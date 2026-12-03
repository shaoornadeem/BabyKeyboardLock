//! Themes and Asset Loader for BabyLock Play Mode
//! - Data-driven themes via `theme.toml`
//! - Loads from `%APPDATA%\BabyLock\themes\` and embedded defaults
//! - Lazy audio decoding and memory cache (dropped on theme change / unlock)
//! - Support for "Mixed" theme (picks randomly across all active packs)
//! - Explorer launch for `%APPDATA%\BabyLock\themes`

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use serde::Deserialize;
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::audio::decode_wav_to_16bit_mono;
use crate::categories::LearningCategory;
use crate::config::get_app_dir;

#[derive(Debug, Clone, Deserialize)]
pub struct ThemePairToml {
    pub image: String,
    pub sound: String,
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ThemeToml {
    pub name: String,
    #[serde(rename = "pair", default)]
    pub pairs: Vec<ThemePairToml>,
}

#[derive(Debug, Clone)]
pub struct ThemePairItem {
    pub image_path: PathBuf,
    pub sound_path: PathBuf,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct ThemeInfo {
    pub id: String,
    pub display_name: String,
    pub pairs: Vec<ThemePairItem>,
}

pub struct ActiveThemeCache {
    pub theme_id: String,
    pub display_name: String,
    pub pairs: Vec<ThemePairItem>,
    pub decoded_sounds: HashMap<PathBuf, Arc<Vec<i16>>>,
}

impl ActiveThemeCache {
    pub fn empty() -> Self {
        Self {
            theme_id: String::new(),
            display_name: String::new(),
            pairs: Vec::new(),
            decoded_sounds: HashMap::new(),
        }
    }

    pub fn get_sound(&mut self, path: &Path) -> Option<Arc<Vec<i16>>> {
        if let Some(cached) = self.decoded_sounds.get(path) {
            return Some(Arc::clone(cached));
        }

        if path.exists() {
            if let Ok(bytes) = fs::read(path) {
                if let Ok(samples) = decode_wav_to_16bit_mono(&bytes) {
                    let arc = Arc::new(samples);
                    self.decoded_sounds.insert(path.to_path_buf(), Arc::clone(&arc));
                    return Some(arc);
                }
            }
        }

        None
    }

    pub fn clear(&mut self) {
        self.theme_id.clear();
        self.display_name.clear();
        self.pairs.clear();
        self.decoded_sounds.clear();
    }
}

pub fn get_themes_dir() -> PathBuf {
    let p = get_app_dir().join("themes");
    let _ = fs::create_dir_all(&p);
    p
}

pub fn open_themes_folder() {
    let path = get_themes_dir();
    let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            windows::core::w!("explore"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

// Embedded default theme data definitions
static EMBEDDED_THEMES: &[(&str, &str, &[(&str, &[u8], &str, &[u8], &str)])] = &[
    (
        "farm",
        "Farm & Cute Animals",
        &[
            (
                "img_friendly_cow.png", include_bytes!("../assets/themes/farm/img_friendly_cow.png"),
                "snd_cow_moo.wav", include_bytes!("../assets/themes/farm/snd_cow_moo.wav"),
                "Cow"
            ),
            (
                "img_happy_puppy.png", include_bytes!("../assets/themes/farm/img_happy_puppy.png"),
                "snd_dog_happy_bark.wav", include_bytes!("../assets/themes/farm/snd_dog_happy_bark.wav"),
                "Puppy"
            ),
            (
                "img_playful_kitten.png", include_bytes!("../assets/themes/farm/img_playful_kitten.png"),
                "snd_cat_soft_meow.wav", include_bytes!("../assets/themes/farm/snd_cat_soft_meow.wav"),
                "Kitten"
            ),
            (
                "img_yellow_duckling.png", include_bytes!("../assets/themes/farm/img_yellow_duckling.png"),
                "snd_duck_quack.wav", include_bytes!("../assets/themes/farm/snd_duck_quack.wav"),
                "Duckling"
            ),
            (
                "img_smiling_pig.png", include_bytes!("../assets/themes/farm/img_smiling_pig.png"),
                "snd_pig_oink.wav", include_bytes!("../assets/themes/farm/snd_pig_oink.wav"),
                "Pig"
            ),
            (
                "img_lion_cub.png", include_bytes!("../assets/themes/farm/img_lion_cub.png"),
                "snd_lion_roar_soft.wav", include_bytes!("../assets/themes/farm/snd_lion_roar_soft.wav"),
                "Lion Cub"
            ),
            (
                "img_little_frog.png", include_bytes!("../assets/themes/farm/img_little_frog.png"),
                "snd_frog_ribbit.wav", include_bytes!("../assets/themes/farm/snd_frog_ribbit.wav"),
                "Frog"
            ),
        ]
    ),
    (
        "musical",
        "Musical & Sensory",
        &[
            (
                "img_sparkle_star.png", include_bytes!("../assets/themes/musical/img_sparkle_star.png"),
                "snd_xylophone_c5.wav", include_bytes!("../assets/themes/musical/snd_xylophone_c5.wav"),
                "Sparkle Star"
            ),
            (
                "img_rainbow_bubble.png", include_bytes!("../assets/themes/musical/img_rainbow_bubble.png"),
                "snd_bubble_pop.wav", include_bytes!("../assets/themes/musical/snd_bubble_pop.wav"),
                "Rainbow Bubble"
            ),
            (
                "img_giggling_sun.png", include_bytes!("../assets/themes/musical/img_giggling_sun.png"),
                "snd_baby_giggle.wav", include_bytes!("../assets/themes/musical/snd_baby_giggle.wav"),
                "Giggling Sun"
            ),
            (
                "img_magic_wand.png", include_bytes!("../assets/themes/musical/img_magic_wand.png"),
                "snd_fairy_chimes.wav", include_bytes!("../assets/themes/musical/snd_fairy_chimes.wav"),
                "Magic Wand"
            ),
            (
                "img_color_balloons.png", include_bytes!("../assets/themes/musical/img_color_balloons.png"),
                "snd_party_horn_soft.wav", include_bytes!("../assets/themes/musical/snd_party_horn_soft.wav"),
                "Balloons"
            ),
            (
                "img_piano_key_red.png", include_bytes!("../assets/themes/musical/img_piano_key_red.png"),
                "snd_piano_note_do.wav", include_bytes!("../assets/themes/musical/snd_piano_note_do.wav"),
                "Piano Key"
            ),
        ]
    ),
    (
        "vehicles",
        "Vehicles & Action",
        &[
            (
                "img_red_firetruck.png", include_bytes!("../assets/themes/vehicles/img_red_firetruck.png"),
                "snd_truck_honk.wav", include_bytes!("../assets/themes/vehicles/snd_truck_honk.wav"),
                "Firetruck"
            ),
            (
                "img_steam_train.png", include_bytes!("../assets/themes/vehicles/img_steam_train.png"),
                "snd_train_choo_choo.wav", include_bytes!("../assets/themes/vehicles/snd_train_choo_choo.wav"),
                "Steam Train"
            ),
            (
                "img_cartoon_airplane.png", include_bytes!("../assets/themes/vehicles/img_cartoon_airplane.png"),
                "snd_airplane_whoosh.wav", include_bytes!("../assets/themes/vehicles/snd_airplane_whoosh.wav"),
                "Airplane"
            ),
            (
                "img_race_car.png", include_bytes!("../assets/themes/vehicles/img_race_car.png"),
                "snd_car_vroom.wav", include_bytes!("../assets/themes/vehicles/snd_car_vroom.wav"),
                "Race Car"
            ),
            (
                "img_tugboat.png", include_bytes!("../assets/themes/vehicles/img_tugboat.png"),
                "snd_boat_horn.wav", include_bytes!("../assets/themes/vehicles/snd_boat_horn.wav"),
                "Tugboat"
            ),
        ]
    ),
    (
        "pets",
        "Pet Triggers",
        &[
            (
                "img_rubber_bone.png", include_bytes!("../assets/themes/pets/img_rubber_bone.png"),
                "snd_squeaky_toy.wav", include_bytes!("../assets/themes/pets/snd_squeaky_toy.wav"),
                "Rubber Bone"
            ),
            (
                "img_tennis_ball.png", include_bytes!("../assets/themes/pets/img_tennis_ball.png"),
                "snd_ball_bounce.wav", include_bytes!("../assets/themes/pets/snd_ball_bounce.wav"),
                "Tennis Ball"
            ),
            (
                "img_treat_bag.png", include_bytes!("../assets/themes/pets/img_treat_bag.png"),
                "snd_snack_rustle.wav", include_bytes!("../assets/themes/pets/snd_snack_rustle.wav"),
                "Treat Bag"
            ),
            (
                "img_red_laser_dot.png", include_bytes!("../assets/themes/pets/img_red_laser_dot.png"),
                "snd_bird_chirp_fast.wav", include_bytes!("../assets/themes/pets/snd_bird_chirp_fast.wav"),
                "Laser Dot"
            ),
            (
                "img_swimming_fish.png", include_bytes!("../assets/themes/pets/img_swimming_fish.png"),
                "snd_water_splash.wav", include_bytes!("../assets/themes/pets/snd_water_splash.wav"),
                "Fish"
            ),
        ]
    ),
];

// Embedded default phonics flashcard cards (A-Z)
static EMBEDDED_PHONICS: &[(&str, &[u8])] = &[
    ("a.png", include_bytes!("../assets/phonics/a.png")),
    ("b.png", include_bytes!("../assets/phonics/b.png")),
    ("c.png", include_bytes!("../assets/phonics/c.png")),
    ("d.png", include_bytes!("../assets/phonics/d.png")),
    ("e.png", include_bytes!("../assets/phonics/e.png")),
    ("f.png", include_bytes!("../assets/phonics/f.png")),
    ("g.png", include_bytes!("../assets/phonics/g.png")),
    ("h.png", include_bytes!("../assets/phonics/h.png")),
    ("i.png", include_bytes!("../assets/phonics/i.png")),
    ("j.png", include_bytes!("../assets/phonics/j.png")),
    ("k.png", include_bytes!("../assets/phonics/k.png")),
    ("l.png", include_bytes!("../assets/phonics/l.png")),
    ("m.png", include_bytes!("../assets/phonics/m.png")),
    ("n.png", include_bytes!("../assets/phonics/n.png")),
    ("o.png", include_bytes!("../assets/phonics/o.png")),
    ("p.png", include_bytes!("../assets/phonics/p.png")),
    ("q.png", include_bytes!("../assets/phonics/q.png")),
    ("r.png", include_bytes!("../assets/phonics/r.png")),
    ("s.png", include_bytes!("../assets/phonics/s.png")),
    ("t.png", include_bytes!("../assets/phonics/t.png")),
    ("u.png", include_bytes!("../assets/phonics/u.png")),
    ("v.png", include_bytes!("../assets/phonics/v.png")),
    ("w.png", include_bytes!("../assets/phonics/w.png")),
    ("x.png", include_bytes!("../assets/phonics/x.png")),
    ("y.png", include_bytes!("../assets/phonics/y.png")),
    ("z.png", include_bytes!("../assets/phonics/z.png")),
];

// Embedded default number cards (0-9)
static EMBEDDED_NUMBERS: &[(&str, &[u8])] = &[
    ("0.png", include_bytes!("../assets/numbers/0.png")),
    ("1.png", include_bytes!("../assets/numbers/1.png")),
    ("2.png", include_bytes!("../assets/numbers/2.png")),
    ("3.png", include_bytes!("../assets/numbers/3.png")),
    ("4.png", include_bytes!("../assets/numbers/4.png")),
    ("5.png", include_bytes!("../assets/numbers/5.png")),
    ("6.png", include_bytes!("../assets/numbers/6.png")),
    ("7.png", include_bytes!("../assets/numbers/7.png")),
    ("8.png", include_bytes!("../assets/numbers/8.png")),
    ("9.png", include_bytes!("../assets/numbers/9.png")),
];

/// Ensures default themes are extracted to `%APPDATA%\BabyLock\themes\` if not already present
pub fn ensure_default_themes_extracted() {
    let themes_dir = get_themes_dir();
    for (id, name, pairs) in EMBEDDED_THEMES {
        let dir = themes_dir.join(id);
        let _ = fs::create_dir_all(&dir);

        let toml_file = dir.join("theme.toml");
        if !toml_file.exists() {
            let mut content = format!("name = \"{}\"\n\n", name);
            for (img, _, snd, _, label) in *pairs {
                content.push_str(&format!(
                    "[[pair]]\nimage = \"{}\"\nsound = \"{}\"\nlabel = \"{}\"\n\n",
                    img, snd, label
                ));
            }
            let _ = fs::write(&toml_file, content);
        }

        for (img, img_bytes, snd, snd_bytes, _) in *pairs {
            let img_p = dir.join(img);
            if !img_p.exists() {
                let _ = fs::write(img_p, img_bytes);
            }
            let snd_p = dir.join(snd);
            if !snd_p.exists() {
                let _ = fs::write(snd_p, snd_bytes);
            }
        }
    }
}

/// Ensures default phonics cards are extracted to `%APPDATA%\BabyLock\phonics\`
pub fn ensure_default_phonics_extracted() {
    let phonics_dir = get_app_dir().join("phonics");
    let _ = fs::create_dir_all(&phonics_dir);

    for (file_name, bytes) in EMBEDDED_PHONICS {
        let p = phonics_dir.join(file_name);
        let needs_write = match fs::metadata(&p) {
            Ok(meta) => meta.len() != bytes.len() as u64,
            Err(_) => true,
        };
        if needs_write {
            let _ = fs::write(p, bytes);
        }
    }
}

/// Ensures default number cards are extracted to `%APPDATA%\BabyLock\numbers\`
pub fn ensure_default_numbers_extracted() {
    let numbers_dir = get_app_dir().join("numbers");
    let _ = fs::create_dir_all(&numbers_dir);

    for (file_name, bytes) in EMBEDDED_NUMBERS {
        let p = numbers_dir.join(file_name);
        let needs_write = match fs::metadata(&p) {
            Ok(meta) => meta.len() != bytes.len() as u64,
            Err(_) => true,
        };
        if needs_write {
            let _ = fs::write(p, bytes);
        }
    }
}

/// Ensures default cute voices are synced to `%APPDATA%\BabyLock\voice\`
pub fn ensure_default_voices_extracted() {
    let app_voice_dir = get_app_dir().join("voice");
    let local_voice_dir = Path::new("assets").join("voice");

    if local_voice_dir.exists() {
        for voice_sub in &["cute_girl", "cute_boy"] {
            let src_dir = local_voice_dir.join(voice_sub);
            let dst_dir = app_voice_dir.join(voice_sub);
            let _ = fs::create_dir_all(&dst_dir);
            if let Ok(entries) = fs::read_dir(&src_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        if let Some(file_name) = path.file_name() {
                            let dst_file = dst_dir.join(file_name);
                            if !dst_file.exists() {
                                let _ = fs::copy(&path, &dst_file);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Ensures default category cards (fruits, vegetables, animals, body_parts) are synced to `%APPDATA%\BabyLock\{category}\`
pub fn ensure_default_categories_extracted() {
    let app_dir = get_app_dir();
    for cat_name in &["fruits", "vegetables", "animals", "body_parts"] {
        let app_cat_dir = app_dir.join(cat_name);
        let _ = fs::create_dir_all(&app_cat_dir);
        let local_cat_dir = Path::new("assets").join(cat_name);
        if local_cat_dir.exists() {
            if let Ok(entries) = fs::read_dir(&local_cat_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        if let Some(file_name) = path.file_name() {
                            let dst = app_cat_dir.join(file_name);
                            let needs_copy = match (fs::metadata(&path), fs::metadata(&dst)) {
                                (Ok(s), Ok(d)) => s.len() != d.len(),
                                _ => true,
                            };
                            if needs_copy {
                                let _ = fs::copy(&path, &dst);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Discovers all available theme folders in `%APPDATA%\BabyLock\themes\`
pub fn discover_all_themes() -> Vec<ThemeInfo> {
    ensure_default_themes_extracted();
    ensure_default_phonics_extracted();
    ensure_default_numbers_extracted();
    ensure_default_voices_extracted();
    ensure_default_categories_extracted();
    let themes_dir = get_themes_dir();
    let mut result = Vec::new();

    if let Ok(entries) = fs::read_dir(&themes_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let id = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let toml_path = path.join("theme.toml");
                if toml_path.exists() {
                    if let Ok(content) = fs::read_to_string(&toml_path) {
                        if let Ok(parsed) = toml::from_str::<ThemeToml>(&content) {
                            let mut pairs = Vec::new();
                            for p in parsed.pairs {
                                let img_p = path.join(&p.image);
                                let snd_p = path.join(&p.sound);
                                pairs.push(ThemePairItem {
                                    image_path: img_p,
                                    sound_path: snd_p,
                                    label: p.label,
                                });
                            }
                            result.push(ThemeInfo {
                                id,
                                display_name: parsed.name,
                                pairs,
                            });
                        }
                    }
                }
            }
        }
    }

    result
}

/// Loads a theme into cache by ID ("farm", "musical", "vehicles", "pets", "mixed", or custom)
pub fn load_theme_to_cache(theme_id: &str, cache: &mut ActiveThemeCache) {
    let all = discover_all_themes();
    let theme_id_lower = theme_id.to_lowercase();

    if theme_id_lower == "mixed" {
        // Aggregate all pairs across all discovered themes
        let mut mixed_pairs = Vec::new();
        for t in &all {
            mixed_pairs.extend(t.pairs.clone());
        }
        cache.clear();
        cache.theme_id = "mixed".to_string();
        cache.display_name = "Mixed / Random".to_string();
        cache.pairs = mixed_pairs;
        return;
    }

    if let Some(found) = all.iter().find(|t| t.id.eq_ignore_ascii_case(&theme_id_lower)) {
        cache.clear();
        cache.theme_id = found.id.clone();
        cache.display_name = found.display_name.clone();
        cache.pairs = found.pairs.clone();
    } else if let Some(first) = all.first() {
        // Fallback to first available
        cache.clear();
        cache.theme_id = first.id.clone();
        cache.display_name = first.display_name.clone();
        cache.pairs = first.pairs.clone();
    }
}

/// Resolves any relative asset path by searching:
/// 1. Direct path if already absolute and exists
/// 2. %APPDATA%\BabyLock\{subpath}
/// 3. %APPDATA%\BabyLock\{stripped of assets/}
/// 4. Executable parent directory / assets subfolder
/// 5. Current working directory / assets subfolder
pub fn resolve_asset_path(subpath: &Path) -> Option<PathBuf> {
    if subpath.is_absolute() && subpath.exists() {
        return Some(subpath.to_path_buf());
    }

    let app_dir = get_app_dir();

    // 1. Direct subpath in AppData (%APPDATA%\BabyLock\...)
    let p_app = app_dir.join(subpath);
    if p_app.exists() {
        return Some(p_app);
    }

    // 2. Strip "assets/" or "assets\" prefix if present
    if let Ok(stripped) = subpath.strip_prefix("assets") {
        let p_stripped = app_dir.join(stripped);
        if p_stripped.exists() {
            return Some(p_stripped);
        }
    }

    // 3. Executable directory
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p_exe = dir.join(subpath);
            if p_exe.exists() {
                return Some(p_exe);
            }
            let p_exe_assets = dir.join("assets").join(subpath);
            if p_exe_assets.exists() {
                return Some(p_exe_assets);
            }
            if let Ok(stripped) = subpath.strip_prefix("assets") {
                let p_exe_stripped = dir.join("assets").join(stripped);
                if p_exe_stripped.exists() {
                    return Some(p_exe_stripped);
                }
            }
        }
    }

    // 4. Current working directory
    if subpath.exists() {
        return Some(subpath.to_path_buf());
    }
    let p_cwd_assets = Path::new("assets").join(subpath);
    if p_cwd_assets.exists() {
        return Some(p_cwd_assets);
    }
    if let Ok(stripped) = subpath.strip_prefix("assets") {
        let p_cwd_stripped = Path::new("assets").join(stripped);
        if p_cwd_stripped.exists() {
            return Some(p_cwd_stripped);
        }
    }

    None
}

/// Returns the full path to a Phonics card image for the given letter (A-Z)
pub fn get_phonics_card_path(letter: char) -> PathBuf {
    ensure_default_phonics_extracted();
    let file_name = format!("{}.png", letter.to_ascii_lowercase());
    let app_path = get_app_dir().join("phonics").join(&file_name);
    if app_path.exists() {
        return app_path;
    }
    if let Some(res) = resolve_asset_path(&Path::new("phonics").join(&file_name)) {
        return res;
    }
    app_path
}

/// Returns the full path to a Number card image for the given digit (0-9)
pub fn get_number_card_path(digit: char) -> PathBuf {
    ensure_default_numbers_extracted();
    let file_name = format!("{}.png", digit);
    let app_path = get_app_dir().join("numbers").join(&file_name);
    if app_path.exists() {
        return app_path;
    }
    if let Some(res) = resolve_asset_path(&Path::new("numbers").join(&file_name)) {
        return res;
    }
    app_path
}

/// Returns the full path to a category card image for the given letter (A-Z)
pub fn get_category_card_path(cat: LearningCategory, letter: char) -> PathBuf {
    if cat == LearningCategory::Alphabet {
        return get_phonics_card_path(letter);
    }
    ensure_default_categories_extracted();
    let cat_sub = cat.to_str();
    let file_name = format!("{}.png", letter.to_ascii_lowercase());
    let app_path = get_app_dir().join(cat_sub).join(&file_name);
    if app_path.exists() {
        return app_path;
    }
    if let Some(res) = resolve_asset_path(&Path::new(cat_sub).join(&file_name)) {
        return res;
    }
    get_phonics_card_path(letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_theme_toml() {
        let sample = r#"
name = "Test Animals"
[[pair]]
image = "cow.png"
sound = "cow.wav"
label = "Cow"

[[pair]]
image = "dog.png"
sound = "dog.wav"
label = "Dog"
"#;
        let parsed: ThemeToml = toml::from_str(sample).expect("Should parse TOML");
        assert_eq!(parsed.name, "Test Animals");
        assert_eq!(parsed.pairs.len(), 2);
        assert_eq!(parsed.pairs[0].label, "Cow");
    }

    #[test]
    fn test_theme_cache_clear() {
        let mut cache = ActiveThemeCache::empty();
        cache.theme_id = "farm".to_string();
        cache.display_name = "Farm".to_string();
        cache.clear();
        assert!(cache.theme_id.is_empty());
        assert!(cache.pairs.is_empty());
    }

    #[test]
    fn test_phonics_extraction_and_get_card_path() {
        ensure_default_phonics_extracted();
        let path_a = get_phonics_card_path('A');
        assert!(path_a.exists(), "Phonics card for A must exist on disk: {:?}", path_a);
        let path_z = get_phonics_card_path('Z');
        assert!(path_z.exists(), "Phonics card for Z must exist on disk: {:?}", path_z);
    }

    #[test]
    fn test_resolve_asset_path() {
        ensure_default_themes_extracted();
        let resolved = resolve_asset_path(Path::new("themes/musical/img_sparkle_star.png"));
        assert!(resolved.is_some(), "Should resolve img_sparkle_star.png");
        assert!(resolved.unwrap().exists());
    }

    #[test]
    fn test_number_cards_extraction_and_get_card_path() {
        ensure_default_numbers_extracted();
        for digit in ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'] {
            let path = get_number_card_path(digit);
            assert!(path.exists(), "Number card for {} must exist on disk: {:?}", digit, path);
        }
    }
}
