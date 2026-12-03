use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush,
    DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP,
    NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreateIconIndirect,
    CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, SetForegroundWindow,
    TrackPopupMenuEx, HICON, ICONINFO, LR_DEFAULTCOLOR, MF_CHECKED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_RIGHTBUTTON,
};
use crate::config::AppConfig;
use crate::hooks::WM_APP_TRAY;
use crate::lock_state::{LockMode, GLOBAL_LOCK_STATE};
use crate::startup::{
    is_elevated, is_run_at_startup_registry, is_run_elevated_at_startup,
};

// Embedded multi-res icon assets
static ICO_UNLOCKED_BYTES: &[u8] = include_bytes!("../assets/icon_unlocked.ico");
static ICO_LOCKED_BYTES: &[u8] = include_bytes!("../assets/icon_locked.ico");

pub const ID_LOCK_TOGGLE: usize = 1001;
pub const ID_MODE_KEYBOARD: usize = 1002;
pub const ID_MODE_MOUSE: usize = 1003;
pub const ID_MODE_BOTH: usize = 1004;
pub const ID_TIMEOUT_NEVER: usize = 1005;
pub const ID_TIMEOUT_5M: usize = 1006;
pub const ID_TIMEOUT_15M: usize = 1007;
pub const ID_TIMEOUT_30M: usize = 1008;
pub const ID_TIMEOUT_1H: usize = 1009;
pub const ID_STARTUP_REG: usize = 1010;
pub const ID_STARTUP_ELEVATED: usize = 1011;
pub const ID_SOUND_TOGGLE: usize = 1012;
pub const ID_HARDENED_TOGGLE: usize = 1013;
pub const ID_OPEN_CONFIG: usize = 1014;
pub const ID_RELOAD_CONFIG: usize = 1015;
pub const ID_RUN_ELEVATED: usize = 1016;
pub const ID_EXIT: usize = 1017;
pub const ID_OPEN_SETTINGS_GUI: usize = 1018;
pub const ID_TOGGLE_TODDLER_COMPANION: usize = 1019;

// Play Mode IDs (2000+)
pub const ID_PLAY_MASTER_TOGGLE: usize = 2001;
pub const ID_PLAY_THEME_FARM: usize = 2002;
pub const ID_PLAY_THEME_MUSICAL: usize = 2003;
pub const ID_PLAY_THEME_VEHICLES: usize = 2004;
pub const ID_PLAY_THEME_PETS: usize = 2005;
pub const ID_PLAY_THEME_MIXED: usize = 2006;

pub const ID_PLAY_MODE_RANDOM: usize = 2020;
pub const ID_PLAY_MODE_LETTERS: usize = 2021;
pub const ID_PLAY_MODE_SCALE: usize = 2022;
pub const ID_PLAY_MODE_DRAWING: usize = 2023;
pub const ID_PLAY_MODE_FAMILY: usize = 2024;
pub const ID_PLAY_FAMILY_CONFIG: usize = 2025;

pub const ID_PLAY_VISUALS_TOGGLE: usize = 2030;
pub const ID_PLAY_SOUNDS_TOGGLE: usize = 2031;

pub const ID_PLAY_VOL_LOW: usize = 2040;
pub const ID_PLAY_VOL_MED: usize = 2041;
pub const ID_PLAY_VOL_HIGH: usize = 2042;
pub const ID_PLAY_SPEED_SLOW: usize = 2043;
pub const ID_PLAY_SPEED_MED: usize = 2044;
pub const ID_PLAY_SPEED_FAST: usize = 2045;

pub const ID_PLAY_INST_XYLOPHONE: usize = 2050;
pub const ID_PLAY_INST_PIANO: usize = 2051;
pub const ID_PLAY_INST_CHIME: usize = 2052;

pub const ID_PLAY_VOICE_GIRL: usize = 2060;
pub const ID_PLAY_VOICE_BOY: usize = 2061;
pub const ID_PLAY_VOICE_RECORDED: usize = 2062;
pub const ID_PLAY_VOICE_SYNTH: usize = 2063;

pub const ID_PLAY_PET_MODE_TOGGLE: usize = 2070;

pub const ID_PLAY_RELOAD_ASSETS: usize = 2080;
pub const ID_PLAY_OPEN_THEMES: usize = 2081;

pub const ID_PLAY_CAT_FRUITS: usize = 2090;
pub const ID_PLAY_CAT_VEGETABLES: usize = 2091;
pub const ID_PLAY_CAT_ANIMALS: usize = 2092;
pub const ID_PLAY_CAT_BODY_PARTS: usize = 2093;
pub const ID_PLAY_CAT_ALPHABET: usize = 2094;

pub const ID_PLAY_CUSTOM_THEME_BASE: usize = 2100;

pub struct TrayManager {
    hwnd: HWND,
    icon_unlocked: HICON,
    icon_locked: HICON,
    is_added: bool,
}

impl TrayManager {
    pub fn new(hwnd: HWND) -> Self {
        let icon_unlocked = load_icon_from_ico_bytes(ICO_UNLOCKED_BYTES, 32, true);
        let icon_locked = load_icon_from_ico_bytes(ICO_LOCKED_BYTES, 32, false);

        Self {
            hwnd,
            icon_unlocked,
            icon_locked,
            is_added: false,
        }
    }

    pub fn add(&mut self) {
        if self.is_added {
            return;
        }

        let mut nid = self.create_notify_data(false);
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;

        let tip = "BabyLock \u{2014} Unlocked";
        copy_str_to_u16_buf(tip, &mut nid.szTip);

        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }
        self.is_added = true;
    }

    pub fn remove(&mut self) {
        if !self.is_added {
            return;
        }
        let nid = self.create_notify_data(false);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.is_added = false;
    }

    pub fn update_state(&self, locked: bool, mode: LockMode, remaining_secs: u32, show_toast: bool) {
        let mut nid = self.create_notify_data(locked);
        nid.uFlags = NIF_ICON | NIF_TIP;

        let tip_str = if locked {
            let mins = (remaining_secs + 59) / 60;
            if remaining_secs > 0 {
                format!("BabyLock \u{2014} LOCKED ({}) | Timeout: {}m", mode.display_name(), mins)
            } else {
                format!("BabyLock \u{2014} LOCKED ({})", mode.display_name())
            }
        } else {
            "BabyLock \u{2014} Unlocked (Click to lock)".to_string()
        };

        copy_str_to_u16_buf(&tip_str, &mut nid.szTip);

        if show_toast {
            nid.uFlags |= NIF_INFO;
            nid.dwInfoFlags = NIIF_INFO;
            if locked {
                copy_str_to_u16_buf("BabyLock \u{2014} Input Locked", &mut nid.szInfoTitle);
                copy_str_to_u16_buf("Hold U + K for 3s or type passphrase to unlock.", &mut nid.szInfo);
            } else {
                copy_str_to_u16_buf("BabyLock \u{2014} Input Restored", &mut nid.szInfoTitle);
                copy_str_to_u16_buf("Keyboard and mouse are now unlocked.", &mut nid.szInfo);
            }
        }

        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn show_config_error_balloon(&self, msg: &str) {
        let mut nid = self.create_notify_data(false);
        nid.uFlags = NIF_INFO;
        nid.dwInfoFlags = NIIF_INFO;
        copy_str_to_u16_buf("BabyLock Config Notice", &mut nid.szInfoTitle);
        copy_str_to_u16_buf(msg, &mut nid.szInfo);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn create_notify_data(&self, locked: bool) -> NOTIFYICONDATAW {
        let mut nid = NOTIFYICONDATAW::default();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.hwnd;
        nid.uID = 1;
        nid.uCallbackMessage = WM_APP_TRAY;
        nid.hIcon = if locked { self.icon_locked } else { self.icon_unlocked };
        nid
    }

    pub fn show_context_menu(&self, config: &AppConfig) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_err() {
                return;
            }
            let hmenu = menu.unwrap();

            let locked = GLOBAL_LOCK_STATE.is_locked();
            let mode = GLOBAL_LOCK_STATE.get_mode();
            let auto_mins = GLOBAL_LOCK_STATE.get_auto_unlock_minutes();

            // 1. Lock / Unlock
            let lock_str = if locked {
                let (k1, k2) = if config.unlock_hold_keys.len() >= 2 {
                    (config.unlock_hold_keys[0].as_str(), config.unlock_hold_keys[1].as_str())
                } else {
                    ("U", "K")
                };
                format!("Unlock Now\t(Hold {}+{})", k1, k2)
            } else if config.quick_lock_enabled {
                format!("Lock Now\t({}x {})", config.quick_lock_taps, config.quick_lock_key)
            } else {
                "Lock Now\t(Ctrl+Alt+L)".to_string()
            };
            let lock_wide: Vec<u16> = lock_str.encode_utf16().chain(std::iter::once(0)).collect();
            let _ = AppendMenuW(hmenu, MF_STRING, ID_LOCK_TOGGLE, PCWSTR(lock_wide.as_ptr()));

            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());

            // 2. Lock Mode Submenu
            let mode_submenu = CreatePopupMenu().unwrap();
            let kbd_check = if mode == LockMode::KeyboardOnly { MF_CHECKED } else { MF_UNCHECKED };
            let mouse_check = if mode == LockMode::MouseOnly { MF_CHECKED } else { MF_UNCHECKED };
            let both_check = if mode == LockMode::Both { MF_CHECKED } else { MF_UNCHECKED };

            let _ = AppendMenuW(mode_submenu, MF_STRING | kbd_check, ID_MODE_KEYBOARD, windows::core::w!("Keyboard Only"));
            let _ = AppendMenuW(mode_submenu, MF_STRING | mouse_check, ID_MODE_MOUSE, windows::core::w!("Mouse Only"));
            let _ = AppendMenuW(mode_submenu, MF_STRING | both_check, ID_MODE_BOTH, windows::core::w!("Keyboard & Mouse"));

            let _ = AppendMenuW(hmenu, MF_POPUP, mode_submenu.0 as usize, windows::core::w!("Lock Mode"));

            // 3. Auto-unlock Timeout Submenu
            let timeout_submenu = CreatePopupMenu().unwrap();
            let chk_never = if auto_mins == 0 { MF_CHECKED } else { MF_UNCHECKED };
            let chk_5m = if auto_mins == 5 { MF_CHECKED } else { MF_UNCHECKED };
            let chk_15m = if auto_mins == 15 { MF_CHECKED } else { MF_UNCHECKED };
            let chk_30m = if auto_mins == 30 { MF_CHECKED } else { MF_UNCHECKED };
            let chk_1h = if auto_mins == 60 { MF_CHECKED } else { MF_UNCHECKED };

            let _ = AppendMenuW(timeout_submenu, MF_STRING | chk_never, ID_TIMEOUT_NEVER, windows::core::w!("Never (Disabled)"));
            let _ = AppendMenuW(timeout_submenu, MF_STRING | chk_5m, ID_TIMEOUT_5M, windows::core::w!("5 Minutes"));
            let _ = AppendMenuW(timeout_submenu, MF_STRING | chk_15m, ID_TIMEOUT_15M, windows::core::w!("15 Minutes (Default)"));
            let _ = AppendMenuW(timeout_submenu, MF_STRING | chk_30m, ID_TIMEOUT_30M, windows::core::w!("30 Minutes"));
            let _ = AppendMenuW(timeout_submenu, MF_STRING | chk_1h, ID_TIMEOUT_1H, windows::core::w!("1 Hour"));

            let _ = AppendMenuW(hmenu, MF_POPUP, timeout_submenu.0 as usize, windows::core::w!("Auto-Unlock Timeout"));

            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());

            // 4. Play Mode Submenu
            let play_submenu = CreatePopupMenu().unwrap();
            let play_master_check = if config.play.enabled { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(play_submenu, MF_STRING | play_master_check, ID_PLAY_MASTER_TOGGLE, windows::core::w!("Enable Play Mode"));

            let _ = AppendMenuW(play_submenu, MF_SEPARATOR, 0, PCWSTR::null());

            // Theme submenu
            let theme_submenu = CreatePopupMenu().unwrap();
            let theme_str = config.play.theme.to_lowercase();
            let chk_farm = if theme_str == "farm" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_musical = if theme_str == "musical" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_vehicles = if theme_str == "vehicles" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_pets = if theme_str == "pets" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_mixed = if theme_str == "mixed" { MF_CHECKED } else { MF_UNCHECKED };

            let _ = AppendMenuW(theme_submenu, MF_STRING | chk_farm, ID_PLAY_THEME_FARM, windows::core::w!("Farm & Cute Animals"));
            let _ = AppendMenuW(theme_submenu, MF_STRING | chk_musical, ID_PLAY_THEME_MUSICAL, windows::core::w!("Musical & Sensory"));
            let _ = AppendMenuW(theme_submenu, MF_STRING | chk_vehicles, ID_PLAY_THEME_VEHICLES, windows::core::w!("Vehicles & Action"));
            let _ = AppendMenuW(theme_submenu, MF_STRING | chk_pets, ID_PLAY_THEME_PETS, windows::core::w!("Pet Triggers (Cats & Dogs)"));
            let _ = AppendMenuW(theme_submenu, MF_STRING | chk_mixed, ID_PLAY_THEME_MIXED, windows::core::w!("Mixed / Random"));

            let all_themes = crate::assets::discover_all_themes();
            let mut custom_idx = 0;
            for t in &all_themes {
                if !["farm", "musical", "vehicles", "pets"].contains(&t.id.as_str()) {
                    if custom_idx < 50 {
                        let chk = if theme_str == t.id.to_lowercase() { MF_CHECKED } else { MF_UNCHECKED };
                        let wide_name: Vec<u16> = t.display_name.encode_utf16().chain(std::iter::once(0)).collect();
                        let _ = AppendMenuW(theme_submenu, MF_STRING | chk, ID_PLAY_CUSTOM_THEME_BASE + custom_idx, PCWSTR(wide_name.as_ptr()));
                        custom_idx += 1;
                    }
                }
            }
            let _ = AppendMenuW(play_submenu, MF_POPUP, theme_submenu.0 as usize, windows::core::w!("Theme"));

            // Key behavior submenu
            let mode_submenu = CreatePopupMenu().unwrap();
            let mode_str = config.play.mode.to_lowercase();
            let chk_random = if mode_str == "random" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_letters = if mode_str == "letters" || mode_str == "phonics" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_scale = if mode_str == "scale" || mode_str == "pitch" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_draw = if mode_str == "drawing" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_family = if mode_str == "family" || config.play.family_mode { MF_CHECKED } else { MF_UNCHECKED };

            let _ = AppendMenuW(mode_submenu, MF_STRING | chk_random, ID_PLAY_MODE_RANDOM, windows::core::w!("Random Pair"));
            let _ = AppendMenuW(mode_submenu, MF_STRING | chk_letters, ID_PLAY_MODE_LETTERS, windows::core::w!("Letters A\u{2013}Z (Phonics)"));
            let _ = AppendMenuW(mode_submenu, MF_STRING | chk_family, ID_PLAY_MODE_FAMILY, windows::core::w!("Family Pictures Mode"));
            let _ = AppendMenuW(mode_submenu, MF_STRING | chk_scale, ID_PLAY_MODE_SCALE, windows::core::w!("Pitch Scale (Ascending Notes)"));
            let _ = AppendMenuW(mode_submenu, MF_STRING | chk_draw, ID_PLAY_MODE_DRAWING, windows::core::w!("Drawing Mode"));
            let _ = AppendMenuW(play_submenu, MF_POPUP, mode_submenu.0 as usize, windows::core::w!("Key Behavior"));

            // Learning Category (A-Z) submenu
            let cat_submenu = CreatePopupMenu().unwrap();
            let cat_str = config.play.category.to_lowercase();
            let chk_cfruits = if mode_str == "fruits" || (cat_str == "fruits" && mode_str != "family" && mode_str != "random") { MF_CHECKED } else { MF_UNCHECKED };
            let chk_cveg = if mode_str == "vegetables" || (cat_str == "vegetables" && mode_str != "family" && mode_str != "random") { MF_CHECKED } else { MF_UNCHECKED };
            let chk_canim = if mode_str == "animals" || (cat_str == "animals" && mode_str != "family" && mode_str != "random") { MF_CHECKED } else { MF_UNCHECKED };
            let chk_cbody = if mode_str == "body_parts" || (cat_str == "body_parts" && mode_str != "family" && mode_str != "random") { MF_CHECKED } else { MF_UNCHECKED };
            let chk_calpha = if mode_str == "letters" && cat_str == "alphabet" { MF_CHECKED } else { MF_UNCHECKED };

            let _ = AppendMenuW(cat_submenu, MF_STRING | chk_cfruits, ID_PLAY_CAT_FRUITS, windows::core::w!("Fruits (A\u{2013}Z)"));
            let _ = AppendMenuW(cat_submenu, MF_STRING | chk_cveg, ID_PLAY_CAT_VEGETABLES, windows::core::w!("Vegetables (A\u{2013}Z)"));
            let _ = AppendMenuW(cat_submenu, MF_STRING | chk_canim, ID_PLAY_CAT_ANIMALS, windows::core::w!("Animals (A\u{2013}Z)"));
            let _ = AppendMenuW(cat_submenu, MF_STRING | chk_cbody, ID_PLAY_CAT_BODY_PARTS, windows::core::w!("Body Parts (A\u{2013}Z)"));
            let _ = AppendMenuW(cat_submenu, MF_STRING | chk_calpha, ID_PLAY_CAT_ALPHABET, windows::core::w!("Alphabet Phonics (A\u{2013}Z)"));
            let _ = AppendMenuW(play_submenu, MF_POPUP, cat_submenu.0 as usize, windows::core::w!("Learning Category (A\u{2013}Z)"));

            let _ = AppendMenuW(play_submenu, MF_STRING, ID_PLAY_FAMILY_CONFIG, windows::core::w!("Configure Family Pictures..."));
            let _ = AppendMenuW(play_submenu, MF_SEPARATOR, 0, PCWSTR::null());

            // Visuals & Sounds checkboxes
            let vis_chk = if config.play.visuals { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(play_submenu, MF_STRING | vis_chk, ID_PLAY_VISUALS_TOGGLE, windows::core::w!("Visuals"));

            let snd_chk = if config.play.sounds { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(play_submenu, MF_STRING | snd_chk, ID_PLAY_SOUNDS_TOGGLE, windows::core::w!("Sounds"));

            // Volume submenu
            let vol_submenu = CreatePopupMenu().unwrap();
            let vol_str = config.play.volume.to_lowercase();
            let chk_vlow = if vol_str == "low" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_vmed = if vol_str == "medium" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_vhigh = if vol_str == "high" { MF_CHECKED } else { MF_UNCHECKED };

            let _ = AppendMenuW(vol_submenu, MF_STRING | chk_vlow, ID_PLAY_VOL_LOW, windows::core::w!("Low (Safe)"));
            let _ = AppendMenuW(vol_submenu, MF_STRING | chk_vmed, ID_PLAY_VOL_MED, windows::core::w!("Medium"));
            let _ = AppendMenuW(vol_submenu, MF_STRING | chk_vhigh, ID_PLAY_VOL_HIGH, windows::core::w!("High (Capped)"));
            let _ = AppendMenuW(play_submenu, MF_POPUP, vol_submenu.0 as usize, windows::core::w!("Volume"));

            // Voice Speed submenu
            let speed_submenu = CreatePopupMenu().unwrap();
            let speed_str = config.play.voice_speed.to_lowercase();
            let chk_sslow = if speed_str == "slow" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_smed = if speed_str == "medium" || speed_str == "normal" || speed_str.is_empty() { MF_CHECKED } else { MF_UNCHECKED };
            let chk_sfast = if speed_str == "fast" { MF_CHECKED } else { MF_UNCHECKED };

            let _ = AppendMenuW(speed_submenu, MF_STRING | chk_sslow, ID_PLAY_SPEED_SLOW, windows::core::w!("Slow (Easy Learning)"));
            let _ = AppendMenuW(speed_submenu, MF_STRING | chk_smed, ID_PLAY_SPEED_MED, windows::core::w!("Medium (Normal)"));
            let _ = AppendMenuW(speed_submenu, MF_STRING | chk_sfast, ID_PLAY_SPEED_FAST, windows::core::w!("Fast"));
            let _ = AppendMenuW(play_submenu, MF_POPUP, speed_submenu.0 as usize, windows::core::w!("Voice Speed"));

            // Instrument submenu
            let inst_submenu = CreatePopupMenu().unwrap();
            let inst_str = config.play.instrument.to_lowercase();
            let chk_xylo = if inst_str == "xylophone" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_piano = if inst_str == "piano" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_chime = if inst_str == "chime" { MF_CHECKED } else { MF_UNCHECKED };

            let _ = AppendMenuW(inst_submenu, MF_STRING | chk_xylo, ID_PLAY_INST_XYLOPHONE, windows::core::w!("Xylophone"));
            let _ = AppendMenuW(inst_submenu, MF_STRING | chk_piano, ID_PLAY_INST_PIANO, windows::core::w!("Piano"));
            let _ = AppendMenuW(inst_submenu, MF_STRING | chk_chime, ID_PLAY_INST_CHIME, windows::core::w!("Chime"));
            let _ = AppendMenuW(play_submenu, MF_POPUP, inst_submenu.0 as usize, windows::core::w!("Instrument"));

            // Voice style submenu
            let voice_submenu = CreatePopupMenu().unwrap();
            let voice_str = config.play.voice.to_lowercase();
            let chk_girl = if voice_str == "cute_girl" || voice_str == "girl" || voice_str.is_empty() { MF_CHECKED } else { MF_UNCHECKED };
            let chk_boy = if voice_str == "cute_boy" || voice_str == "boy" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_rec = if voice_str == "recorded" { MF_CHECKED } else { MF_UNCHECKED };
            let chk_syn = if voice_str == "synth" { MF_CHECKED } else { MF_UNCHECKED };

            let _ = AppendMenuW(voice_submenu, MF_STRING | chk_girl, ID_PLAY_VOICE_GIRL, windows::core::w!("Cute Little Girl"));
            let _ = AppendMenuW(voice_submenu, MF_STRING | chk_boy, ID_PLAY_VOICE_BOY, windows::core::w!("Cute Little Boy"));
            let _ = AppendMenuW(voice_submenu, MF_STRING | chk_rec, ID_PLAY_VOICE_RECORDED, windows::core::w!("Recorded Voice Pack"));
            let _ = AppendMenuW(voice_submenu, MF_STRING | chk_syn, ID_PLAY_VOICE_SYNTH, windows::core::w!("Speech Synthesizer (SAPI)"));
            let _ = AppendMenuW(play_submenu, MF_POPUP, voice_submenu.0 as usize, windows::core::w!("Voice Style"));

            // Pet-friendly mode checkbox
            let pet_chk = if config.play.pet_mode { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(play_submenu, MF_STRING | pet_chk, ID_PLAY_PET_MODE_TOGGLE, windows::core::w!("Pet-Friendly Mode"));

            let _ = AppendMenuW(play_submenu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(play_submenu, MF_STRING, ID_PLAY_RELOAD_ASSETS, windows::core::w!("Reload Assets"));
            let _ = AppendMenuW(play_submenu, MF_STRING, ID_PLAY_OPEN_THEMES, windows::core::w!("Open Themes Folder"));

            let _ = AppendMenuW(hmenu, MF_POPUP, play_submenu.0 as usize, windows::core::w!("Play Mode"));

            // Toddler Companion Mode (Play While Unlocked)
            let comp_check = if config.toddler_companion_mode { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(hmenu, MF_STRING | comp_check, ID_TOGGLE_TODDLER_COMPANION, windows::core::w!("🧸 Toddler Companion Mode (Unlocked Play)"));

            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());

            // 4. Startup & Settings Checkboxes
            let is_reg = is_run_at_startup_registry();
            let reg_check = if is_reg { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(hmenu, MF_STRING | reg_check, ID_STARTUP_REG, windows::core::w!("Run at Startup"));

            let is_sch = is_run_elevated_at_startup();
            let sch_check = if is_sch { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(hmenu, MF_STRING | sch_check, ID_STARTUP_ELEVATED, windows::core::w!("Run Elevated at Startup"));

            let snd_check = if config.sound_enabled { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(hmenu, MF_STRING | snd_check, ID_SOUND_TOGGLE, windows::core::w!("Sound Effects"));

            let hard_check = if config.hardened_mode { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(hmenu, MF_STRING | hard_check, ID_HARDENED_TOGGLE, windows::core::w!("Hardened Mode (TaskMgr Block)"));

            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());

            // 5. Settings GUI, Config, Elevation, Exit
            let _ = AppendMenuW(hmenu, MF_STRING, ID_OPEN_SETTINGS_GUI, windows::core::w!("Keyboard & Lock Settings..."));
            let _ = AppendMenuW(hmenu, MF_STRING, ID_OPEN_CONFIG, windows::core::w!("Open Config File"));
            let _ = AppendMenuW(hmenu, MF_STRING, ID_RELOAD_CONFIG, windows::core::w!("Reload Config"));

            if !is_elevated() {
                let _ = AppendMenuW(hmenu, MF_STRING, ID_RUN_ELEVATED, windows::core::w!("Run Elevated (Admin)"));
            }

            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(hmenu, MF_STRING, ID_EXIT, windows::core::w!("Exit"));

            let mut pt = POINT { x: 0, y: 0 };
            let _ = GetCursorPos(&mut pt);

            let _ = SetForegroundWindow(self.hwnd);
            let _ = TrackPopupMenuEx(
                hmenu,
                (TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON).0,
                pt.x,
                pt.y,
                self.hwnd,
                None,
            );

            let _ = DestroyMenu(hmenu);
        }
    }
}

impl Drop for TrayManager {
    fn drop(&mut self) {
        self.remove();
        unsafe {
            if !self.icon_unlocked.0.is_null() {
                let _ = DestroyIcon(self.icon_unlocked);
            }
            if !self.icon_locked.0.is_null() {
                let _ = DestroyIcon(self.icon_locked);
            }
        }
    }
}

fn copy_str_to_u16_buf(s: &str, buf: &mut [u16]) {
    let mut i = 0;
    for ch in s.encode_utf16() {
        if i < buf.len() - 1 {
            buf[i] = ch;
            i += 1;
        } else {
            break;
        }
    }
    buf[i] = 0;
}

fn load_icon_from_ico_bytes(bytes: &[u8], desired_size: i32, is_unlocked: bool) -> HICON {
    if bytes.len() > 6 {
        let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
        let mut best_offset = 0;
        let mut best_size = 0;
        let mut min_diff = i32::MAX;

        let mut offset = 6;
        for _ in 0..count {
            if offset + 16 > bytes.len() {
                break;
            }
            let w = bytes[offset] as i32;
            let actual_w = if w == 0 { 256 } else { w };
            let bytes_in_res = u32::from_le_bytes([
                bytes[offset + 8], bytes[offset + 9], bytes[offset + 10], bytes[offset + 11],
            ]) as usize;
            let image_offset = u32::from_le_bytes([
                bytes[offset + 12], bytes[offset + 13], bytes[offset + 14], bytes[offset + 15],
            ]) as usize;

            let diff = (actual_w - desired_size).abs();
            if diff < min_diff && image_offset + bytes_in_res <= bytes.len() {
                min_diff = diff;
                best_offset = image_offset;
                best_size = bytes_in_res;
            }
            offset += 16;
        }

        if best_size > 0 && best_offset + best_size <= bytes.len() {
            unsafe {
                let res_bits = &bytes[best_offset..best_offset + best_size];
                let hicon = CreateIconFromResourceEx(
                    res_bits,
                    true,
                    0x00030000,
                    desired_size,
                    desired_size,
                    LR_DEFAULTCOLOR,
                );
                if let Ok(icon) = hicon {
                    return icon;
                }
            }
        }
    }

    create_fallback_gdi_icon(desired_size, is_unlocked)
}

fn create_fallback_gdi_icon(size: i32, is_unlocked: bool) -> HICON {
    unsafe {
        let hdc = GetDC(HWND::default());
        let mem_dc = CreateCompatibleDC(hdc);
        let hbm_color = CreateCompatibleBitmap(hdc, size, size);
        let hbm_mask = CreateBitmap(size, size, 1, 1, None);

        let old_bmp = SelectObject(mem_dc, hbm_color);

        let color = if is_unlocked { COLORREF(0x0081B910) } else { COLORREF(0x004444EF) };
        let brush = CreateSolidBrush(color);
        let rect = windows::Win32::Foundation::RECT { left: 0, top: 0, right: size, bottom: size };
        let _ = windows::Win32::Graphics::Gdi::FillRect(mem_dc, &rect, brush);
        let _ = DeleteObject(brush);

        let _ = SelectObject(mem_dc, old_bmp);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(HWND::default(), hdc);

        let mut icon_info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };

        let hicon = CreateIconIndirect(&mut icon_info).unwrap_or(HICON::default());

        let _ = DeleteObject(hbm_color);
        let _ = DeleteObject(hbm_mask);

        hicon
    }
}
