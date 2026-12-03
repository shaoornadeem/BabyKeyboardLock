#![windows_subsystem = "windows"]

pub mod assets;
pub mod audio;
pub mod categories;
pub mod config;
pub mod drawing;
pub mod family;
pub mod hooks;
pub mod indicator;
pub mod lock_state;
pub mod overlay;
pub mod phonics;
pub mod pitch_scale;
pub mod play_mode;
pub mod settings_gui;
pub mod sound;
pub mod startup;
pub mod system_guard;
pub mod touch_blocker;
pub mod tray;
pub mod unlock;
pub mod unlock_hud;
pub mod watchdog;

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    BOOL, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
    NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    FindWindowW, GetMessageW, KillTimer, PostMessageW, PostQuitMessage,
    RegisterClassExW, SetTimer, TranslateMessage,
    CS_HREDRAW, CS_VREDRAW, MSG, SW_SHOWNORMAL,
    WNDCLASSEXW, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY,
    WM_DEVICECHANGE, WM_ENDSESSION, WM_HOTKEY, WM_LBUTTONUP,
    WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_TIMER,
    WM_WTSSESSION_CHANGE,
};

use crate::config::{get_config_path, AppConfig};
use crate::hooks::{
    configure_hook_state, install_hooks, set_message_hwnd, uninstall_all_hooks, uninstall_hooks,
    WM_APP_ANIMATION_TICK, WM_APP_CANCEL_CHORD_TIMER, WM_APP_CANCEL_MOUSE_ESCAPE_TIMER,
    WM_APP_OPEN_SETTINGS, WM_APP_PLAY_KEY, WM_APP_PLAY_MOUSE_CLICK, WM_APP_PLAY_MOUSE_MOVE,
    WM_APP_RELOAD_CONFIG, WM_APP_START_CHORD_TIMER,
    WM_APP_START_MOUSE_ESCAPE_TIMER, WM_APP_TOGGLE, WM_APP_TRAY,
    WM_APP_TRIGGER_LOCK, WM_APP_TRIGGER_UNLOCK,
};
use crate::indicator::{destroy_indicator, hide_indicator, init_indicator_window, show_indicator};
use crate::lock_state::{LockMode, GLOBAL_LOCK_STATE};
use crate::play_mode::PlayModeEngine;
use crate::settings_gui::open_settings_window;
use crate::sound::{play_lock_sound, play_unlock_sound};
use crate::startup::{
    is_run_at_startup_registry, is_run_elevated_at_startup, restart_elevated,
    set_run_at_startup_registry, set_run_elevated_at_startup,
};
use crate::system_guard::SYSTEM_GUARD;
use crate::tray::*;
use crate::unlock_hud::{
    destroy_unlock_hud, hide_unlock_hud, init_unlock_hud, show_unlock_hud,
    show_unlock_hud_cancelled, show_unlock_hud_success, update_unlock_hud_progress,
};
use crate::watchdog::{start_watchdog, stop_watchdog};

const CLASS_NAME: &[u16] = &[
    b'B' as u16, b'a' as u16, b'b' as u16, b'y' as u16, b'L' as u16, b'o' as u16,
    b'c' as u16, b'k' as u16, b'_' as u16, b'M' as u16, b's' as u16, b'g' as u16,
    b'W' as u16, b'n' as u16, b'd' as u16, 0,
];

const WINDOW_TITLE: &[u16] = &[
    b'B' as u16, b'a' as u16, b'b' as u16, b'y' as u16, b'L' as u16, b'o' as u16,
    b'c' as u16, b'k' as u16, b'_' as u16, b'H' as u16, b'o' as u16, b's' as u16,
    b't' as u16, 0,
];

const MUTEX_NAME: &[u16] = &[
    b'G' as u16, b'l' as u16, b'o' as u16, b'b' as u16, b'a' as u16, b'l' as u16,
    b'\\' as u16, b'B' as u16, b'a' as u16, b'b' as u16, b'y' as u16, b'L' as u16,
    b'o' as u16, b'c' as u16, b'k' as u16, b'_' as u16, b'S' as u16, b'i' as u16,
    b'n' as u16, b'g' as u16, b'l' as u16, b'e' as u16, b'I' as u16, b'n' as u16,
    b's' as u16, b't' as u16, 0,
];

const TIMER_CHORD_HOLD: usize = 1;
const TIMER_AUTO_UNLOCK_TICK: usize = 2;
const TIMER_MOUSE_ESCAPE: usize = 3;
const TIMER_HEARTBEAT: usize = 4;
const TIMER_UNLOCK_PROGRESS: usize = 5;
const TIMER_UNLOCK_HUD_FADE: usize = 6;
const HOTKEY_ID: i32 = 100;
const PBT_APMSUSPEND_VAL: usize = 0x0004;

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

#[derive(Copy, Clone, PartialEq, Eq)]
enum UnlockSource {
    None,
    Chord,
    MouseEscape,
}

struct AppInstance {
    config: AppConfig,
    tray: Option<TrayManager>,
    play_engine: Option<PlayModeEngine>,
    unlock_source: UnlockSource,
    unlock_start_ms: u64,
    unlock_target_ms: u64,
}

struct AppCell(UnsafeCell<Option<AppInstance>>);
unsafe impl Sync for AppCell {}

static APP_INSTANCE: AppCell = AppCell(UnsafeCell::new(None));

fn get_app() -> &'static mut AppInstance {
    unsafe {
        (*APP_INSTANCE.0.get())
            .as_mut()
            .expect("AppInstance not initialized")
    }
}

fn cleanup_on_shutdown() {
    uninstall_all_hooks();
    SYSTEM_GUARD.on_lock_released();
    hide_indicator();
    destroy_indicator();
    destroy_unlock_hud();
    GLOBAL_LOCK_STATE.set_locked(false, 0);
    stop_watchdog();
    unsafe {
        if let Some(app) = (*APP_INSTANCE.0.get()).as_mut() {
            app.play_engine = None;
        }
    }
}

unsafe extern "system" fn console_ctrl_handler(_ctrl_type: u32) -> BOOL {
    cleanup_on_shutdown();
    BOOL(0)
}

fn main() {
    // 1. High-DPI awareness
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // 2. Set Panic Hook to ensure hooks and policies are cleanly restored on panic
    let default_panic = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        cleanup_on_shutdown();
        default_panic(info);
    }));

    // 3. Set Console Ctrl Handler
    unsafe {
        let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), true);
    }

    // 4. Single-instance enforcement via Named Mutex
    let mutex = unsafe {
        CreateMutexW(None, true, PCWSTR(MUTEX_NAME.as_ptr()))
    };
    let last_err = unsafe { windows::Win32::Foundation::GetLastError() };
    if last_err == windows::Win32::Foundation::ERROR_ALREADY_EXISTS {
        // Another instance is already running!
        let args: Vec<String> = std::env::args().collect();
        let target_msg = if args.iter().any(|a| a == "--lock") {
            WM_APP_TRIGGER_LOCK
        } else if args.iter().any(|a| a == "--unlock") {
            WM_APP_TRIGGER_UNLOCK
        } else if args.iter().any(|a| a == "--settings" || a == "--config") {
            WM_APP_OPEN_SETTINGS
        } else {
            WM_APP_TOGGLE
        };

        // Forward action to existing running instance
        unsafe {
            if let Ok(existing_hwnd) = FindWindowW(
                PCWSTR(CLASS_NAME.as_ptr()),
                PCWSTR(WINDOW_TITLE.as_ptr()),
            ) {
                if !existing_hwnd.0.is_null() {
                    let _ = PostMessageW(existing_hwnd, target_msg, WPARAM(0), LPARAM(0));
                }
            }
        }
        return;
    }

    // 5. Restore any settings if previous run crashed or lost power while locked
    SYSTEM_GUARD.check_and_restore_crash_recovery();

    // 6. Load or create configuration
    let (cfg, valid) = AppConfig::load_or_create();

    // 7. Register window class and create hidden message host window
    let hinstance = HINSTANCE::default();
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(main_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: Default::default(),
        hCursor: Default::default(),
        hbrBackground: Default::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: PCWSTR(CLASS_NAME.as_ptr()),
        hIconSm: Default::default(),
    };

    unsafe {
        let _ = RegisterClassExW(&wc);
    }

    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            PCWSTR(CLASS_NAME.as_ptr()),
            PCWSTR(WINDOW_TITLE.as_ptr()),
            Default::default(),
            0,
            0,
            0,
            0,
            HWND::default(),
            None,
            hinstance,
            None,
        )
    };

    let hwnd = match hwnd {
        Ok(h) => h,
        Err(_) => return,
    };

    MAIN_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
    set_message_hwnd(hwnd);

    // 8. Initialize AppInstance
    let tray = TrayManager::new(hwnd);
    unsafe {
        *APP_INSTANCE.0.get() = Some(AppInstance {
            config: cfg,
            tray: Some(tray),
            play_engine: None,
            unlock_source: UnlockSource::None,
            unlock_start_ms: 0,
            unlock_target_ms: 0,
        });
    }

    let app = get_app();
    if let Some(t) = &mut app.tray {
        t.add();
        if !valid {
            t.show_config_error_balloon("Invalid config detected; defaults were restored safely.");
        }
    }

    // 9. Sync Lock State and Hooks configuration
    let initial_mode = app.config.get_lock_mode();
    GLOBAL_LOCK_STATE.set_mode(initial_mode);
    GLOBAL_LOCK_STATE.set_auto_unlock_minutes(app.config.auto_unlock_minutes);

    sync_hook_configuration(&app.config);
    register_global_hotkey(hwnd, &app.config);

    // 10. Register WTS Session notifications (for lock workstation / switch user)
    unsafe {
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
    }

    // 11. Start background heartbeat timer and watchdog thread
    unsafe {
        let _ = SetTimer(hwnd, TIMER_HEARTBEAT, 5000, None);
    }
    start_watchdog();

    // 12. Check if launched with --lock
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--lock") {
        engage_lock(hwnd);
    }
    if args.iter().any(|a| a == "--settings" || a == "--config") {
        open_settings_window(hwnd);
    }

    // 13. Win32 Event-Driven Message Loop (0% idle CPU)
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // 14. Clean exit
    cleanup_on_shutdown();
    if let Ok(m) = mutex {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(m);
        }
    }
}

fn sync_hook_configuration(config: &AppConfig) {
    let chord_keys = config.get_unlock_chord_keys();
    let passphrase_vks = config.get_passphrase_vk_sequence();
    let hotkey_vk = config.get_hotkey_virtual_key().0;
    let (_, ctrl, alt, shift, win) = config.get_hotkey_modifiers();
    let quick_lock_vk = config.get_quick_lock_vk();

    configure_hook_state(
        &chord_keys,
        &passphrase_vks,
        config.passphrase_enabled,
        config.mouse_escape_enabled,
        hotkey_vk,
        ctrl,
        alt,
        shift,
        win,
        config.hotkey_toggle_enabled,
        quick_lock_vk,
        config.quick_lock_taps,
        config.quick_lock_window_ms as u64,
        config.quick_lock_consecutive,
        config.quick_lock_enabled,
        config.toddler_companion_mode,
    );

    if !GLOBAL_LOCK_STATE.is_locked() {
        uninstall_hooks();

        // If toddler companion mode is enabled, ensure PlayModeEngine is active for unlocked play!
        let app = get_app();
        if app.config.toddler_companion_mode {
            if app.play_engine.is_none() {
                let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
                let mut companion_cfg = app.config.play.clone();
                companion_cfg.enabled = true;
                companion_cfg.mode = "letters".to_string();
                companion_cfg.visuals = true;
                companion_cfg.sounds = true;
                app.play_engine = Some(PlayModeEngine::new(&companion_cfg, now_ms));
            }
        } else {
            app.play_engine = None;
        }
    }
}

fn register_global_hotkey(hwnd: HWND, config: &AppConfig) {
    unsafe {
        let _ = UnregisterHotKey(hwnd, HOTKEY_ID);
        let (mods, _, _, _, _) = config.get_hotkey_modifiers();
        let vk = config.get_hotkey_virtual_key();
        let _ = RegisterHotKey(hwnd, HOTKEY_ID, mods, vk.0 as u32);
    }
}

fn engage_lock(hwnd: HWND) {
    if GLOBAL_LOCK_STATE.is_locked() {
        return;
    }

    let app = get_app();
    let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
    GLOBAL_LOCK_STATE.set_locked(true, now_ms);

    let mode = GLOBAL_LOCK_STATE.get_mode();

    // Install low-level hooks
    install_hooks(mode);

    // Apply system protections (disable sticky keys hotkeys, keep awake, cursor clip, hardened registry)
    SYSTEM_GUARD.on_lock_engaged(
        app.config.keep_awake_while_locked,
        mode.locks_mouse(),
        app.config.hardened_mode,
    );

    // Install touch & gesture blocker window if mouse is locked
    if mode.locks_mouse() {
        touch_blocker::start_touch_blocker();
    }

    // Show indicator badge if enabled
    show_indicator(&app.config);

    // Initialize Play Mode if enabled
    if app.config.play.enabled {
        app.play_engine = Some(PlayModeEngine::new(&app.config.play, now_ms));
    }

    // Start 1-second auto-unlock countdown timer
    if app.config.auto_unlock_minutes > 0 {
        unsafe {
            let _ = SetTimer(hwnd, TIMER_AUTO_UNLOCK_TICK, 1000, None);
        }
    }

    // Update tray icon & toast
    if let Some(t) = &app.tray {
        t.update_state(true, mode, GLOBAL_LOCK_STATE.get_remaining_seconds(), true);
    }

    // Play lock sound
    play_lock_sound(&app.config);
}

fn release_lock(hwnd: HWND) {
    if !GLOBAL_LOCK_STATE.is_locked() {
        return;
    }

    GLOBAL_LOCK_STATE.set_locked(false, 0);

    // Stop touch & gesture blocker window immediately
    touch_blocker::stop_touch_blocker();

    // Uninstall low-level hooks immediately
    uninstall_hooks();

    // Terminate Play Mode unless toddler companion mode is active!
    let app = get_app();
    if app.config.toddler_companion_mode {
        let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
        let mut companion_cfg = app.config.play.clone();
        companion_cfg.enabled = true;
        companion_cfg.mode = "letters".to_string();
        companion_cfg.visuals = true;
        companion_cfg.sounds = true;
        app.play_engine = Some(PlayModeEngine::new(&companion_cfg, now_ms));
    } else {
        app.play_engine = None;
    }

    // Restore sticky keys, execution state, cursor clip, and policies
    SYSTEM_GUARD.on_lock_released();

    // Hide indicator badge
    // Hide indicator badge and unlock HUD
    hide_indicator();
    hide_unlock_hud();

    // Kill hold, progress, and countdown timers
    unsafe {
        let _ = KillTimer(hwnd, TIMER_CHORD_HOLD);
        let _ = KillTimer(hwnd, TIMER_AUTO_UNLOCK_TICK);
        let _ = KillTimer(hwnd, TIMER_MOUSE_ESCAPE);
        let _ = KillTimer(hwnd, TIMER_UNLOCK_PROGRESS);
        let _ = KillTimer(hwnd, TIMER_UNLOCK_HUD_FADE);
    }

    let app = get_app();
    app.unlock_source = UnlockSource::None;

    // Update tray icon & toast
    if let Some(t) = &app.tray {
        t.update_state(false, GLOBAL_LOCK_STATE.get_mode(), 0, true);
    }

    // Play unlock sound
    play_unlock_sound(&app.config);
}

fn toggle_lock(hwnd: HWND) {
    if GLOBAL_LOCK_STATE.is_locked() {
        release_lock(hwnd);
    } else {
        engage_lock(hwnd);
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            init_indicator_window();
            init_unlock_hud();
            LRESULT(0)
        }

        WM_HOTKEY => {
            if wparam.0 as i32 == HOTKEY_ID {
                engage_lock(hwnd);
            }
            LRESULT(0)
        }

        WM_APP_TRAY => {
            let event = (lparam.0 as u32) & 0xFFFF;
            match event {
                WM_LBUTTONUP => {
                    // Left click on tray: toggle lock
                    toggle_lock(hwnd);
                }
                WM_RBUTTONUP => {
                    // Right click on tray: show context menu
                    let app = get_app();
                    if let Some(t) = &app.tray {
                        t.show_context_menu(&app.config);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }

        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
            handle_menu_command(hwnd, id);
            LRESULT(0)
        }

        WM_APP_TRIGGER_LOCK => {
            engage_lock(hwnd);
            LRESULT(0)
        }

        WM_APP_TRIGGER_UNLOCK => {
            release_lock(hwnd);
            LRESULT(0)
        }

        WM_APP_TOGGLE => {
            toggle_lock(hwnd);
            LRESULT(0)
        }

        WM_APP_OPEN_SETTINGS => {
            open_settings_window(hwnd);
            LRESULT(0)
        }

        WM_APP_PLAY_KEY => {
            let vk = wparam.0 as u16;
            let is_down = lparam.0 == 1;
            let app = get_app();
            let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
            if app.play_engine.is_none() {
                let mut preview_cfg = app.config.play.clone();
                preview_cfg.enabled = true;
                preview_cfg.visuals = true;
                preview_cfg.sounds = true;
                app.play_engine = Some(PlayModeEngine::new(&preview_cfg, now_ms));
            }
            if let Some(engine) = &mut app.play_engine {
                if is_down {
                    engine.on_key_down(vk, now_ms);
                } else {
                    engine.on_key_up(vk);
                }
            }
            LRESULT(0)
        }

        WM_APP_PLAY_MOUSE_MOVE => {
            let x = wparam.0 as u32 as i32 as f32;
            let y = lparam.0 as isize as i32 as f32;
            let app = get_app();
            if let Some(engine) = &mut app.play_engine {
                let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
                engine.on_mouse_move(x, y, now_ms);
            }
            LRESULT(0)
        }

        WM_APP_PLAY_MOUSE_CLICK => {
            let app = get_app();
            if let Some(engine) = &mut app.play_engine {
                let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
                engine.on_mouse_click(now_ms);
            }
            LRESULT(0)
        }

        WM_APP_ANIMATION_TICK => {
            let app = get_app();
            if let Some(engine) = &mut app.play_engine {
                let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
                engine.on_animation_tick(now_ms);
            }
            LRESULT(0)
        }

        WM_APP_START_CHORD_TIMER => {
            let app = get_app();
            let hold_ms = (app.config.unlock_hold_seconds * 1000) as u64;
            let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };

            let keys_hint = if app.config.unlock_hold_keys.is_empty() {
                "U + N + K".to_string()
            } else {
                app.config.unlock_hold_keys.join(" + ")
            };

            show_unlock_hud("UNLOCKING KEYBOARD...", &keys_hint, hold_ms as u32);

            app.unlock_source = UnlockSource::Chord;
            app.unlock_start_ms = now_ms;
            app.unlock_target_ms = hold_ms;

            unsafe {
                let _ = KillTimer(hwnd, TIMER_UNLOCK_HUD_FADE);
                let _ = SetTimer(hwnd, TIMER_UNLOCK_PROGRESS, 16, None);
            }
            LRESULT(0)
        }

        WM_APP_CANCEL_CHORD_TIMER => {
            let app = get_app();
            if app.unlock_source == UnlockSource::Chord {
                unsafe {
                    let _ = KillTimer(hwnd, TIMER_UNLOCK_PROGRESS);
                }
                show_unlock_hud_cancelled();
                unsafe {
                    let _ = SetTimer(hwnd, TIMER_UNLOCK_HUD_FADE, 450, None);
                }
                app.unlock_source = UnlockSource::None;
            }
            LRESULT(0)
        }

        WM_APP_START_MOUSE_ESCAPE_TIMER => {
            let app = get_app();
            let esc_ms = (app.config.mouse_escape_seconds * 1000) as u64;
            let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };

            show_unlock_hud("MOUSE ESCAPE...", "Left + Right Mouse Buttons", esc_ms as u32);

            app.unlock_source = UnlockSource::MouseEscape;
            app.unlock_start_ms = now_ms;
            app.unlock_target_ms = esc_ms;

            unsafe {
                let _ = KillTimer(hwnd, TIMER_UNLOCK_HUD_FADE);
                let _ = SetTimer(hwnd, TIMER_UNLOCK_PROGRESS, 16, None);
            }
            LRESULT(0)
        }

        WM_APP_CANCEL_MOUSE_ESCAPE_TIMER => {
            let app = get_app();
            if app.unlock_source == UnlockSource::MouseEscape {
                unsafe {
                    let _ = KillTimer(hwnd, TIMER_UNLOCK_PROGRESS);
                }
                show_unlock_hud_cancelled();
                unsafe {
                    let _ = SetTimer(hwnd, TIMER_UNLOCK_HUD_FADE, 450, None);
                }
                app.unlock_source = UnlockSource::None;
            }
            LRESULT(0)
        }

        WM_TIMER => {
            let timer_id = wparam.0 as usize;
            match timer_id {
                TIMER_UNLOCK_PROGRESS => {
                    let app = get_app();
                    if app.unlock_source == UnlockSource::None {
                        unsafe {
                            let _ = KillTimer(hwnd, TIMER_UNLOCK_PROGRESS);
                        }
                        return LRESULT(0);
                    }

                    let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
                    let elapsed = now_ms.saturating_sub(app.unlock_start_ms);
                    let target = app.unlock_target_ms;

                    if elapsed >= target {
                        unsafe {
                            let _ = KillTimer(hwnd, TIMER_UNLOCK_PROGRESS);
                        }
                        show_unlock_hud_success();
                        release_lock(hwnd);
                        unsafe {
                            let _ = SetTimer(hwnd, TIMER_UNLOCK_HUD_FADE, 500, None);
                        }
                        app.unlock_source = UnlockSource::None;
                    } else {
                        let progress = (elapsed as f32 / target as f32).clamp(0.0, 1.0);
                        update_unlock_hud_progress(progress, elapsed as u32, target as u32);
                    }
                }
                TIMER_UNLOCK_HUD_FADE => {
                    unsafe {
                        let _ = KillTimer(hwnd, TIMER_UNLOCK_HUD_FADE);
                    }
                    hide_unlock_hud();
                }
                TIMER_CHORD_HOLD => {
                    unsafe {
                        let _ = KillTimer(hwnd, TIMER_CHORD_HOLD);
                    }
                    release_lock(hwnd);
                }
                TIMER_MOUSE_ESCAPE => {
                    unsafe {
                        let _ = KillTimer(hwnd, TIMER_MOUSE_ESCAPE);
                    }
                    release_lock(hwnd);
                }
                TIMER_AUTO_UNLOCK_TICK => {
                    if let Some(remaining) = GLOBAL_LOCK_STATE.tick_second() {
                        let app = get_app();
                        if let Some(t) = &app.tray {
                            t.update_state(true, GLOBAL_LOCK_STATE.get_mode(), remaining, false);
                        }
                        if remaining == 0 {
                            unsafe {
                                let _ = KillTimer(hwnd, TIMER_AUTO_UNLOCK_TICK);
                            }
                            release_lock(hwnd);
                        }
                    }
                }
                TIMER_HEARTBEAT => {
                    GLOBAL_LOCK_STATE.bump_heartbeat();
                }
                _ => {}
            }
            LRESULT(0)
        }

        WM_WTSSESSION_CHANGE => {
            let event = wparam.0;
            // WTS_SESSION_LOCK (0x7) or WTS_SESSION_LOGOFF (0x6)
            if event == 0x7 || event == 0x6 {
                // Auto-unlock on session lock/switch so user is never locked out of Windows login
                release_lock(hwnd);
            }
            LRESULT(0)
        }

        WM_POWERBROADCAST => {
            if wparam.0 == PBT_APMSUSPEND_VAL {
                // System entering sleep: auto-unlock
                release_lock(hwnd);
            }
            LRESULT(0)
        }

        WM_DEVICECHANGE => {
            // Hardware device arrival or removal: if keyboard was disconnected, ensure tray escape is ready
            LRESULT(0)
        }

        WM_APP_RELOAD_CONFIG => {
            let (new_cfg, _) = AppConfig::load_or_create();
            let app = get_app();
            app.config = new_cfg;
            if let Some(engine) = &mut app.play_engine {
                engine.config = app.config.play.clone();
                let vol_level = crate::audio::VolumeLevel::from_str(&app.config.play.volume);
                engine.set_volume(vol_level);
                engine.reload_family_config();
                engine.reload_theme();
            }
            sync_hook_configuration(&app.config);
            register_global_hotkey(hwnd, &app.config);
            GLOBAL_LOCK_STATE.set_auto_unlock_minutes(app.config.auto_unlock_minutes);
            if let Some(t) = &app.tray {
                t.show_config_error_balloon("Configuration reloaded successfully.");
            }
            LRESULT(0)
        }

        WM_QUERYENDSESSION | WM_ENDSESSION => {
            cleanup_on_shutdown();
            LRESULT(1)
        }

        WM_CLOSE | WM_DESTROY => {
            cleanup_on_shutdown();
            unsafe {
                let _ = WTSUnRegisterSessionNotification(hwnd);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }

        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn handle_menu_command(hwnd: HWND, id: usize) {
    let app = get_app();

    match id {
        ID_LOCK_TOGGLE => {
            toggle_lock(hwnd);
        }
        ID_MODE_KEYBOARD => {
            GLOBAL_LOCK_STATE.set_mode(LockMode::KeyboardOnly);
            app.config.lock_mode = "keyboard_only".to_string();
            app.config.save();
            if GLOBAL_LOCK_STATE.is_locked() {
                install_hooks(LockMode::KeyboardOnly);
            }
        }
        ID_MODE_MOUSE => {
            GLOBAL_LOCK_STATE.set_mode(LockMode::MouseOnly);
            app.config.lock_mode = "mouse_only".to_string();
            app.config.save();
            if GLOBAL_LOCK_STATE.is_locked() {
                install_hooks(LockMode::MouseOnly);
            }
        }
        ID_MODE_BOTH => {
            GLOBAL_LOCK_STATE.set_mode(LockMode::Both);
            app.config.lock_mode = "both".to_string();
            app.config.save();
            if GLOBAL_LOCK_STATE.is_locked() {
                install_hooks(LockMode::Both);
            }
        }
        ID_TIMEOUT_NEVER => {
            GLOBAL_LOCK_STATE.set_auto_unlock_minutes(0);
            app.config.auto_unlock_minutes = 0;
            app.config.save();
        }
        ID_TIMEOUT_5M => {
            GLOBAL_LOCK_STATE.set_auto_unlock_minutes(5);
            app.config.auto_unlock_minutes = 5;
            app.config.save();
        }
        ID_TIMEOUT_15M => {
            GLOBAL_LOCK_STATE.set_auto_unlock_minutes(15);
            app.config.auto_unlock_minutes = 15;
            app.config.save();
        }
        ID_TIMEOUT_30M => {
            GLOBAL_LOCK_STATE.set_auto_unlock_minutes(30);
            app.config.auto_unlock_minutes = 30;
            app.config.save();
        }
        ID_TIMEOUT_1H => {
            GLOBAL_LOCK_STATE.set_auto_unlock_minutes(60);
            app.config.auto_unlock_minutes = 60;
            app.config.save();
        }
        ID_STARTUP_REG => {
            let currently = is_run_at_startup_registry();
            let _ = set_run_at_startup_registry(!currently);
            app.config.start_with_windows = !currently;
            app.config.save();
        }
        ID_STARTUP_ELEVATED => {
            let currently = is_run_elevated_at_startup();
            let _ = set_run_elevated_at_startup(!currently);
            app.config.run_elevated_at_startup = !currently;
            app.config.save();
        }
        ID_SOUND_TOGGLE => {
            app.config.sound_enabled = !app.config.sound_enabled;
            app.config.save();
        }
        ID_HARDENED_TOGGLE => {
            app.config.hardened_mode = !app.config.hardened_mode;
            app.config.save();
        }
        ID_OPEN_SETTINGS_GUI => {
            open_settings_window(hwnd);
        }
        ID_OPEN_CONFIG => {
            let path = get_config_path();
            let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
            let notepad = windows::core::w!("notepad.exe");
            unsafe {
                let _ = ShellExecuteW(
                    None,
                    windows::core::w!("open"),
                    notepad,
                    PCWSTR(wide.as_ptr()),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                );
            }
        }
        ID_RELOAD_CONFIG => {
            unsafe {
                let _ = PostMessageW(hwnd, WM_APP_RELOAD_CONFIG, WPARAM(0), LPARAM(0));
            }
        }
        ID_TOGGLE_TODDLER_COMPANION => {
            app.config.toddler_companion_mode = !app.config.toddler_companion_mode;
            app.config.save();
            sync_hook_configuration(&app.config);
            if let Some(t) = &app.tray {
                let msg = if app.config.toddler_companion_mode {
                    "Toddler Companion Mode enabled: Your toddler can press letters to see cards and hear sounds while you continue working without lock."
                } else {
                    "Toddler Companion Mode disabled."
                };
                t.show_config_error_balloon(msg);
            }
        }
        ID_RUN_ELEVATED => {
            restart_elevated();
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        ID_EXIT => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        ID_PLAY_MASTER_TOGGLE => {
            app.config.play.enabled = !app.config.play.enabled;
            app.config.save();
            let is_locked = GLOBAL_LOCK_STATE.is_locked();
            if is_locked {
                if app.config.play.enabled {
                    let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
                    app.play_engine = Some(PlayModeEngine::new(&app.config.play, now_ms));
                } else {
                    app.play_engine = None;
                }
            }
        }
        ID_PLAY_THEME_FARM => {
            app.config.play.theme = "farm".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.theme = "farm".to_string();
                engine.reload_theme();
            }
        }
        ID_PLAY_THEME_MUSICAL => {
            app.config.play.theme = "musical".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.theme = "musical".to_string();
                engine.reload_theme();
            }
        }
        ID_PLAY_THEME_VEHICLES => {
            app.config.play.theme = "vehicles".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.theme = "vehicles".to_string();
                engine.reload_theme();
            }
        }
        ID_PLAY_THEME_PETS => {
            app.config.play.theme = "pets".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.theme = "pets".to_string();
                engine.reload_theme();
            }
        }
        ID_PLAY_THEME_MIXED => {
            app.config.play.theme = "mixed".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.theme = "mixed".to_string();
                engine.reload_theme();
            }
        }
        ID_PLAY_MODE_RANDOM => {
            app.config.play.mode = "random".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.mode = "random".to_string();
            }
        }
        ID_PLAY_MODE_LETTERS => {
            app.config.play.mode = "letters".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.mode = "letters".to_string();
            }
        }
        ID_PLAY_MODE_SCALE => {
            app.config.play.mode = "scale".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.mode = "scale".to_string();
            }
        }
        ID_PLAY_MODE_DRAWING => {
            app.config.play.mode = "drawing".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.mode = "drawing".to_string();
            }
        }
        ID_PLAY_MODE_FAMILY => {
            app.config.play.mode = "family".to_string();
            app.config.play.family_mode = true;
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.mode = "family".to_string();
                engine.config.family_mode = true;
                engine.reload_family_config();
            }
        }
        ID_PLAY_FAMILY_CONFIG => {
            crate::settings_gui::open_settings_window_tab(hwnd, crate::settings_gui::SettingsTab::FamilyPictures);
        }
        ID_PLAY_CAT_FRUITS => {
            app.config.play.category = "fruits".to_string();
            app.config.play.mode = "fruits".to_string();
            app.config.play.family_mode = false;
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.category = "fruits".to_string();
                engine.config.mode = "fruits".to_string();
                engine.config.family_mode = false;
            }
        }
        ID_PLAY_CAT_VEGETABLES => {
            app.config.play.category = "vegetables".to_string();
            app.config.play.mode = "vegetables".to_string();
            app.config.play.family_mode = false;
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.category = "vegetables".to_string();
                engine.config.mode = "vegetables".to_string();
                engine.config.family_mode = false;
            }
        }
        ID_PLAY_CAT_ANIMALS => {
            app.config.play.category = "animals".to_string();
            app.config.play.mode = "animals".to_string();
            app.config.play.family_mode = false;
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.category = "animals".to_string();
                engine.config.mode = "animals".to_string();
                engine.config.family_mode = false;
            }
        }
        ID_PLAY_CAT_BODY_PARTS => {
            app.config.play.category = "body_parts".to_string();
            app.config.play.mode = "body_parts".to_string();
            app.config.play.family_mode = false;
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.category = "body_parts".to_string();
                engine.config.mode = "body_parts".to_string();
                engine.config.family_mode = false;
            }
        }
        ID_PLAY_CAT_ALPHABET => {
            app.config.play.category = "alphabet".to_string();
            app.config.play.mode = "letters".to_string();
            app.config.play.family_mode = false;
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.category = "alphabet".to_string();
                engine.config.mode = "letters".to_string();
                engine.config.family_mode = false;
            }
        }
        ID_PLAY_VISUALS_TOGGLE => {
            app.config.play.visuals = !app.config.play.visuals;
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.visuals = app.config.play.visuals;
            }
        }
        ID_PLAY_SOUNDS_TOGGLE => {
            app.config.play.sounds = !app.config.play.sounds;
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.sounds = app.config.play.sounds;
            }
        }
        ID_PLAY_VOL_LOW => {
            app.config.play.volume = "low".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.volume = "low".to_string();
                engine.set_volume(crate::audio::VolumeLevel::Low);
            }
        }
        ID_PLAY_VOL_MED => {
            app.config.play.volume = "medium".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.volume = "medium".to_string();
                engine.set_volume(crate::audio::VolumeLevel::Medium);
            }
        }
        ID_PLAY_VOL_HIGH => {
            app.config.play.volume = "high".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.volume = "high".to_string();
                engine.set_volume(crate::audio::VolumeLevel::High);
            }
        }
        ID_PLAY_SPEED_SLOW => {
            app.config.play.voice_speed = "slow".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.voice_speed = "slow".to_string();
            }
        }
        ID_PLAY_SPEED_MED => {
            app.config.play.voice_speed = "medium".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.voice_speed = "medium".to_string();
            }
        }
        ID_PLAY_SPEED_FAST => {
            app.config.play.voice_speed = "fast".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.voice_speed = "fast".to_string();
            }
        }
        ID_PLAY_INST_XYLOPHONE => {
            app.config.play.instrument = "xylophone".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.instrument = "xylophone".to_string();
            }
        }
        ID_PLAY_INST_PIANO => {
            app.config.play.instrument = "piano".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.instrument = "piano".to_string();
            }
        }
        ID_PLAY_INST_CHIME => {
            app.config.play.instrument = "chime".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.instrument = "chime".to_string();
            }
        }
        ID_PLAY_VOICE_GIRL => {
            app.config.play.voice = "cute_girl".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.voice = "cute_girl".to_string();
            }
        }
        ID_PLAY_VOICE_BOY => {
            app.config.play.voice = "cute_boy".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.voice = "cute_boy".to_string();
            }
        }
        ID_PLAY_VOICE_RECORDED => {
            app.config.play.voice = "recorded".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.voice = "recorded".to_string();
            }
        }
        ID_PLAY_VOICE_SYNTH => {
            app.config.play.voice = "synth".to_string();
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.voice = "synth".to_string();
            }
        }
        ID_PLAY_PET_MODE_TOGGLE => {
            app.config.play.pet_mode = !app.config.play.pet_mode;
            app.config.save();
            if let Some(engine) = &mut app.play_engine {
                engine.config.pet_mode = app.config.play.pet_mode;
            }
        }
        ID_PLAY_RELOAD_ASSETS => {
            if let Some(engine) = &mut app.play_engine {
                engine.reload_theme();
            }
            if let Some(t) = &app.tray {
                t.show_config_error_balloon("Play Mode assets reloaded successfully.");
            }
        }
        ID_PLAY_OPEN_THEMES => {
            crate::assets::open_themes_folder();
        }
        other_id if (ID_PLAY_CUSTOM_THEME_BASE..ID_PLAY_CUSTOM_THEME_BASE + 50).contains(&other_id) => {
            let offset = other_id - ID_PLAY_CUSTOM_THEME_BASE;
            let all = crate::assets::discover_all_themes();
            let custom_themes: Vec<_> = all.iter().filter(|t| !["farm", "musical", "vehicles", "pets"].contains(&t.id.as_str())).collect();
            if let Some(t) = custom_themes.get(offset) {
                app.config.play.theme = t.id.clone();
                app.config.save();
                if let Some(engine) = &mut app.play_engine {
                    engine.config.theme = t.id.clone();
                    engine.reload_theme();
                }
            }
        }
        _ => {}
    }
}
