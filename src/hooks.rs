use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    HHOOK, KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT,
    LLKHF_INJECTED, LLMHF_INJECTED,
    WH_KEYBOARD_LL, WH_MOUSE_LL,
    WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_MOUSEMOVE,
};
use crate::lock_state::{LockMode, GLOBAL_LOCK_STATE};
use crate::unlock::{
    ChordEvent, HoldChordTracker, MouseEscapeEvent, MouseEscapeTracker,
    PassphraseTracker, QuickLockTracker,
};

pub const WM_APP_TRAY: u32 = 0x8000 + 1;
pub const WM_APP_START_CHORD_TIMER: u32 = 0x8000 + 2;
pub const WM_APP_CANCEL_CHORD_TIMER: u32 = 0x8000 + 3;
pub const WM_APP_START_MOUSE_ESCAPE_TIMER: u32 = 0x8000 + 4;
pub const WM_APP_CANCEL_MOUSE_ESCAPE_TIMER: u32 = 0x8000 + 5;
pub const WM_APP_TRIGGER_UNLOCK: u32 = 0x8000 + 6;
pub const WM_APP_TRIGGER_LOCK: u32 = 0x8000 + 7;
pub const WM_APP_TOGGLE: u32 = 0x8000 + 8;
pub const WM_APP_RELOAD_CONFIG: u32 = 0x8000 + 9;
pub const WM_APP_PLAY_KEY: u32 = 0x8000 + 10;
pub const WM_APP_PLAY_MOUSE_MOVE: u32 = 0x8000 + 11;
pub const WM_APP_PLAY_MOUSE_CLICK: u32 = 0x8000 + 12;
pub const WM_APP_ANIMATION_TICK: u32 = 0x8000 + 13;
pub const WM_APP_OPEN_SETTINGS: u32 = 0x8000 + 14;

static MSG_HWND: AtomicIsize = AtomicIsize::new(0);

struct HookGlobalState {
    kbd_hook: Option<HHOOK>,
    mouse_hook: Option<HHOOK>,
    chord_tracker: HoldChordTracker,
    passphrase_tracker: PassphraseTracker,
    mouse_escape_tracker: MouseEscapeTracker,
    quick_lock_tracker: QuickLockTracker,
    hotkey_vk: u16,
    hotkey_ctrl: bool,
    hotkey_alt: bool,
    hotkey_shift: bool,
    hotkey_win: bool,
    hotkey_toggle_enabled: bool,
    toddler_companion_enabled: bool,
}

struct HookGlobalStateWrapper(UnsafeCell<HookGlobalState>);
unsafe impl Sync for HookGlobalStateWrapper {}

static HOOK_STATE: HookGlobalStateWrapper = HookGlobalStateWrapper(UnsafeCell::new(HookGlobalState {
    kbd_hook: None,
    mouse_hook: None,
    chord_tracker: HoldChordTracker::new(0x55, 0x4B), // U and K
    passphrase_tracker: PassphraseTracker::empty(),
    mouse_escape_tracker: MouseEscapeTracker::new(true),
    quick_lock_tracker: QuickLockTracker::new(0x20, 2, 2500, true, true), // Space 2x in 2.5s
    hotkey_vk: 0x4C, // L
    hotkey_ctrl: true,
    hotkey_alt: true,
    hotkey_shift: false,
    hotkey_win: false,
    hotkey_toggle_enabled: true,
    toddler_companion_enabled: false,
}));

pub fn set_message_hwnd(hwnd: HWND) {
    MSG_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
}

pub fn get_message_hwnd() -> HWND {
    HWND(MSG_HWND.load(Ordering::SeqCst) as *mut _)
}

pub fn configure_hook_state(
    chord_keys: &[u16],
    passphrase_keys: &[u16],
    passphrase_enabled: bool,
    mouse_escape_enabled: bool,
    hotkey_vk: u16,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    hotkey_toggle_enabled: bool,
    quick_lock_vk: u16,
    quick_lock_taps: u32,
    quick_lock_window_ms: u64,
    quick_lock_consecutive: bool,
    quick_lock_enabled: bool,
    toddler_companion_enabled: bool,
) {
    unsafe {
        let state = &mut *HOOK_STATE.0.get();
        state.chord_tracker.set_chord_keys(chord_keys);
        state.passphrase_tracker.set_passphrase(passphrase_keys, passphrase_enabled);
        state.mouse_escape_tracker.set_enabled(mouse_escape_enabled);
        state.hotkey_vk = hotkey_vk;
        state.hotkey_ctrl = ctrl;
        state.hotkey_alt = alt;
        state.hotkey_shift = shift;
        state.hotkey_win = win;
        state.hotkey_toggle_enabled = hotkey_toggle_enabled;
        state.toddler_companion_enabled = toddler_companion_enabled;
        state.quick_lock_tracker.configure(
            quick_lock_vk,
            quick_lock_taps,
            quick_lock_window_ms,
            quick_lock_consecutive,
            quick_lock_enabled,
        );
    }
}

pub fn install_hooks(mode: LockMode) {
    unsafe {
        let state = &mut *HOOK_STATE.0.get();
        // Reset state machines
        state.chord_tracker.reset();
        state.passphrase_tracker.reset();
        state.mouse_escape_tracker.reset();
        state.quick_lock_tracker.reset();

        if mode.locks_keyboard() && state.kbd_hook.is_none() {
            let hook = SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(low_level_keyboard_proc),
                HINSTANCE::default(),
                0,
            );
            if let Ok(h) = hook {
                state.kbd_hook = Some(h);
            }
        }

        if mode.locks_mouse() && state.mouse_hook.is_none() {
            let hook = SetWindowsHookExW(
                WH_MOUSE_LL,
                Some(low_level_mouse_proc),
                HINSTANCE::default(),
                0,
            );
            if let Ok(h) = hook {
                state.mouse_hook = Some(h);
            }
        }
    }
}

pub fn uninstall_hooks() {
    unsafe {
        let state = &mut *HOOK_STATE.0.get();
        // Always remove mouse hook when unlocked
        if let Some(h) = state.mouse_hook.take() {
            let _ = UnhookWindowsHookEx(h);
        }
        state.chord_tracker.reset();
        state.passphrase_tracker.reset();
        state.mouse_escape_tracker.reset();
        state.quick_lock_tracker.reset();

        // If quick lock or toddler companion mode is active, maintain passive keyboard hook while unlocked
        if state.quick_lock_tracker.enabled || state.toddler_companion_enabled {
            if state.kbd_hook.is_none() {
                let hook = SetWindowsHookExW(
                    WH_KEYBOARD_LL,
                    Some(low_level_keyboard_proc),
                    HINSTANCE::default(),
                    0,
                );
                if let Ok(h) = hook {
                    state.kbd_hook = Some(h);
                }
            }
        } else {
            // Both disabled: unhook keyboard completely
            if let Some(h) = state.kbd_hook.take() {
                let _ = UnhookWindowsHookEx(h);
            }
        }
    }
}

pub fn uninstall_all_hooks() {
    unsafe {
        let state = &mut *HOOK_STATE.0.get();
        if let Some(h) = state.kbd_hook.take() {
            let _ = UnhookWindowsHookEx(h);
        }
        if let Some(h) = state.mouse_hook.take() {
            let _ = UnhookWindowsHookEx(h);
        }
        state.chord_tracker.reset();
        state.passphrase_tracker.reset();
        state.mouse_escape_tracker.reset();
        state.quick_lock_tracker.reset();
    }
}

unsafe extern "system" fn low_level_keyboard_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code < 0 {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }

    let kbd = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
    let is_injected = (kbd.flags.0 & LLKHF_INJECTED.0) != 0;

    let msg = wparam.0 as u32;
    let raw_vk = kbd.vkCode as u16;
    let vk = crate::unlock::normalize_vk(raw_vk);
    let is_key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let is_key_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

    if !GLOBAL_LOCK_STATE.is_locked() {
        let state = unsafe { &mut *HOOK_STATE.0.get() };
        if state.quick_lock_tracker.enabled {
            if is_key_down && !is_injected {
                let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
                if state.quick_lock_tracker.on_key_down(vk, now_ms) {
                    let hwnd = get_message_hwnd();
                    unsafe {
                        let _ = PostMessageW(hwnd, WM_APP_TRIGGER_LOCK, WPARAM(0), LPARAM(0));
                    }
                    // Swallow the trigger keystroke so it is not typed into foreground apps
                    return LRESULT(1);
                }
            } else if is_key_up {
                state.quick_lock_tracker.on_key_up(vk);
            }
        }

        // --- Toddler Companion Mode (Play While Unlocked) ---
        // Forward alphabet keys (A-Z) and numbers (0-9 top-row and numpad) to play mode without blocking parent
        if state.toddler_companion_enabled && (is_key_down || is_key_up) {
            if (0x41..=0x5A).contains(&raw_vk) || (0x30..=0x39).contains(&raw_vk) || (0x60..=0x69).contains(&raw_vk) {
                let hwnd = get_message_hwnd();
                unsafe {
                    let _ = PostMessageW(
                        hwnd,
                        WM_APP_PLAY_KEY,
                        WPARAM(raw_vk as usize),
                        LPARAM(if is_key_down { 1 } else { 0 }),
                    );
                }
            }
        }

        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }

    // CRITICAL TRACKPAD & SHORTCUT BLOCKER:
    // When keyboard is locked, NEVER pass through injected keys to foreground apps!
    // Trackpads on Windows synthesize 3-finger and 4-finger swipes as injected keystrokes
    // (e.g. Win+Tab for Task View, Alt+Tab for App Switcher, Win+D for Show Desktop).
    // Swallowing injected keys blocks all trackpad multi-finger swipe shortcuts!
    if is_injected {
        return LRESULT(1);
    }

    let state = unsafe { &mut *HOOK_STATE.0.get() };
    let hwnd = get_message_hwnd();


    if is_key_down {
        // 1. Check same hotkey toggle
        if state.hotkey_toggle_enabled && vk == state.hotkey_vk {
            let ctrl_down = unsafe { (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
            let alt_down = unsafe { (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 };
            let shift_down = unsafe { (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };
            let win_down = unsafe {
                ((GetKeyState(VK_LWIN.0 as i32) as u16 & 0x8000) != 0)
                    || ((GetKeyState(VK_RWIN.0 as i32) as u16 & 0x8000) != 0)
            };

            if ctrl_down == state.hotkey_ctrl
                && alt_down == state.hotkey_alt
                && shift_down == state.hotkey_shift
                && win_down == state.hotkey_win
            {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_APP_TRIGGER_UNLOCK, WPARAM(0), LPARAM(0));
                }
                return LRESULT(1);
            }
        }

        // 2. Check hold chord
        match state.chord_tracker.on_key_down(vk) {
            ChordEvent::StartHoldTimer => unsafe {
                let _ = PostMessageW(hwnd, WM_APP_START_CHORD_TIMER, WPARAM(0), LPARAM(0));
            },
            ChordEvent::CancelHoldTimer => unsafe {
                let _ = PostMessageW(hwnd, WM_APP_CANCEL_CHORD_TIMER, WPARAM(0), LPARAM(0));
            },
            ChordEvent::None => {}
        }

        // 3. Check passphrase
        let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
        if state.passphrase_tracker.on_key_down(vk, now_ms) {
            unsafe {
                let _ = PostMessageW(hwnd, WM_APP_TRIGGER_UNLOCK, WPARAM(0), LPARAM(0));
            }
            return LRESULT(1);
        }
    } else if is_key_up {
        // Key released: check if chord broken
        if let ChordEvent::CancelHoldTimer = state.chord_tracker.on_key_up(vk) {
            unsafe {
                let _ = PostMessageW(hwnd, WM_APP_CANCEL_CHORD_TIMER, WPARAM(0), LPARAM(0));
            }
        }
    }

    // Forward to Play Mode if active
    if crate::play_mode::PLAY_MODE_ACTIVE.load(Ordering::Relaxed) {
        unsafe {
            let _ = PostMessageW(
                hwnd,
                WM_APP_PLAY_KEY,
                WPARAM(vk as usize),
                LPARAM(if is_key_down { 1 } else { 0 }),
            );
        }
    }

    // Swallow event completely
    LRESULT(1)
}

unsafe extern "system" fn low_level_mouse_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code < 0 {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }

    let mouse = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };

    if !GLOBAL_LOCK_STATE.is_locked() || !GLOBAL_LOCK_STATE.get_mode().locks_mouse() {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }

    let is_injected = (mouse.flags & LLMHF_INJECTED) != 0;
    // When mouse is locked, NEVER pass through injected mouse events!
    // Trackpads synthesize 2-finger scrolling (WM_MOUSEWHEEL / WM_MOUSEHWHEEL),
    // pinch zoom, and multi-finger gestures as injected mouse events.
    // Swallowing them completely prevents any trackpad gestures or scrolls from reaching apps.
    if is_injected {
        return LRESULT(1);
    }

    let state = unsafe { &mut *HOOK_STATE.0.get() };
    let msg = wparam.0 as u32;
    let hwnd = get_message_hwnd();

    match msg {
        WM_LBUTTONDOWN => {
            if let MouseEscapeEvent::StartEscapeTimer = state.mouse_escape_tracker.on_lbutton_down() {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_APP_START_MOUSE_ESCAPE_TIMER, WPARAM(0), LPARAM(0));
                }
            }
            if crate::play_mode::PLAY_MODE_ACTIVE.load(Ordering::Relaxed) {
                unsafe {
                    let _ = PostMessageW(
                        hwnd,
                        WM_APP_PLAY_MOUSE_CLICK,
                        WPARAM(mouse.pt.x as u32 as usize),
                        LPARAM(mouse.pt.y as isize),
                    );
                }
            }
        }
        WM_LBUTTONUP => {
            if let MouseEscapeEvent::CancelEscapeTimer = state.mouse_escape_tracker.on_lbutton_up() {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_APP_CANCEL_MOUSE_ESCAPE_TIMER, WPARAM(0), LPARAM(0));
                }
            }
        }
        WM_RBUTTONDOWN => {
            if let MouseEscapeEvent::StartEscapeTimer = state.mouse_escape_tracker.on_rbutton_down() {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_APP_START_MOUSE_ESCAPE_TIMER, WPARAM(0), LPARAM(0));
                }
            }
            if crate::play_mode::PLAY_MODE_ACTIVE.load(Ordering::Relaxed) {
                unsafe {
                    let _ = PostMessageW(
                        hwnd,
                        WM_APP_PLAY_MOUSE_CLICK,
                        WPARAM(mouse.pt.x as u32 as usize),
                        LPARAM(mouse.pt.y as isize),
                    );
                }
            }
        }
        WM_RBUTTONUP => {
            if let MouseEscapeEvent::CancelEscapeTimer = state.mouse_escape_tracker.on_rbutton_up() {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_APP_CANCEL_MOUSE_ESCAPE_TIMER, WPARAM(0), LPARAM(0));
                }
            }
        }
        WM_MOUSEMOVE => {
            // Re-pin cursor position to prevent any trackpad drift
            crate::system_guard::reassert_cursor_clip();

            if crate::play_mode::PLAY_MODE_ACTIVE.load(Ordering::Relaxed) {
                unsafe {
                    let _ = PostMessageW(
                        hwnd,
                        WM_APP_PLAY_MOUSE_MOVE,
                        WPARAM(mouse.pt.x as u32 as usize),
                        LPARAM(mouse.pt.y as isize),
                    );
                }
            }
        }
        _ => {}
    }

    // Swallow all mouse clicks, moves, wheels
    LRESULT(1)
}
