//! Play Mode Controller and Event Dispatcher for BabyLock
//! - Coordinates Theme Loader, Audio Mixer, Overlay Window, Phonics, Pitch Scale, and Drawing
//! - Rate limiting (`min_trigger_interval_ms`) to avoid noisy clatter during frantic mashing
//! - No-repeat random picker (never repeats same pair twice consecutively)
//! - Key auto-repeat suppression (ignores repeated events from held keys)
//! - Quiet-after timer to prevent toddler/pet overstimulation
//! - Fully active when locked; drops audio and overlay on unlock for near-zero idle memory

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::assets::{load_theme_to_cache, ActiveThemeCache};
use crate::audio::{AudioEngine, VolumeLevel, VoiceSpeed};
use crate::config::PlayConfig;
use crate::drawing::DrawingState;
use crate::family::FamilyPicturesConfig;
use crate::categories::{get_category_item, load_or_synthesize_category_audio, LearningCategory};
use crate::overlay::OverlayManager;
use crate::phonics::{
    get_number_item, load_family_voice_audio, load_or_synthesize_number_audio,
    load_theme_item_voice_audio, NumberItem, VoiceSource,
};
use crate::pitch_scale::{
    get_key_note, synthesize_note, synthesize_percussion, InstrumentType,
};

pub static PLAY_MODE_ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyBehaviorMode {
    Random,
    Letters,
    Fruits,
    Vegetables,
    Animals,
    BodyParts,
    Scale,
    Drawing,
    Family,
}

impl KeyBehaviorMode {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "letters" | "phonics" => KeyBehaviorMode::Letters,
            "fruits" | "fruit" => KeyBehaviorMode::Fruits,
            "vegetables" | "veggies" | "vegetable" => KeyBehaviorMode::Vegetables,
            "animals" | "animal" => KeyBehaviorMode::Animals,
            "body_parts" | "body" | "bodyparts" => KeyBehaviorMode::BodyParts,
            "scale" | "pitch" => KeyBehaviorMode::Scale,
            "drawing" => KeyBehaviorMode::Drawing,
            "family" | "family_pictures" | "family_mode" => KeyBehaviorMode::Family,
            _ => KeyBehaviorMode::Random,
        }
    }

    pub fn to_str(&self) -> &'static str {
        match self {
            KeyBehaviorMode::Random => "random",
            KeyBehaviorMode::Letters => "letters",
            KeyBehaviorMode::Fruits => "fruits",
            KeyBehaviorMode::Vegetables => "vegetables",
            KeyBehaviorMode::Animals => "animals",
            KeyBehaviorMode::BodyParts => "body_parts",
            KeyBehaviorMode::Scale => "scale",
            KeyBehaviorMode::Drawing => "drawing",
            KeyBehaviorMode::Family => "family",
        }
    }
}

pub struct PlayModeEngine {
    pub config: PlayConfig,
    pub audio: Option<AudioEngine>,
    pub overlay: Option<OverlayManager>,
    pub theme_cache: ActiveThemeCache,
    pub drawing_state: DrawingState,
    pub family_config: FamilyPicturesConfig,
    pub family_indices: HashMap<char, usize>,
    pub held_keys: HashSet<u16>,
    pub last_trigger_time_ms: u64,
    pub last_picked_index: Option<usize>,
    pub last_phonics_key: Option<u16>,
    pub lock_start_time_ms: u64,
}

impl PlayModeEngine {
    pub fn new(cfg: &PlayConfig, lock_start_ms: u64) -> Self {
        let mut theme_cache = ActiveThemeCache::empty();
        load_theme_to_cache(&cfg.theme, &mut theme_cache);

        let vol_level = VolumeLevel::from_str(&cfg.volume);
        let audio = if cfg.sounds {
            AudioEngine::start(vol_level)
        } else {
            None
        };

        let overlay = if cfg.visuals || cfg.mode.eq_ignore_ascii_case("drawing") {
            OverlayManager::new(cfg.max_visuals as usize)
        } else {
            None
        };

        PLAY_MODE_ACTIVE.store(true, Ordering::SeqCst);

        Self {
            config: cfg.clone(),
            audio,
            overlay,
            theme_cache,
            drawing_state: DrawingState::new(),
            family_config: FamilyPicturesConfig::load_or_default(),
            family_indices: HashMap::new(),
            held_keys: HashSet::new(),
            last_trigger_time_ms: 0,
            last_picked_index: None,
            last_phonics_key: None,
            lock_start_time_ms: lock_start_ms,
        }
    }

    pub fn reload_family_config(&mut self) {
        self.family_config = FamilyPicturesConfig::load_or_default();
    }

    pub fn reload_theme(&mut self) {
        load_theme_to_cache(&self.config.theme, &mut self.theme_cache);
        if let Some(ov) = &mut self.overlay {
            ov.unload_images();
        }
    }

    pub fn set_volume(&mut self, vol: VolumeLevel) {
        if let Some(aud) = &self.audio {
            aud.set_volume(vol);
        }
    }

    pub fn is_quiet_time(&self, now_ms: u64) -> bool {
        if self.config.quiet_after_minutes > 0 {
            let quiet_threshold_ms = self.config.quiet_after_minutes as u64 * 60 * 1000;
            now_ms.saturating_sub(self.lock_start_time_ms) > quiet_threshold_ms
        } else {
            false
        }
    }

    pub fn on_key_down(&mut self, vk: u16, now_ms: u64) {
        // 1. Ignore auto-repeat: if key is already held down, do nothing
        if self.held_keys.contains(&vk) {
            return;
        }

        // 2. Visual Busy Guard: If a visual is currently showing on screen and has not vanished properly,
        // ignore any subsequent key presses so the child can admire the shiny, bulky card without overlap or interruption!
        if self.config.visuals {
            if let Some(ov) = &self.overlay {
                if ov.has_active_visuals(now_ms) {
                    return;
                }
            }
        }

        self.held_keys.insert(vk);

        // 3. Check quiet-after timer
        if self.is_quiet_time(now_ms) {
            return;
        }

        // 4. Global rate limiting (prevents noisy clattering during frantic mashing)
        let min_interval = if self.config.pet_mode {
            self.config.min_trigger_interval_ms.max(260) as u64
        } else {
            self.config.min_trigger_interval_ms as u64
        };

        if now_ms.saturating_sub(self.last_trigger_time_ms) < min_interval {
            return;
        }
        self.last_trigger_time_ms = now_ms;

        // 5. Critical: If ANY digit (0-9) was pressed, ALWAYS display the animated number card & voice!
        if let Some(num_item) = get_number_item(vk) {
            self.handle_number_key(vk, &num_item, now_ms);
            return;
        }

        // 6. Dispatch based on Key Behavior Mode (Strict mode separation)
        let mode = KeyBehaviorMode::from_str(&self.config.mode);
        match mode {
            KeyBehaviorMode::Family => self.handle_family_mode(vk, now_ms),
            KeyBehaviorMode::Fruits => self.handle_category_or_letters_mode(LearningCategory::Fruits, vk, now_ms),
            KeyBehaviorMode::Vegetables => self.handle_category_or_letters_mode(LearningCategory::Vegetables, vk, now_ms),
            KeyBehaviorMode::Animals => self.handle_category_or_letters_mode(LearningCategory::Animals, vk, now_ms),
            KeyBehaviorMode::BodyParts => self.handle_category_or_letters_mode(LearningCategory::BodyParts, vk, now_ms),
            KeyBehaviorMode::Letters => {
                let cat = LearningCategory::from_str(&self.config.category);
                self.handle_category_or_letters_mode(cat, vk, now_ms);
            }
            KeyBehaviorMode::Scale => self.handle_scale_mode(vk, now_ms),
            KeyBehaviorMode::Drawing => self.handle_drawing_key(vk, now_ms),
            KeyBehaviorMode::Random => {
                if self.config.family_mode || self.family_config.enabled {
                    self.handle_family_mode(vk, now_ms);
                } else {
                    self.handle_random_pair(vk, now_ms);
                }
            }
        }
    }

    pub fn on_key_up(&mut self, vk: u16) {
        self.held_keys.remove(&vk);
    }

    pub fn on_mouse_move(&mut self, x: f32, y: f32, now_ms: u64) {
        let mode = KeyBehaviorMode::from_str(&self.config.mode);
        if mode == KeyBehaviorMode::Drawing {
            self.drawing_state.set_brush_pos(x, y, now_ms);
            if let Some(ov) = &mut self.overlay {
                // Ensure overlay is ticking to render brush movements
                ov.render_frame(now_ms, Some(&mut self.drawing_state));
            }
        }
    }

    pub fn on_mouse_click(&mut self, now_ms: u64) {
        let mode = KeyBehaviorMode::from_str(&self.config.mode);
        if mode == KeyBehaviorMode::Drawing {
            self.drawing_state.on_mouse_click(now_ms);

            // Play soft pop sound
            if self.config.sounds {
                if let Some(aud) = &self.audio {
                    aud.play_sound(
                        9999,
                        Arc::clone(&self.drawing_state.pop_sound_samples),
                        1.0,
                    );
                }
            }

            if let Some(ov) = &mut self.overlay {
                ov.render_frame(now_ms, Some(&mut self.drawing_state));
            }
        }
    }

    pub fn on_animation_tick(&mut self, now_ms: u64) {
        let mode = KeyBehaviorMode::from_str(&self.config.mode);
        let is_drawing = mode == KeyBehaviorMode::Drawing;

        if let Some(ov) = &mut self.overlay {
            if is_drawing {
                self.drawing_state.update(now_ms, 0.025);
                ov.render_frame(now_ms, Some(&mut self.drawing_state));
            } else {
                ov.render_frame(now_ms, None);
            }
        }
    }

    // =========================================================================
    // Mode Handlers
    // =========================================================================

    fn handle_random_pair(&mut self, _vk: u16, now_ms: u64) {
        if self.theme_cache.pairs.is_empty() {
            return;
        }

        let num_pairs = self.theme_cache.pairs.len();
        let picked_idx = pick_random_no_repeat(num_pairs, self.last_picked_index, now_ms);
        self.last_picked_index = Some(picked_idx);

        let pair = self.theme_cache.pairs[picked_idx].clone();

        // 1. Play sound effect and cute voice pronunciation
        if self.config.sounds {
            if let Some(aud) = &self.audio {
                if let Some(samples) = self.theme_cache.get_sound(&pair.sound_path) {
                    aud.play_sound(picked_idx, samples, 0.9);
                }

                // Also play cute voice pronunciation for the card item!
                let voice_src = VoiceSource::from_str(&self.config.voice);
                let voice_speed = VoiceSpeed::from_str(&self.config.voice_speed);
                if let Some(voice_samples) = load_theme_item_voice_audio(&pair.label, voice_src, voice_speed) {
                    aud.play_sound(1000 + picked_idx, voice_samples, 1.0);
                }
            }
        }

        // 2. Spawn Visual
        if self.config.visuals {
            if let Some(ov) = &mut self.overlay {
                ov.spawn_visual(
                    pair.image_path,
                    pair.label,
                    self.config.pet_mode,
                    now_ms,
                );
            }
        }
    }

    fn handle_number_key(&mut self, vk: u16, num_item: &NumberItem, now_ms: u64) {
        let voice_src = VoiceSource::from_str(&self.config.voice);
        let voice_speed = VoiceSpeed::from_str(&self.config.voice_speed);
        if self.config.sounds {
            if let Some(aud) = &self.audio {
                if let Some(samples) = load_or_synthesize_number_audio(num_item, voice_src, voice_speed) {
                    aud.play_sound(vk as usize, samples, 1.0);
                }
            }
        }

        if self.config.visuals {
            if let Some(ov) = &mut self.overlay {
                let card_path = crate::assets::get_number_card_path(num_item.digit);
                let label = format!("{} \u{2014} {}", num_item.digit, num_item.name.to_uppercase());
                ov.spawn_visual(card_path, label, self.config.pet_mode, now_ms);
            }
        }
    }

    fn handle_category_or_letters_mode(&mut self, cat: LearningCategory, vk: u16, now_ms: u64) {
        let is_repeat = self.last_phonics_key == Some(vk);
        self.last_phonics_key = Some(vk);

        if let Some(item) = get_category_item(cat, vk) {
            // A-Z letter pressed in selected subsection!
            let voice_src = VoiceSource::from_str(&self.config.voice);
            let voice_speed = VoiceSpeed::from_str(&self.config.voice_speed);

            if self.config.sounds {
                if let Some(aud) = &self.audio {
                    if let Some(samples) = load_or_synthesize_category_audio(cat, &item, voice_src, &self.config.speech_style, is_repeat, voice_speed) {
                        aud.play_sound(vk as usize, samples, 1.0);
                    }
                }
            }

            if self.config.visuals {
                if let Some(ov) = &mut self.overlay {
                    let card_path = crate::assets::get_category_card_path(cat, item.letter);
                    let is_simple = self.config.speech_style.eq_ignore_ascii_case("simple") || is_repeat;
                    let label = if is_simple {
                        format!("{}: {}!", item.letter, item.word)
                    } else {
                        format!("{} is for {}", item.letter, item.word)
                    };
                    ov.spawn_visual(card_path, label, self.config.pet_mode, now_ms);
                }
            }
        } else if let Some(num_item) = get_number_item(vk) {
            // 0-9 number pressed
            self.handle_number_key(vk, &num_item, now_ms);
        } else {
            // Neutral key: Space, Enter, Backspace, Esc, Arrows, Shift, etc.
            if self.config.sounds {
                if let Some(aud) = &self.audio {
                    let chime = synthesize_note(523.25, InstrumentType::Chime);
                    aud.play_sound(999, chime, 0.85);
                }
            }

            // Always spawn a celebratory visual so every key press produces rich feedback!
            if self.config.visuals {
                if let Some(ov) = &mut self.overlay {
                    let celebration_items = [
                        ("themes/musical/img_sparkle_star.png", "⭐ Super Star!"),
                        ("themes/musical/img_rainbow_bubble.png", "🫧 Rainbow Bubble!"),
                        ("themes/musical/img_giggling_sun.png", "🌞 Giggling Sun!"),
                        ("themes/musical/img_color_balloons.png", "🎈 Party Balloons!"),
                        ("themes/vehicles/img_steam_train.png", "🚂 Choo Choo Train!"),
                        ("themes/farm/img_happy_puppy.png", "🐶 Happy Puppy!"),
                    ];
                    let idx = ((now_ms / 150) as usize) % celebration_items.len();
                    let (rel, label) = celebration_items[idx];
                    let card_path = crate::assets::resolve_asset_path(std::path::Path::new(rel))
                        .unwrap_or_else(|| PathBuf::from(rel));
                    ov.spawn_visual(card_path, label.to_string(), self.config.pet_mode, now_ms);
                }
            }
        }
    }

    fn handle_family_mode(&mut self, vk: u16, now_ms: u64) {
        if !(0x41..=0x5A).contains(&vk) {
            // If not an A-Z letter (e.g. 0-9 digits or celebration key), delegate to category/digits handler
            let cat = LearningCategory::from_str(&self.config.category);
            self.handle_category_or_letters_mode(cat, vk, now_ms);
            return;
        }

        let letter = (vk as u8) as char;
        let pictures = self.family_config.get_pictures(letter);

        if !pictures.is_empty() {
            let num_pics = pictures.len();
            let cur_idx = self.family_indices.get(&letter).copied().unwrap_or(0) % num_pics;
            let pic = &pictures[cur_idx];
            // Advance to next picture for subsequent presses of this same letter
            self.family_indices.insert(letter, (cur_idx + 1) % num_pics);

            // 1. Play cheerful audio & speech pronunciation
            if self.config.sounds {
                if let Some(aud) = &self.audio {
                    // Play sweet musical chime
                    let chime = synthesize_note(587.33, InstrumentType::Chime); // D5
                    aud.play_sound(vk as usize, chime, 0.9);

                    // Speak the family picture's label: "<Letter> is for <Label>"!
                    let voice_src = VoiceSource::from_str(&self.config.voice);
                    let voice_speed = VoiceSpeed::from_str(&self.config.voice_speed);
                    if let Some(voice_samples) = load_family_voice_audio(letter, &pic.label, voice_src, voice_speed) {
                        aud.play_sound(2000 + vk as usize, voice_samples, 1.0);
                    }
                }
            }

            // 2. Spawn animated visual card
            if self.config.visuals {
                if let Some(ov) = &mut self.overlay {
                    let path = PathBuf::from(&pic.path);
                    let label = if num_pics > 1 {
                        format!("{}: {} (#{}/{})", letter, pic.label, cur_idx + 1, num_pics)
                    } else {
                        format!("{}: {}", letter, pic.label)
                    };
                    ov.spawn_visual(path, label, self.config.pet_mode, now_ms);
                }
            }
        } else {
            // Fallback to active category card if no custom picture configured for this letter
            let cat = LearningCategory::from_str(&self.config.category);
            self.handle_category_or_letters_mode(cat, vk, now_ms);
        }
    }

    fn handle_scale_mode(&mut self, vk: u16, now_ms: u64) {
        let inst = InstrumentType::from_str(&self.config.instrument);

        if let Some(note) = get_key_note(vk) {
            if self.config.sounds {
                if let Some(aud) = &self.audio {
                    let samples = synthesize_note(note.freq, inst);
                    aud.play_sound(vk as usize, samples, 1.0);
                }
            }

            if self.config.visuals {
                if let Some(ov) = &mut self.overlay {
                    let img_path = crate::assets::resolve_asset_path(std::path::Path::new("themes/musical/img_rainbow_bubble.png"))
                        .unwrap_or_else(|| PathBuf::from("img_rainbow_bubble.png"));
                    let label = format!("🎵 Note: {}", note.name);
                    ov.spawn_visual(img_path, label, self.config.pet_mode, now_ms);
                }
            }
        } else if let Some((perc_name, samples)) = synthesize_percussion(vk) {
            if self.config.sounds {
                if let Some(aud) = &self.audio {
                    aud.play_sound(vk as usize, samples, 1.0);
                }
            }

            if self.config.visuals {
                if let Some(ov) = &mut self.overlay {
                    let img_path = crate::assets::resolve_asset_path(std::path::Path::new("themes/musical/img_sparkle_star.png"))
                        .unwrap_or_else(|| PathBuf::from("img_sparkle_star.png"));
                    ov.spawn_visual(img_path, perc_name.to_string(), self.config.pet_mode, now_ms);
                }
            }
        }
    }

    fn handle_drawing_key(&mut self, _vk: u16, now_ms: u64) {
        let (sw, sh) = if let Some(ov) = &self.overlay {
            (ov.screen_w as f32, ov.screen_h as f32)
        } else {
            (1920.0, 1080.0)
        };

        self.drawing_state.on_key_press(now_ms, sw, sh);

        if self.config.sounds {
            if let Some(aud) = &self.audio {
                let note = synthesize_note(659.25, InstrumentType::Xylophone);
                aud.play_sound(777, note, 0.8);
            }
        }

        if let Some(ov) = &mut self.overlay {
            ov.render_frame(now_ms, Some(&mut self.drawing_state));
        }
    }
}

impl Drop for PlayModeEngine {
    fn drop(&mut self) {
        PLAY_MODE_ACTIVE.store(false, Ordering::SeqCst);
        if let Some(aud) = &mut self.audio {
            aud.stop();
        }
        self.theme_cache.clear();
        self.drawing_state.clear();
    }
}

pub fn pick_random_no_repeat(
    total: usize,
    last_picked: Option<usize>,
    seed: u64,
) -> usize {
    if total <= 1 {
        return 0;
    }

    let mut candidate = ((seed ^ (seed >> 13)) as usize) % total;
    if Some(candidate) == last_picked {
        candidate = (candidate + 1) % total;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pick_random_no_repeat() {
        for i in 0..100 {
            let last = Some(3);
            let next = pick_random_no_repeat(5, last, i * 7919);
            assert_ne!(next, 3);
            assert!(next < 5);
        }
    }

    #[test]
    fn test_key_behavior_mode_conversion() {
        assert_eq!(KeyBehaviorMode::from_str("random"), KeyBehaviorMode::Random);
        assert_eq!(KeyBehaviorMode::from_str("letters"), KeyBehaviorMode::Letters);
        assert_eq!(KeyBehaviorMode::from_str("scale"), KeyBehaviorMode::Scale);
        assert_eq!(KeyBehaviorMode::from_str("drawing"), KeyBehaviorMode::Drawing);
    }

    #[test]
    fn test_quiet_time_check() {
        let mut cfg = PlayConfig::default();
        cfg.quiet_after_minutes = 10;
        let engine = PlayModeEngine::new(&cfg, 1000);
        // At 5 minutes (300,000 ms), quiet time is false
        assert!(!engine.is_quiet_time(1000 + 5 * 60 * 1000));
        // At 11 minutes (660,000 ms), quiet time is true
        assert!(engine.is_quiet_time(1000 + 11 * 60 * 1000));
    }

    #[test]
    fn test_held_keys_auto_repeat() {
        let cfg = PlayConfig::default();
        let mut engine = PlayModeEngine::new(&cfg, 1000);
        let vk = 0x41; // 'A'
        assert!(!engine.held_keys.contains(&vk));

        engine.on_key_down(vk, 1100);
        assert!(engine.held_keys.contains(&vk));

        // Key up releases it
        engine.on_key_up(vk);
        assert!(!engine.held_keys.contains(&vk));
    }

    #[test]
    fn test_letters_mode_neutral_key_handling() {
        let mut cfg = PlayConfig::default();
        cfg.mode = "letters".to_string();
        cfg.visuals = true;
        cfg.sounds = false;
        let mut engine = PlayModeEngine::new(&cfg, 1000);

        // Neutral key: Space (0x20)
        engine.on_key_down(0x20, 1200);
        assert!(engine.held_keys.contains(&0x20));
        engine.on_key_up(0x20);

        // Neutral key: Enter (0x0D) after Space has vanished (1200 + 3000 = 4200ms)
        engine.on_key_down(0x0D, 4300);
        assert!(engine.held_keys.contains(&0x0D));
    }

    #[test]
    fn test_visual_busy_guard() {
        let mut cfg = PlayConfig::default();
        cfg.mode = "letters".to_string();
        cfg.visuals = true;
        cfg.sounds = false;
        let mut engine = PlayModeEngine::new(&cfg, 1000);

        // Toddler presses 'A' (0x41) at t = 1100ms
        engine.on_key_down(0x41, 1100);
        assert_eq!(engine.last_phonics_key, Some(0x41));

        // If overlay window was created, verify active visuals logic
        if let Some(ov) = &engine.overlay {
            assert!(ov.has_active_visuals(1500));
            assert!(ov.has_active_visuals(2500));
            assert!(ov.has_active_visuals(4000));
            // Vanished after 3000ms duration (1100 + 3000 = 4100ms)
            assert!(!ov.has_active_visuals(4150));
        }

        // Toddler immediately mashes 'B' (0x42) at t = 1500ms while 'A' is still showing
        engine.on_key_down(0x42, 1500);
        // If overlay is present, 'B' was blocked by the visual busy guard:
        if engine.overlay.is_some() {
            // Last phonics key remains 'A' and 'B' was not registered
            assert_eq!(engine.last_phonics_key, Some(0x41));
            assert!(!engine.held_keys.contains(&0x42));
        }

        // Once 'A' has completely vanished at t = 4200ms, pressing 'B' is accepted!
        engine.on_key_down(0x42, 4200);
        assert_eq!(engine.last_phonics_key, Some(0x42));
        assert!(engine.held_keys.contains(&0x42));
    }
}

