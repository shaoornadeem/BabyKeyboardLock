use std::fs;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, VIRTUAL_KEY,
    VK_0, VK_1, VK_2, VK_3, VK_4, VK_5, VK_6, VK_7, VK_8, VK_9,
    VK_A, VK_B, VK_C, VK_D, VK_E, VK_F, VK_G, VK_H, VK_I, VK_J,
    VK_K, VK_L, VK_M, VK_N, VK_O, VK_P, VK_Q, VK_R, VK_S, VK_T,
    VK_U, VK_V, VK_W, VK_X, VK_Y, VK_Z,
    VK_ESCAPE, VK_SPACE, VK_RETURN, VK_TAB, VK_BACK,
    VK_F1, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6,
    VK_F7, VK_F8, VK_F9, VK_F10, VK_F11, VK_F12,
};
use crate::lock_state::LockMode;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_hotkey_modifiers")]
    pub hotkey_modifiers: Vec<String>,

    #[serde(default = "default_hotkey_key")]
    pub hotkey_key: String,

    #[serde(default = "default_lock_mode")]
    pub lock_mode: String,

    #[serde(default = "default_unlock_hold_keys")]
    pub unlock_hold_keys: Vec<String>,

    #[serde(default = "default_unlock_hold_seconds")]
    pub unlock_hold_seconds: u32,

    #[serde(default = "default_passphrase")]
    pub passphrase: String,

    #[serde(default = "default_true")]
    pub passphrase_enabled: bool,

    #[serde(default = "default_true")]
    pub hotkey_toggle_enabled: bool,

    #[serde(default = "default_true")]
    pub mouse_escape_enabled: bool,

    #[serde(default = "default_mouse_escape_seconds")]
    pub mouse_escape_seconds: u32,

    #[serde(default = "default_auto_unlock_minutes")]
    pub auto_unlock_minutes: u32,

    #[serde(default = "default_true")]
    pub keep_awake_while_locked: bool,

    #[serde(default = "default_true")]
    pub indicator_enabled: bool,

    #[serde(default = "default_indicator_corner")]
    pub indicator_corner: String,

    #[serde(default = "default_indicator_opacity")]
    pub indicator_opacity: u8,

    #[serde(default = "default_true")]
    pub sound_enabled: bool,

    #[serde(default = "default_empty_string")]
    pub lock_sound_path: String,

    #[serde(default = "default_empty_string")]
    pub unlock_sound_path: String,

    #[serde(default = "default_false")]
    pub start_with_windows: bool,

    #[serde(default = "default_false")]
    pub run_elevated_at_startup: bool,

    #[serde(default = "default_false")]
    pub hardened_mode: bool,

    // --- Emergency Quick Lock (Baby Approach Trigger) ---
    #[serde(default = "default_true")]
    pub quick_lock_enabled: bool,

    #[serde(default = "default_quick_lock_key")]
    pub quick_lock_key: String,

    #[serde(default = "default_quick_lock_taps")]
    pub quick_lock_taps: u32,

    #[serde(default = "default_quick_lock_window_ms")]
    pub quick_lock_window_ms: u32,

    #[serde(default = "default_true")]
    pub quick_lock_consecutive: bool,

    // --- Toddler Companion Mode (Play While Unlocked) ---
    #[serde(default = "default_false")]
    pub toddler_companion_mode: bool,

    #[serde(default)]
    pub play: PlayConfig,
}

fn default_hotkey_modifiers() -> Vec<String> {
    vec!["ctrl".to_string(), "alt".to_string()]
}
fn default_hotkey_key() -> String { "L".to_string() }
fn default_lock_mode() -> String { "both".to_string() }
fn default_unlock_hold_keys() -> Vec<String> {
    vec!["U".to_string(), "K".to_string()]
}
fn default_unlock_hold_seconds() -> u32 { 3 }
fn default_passphrase() -> String { "baby".to_string() }
fn default_mouse_escape_seconds() -> u32 { 5 }
fn default_auto_unlock_minutes() -> u32 { 15 }
fn default_indicator_corner() -> String { "top-right".to_string() }
fn default_indicator_opacity() -> u8 { 180 }
fn default_empty_string() -> String { String::new() }
fn default_true() -> bool { true }
fn default_false() -> bool { false }

fn default_quick_lock_key() -> String { "Space".to_string() }
fn default_quick_lock_taps() -> u32 { 2 }
fn default_quick_lock_window_ms() -> u32 { 2500 }

fn default_play_theme() -> String { "farm".to_string() }
fn default_play_mode() -> String { "random".to_string() }
fn default_play_volume() -> String { "low".to_string() }
fn default_min_trigger_interval() -> u32 { 120 }
fn default_max_visuals() -> u32 { 4 }
fn default_voice_source() -> String { "cute_girl".to_string() }
fn default_instrument() -> String { "xylophone".to_string() }
fn default_zero() -> u32 { 0 }
fn default_learning_category() -> String { "fruits".to_string() }
fn default_speech_style() -> String { "full_phrase".to_string() }
fn default_voice_speed() -> String { "medium".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayConfig {
    #[serde(default = "default_false")]
    pub enabled: bool,

    #[serde(default = "default_play_theme")]
    pub theme: String,

    #[serde(default = "default_play_mode")]
    pub mode: String,

    #[serde(default = "default_learning_category")]
    pub category: String,

    #[serde(default = "default_true")]
    pub visuals: bool,

    #[serde(default = "default_true")]
    pub sounds: bool,

    #[serde(default = "default_play_volume")]
    pub volume: String,

    #[serde(default = "default_voice_speed")]
    pub voice_speed: String,

    #[serde(default = "default_false")]
    pub pet_mode: bool,

    #[serde(default = "default_min_trigger_interval")]
    pub min_trigger_interval_ms: u32,

    #[serde(default = "default_max_visuals")]
    pub max_visuals: u32,

    #[serde(default = "default_voice_source")]
    pub voice: String,

    #[serde(default = "default_speech_style")]
    pub speech_style: String,

    #[serde(default = "default_instrument")]
    pub instrument: String,

    #[serde(default = "default_zero")]
    pub quiet_after_minutes: u32,

    #[serde(default = "default_false")]
    pub family_mode: bool,
}

impl Default for PlayConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            theme: default_play_theme(),
            mode: default_play_mode(),
            category: default_learning_category(),
            visuals: true,
            sounds: true,
            volume: default_play_volume(),
            voice_speed: default_voice_speed(),
            pet_mode: false,
            min_trigger_interval_ms: default_min_trigger_interval(),
            max_visuals: default_max_visuals(),
            voice: default_voice_source(),
            speech_style: default_speech_style(),
            instrument: default_instrument(),
            quiet_after_minutes: 0,
            family_mode: false,
        }
    }
}

impl PlayConfig {
    pub fn sanitize(&mut self) {
        if self.min_trigger_interval_ms < 50 {
            self.min_trigger_interval_ms = 50;
        } else if self.min_trigger_interval_ms > 2000 {
            self.min_trigger_interval_ms = 2000;
        }

        if self.max_visuals < 1 {
            self.max_visuals = 1;
        } else if self.max_visuals > 10 {
            self.max_visuals = 10;
        }

        let vol_lower = self.volume.to_lowercase();
        if !["low", "medium", "high"].contains(&vol_lower.as_str()) {
            self.volume = "low".to_string();
        }

        let speed_lower = self.voice_speed.to_lowercase();
        if !["slow", "medium", "normal", "fast"].contains(&speed_lower.as_str()) {
            self.voice_speed = "medium".to_string();
        }

        let mode_lower = self.mode.to_lowercase();
        if !["random", "letters", "scale", "drawing", "family"].contains(&mode_lower.as_str()) {
            self.mode = "random".to_string();
        }

        let voice_lower = self.voice.to_lowercase();
        if !["cute_girl", "cute_boy", "recorded", "synth"].contains(&voice_lower.as_str()) {
            self.voice = "cute_girl".to_string();
        }

        let style_lower = self.speech_style.to_lowercase();
        if !["simple", "full_phrase"].contains(&style_lower.as_str()) {
            self.speech_style = "full_phrase".to_string();
        }

        let inst_lower = self.instrument.to_lowercase();
        if !["xylophone", "piano", "chime"].contains(&inst_lower.as_str()) {
            self.instrument = "xylophone".to_string();
        }

        if self.quiet_after_minutes > 180 {
            self.quiet_after_minutes = 180;
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            hotkey_modifiers: default_hotkey_modifiers(),
            hotkey_key: default_hotkey_key(),
            lock_mode: default_lock_mode(),
            unlock_hold_keys: default_unlock_hold_keys(),
            unlock_hold_seconds: default_unlock_hold_seconds(),
            passphrase: default_passphrase(),
            passphrase_enabled: true,
            hotkey_toggle_enabled: true,
            mouse_escape_enabled: true,
            mouse_escape_seconds: default_mouse_escape_seconds(),
            auto_unlock_minutes: default_auto_unlock_minutes(),
            keep_awake_while_locked: true,
            indicator_enabled: true,
            indicator_corner: default_indicator_corner(),
            indicator_opacity: default_indicator_opacity(),
            sound_enabled: true,
            lock_sound_path: default_empty_string(),
            unlock_sound_path: default_empty_string(),
            start_with_windows: false,
            run_elevated_at_startup: false,
            hardened_mode: false,
            quick_lock_enabled: true,
            quick_lock_key: default_quick_lock_key(),
            quick_lock_taps: default_quick_lock_taps(),
            quick_lock_window_ms: default_quick_lock_window_ms(),
            quick_lock_consecutive: true,
            toddler_companion_mode: false,
            play: PlayConfig::default(),
        }
    }
}

pub fn get_app_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("BabyLock");
        let _ = fs::create_dir_all(&dir);
        dir
    } else {
        PathBuf::from(".")
    }
}

pub fn get_config_path() -> PathBuf {
    get_app_dir().join("config.toml")
}

pub fn get_recovery_path() -> PathBuf {
    get_app_dir().join("recovery.json")
}

impl AppConfig {
    pub fn load_or_create() -> (Self, bool) {
        let path = get_config_path();
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                match toml::from_str::<AppConfig>(&content) {
                    Ok(mut cfg) => {
                        cfg.sanitize();
                        return (cfg, true);
                    }
                    Err(_) => {
                        // Return default on error, don't crash
                        let mut cfg = AppConfig::default();
                        cfg.sanitize();
                        return (cfg, false);
                    }
                }
            }
        }

        let cfg = AppConfig::default();
        cfg.save();
        (cfg, true)
    }

    pub fn save(&self) {
        let path = get_config_path();
        let comment_header = r#"# ==============================================================================
# BabyLock Configuration
# Ultra-light Windows Keyboard & Mouse Lock Utility
# ==============================================================================

# Lock hotkey modifiers: any combination of "ctrl", "alt", "shift", "win"
"#;
        if let Ok(serialized) = toml::to_string_pretty(self) {
            let full_text = format!("{}\n{}", comment_header, serialized);
            let _ = fs::write(path, full_text);
        }
    }

    pub fn sanitize(&mut self) {
        if self.unlock_hold_seconds < 1 {
            self.unlock_hold_seconds = 1;
        } else if self.unlock_hold_seconds > 10 {
            self.unlock_hold_seconds = 10;
        }

        if self.mouse_escape_seconds < 2 {
            self.mouse_escape_seconds = 2;
        } else if self.mouse_escape_seconds > 15 {
            self.mouse_escape_seconds = 15;
        }

        if self.indicator_opacity < 30 {
            self.indicator_opacity = 30;
        }

        let mode_lower = self.lock_mode.to_lowercase();
        if !["both", "keyboard_only", "mouse_only"].contains(&mode_lower.as_str()) {
            self.lock_mode = "both".to_string();
        }

        let corner_lower = self.indicator_corner.to_lowercase();
        if !["top-right", "top-left", "bottom-right", "bottom-left"].contains(&corner_lower.as_str()) {
            self.indicator_corner = "top-right".to_string();
        }

        if self.quick_lock_taps < 1 {
            self.quick_lock_taps = 1;
        } else if self.quick_lock_taps > 5 {
            self.quick_lock_taps = 5;
        }

        if self.quick_lock_window_ms < 500 {
            self.quick_lock_window_ms = 500;
        } else if self.quick_lock_window_ms > 10000 {
            self.quick_lock_window_ms = 10000;
        }

        if self.quick_lock_key.trim().is_empty() {
            self.quick_lock_key = "Space".to_string();
        }

        self.play.sanitize();
    }

    pub fn get_lock_mode(&self) -> LockMode {
        match self.lock_mode.to_lowercase().as_str() {
            "keyboard_only" => LockMode::KeyboardOnly,
            "mouse_only" => LockMode::MouseOnly,
            _ => LockMode::Both,
        }
    }

    pub fn get_hotkey_virtual_key(&self) -> VIRTUAL_KEY {
        parse_vk_string(&self.hotkey_key).unwrap_or(VK_L)
    }

    pub fn get_quick_lock_vk(&self) -> u16 {
        parse_vk_string(&self.quick_lock_key).map(|v| v.0).unwrap_or(VK_SPACE.0)
    }

    pub fn get_hotkey_modifiers(&self) -> (HOT_KEY_MODIFIERS, bool, bool, bool, bool) {
        let mut mods = HOT_KEY_MODIFIERS(0);
        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut win = false;

        for m in &self.hotkey_modifiers {
            match m.to_lowercase().as_str() {
                "ctrl" | "control" => {
                    mods |= MOD_CONTROL;
                    ctrl = true;
                }
                "alt" => {
                    mods |= MOD_ALT;
                    alt = true;
                }
                "shift" => {
                    mods |= MOD_SHIFT;
                    shift = true;
                }
                "win" | "windows" => {
                    mods |= MOD_WIN;
                    win = true;
                }
                _ => {}
            }
        }
        (mods, ctrl, alt, shift, win)
    }

    pub fn get_unlock_chord_keys(&self) -> Vec<u16> {
        let mut vks = Vec::new();
        for k in &self.unlock_hold_keys {
            if let Some(vk) = parse_vk_string(k) {
                vks.push(vk.0);
            }
        }
        if vks.is_empty() {
            vec![VK_U.0, VK_K.0]
        } else {
            vks
        }
    }

    pub fn get_passphrase_vk_sequence(&self) -> Vec<u16> {
        let mut seq = Vec::new();
        for ch in self.passphrase.chars() {
            if let Some(vk) = char_to_vk(ch) {
                seq.push(vk.0);
            }
        }
        seq
    }
}

pub fn parse_vk_string(s: &str) -> Option<VIRTUAL_KEY> {
    let s = s.trim().to_uppercase();
    match s.as_str() {
        "A" => Some(VK_A), "B" => Some(VK_B), "C" => Some(VK_C), "D" => Some(VK_D),
        "E" => Some(VK_E), "F" => Some(VK_F), "G" => Some(VK_G), "H" => Some(VK_H),
        "I" => Some(VK_I), "J" => Some(VK_J), "K" => Some(VK_K), "L" => Some(VK_L),
        "M" => Some(VK_M), "N" => Some(VK_N), "O" => Some(VK_O), "P" => Some(VK_P),
        "Q" => Some(VK_Q), "R" => Some(VK_R), "S" => Some(VK_S), "T" => Some(VK_T),
        "U" => Some(VK_U), "V" => Some(VK_V), "W" => Some(VK_W), "X" => Some(VK_X),
        "Y" => Some(VK_Y), "Z" => Some(VK_Z),
        "0" => Some(VK_0), "1" => Some(VK_1), "2" => Some(VK_2), "3" => Some(VK_3),
        "4" => Some(VK_4), "5" => Some(VK_5), "6" => Some(VK_6), "7" => Some(VK_7),
        "8" => Some(VK_8), "9" => Some(VK_9),
        "F1" => Some(VK_F1), "F2" => Some(VK_F2), "F3" => Some(VK_F3), "F4" => Some(VK_F4),
        "F5" => Some(VK_F5), "F6" => Some(VK_F6), "F7" => Some(VK_F7), "F8" => Some(VK_F8),
        "F9" => Some(VK_F9), "F10" => Some(VK_F10), "F11" => Some(VK_F11), "F12" => Some(VK_F12),
        "F13" => Some(VIRTUAL_KEY(0x7C)), "F14" => Some(VIRTUAL_KEY(0x7D)),
        "F15" => Some(VIRTUAL_KEY(0x7E)), "F16" => Some(VIRTUAL_KEY(0x7F)),
        "F17" => Some(VIRTUAL_KEY(0x80)), "F18" => Some(VIRTUAL_KEY(0x81)),
        "F19" => Some(VIRTUAL_KEY(0x82)), "F20" => Some(VIRTUAL_KEY(0x83)),
        "F21" => Some(VIRTUAL_KEY(0x84)), "F22" => Some(VIRTUAL_KEY(0x85)),
        "F23" => Some(VIRTUAL_KEY(0x86)), "F24" => Some(VIRTUAL_KEY(0x87)),
        "ESC" | "ESCAPE" => Some(VK_ESCAPE),
        "SPACE" => Some(VK_SPACE),
        "ENTER" | "RETURN" => Some(VK_RETURN),
        "TAB" => Some(VK_TAB),
        "BACKSPACE" | "BACK" => Some(VK_BACK),
        "DELETE" | "DEL" => Some(VIRTUAL_KEY(0x2E)),
        "INSERT" | "INS" => Some(VIRTUAL_KEY(0x2D)),
        "HOME" => Some(VIRTUAL_KEY(0x24)),
        "END" => Some(VIRTUAL_KEY(0x23)),
        "PAGE UP" | "PAGEUP" | "PGUP" | "PRIOR" => Some(VIRTUAL_KEY(0x21)),
        "PAGE DOWN" | "PAGEDOWN" | "PGDN" | "NEXT" => Some(VIRTUAL_KEY(0x22)),
        "LEFT" | "LEFT ARROW" => Some(VIRTUAL_KEY(0x25)),
        "UP" | "UP ARROW" => Some(VIRTUAL_KEY(0x26)),
        "RIGHT" | "RIGHT ARROW" => Some(VIRTUAL_KEY(0x27)),
        "DOWN" | "DOWN ARROW" => Some(VIRTUAL_KEY(0x28)),
        "PAUSE" | "BREAK" => Some(VIRTUAL_KEY(0x13)),
        "CAPS LOCK" | "CAPSLOCK" | "CAPITAL" => Some(VIRTUAL_KEY(0x14)),
        "SCROLL LOCK" | "SCROLLLOCK" | "SCROLL" => Some(VIRTUAL_KEY(0x91)),
        "NUM LOCK" | "NUMLOCK" => Some(VIRTUAL_KEY(0x90)),
        "PRINT SCREEN" | "PRINTSCREEN" | "SNAPSHOT" => Some(VIRTUAL_KEY(0x2C)),
        "`" | "~" | "GRAVE" | "TILDE" | "BACKQUOTE" => Some(VIRTUAL_KEY(0xC0)),
        "-" | "_" | "MINUS" | "DASH" => Some(VIRTUAL_KEY(0xBD)),
        "=" | "+" | "EQUALS" | "PLUS" => Some(VIRTUAL_KEY(0xBB)),
        "[" | "{" | "LBRACKET" => Some(VIRTUAL_KEY(0xDB)),
        "]" | "}" | "RBRACKET" => Some(VIRTUAL_KEY(0xDD)),
        "\\" | "|" | "BACKSLASH" => Some(VIRTUAL_KEY(0xDC)),
        ";" | ":" | "SEMICOLON" => Some(VIRTUAL_KEY(0xBA)),
        "'" | "\"" | "QUOTE" | "APOSTROPHE" => Some(VIRTUAL_KEY(0xDE)),
        "," | "<" | "COMMA" => Some(VIRTUAL_KEY(0xBC)),
        "." | ">" | "PERIOD" | "DOT" => Some(VIRTUAL_KEY(0xBE)),
        "/" | "?" | "SLASH" => Some(VIRTUAL_KEY(0xBF)),
        "NUMPAD0" | "NUM 0" => Some(VIRTUAL_KEY(0x60)),
        "NUMPAD1" | "NUM 1" => Some(VIRTUAL_KEY(0x61)),
        "NUMPAD2" | "NUM 2" => Some(VIRTUAL_KEY(0x62)),
        "NUMPAD3" | "NUM 3" => Some(VIRTUAL_KEY(0x63)),
        "NUMPAD4" | "NUM 4" => Some(VIRTUAL_KEY(0x64)),
        "NUMPAD5" | "NUM 5" => Some(VIRTUAL_KEY(0x65)),
        "NUMPAD6" | "NUM 6" => Some(VIRTUAL_KEY(0x66)),
        "NUMPAD7" | "NUM 7" => Some(VIRTUAL_KEY(0x67)),
        "NUMPAD8" | "NUM 8" => Some(VIRTUAL_KEY(0x68)),
        "NUMPAD9" | "NUM 9" => Some(VIRTUAL_KEY(0x69)),
        "NUMPAD*" | "NUM *" => Some(VIRTUAL_KEY(0x6A)),
        "NUMPAD+" | "NUM +" => Some(VIRTUAL_KEY(0x6B)),
        "NUMPAD-" | "NUM -" => Some(VIRTUAL_KEY(0x6D)),
        "NUMPAD." | "NUM ." => Some(VIRTUAL_KEY(0x6E)),
        "NUMPAD/" | "NUM /" => Some(VIRTUAL_KEY(0x6F)),
        "SHIFT" | "LSHIFT" | "RSHIFT" | "LEFT SHIFT" | "RIGHT SHIFT" => Some(VIRTUAL_KEY(0x10)),
        "CTRL" | "CONTROL" | "LCTRL" | "RCTRL" | "LEFT CTRL" | "RIGHT CTRL" | "LCONTROL" | "RCONTROL" | "LEFT CONTROL" | "RIGHT CONTROL" => Some(VIRTUAL_KEY(0x11)),
        "ALT" | "LALT" | "RALT" | "LEFT ALT" | "RIGHT ALT" | "MENU" => Some(VIRTUAL_KEY(0x12)),
        "WIN" | "WINDOWS" | "LWIN" | "RWIN" | "LEFT WIN" | "RIGHT WIN" | "LEFT WINDOWS" | "RIGHT WINDOWS" => Some(VIRTUAL_KEY(0x5B)),
        other => {
            if let Some(hex_str) = other.strip_prefix("KEY 0X").or_else(|| other.strip_prefix("0X")) {
                if let Ok(code) = u16::from_str_radix(hex_str, 16) {
                    return Some(VIRTUAL_KEY(code));
                }
            }
            None
        }
    }
}

pub fn vk_to_string(vk: u16) -> String {
    match vk {
        0x08 => "Backspace".to_string(),
        0x09 => "Tab".to_string(),
        0x0D => "Enter".to_string(),
        0x10 | 0xA0 | 0xA1 => "Shift".to_string(),
        0x11 | 0xA2 | 0xA3 => "Ctrl".to_string(),
        0x12 | 0xA4 | 0xA5 => "Alt".to_string(),
        0x13 => "Pause".to_string(),
        0x14 => "Caps Lock".to_string(),
        0x1B => "Escape".to_string(),
        0x20 => "Space".to_string(),
        0x21 => "Page Up".to_string(),
        0x22 => "Page Down".to_string(),
        0x23 => "End".to_string(),
        0x24 => "Home".to_string(),
        0x25 => "Left Arrow".to_string(),
        0x26 => "Up Arrow".to_string(),
        0x27 => "Right Arrow".to_string(),
        0x28 => "Down Arrow".to_string(),
        0x2C => "Print Screen".to_string(),
        0x2D => "Insert".to_string(),
        0x2E => "Delete".to_string(),
        0x30..=0x39 => format!("{}", (vk as u8) as char),
        0x41..=0x5A => format!("{}", (vk as u8) as char),
        0x5B | 0x5C => "Windows".to_string(),
        0x60..=0x69 => format!("Num {}", vk - 0x60),
        0x6A => "Num *".to_string(),
        0x6B => "Num +".to_string(),
        0x6D => "Num -".to_string(),
        0x6E => "Num .".to_string(),
        0x6F => "Num /".to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x70 + 1),
        0x7C..=0x87 => format!("F{}", vk - 0x7C + 13),
        0x90 => "Num Lock".to_string(),
        0x91 => "Scroll Lock".to_string(),
        0xBA => ";".to_string(),
        0xBB => "=".to_string(),
        0xBC => ",".to_string(),
        0xBD => "-".to_string(),
        0xBE => ".".to_string(),
        0xBF => "/".to_string(),
        0xC0 => "`".to_string(),
        0xDB => "[".to_string(),
        0xDC => "\\".to_string(),
        0xDD => "]".to_string(),
        0xDE => "'".to_string(),
        other => format!("Key 0x{:02X}", other),
    }
}

pub fn char_to_vk(ch: char) -> Option<VIRTUAL_KEY> {
    let upper = ch.to_ascii_uppercase();
    match upper {
        'A'..='Z' => Some(VIRTUAL_KEY(upper as u16)),
        '0'..='9' => Some(VIRTUAL_KEY(upper as u16)),
        ' ' => Some(VK_SPACE),
        _ => None,
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_play_config_default_and_sanitize() {
        let mut cfg = PlayConfig::default();
        assert!(!cfg.enabled);
        assert_eq!(cfg.theme, "farm");
        assert_eq!(cfg.volume, "low");
        assert_eq!(cfg.voice_speed, "medium");
        assert_eq!(cfg.mode, "random");

        // Test out of bound sanitization
        cfg.min_trigger_interval_ms = 10;
        cfg.max_visuals = 99;
        cfg.volume = "super_loud".to_string();
        cfg.voice_speed = "hyperspeed".to_string();
        cfg.mode = "invalid_mode".to_string();
        cfg.sanitize();

        assert_eq!(cfg.min_trigger_interval_ms, 50);
        assert_eq!(cfg.max_visuals, 10);
        assert_eq!(cfg.volume, "low");
        assert_eq!(cfg.voice_speed, "medium");
        assert_eq!(cfg.mode, "random");
    }

    #[test]
    fn test_play_config_serialization() {
        let sample = r#"
[play]
enabled = true
theme = "musical"
mode = "scale"
volume = "high"
voice_speed = "slow"
visuals = true
sounds = false
pet_mode = true
"#;
        let app_cfg: AppConfig = toml::from_str(sample).expect("Should parse config with [play]");
        assert!(app_cfg.play.enabled);
        assert_eq!(app_cfg.play.theme, "musical");
        assert_eq!(app_cfg.play.mode, "scale");
        assert_eq!(app_cfg.play.volume, "high");
        assert_eq!(app_cfg.play.voice_speed, "slow");
        assert!(app_cfg.play.visuals);
        assert!(!app_cfg.play.sounds);
        assert!(app_cfg.play.pet_mode);
    }

    #[test]
    fn test_quick_lock_config_defaults_and_roundtrip() {
        let mut cfg = AppConfig::default();
        assert!(cfg.quick_lock_enabled);
        assert_eq!(cfg.quick_lock_key, "Space");
        assert_eq!(cfg.quick_lock_taps, 2);
        assert_eq!(cfg.quick_lock_window_ms, 2500);
        assert!(cfg.quick_lock_consecutive);
        assert_eq!(cfg.get_quick_lock_vk(), VK_SPACE.0);

        // Test custom key 'L' as requested by user
        cfg.quick_lock_key = "L".to_string();
        assert_eq!(cfg.get_quick_lock_vk(), VK_L.0);

        // Test sanitization limits
        cfg.quick_lock_taps = 0;
        cfg.quick_lock_window_ms = 100;
        cfg.sanitize();
        assert_eq!(cfg.quick_lock_taps, 1);
        assert_eq!(cfg.quick_lock_window_ms, 500);

        cfg.quick_lock_taps = 99;
        cfg.quick_lock_window_ms = 99999;
        cfg.sanitize();
        assert_eq!(cfg.quick_lock_taps, 5);
        assert_eq!(cfg.quick_lock_window_ms, 10000);
    }

    #[test]
    fn test_vk_string_conversions() {
        assert_eq!(vk_to_string(VK_SPACE.0), "Space");
        assert_eq!(vk_to_string(VK_L.0), "L");
        assert_eq!(vk_to_string(VK_U.0), "U");
        assert_eq!(vk_to_string(VK_K.0), "K");
        assert_eq!(vk_to_string(VK_ESCAPE.0), "Escape");
        assert_eq!(vk_to_string(VK_RETURN.0), "Enter");
        assert_eq!(vk_to_string(VK_F12.0), "F12");

        assert_eq!(parse_vk_string("Space"), Some(VK_SPACE));
        assert_eq!(parse_vk_string("L"), Some(VK_L));
        assert_eq!(parse_vk_string("Esc"), Some(VK_ESCAPE));
        assert_eq!(parse_vk_string("Enter"), Some(VK_RETURN));
        assert_eq!(parse_vk_string("F12"), Some(VK_F12));
    }

    #[test]
    fn test_unlock_hold_seconds_sanitization() {
        let mut cfg = AppConfig::default();
        cfg.unlock_hold_seconds = 1;
        cfg.sanitize();
        assert_eq!(cfg.unlock_hold_seconds, 1);

        cfg.unlock_hold_seconds = 0;
        cfg.sanitize();
        assert_eq!(cfg.unlock_hold_seconds, 1);

        cfg.unlock_hold_seconds = 15;
        cfg.sanitize();
        assert_eq!(cfg.unlock_hold_seconds, 10);
    }
}


