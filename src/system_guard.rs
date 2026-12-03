use std::fs;
use std::sync::Mutex;
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD,
};
use windows::Win32::UI::Accessibility::{
    FILTERKEYS, STICKYKEYS, STICKYKEYS_FLAGS, TOGGLEKEYS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ClipCursor, GetCursorPos, SystemParametersInfoW, SYSTEM_PARAMETERS_INFO_ACTION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};
use crate::config::get_recovery_path;

const SPI_GETSTICKYKEYS_VAL: u32 = 0x003A;
const SPI_SETSTICKYKEYS_VAL: u32 = 0x003B;
const SPI_GETFILTERKEYS_VAL: u32 = 0x0032;
const SPI_SETFILTERKEYS_VAL: u32 = 0x0033;
const SPI_GETTOGGLEKEYS_VAL: u32 = 0x0034;
const SPI_SETTOGGLEKEYS_VAL: u32 = 0x0035;

const SKF_HOTKEYACTIVE_VAL: u32 = 0x00000004;
const FKF_HOTKEYACTIVE_VAL: u32 = 0x00000004;
const TKF_HOTKEYACTIVE_VAL: u32 = 0x00000004;

const SPIF_SENDCHANGE_VAL: u32 = 0x0002;

static PINNED_CURSOR_PT: Mutex<Option<POINT>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrecisionTouchpadBackup {
    pub status_enabled: Option<u32>,
    pub three_finger_slide: Option<u32>,
    pub four_finger_slide: Option<u32>,
    pub three_finger_tap: Option<u32>,
    pub four_finger_tap: Option<u32>,
    pub two_finger_tap: Option<u32>,
    pub pan_enabled: Option<u32>,
    pub zoom_enabled: Option<u32>,
    pub tap_and_drag: Option<u32>,
    pub taps_enabled: Option<u32>,
    pub enable_edgy: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryData {
    pub sticky_flags: u32,
    pub filter_flags: u32,
    pub toggle_flags: u32,
    pub had_hardened_mode: bool,
    pub orig_disable_taskmgr: Option<u32>,
    pub orig_disable_lockworkstation: Option<u32>,
    #[serde(default)]
    pub orig_touchpad_backup: Option<PrecisionTouchpadBackup>,
}

pub struct SystemGuard {
    active_recovery: Mutex<Option<RecoveryData>>,
}

impl SystemGuard {
    pub const fn new() -> Self {
        Self {
            active_recovery: Mutex::new(None),
        }
    }

    /// Check if recovery file exists from a previous crash/kill while locked and restore!
    pub fn check_and_restore_crash_recovery(&self) {
        let path = get_recovery_path();
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(data) = serde_json::from_str::<RecoveryData>(&content) {
                    Self::apply_restore(&data);
                }
            }
            let _ = fs::remove_file(&path);
        }
    }

    pub fn on_lock_engaged(&self, keep_awake: bool, clip_mouse: bool, hardened_mode: bool) {
        // 1. Keep awake
        if keep_awake {
            unsafe {
                SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
            }
        }

        // 2. Clip mouse if requested
        if clip_mouse {
            unsafe {
                let mut pt = POINT { x: 0, y: 0 };
                let _ = GetCursorPos(&mut pt);
                if let Ok(mut lock) = PINNED_CURSOR_PT.lock() {
                    *lock = Some(pt);
                }
                let rect = RECT {
                    left: pt.x,
                    top: pt.y,
                    right: pt.x + 1,
                    bottom: pt.y + 1,
                };
                let _ = ClipCursor(Some(&rect));
            }
        }

        // 3. Save current Sticky / Filter / Toggle Keys
        let mut sk = STICKYKEYS {
            cbSize: std::mem::size_of::<STICKYKEYS>() as u32,
            dwFlags: STICKYKEYS_FLAGS(0),
        };
        let mut fk = FILTERKEYS {
            cbSize: std::mem::size_of::<FILTERKEYS>() as u32,
            dwFlags: 0,
            iWaitMSec: 0,
            iDelayMSec: 0,
            iRepeatMSec: 0,
            iBounceMSec: 0,
        };
        let mut tk = TOGGLEKEYS {
            cbSize: std::mem::size_of::<TOGGLEKEYS>() as u32,
            dwFlags: 0,
        };

        unsafe {
            let _ = SystemParametersInfoW(
                SYSTEM_PARAMETERS_INFO_ACTION(SPI_GETSTICKYKEYS_VAL),
                sk.cbSize,
                Some(&mut sk as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
            let _ = SystemParametersInfoW(
                SYSTEM_PARAMETERS_INFO_ACTION(SPI_GETFILTERKEYS_VAL),
                fk.cbSize,
                Some(&mut fk as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
            let _ = SystemParametersInfoW(
                SYSTEM_PARAMETERS_INFO_ACTION(SPI_GETTOGGLEKEYS_VAL),
                tk.cbSize,
                Some(&mut tk as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }

        let mut recovery = RecoveryData {
            sticky_flags: sk.dwFlags.0,
            filter_flags: fk.dwFlags,
            toggle_flags: tk.dwFlags,
            had_hardened_mode: hardened_mode,
            orig_disable_taskmgr: None,
            orig_disable_lockworkstation: None,
            orig_touchpad_backup: None,
        };

        // 4. Disable hotkey flags
        let mut new_sk = sk;
        new_sk.dwFlags = STICKYKEYS_FLAGS(new_sk.dwFlags.0 & !SKF_HOTKEYACTIVE_VAL);
        let mut new_fk = fk;
        new_fk.dwFlags &= !FKF_HOTKEYACTIVE_VAL;
        let mut new_tk = tk;
        new_tk.dwFlags &= !TKF_HOTKEYACTIVE_VAL;

        unsafe {
            let _ = SystemParametersInfoW(
                SYSTEM_PARAMETERS_INFO_ACTION(SPI_SETSTICKYKEYS_VAL),
                new_sk.cbSize,
                Some(&mut new_sk as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(SPIF_SENDCHANGE_VAL),
            );
            let _ = SystemParametersInfoW(
                SYSTEM_PARAMETERS_INFO_ACTION(SPI_SETFILTERKEYS_VAL),
                new_fk.cbSize,
                Some(&mut new_fk as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(SPIF_SENDCHANGE_VAL),
            );
            let _ = SystemParametersInfoW(
                SYSTEM_PARAMETERS_INFO_ACTION(SPI_SETTOGGLEKEYS_VAL),
                new_tk.cbSize,
                Some(&mut new_tk as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(SPIF_SENDCHANGE_VAL),
            );
        }

        // 5. Hardened mode registry policies if enabled
        if hardened_mode {
            let (tm, lw) = Self::enable_hardened_policies();
            recovery.orig_disable_taskmgr = tm;
            recovery.orig_disable_lockworkstation = lw;
        }

        // 6. Disable trackpad multi-finger gestures while mouse is locked
        if clip_mouse {
            recovery.orig_touchpad_backup = Self::backup_and_disable_precision_touchpad();
        }

        // Save to recovery file
        if let Ok(json) = serde_json::to_string_pretty(&recovery) {
            let _ = fs::write(get_recovery_path(), json);
        }

        if let Ok(mut lock) = self.active_recovery.lock() {
            *lock = Some(recovery);
        }
    }

    pub fn on_lock_released(&self) {
        // 1. Release keep awake
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS);
        }

        // 2. Release mouse clip & clear pinned coordinates
        if let Ok(mut lock) = PINNED_CURSOR_PT.lock() {
            *lock = None;
        }
        unsafe {
            let _ = ClipCursor(None);
        }

        // 3. Restore sticky keys and policies
        let recovery_opt = {
            if let Ok(mut lock) = self.active_recovery.lock() {
                lock.take()
            } else {
                None
            }
        };

        if let Some(recovery) = recovery_opt {
            Self::apply_restore(&recovery);
        } else {
            // Check recovery file if memory wasn't present
            self.check_and_restore_crash_recovery();
        }

        let _ = fs::remove_file(get_recovery_path());
    }

    fn apply_restore(data: &RecoveryData) {
        let mut sk = STICKYKEYS {
            cbSize: std::mem::size_of::<STICKYKEYS>() as u32,
            dwFlags: STICKYKEYS_FLAGS(data.sticky_flags),
        };
        let mut fk = FILTERKEYS {
            cbSize: std::mem::size_of::<FILTERKEYS>() as u32,
            dwFlags: data.filter_flags,
            iWaitMSec: 0,
            iDelayMSec: 0,
            iRepeatMSec: 0,
            iBounceMSec: 0,
        };
        let mut tk = TOGGLEKEYS {
            cbSize: std::mem::size_of::<TOGGLEKEYS>() as u32,
            dwFlags: data.toggle_flags,
        };

        unsafe {
            let _ = SystemParametersInfoW(
                SYSTEM_PARAMETERS_INFO_ACTION(SPI_SETSTICKYKEYS_VAL),
                sk.cbSize,
                Some(&mut sk as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(SPIF_SENDCHANGE_VAL),
            );
            let _ = SystemParametersInfoW(
                SYSTEM_PARAMETERS_INFO_ACTION(SPI_SETFILTERKEYS_VAL),
                fk.cbSize,
                Some(&mut fk as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(SPIF_SENDCHANGE_VAL),
            );
            let _ = SystemParametersInfoW(
                SYSTEM_PARAMETERS_INFO_ACTION(SPI_SETTOGGLEKEYS_VAL),
                tk.cbSize,
                Some(&mut tk as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(SPIF_SENDCHANGE_VAL),
            );
        }

        if data.had_hardened_mode {
            Self::restore_hardened_policies(data.orig_disable_taskmgr, data.orig_disable_lockworkstation);
        }

        // Restore Precision Touchpad multi-finger gestures
        if let Some(backup) = &data.orig_touchpad_backup {
            Self::restore_precision_touchpad(backup);
        }
    }

    fn backup_and_disable_precision_touchpad() -> Option<PrecisionTouchpadBackup> {
        let ptp_key = windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\PrecisionTouchPad");
        let status_key = windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\PrecisionTouchPad\\Status");

        let mut backup = PrecisionTouchpadBackup {
            status_enabled: None,
            three_finger_slide: None,
            four_finger_slide: None,
            three_finger_tap: None,
            four_finger_tap: None,
            two_finger_tap: None,
            pan_enabled: None,
            zoom_enabled: None,
            tap_and_drag: None,
            taps_enabled: None,
            enable_edgy: None,
        };

        unsafe {
            let mut hkey = HKEY::default();
            if RegCreateKeyW(HKEY_CURRENT_USER, ptp_key, &mut hkey).is_ok() {
                let n_three_slide = windows::core::w!("ThreeFingerSlideEnabled");
                let n_four_slide = windows::core::w!("FourFingerSlideEnabled");
                let n_three_tap = windows::core::w!("ThreeFingerTapEnabled");
                let n_four_tap = windows::core::w!("FourFingerTapEnabled");
                let n_two_tap = windows::core::w!("TwoFingerTapEnabled");
                let n_pan = windows::core::w!("PanEnabled");
                let n_zoom = windows::core::w!("ZoomEnabled");
                let n_tap_drag = windows::core::w!("TapAndDrag");
                let n_taps = windows::core::w!("TapsEnabled");
                let n_edgy = windows::core::w!("EnableEdgy");

                backup.three_finger_slide = Self::read_reg_dword(hkey, n_three_slide);
                backup.four_finger_slide = Self::read_reg_dword(hkey, n_four_slide);
                backup.three_finger_tap = Self::read_reg_dword(hkey, n_three_tap);
                backup.four_finger_tap = Self::read_reg_dword(hkey, n_four_tap);
                backup.two_finger_tap = Self::read_reg_dword(hkey, n_two_tap);
                backup.pan_enabled = Self::read_reg_dword(hkey, n_pan);
                backup.zoom_enabled = Self::read_reg_dword(hkey, n_zoom);
                backup.tap_and_drag = Self::read_reg_dword(hkey, n_tap_drag);
                backup.taps_enabled = Self::read_reg_dword(hkey, n_taps);
                backup.enable_edgy = Self::read_reg_dword(hkey, n_edgy);

                // Set all gesture toggles to 0 while mouse is locked
                Self::set_reg_dword(hkey, n_three_slide, 0);
                Self::set_reg_dword(hkey, n_four_slide, 0);
                Self::set_reg_dword(hkey, n_three_tap, 0);
                Self::set_reg_dword(hkey, n_four_tap, 0);
                Self::set_reg_dword(hkey, n_two_tap, 0);
                Self::set_reg_dword(hkey, n_pan, 0);
                Self::set_reg_dword(hkey, n_zoom, 0);
                Self::set_reg_dword(hkey, n_tap_drag, 0);
                Self::set_reg_dword(hkey, n_taps, 0);
                Self::set_reg_dword(hkey, n_edgy, 0);

                let _ = RegCloseKey(hkey);
            }

            let mut h_status = HKEY::default();
            if RegCreateKeyW(HKEY_CURRENT_USER, status_key, &mut h_status).is_ok() {
                let n_enabled = windows::core::w!("Enabled");
                backup.status_enabled = Self::read_reg_dword(h_status, n_enabled);
                Self::set_reg_dword(h_status, n_enabled, 0);
                let _ = RegCloseKey(h_status);
            }

            // Broadcast setting change
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                windows::Win32::UI::WindowsAndMessaging::HWND_BROADCAST,
                windows::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            );
        }

        Some(backup)
    }

    fn restore_precision_touchpad(backup: &PrecisionTouchpadBackup) {
        let ptp_key = windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\PrecisionTouchPad");
        let status_key = windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\PrecisionTouchPad\\Status");

        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, ptp_key, 0, KEY_SET_VALUE, &mut hkey).is_ok() {
                let n_three_slide = windows::core::w!("ThreeFingerSlideEnabled");
                let n_four_slide = windows::core::w!("FourFingerSlideEnabled");
                let n_three_tap = windows::core::w!("ThreeFingerTapEnabled");
                let n_four_tap = windows::core::w!("FourFingerTapEnabled");
                let n_two_tap = windows::core::w!("TwoFingerTapEnabled");
                let n_pan = windows::core::w!("PanEnabled");
                let n_zoom = windows::core::w!("ZoomEnabled");
                let n_tap_drag = windows::core::w!("TapAndDrag");
                let n_taps = windows::core::w!("TapsEnabled");
                let n_edgy = windows::core::w!("EnableEdgy");

                Self::restore_reg_dword(hkey, n_three_slide, backup.three_finger_slide);
                Self::restore_reg_dword(hkey, n_four_slide, backup.four_finger_slide);
                Self::restore_reg_dword(hkey, n_three_tap, backup.three_finger_tap);
                Self::restore_reg_dword(hkey, n_four_tap, backup.four_finger_tap);
                Self::restore_reg_dword(hkey, n_two_tap, backup.two_finger_tap);
                Self::restore_reg_dword(hkey, n_pan, backup.pan_enabled);
                Self::restore_reg_dword(hkey, n_zoom, backup.zoom_enabled);
                Self::restore_reg_dword(hkey, n_tap_drag, backup.tap_and_drag);
                Self::restore_reg_dword(hkey, n_taps, backup.taps_enabled);
                Self::restore_reg_dword(hkey, n_edgy, backup.enable_edgy);

                let _ = RegCloseKey(hkey);
            }

            let mut h_status = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, status_key, 0, KEY_SET_VALUE, &mut h_status).is_ok() {
                let n_enabled = windows::core::w!("Enabled");
                Self::restore_reg_dword(h_status, n_enabled, backup.status_enabled);
                let _ = RegCloseKey(h_status);
            }

            // Broadcast setting change
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                windows::Win32::UI::WindowsAndMessaging::HWND_BROADCAST,
                windows::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            );
        }
    }

    fn read_reg_dword(hkey: HKEY, name: windows::core::PCWSTR) -> Option<u32> {
        unsafe {
            let mut dword_val: u32 = 0;
            let mut size = std::mem::size_of::<u32>() as u32;
            if RegQueryValueExW(
                hkey,
                name,
                None,
                None,
                Some(&mut dword_val as *mut _ as *mut _),
                Some(&mut size),
            ).is_ok() {
                Some(dword_val)
            } else {
                None
            }
        }
    }

    fn set_reg_dword(hkey: HKEY, name: windows::core::PCWSTR, val: u32) {
        unsafe {
            let _ = RegSetValueExW(
                hkey,
                name,
                0,
                REG_DWORD,
                Some(std::slice::from_raw_parts(&val as *const _ as *const u8, 4)),
            );
        }
    }

    fn restore_reg_dword(hkey: HKEY, name: windows::core::PCWSTR, orig: Option<u32>) {
        unsafe {
            if let Some(val) = orig {
                Self::set_reg_dword(hkey, name, val);
            } else {
                let _ = RegDeleteValueW(hkey, name);
            }
        }
    }

    fn enable_hardened_policies() -> (Option<u32>, Option<u32>) {
        let subkey = windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System");
        let mut hkey = HKEY::default();
        let mut orig_tm = None;
        let mut orig_lw = None;

        unsafe {
            if RegCreateKeyW(HKEY_CURRENT_USER, subkey, &mut hkey).is_ok() {
                // Read original DisableTaskMgr
                let tm_name = windows::core::w!("DisableTaskMgr");
                orig_tm = Self::read_reg_dword(hkey, tm_name);

                // Set DisableTaskMgr = 1
                Self::set_reg_dword(hkey, tm_name, 1);

                // Read original DisableLockWorkstation
                let lw_name = windows::core::w!("DisableLockWorkstation");
                orig_lw = Self::read_reg_dword(hkey, lw_name);

                // Set DisableLockWorkstation = 1
                Self::set_reg_dword(hkey, lw_name, 1);

                let _ = RegCloseKey(hkey);
            }
        }
        (orig_tm, orig_lw)
    }

    fn restore_hardened_policies(orig_tm: Option<u32>, orig_lw: Option<u32>) {
        let subkey = windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System");
        let mut hkey = HKEY::default();

        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_SET_VALUE, &mut hkey).is_ok() {
                let tm_name = windows::core::w!("DisableTaskMgr");
                Self::restore_reg_dword(hkey, tm_name, orig_tm);

                let lw_name = windows::core::w!("DisableLockWorkstation");
                Self::restore_reg_dword(hkey, lw_name, orig_lw);

                let _ = RegCloseKey(hkey);
            }
        }
    }
}

pub fn reassert_cursor_clip() {
    if let Ok(lock) = PINNED_CURSOR_PT.lock() {
        if let Some(pt) = *lock {
            unsafe {
                let rect = RECT {
                    left: pt.x,
                    top: pt.y,
                    right: pt.x + 1,
                    bottom: pt.y + 1,
                };
                let _ = ClipCursor(Some(&rect));
                let _ = windows::Win32::UI::WindowsAndMessaging::SetCursorPos(pt.x, pt.y);
            }
        }
    }
}

pub static SYSTEM_GUARD: SystemGuard = SystemGuard::new();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_recovery_data_with_touchpad_backup_roundtrip() {
        let backup = PrecisionTouchpadBackup {
            status_enabled: Some(1),
            three_finger_slide: Some(1),
            four_finger_slide: Some(1),
            three_finger_tap: Some(1),
            four_finger_tap: Some(1),
            two_finger_tap: Some(1),
            pan_enabled: Some(1),
            zoom_enabled: Some(1),
            tap_and_drag: Some(1),
            taps_enabled: Some(1),
            enable_edgy: Some(1),
        };

        let recovery = RecoveryData {
            sticky_flags: 123,
            filter_flags: 456,
            toggle_flags: 789,
            had_hardened_mode: false,
            orig_disable_taskmgr: None,
            orig_disable_lockworkstation: None,
            orig_touchpad_backup: Some(backup),
        };

        let json = serde_json::to_string(&recovery).expect("Serialize failed");
        let decoded: RecoveryData = serde_json::from_str(&json).expect("Deserialize failed");

        assert_eq!(decoded.sticky_flags, 123);
        assert!(decoded.orig_touchpad_backup.is_some());
        let tb = decoded.orig_touchpad_backup.unwrap();
        assert_eq!(tb.three_finger_slide, Some(1));
        assert_eq!(tb.four_finger_slide, Some(1));
        assert_eq!(tb.pan_enabled, Some(1));
    }

    #[test]
    fn test_recovery_data_backwards_compatible() {
        // Old recovery JSON without orig_touchpad_backup
        let old_json = r#"{
            "sticky_flags": 10,
            "filter_flags": 20,
            "toggle_flags": 30,
            "had_hardened_mode": false,
            "orig_disable_taskmgr": null,
            "orig_disable_lockworkstation": null
        }"#;

        let decoded: RecoveryData = serde_json::from_str(old_json).expect("Backwards compatibility failed");
        assert_eq!(decoded.sticky_flags, 10);
        assert!(decoded.orig_touchpad_backup.is_none());
    }
}
