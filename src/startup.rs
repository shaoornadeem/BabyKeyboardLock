use std::os::windows::process::CommandExt;
use std::process::Command;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const RUN_SUBKEY: &[u16] = &[
    b'S' as u16, b'o' as u16, b'f' as u16, b't' as u16, b'w' as u16, b'a' as u16, b'r' as u16, b'e' as u16,
    b'\\' as u16, b'M' as u16, b'i' as u16, b'c' as u16, b'r' as u16, b'o' as u16, b's' as u16, b'o' as u16,
    b'f' as u16, b't' as u16, b'\\' as u16, b'W' as u16, b'i' as u16, b'n' as u16, b'd' as u16, b'o' as u16,
    b'w' as u16, b's' as u16, b'\\' as u16, b'C' as u16, b'u' as u16, b'r' as u16, b'r' as u16, b'e' as u16,
    b'n' as u16, b't' as u16, b'V' as u16, b'e' as u16, b'r' as u16, b's' as u16, b'i' as u16, b'o' as u16,
    b'n' as u16, b'\\' as u16, b'R' as u16, b'u' as u16, b'n' as u16, 0,
];
const APP_NAME_VAL: &[u16] = &[
    b'B' as u16, b'a' as u16, b'b' as u16, b'y' as u16, b'L' as u16, b'o' as u16, b'c' as u16, b'k' as u16, 0,
];

pub fn get_current_exe_path() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "babylock.exe".to_string())
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_ok() {
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut ret_len = 0;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                Some(&mut elevation as *mut _ as *mut _),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            );
            let _ = windows::Win32::Foundation::CloseHandle(token);
            if ok.is_ok() {
                return elevation.TokenIsElevated != 0;
            }
        }
    }
    false
}

pub fn set_run_at_startup_registry(enable: bool) -> bool {
    let exe = get_current_exe_path();
    let quoted_exe = format!("\"{}\"", exe);
    let mut hkey = HKEY::default();

    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(RUN_SUBKEY.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        ).is_ok() {
            let res = if enable {
                let wide_path: Vec<u16> = quoted_exe.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(
                    wide_path.as_ptr() as *const u8,
                    wide_path.len() * 2,
                );
                RegSetValueExW(
                    hkey,
                    PCWSTR(APP_NAME_VAL.as_ptr()),
                    0,
                    REG_SZ,
                    Some(bytes),
                ).is_ok()
            } else {
                let _ = RegDeleteValueW(hkey, PCWSTR(APP_NAME_VAL.as_ptr()));
                true
            };
            let _ = RegCloseKey(hkey);
            update_startup_shortcut(enable);
            return res;
        }
    }
    update_startup_shortcut(enable);
    false
}

pub fn update_startup_shortcut(enable: bool) {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let lnk_path = std::path::PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup")
            .join("BabyLock.lnk");

        if enable {
            let exe = get_current_exe_path();
            let exe_dir = std::path::Path::new(&exe)
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();

            let ps_script = format!(
                "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Save()",
                lnk_path.to_string_lossy().replace('\'', "''"),
                exe.replace('\'', "''"),
                exe_dir.replace('\'', "''")
            );

            let _ = Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        } else {
            let _ = std::fs::remove_file(lnk_path);
        }
    }
}

pub fn is_run_at_startup_registry() -> bool {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let lnk_path = std::path::PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup")
            .join("BabyLock.lnk");
        if lnk_path.exists() {
            return true;
        }
    }

    let mut hkey = HKEY::default();
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(RUN_SUBKEY.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        ).is_ok() {
            let res = RegQueryValueExW(
                hkey,
                PCWSTR(APP_NAME_VAL.as_ptr()),
                None,
                None,
                None,
                None,
            ).is_ok();
            let _ = RegCloseKey(hkey);
            return res;
        }
    }
    false
}

pub fn set_run_elevated_at_startup(enable: bool) -> bool {
    let exe = get_current_exe_path();
    let exe_dir = std::path::Path::new(&exe)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    if enable {
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>BabyLock Auto-Start at Logon</Description>
  </RegistrationInfo>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <IdleSettings>
      <StopOnIdleEnd>false</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
  </Settings>
  <Triggers>
    <LogonTrigger />
  </Triggers>
  <Actions Context="Author">
    <Exec>
      <Command>"{}"</Command>
      <WorkingDirectory>{}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>"#,
            exe, exe_dir
        );

        let temp_xml = std::env::temp_dir().join("babylock_task.xml");
        let utf16: Vec<u16> = xml.encode_utf16().collect();
        let bytes: Vec<u8> = [0xFF, 0xFE]
            .iter()
            .copied()
            .chain(utf16.iter().flat_map(|&w| w.to_le_bytes()))
            .collect();

        let mut success = false;
        if std::fs::write(&temp_xml, bytes).is_ok() {
            let status = Command::new("schtasks.exe")
                .args(["/create", "/tn", "BabyLock", "/xml", &temp_xml.to_string_lossy(), "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            let _ = std::fs::remove_file(&temp_xml);
            if matches!(status, Ok(s) if s.success()) {
                success = true;
            }
        }

        if !success {
            let tr_arg = format!("\"{}\"", exe);
            let status = Command::new("schtasks.exe")
                .args(["/create", "/tn", "BabyLock", "/tr", &tr_arg, "/rl", "HIGHEST", "/sc", "ONLOGON", "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            success = matches!(status, Ok(s) if s.success());
        }

        // Also set HKCU Run registry value as dual-layer fallback
        let _ = set_run_at_startup_registry(true);
        success
    } else {
        let _ = set_run_at_startup_registry(false);
        let status = Command::new("schtasks.exe")
            .args(["/delete", "/tn", "BabyLock", "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        matches!(status, Ok(s) if s.success())
    }
}

pub fn is_run_elevated_at_startup() -> bool {
    let output = Command::new("schtasks.exe")
        .args(["/query", "/tn", "BabyLock"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    matches!(output, Ok(o) if o.status.success())
}

pub fn restart_elevated() {
    let exe = get_current_exe_path();
    let wide_exe: Vec<u16> = exe.encode_utf16().chain(std::iter::once(0)).collect();
    let runas = windows::core::w!("runas");

    unsafe {
        let _ = ShellExecuteW(
            None,
            runas,
            PCWSTR(wide_exe.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}
