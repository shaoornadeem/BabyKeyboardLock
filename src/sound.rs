use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
use crate::config::AppConfig;

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBeep(utype: u32) -> windows::Win32::Foundation::BOOL;
}

const MB_ICONASTERISK: u32 = 0x00000040;
const MB_OK: u32 = 0x00000000;

pub fn play_lock_sound(config: &AppConfig) {
    if !config.sound_enabled {
        return;
    }

    if !config.lock_sound_path.is_empty() && std::path::Path::new(&config.lock_sound_path).exists() {
        let wide: Vec<u16> = config.lock_sound_path.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = PlaySoundW(
                PCWSTR(wide.as_ptr()),
                None,
                SND_ASYNC | SND_FILENAME | SND_NODEFAULT,
            );
        }
    } else {
        unsafe {
            let _ = MessageBeep(MB_ICONASTERISK);
        }
    }
}

pub fn play_unlock_sound(config: &AppConfig) {
    if !config.sound_enabled {
        return;
    }

    if !config.unlock_sound_path.is_empty() && std::path::Path::new(&config.unlock_sound_path).exists() {
        let wide: Vec<u16> = config.unlock_sound_path.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = PlaySoundW(
                PCWSTR(wide.as_ptr()),
                None,
                SND_ASYNC | SND_FILENAME | SND_NODEFAULT,
            );
        }
    } else {
        unsafe {
            let _ = MessageBeep(MB_OK);
        }
    }
}
