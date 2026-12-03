#![allow(unsafe_op_in_unsafe_fn)]
#![allow(unused_must_use)]

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
    CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, EndPaint, FillRect,
    InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor, DrawTextW,
    DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
    FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, PostMessageW, RegisterClassExW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, ShowWindow, TranslateMessage,
    CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HMENU, MSG, SM_CXSCREEN, SM_CYSCREEN,
    SW_SHOWNORMAL, WNDCLASSEXW, WM_CLOSE, WM_COMMAND, WM_CTLCOLORDLG, WM_CTLCOLOREDIT,
    WM_CTLCOLORSTATIC, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_PAINT,
    WM_SYSKEYDOWN, WM_SYSKEYUP, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE,
    WS_EX_TOPMOST, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};

use crate::config::{vk_to_string, AppConfig};
use crate::family::{
    clean_filename_to_label, get_example_for_letter, open_picture_file_dialog,
    trigger_auto_pixar_generation, FamilyPicturesConfig,
};
use crate::hooks::{WM_APP_PLAY_KEY, WM_APP_RELOAD_CONFIG, WM_APP_TRIGGER_LOCK};
use crate::phonics::VoiceSource;

const WIN_WIDTH: i32 = 700;
const WIN_HEIGHT: i32 = 880;

static SETTINGS_HWND: AtomicIsize = AtomicIsize::new(0);

const CLASS_NAME: &[u16] = &[
    b'B' as u16, b'a' as u16, b'b' as u16, b'y' as u16, b'L' as u16, b'o' as u16,
    b'c' as u16, b'k' as u16, b'_' as u16, b'S' as u16, b'e' as u16, b't' as u16,
    b't' as u16, b'i' as u16, b'n' as u16, b'g' as u16, b's' as u16, 0,
];

const WINDOW_TITLE: &[u16] = &[
    b'B' as u16, b'a' as u16, b'b' as u16, b'y' as u16, b'L' as u16, b'o' as u16,
    b'c' as u16, b'k' as u16, b' ' as u16, 0x2014, b' ' as u16,
    b'S' as u16, b'e' as u16, b't' as u16, b't' as u16, b'i' as u16, b'n' as u16,
    b'g' as u16, b's' as u16, 0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    LockControls,
    LearningSubsections,
    FamilyPictures,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureTarget {
    QuickLockKey,
    ChordKey1,
    ChordKey2,
    HotkeyKey,
}

pub struct SettingsState {
    pub host_hwnd: HWND,
    pub draft: AppConfig,
    pub family_cfg: FamilyPicturesConfig,
    pub active_tab: SettingsTab,
    pub selected_letter: char,
    pub capture_target: Option<CaptureTarget>,
    pub status_msg: Option<(String, bool)>, // (text, is_success)
}

struct SettingsStateWrapper(UnsafeCell<Option<SettingsState>>);
unsafe impl Sync for SettingsStateWrapper {}

static SETTINGS_STATE: SettingsStateWrapper = SettingsStateWrapper(UnsafeCell::new(None));

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

const COLOR_BG: COLORREF = COLORREF(0x002A170F); // #0F172A
const COLOR_CARD_BG: COLORREF = COLORREF(0x00322016); // #162032
const COLOR_CARD_BORDER: COLORREF = COLORREF(0x00483529); // #293548
const COLOR_TEXT_WHITE: COLORREF = COLORREF(0x00F9F5F1); // #F1F5F9
const COLOR_TEXT_MUTED: COLORREF = COLORREF(0x00B8A394); // #94A3B8
const COLOR_ACCENT_CYAN: COLORREF = COLORREF(0x00F8BD38); // #38BDF8
const COLOR_BTN_BLUE: COLORREF = COLORREF(0x00C78402); // #0284C7
const COLOR_BTN_SLATE: COLORREF = COLORREF(0x00554133); // #334155
const COLOR_BADGE_BG: COLORREF = COLORREF(0x003B291E); // #1E293B
const COLOR_BADGE_BORDER: COLORREF = COLORREF(0x00695547); // #475569
const COLOR_CAPTURING_BG: COLORREF = COLORREF(0x000B9EF5); // #F59E0B Amber
const COLOR_CAPTURING_TEXT: COLORREF = COLORREF(0x00000000); // Black text
const COLOR_SUCCESS_GREEN: COLORREF = COLORREF(0x0081B910); // #10B981
const COLOR_AMBER_BORDER: COLORREF = COLORREF(0x000B9EF5); // #F59E0B

pub fn open_settings_window(host_hwnd: HWND) {
    open_settings_window_tab(host_hwnd, SettingsTab::LockControls);
}

pub fn open_settings_window_tab(host_hwnd: HWND, tab: SettingsTab) {
    let existing = SETTINGS_HWND.load(Ordering::SeqCst);
    if existing != 0 {
        let hwnd = HWND(existing as *mut _);
        unsafe {
            if let Some(state) = (*SETTINGS_STATE.0.get()).as_mut() {
                state.active_tab = tab;
            }
            let _ = InvalidateRect(hwnd, None, false);
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(hwnd);
        }
        return;
    }

    let (current_cfg, _) = AppConfig::load_or_create();
    let family_cfg = FamilyPicturesConfig::load_or_default();

    unsafe {
        *SETTINGS_STATE.0.get() = Some(SettingsState {
            host_hwnd,
            draft: current_cfg,
            family_cfg,
            active_tab: tab,
            selected_letter: 'F', // Default to 'F' for Father / Family
            capture_target: None,
            status_msg: None,
        });
    }

    let hinstance = HINSTANCE::default();
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(settings_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: Default::default(),
        hCursor: Default::default(),
        hbrBackground: HBRUSH::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: PCWSTR(CLASS_NAME.as_ptr()),
        hIconSm: Default::default(),
    };

    unsafe {
        let _ = RegisterClassExW(&wc);
    }

    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let pos_x = (screen_w - WIN_WIDTH) / 2;
    let pos_y = (screen_h - WIN_HEIGHT) / 2;

    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE;

    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            PCWSTR(CLASS_NAME.as_ptr()),
            PCWSTR(WINDOW_TITLE.as_ptr()),
            style,
            pos_x,
            pos_y,
            WIN_WIDTH,
            WIN_HEIGHT,
            HWND::default(),
            None,
            hinstance,
            None,
        )
    };

    if let Ok(h) = hwnd {
        SETTINGS_HWND.store(h.0 as isize, Ordering::SeqCst);
        unsafe {
            let _ = ShowWindow(h, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(h);
        }
    }
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1), // Prevent flicker

        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };

            let mut client_rect = RECT::default();
            unsafe {
                let _ = GetClientRect(hwnd, &mut client_rect);
            }
            let width = client_rect.right - client_rect.left;
            let height = client_rect.bottom - client_rect.top;

            // Double buffered painting
            unsafe {
                let mem_dc = CreateCompatibleDC(hdc);
                let mem_bmp = CreateCompatibleBitmap(hdc, width, height);
                let old_bmp = SelectObject(mem_dc, mem_bmp);

                render_settings_ui(mem_dc, width, height);

                let _ = BitBlt(hdc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);

                let _ = SelectObject(mem_dc, old_bmp);
                let _ = DeleteObject(mem_bmp);
                let _ = DeleteDC(mem_dc);

                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }

        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i32;
            handle_click(hwnd, x, y);
            LRESULT(0)
        }

        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = (wparam.0 & 0xFFFF) as u16;
            handle_key_press(hwnd, vk);
            LRESULT(0)
        }

        WM_SYSKEYUP => LRESULT(0),

        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }

        WM_DESTROY => {
            SETTINGS_HWND.store(0, Ordering::SeqCst);
            unsafe {
                *SETTINGS_STATE.0.get() = None;
            }
            LRESULT(0)
        }

        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn handle_key_press(hwnd: HWND, vk: u16) {
    let state_opt = unsafe { &mut *SETTINGS_STATE.0.get() };
    let state = match state_opt.as_mut() {
        Some(s) => s,
        None => return,
    };

    if let Some(target) = state.capture_target {
        if vk == 0x1B {
            state.capture_target = None;
            state.status_msg = Some(("Key assignment cancelled.".to_string(), false));
            redraw(hwnd);
            return;
        }

        let key_name = vk_to_string(vk);

        match target {
            CaptureTarget::QuickLockKey => {
                state.draft.quick_lock_key = key_name.clone();
            }
            CaptureTarget::ChordKey1 => {
                if state.draft.unlock_hold_keys.is_empty() {
                    state.draft.unlock_hold_keys = vec![key_name.clone(), "K".to_string()];
                } else {
                    state.draft.unlock_hold_keys[0] = key_name.clone();
                }
            }
            CaptureTarget::ChordKey2 => {
                if state.draft.unlock_hold_keys.len() < 2 {
                    state.draft.unlock_hold_keys = vec!["U".to_string(), key_name.clone()];
                } else {
                    state.draft.unlock_hold_keys[1] = key_name.clone();
                }
            }
            CaptureTarget::HotkeyKey => {
                state.draft.hotkey_key = key_name.clone();
            }
        }

        state.capture_target = None;
        state.status_msg = Some((format!("Assigned key: {}", key_name), true));
        redraw(hwnd);
    }
}

fn handle_click(hwnd: HWND, x: i32, y: i32) {
    let state_opt = unsafe { &mut *SETTINGS_STATE.0.get() };
    let state = match state_opt.as_mut() {
        Some(s) => s,
        None => return,
    };

    if state.capture_target.is_some() {
        state.capture_target = None;
        redraw(hwnd);
        return;
    }

    // --- Tab Switcher Clicks ---
    // Tab 1: Lock Controls (x: 20..225, y: 68..102)
    if in_rect(x, y, 20, 68, 205, 34) {
        state.active_tab = SettingsTab::LockControls;
        redraw(hwnd);
        return;
    }
    // Tab 2: Learning Subsections (x: 235..460, y: 68..102)
    if in_rect(x, y, 235, 68, 225, 34) {
        state.active_tab = SettingsTab::LearningSubsections;
        redraw(hwnd);
        return;
    }
    // Tab 3: Family Pictures (x: 470..680, y: 68..102)
    if in_rect(x, y, 470, 68, 210, 34) {
        state.active_tab = SettingsTab::FamilyPictures;
        redraw(hwnd);
        return;
    }

    // --- TAB 1: LOCK CONTROLS ---
    if state.active_tab == SettingsTab::LockControls {
        // Quick Lock Enabled (x: 40..280, y: 154..176)
        if in_rect(x, y, 40, 154, 260, 24) {
            state.draft.quick_lock_enabled = !state.draft.quick_lock_enabled;
            redraw(hwnd);
            return;
        }

        // Trigger Key Badge (x: 150..270, y: 188..220)
        if in_rect(x, y, 150, 188, 120, 32) {
            state.capture_target = Some(CaptureTarget::QuickLockKey);
            state.status_msg = Some(("Press ANY key on your keyboard to assign...".to_string(), false));
            redraw(hwnd);
            return;
        }

        // Taps selector: 2 Taps (x: 150..220, y: 228..254)
        if in_rect(x, y, 150, 228, 75, 26) {
            state.draft.quick_lock_taps = 2;
            redraw(hwnd);
            return;
        }
        // Taps selector: 3 Taps (x: 235..305, y: 228..254)
        if in_rect(x, y, 235, 228, 75, 26) {
            state.draft.quick_lock_taps = 3;
            redraw(hwnd);
            return;
        }

        // Time window selector: 1.5s, 2.0s, 2.5s, 3.0s, 4.0s (y: 264..290)
        let win_times = [(1500, 150), (2000, 220), (2500, 290), (3000, 360), (4000, 430)];
        for (ms, bx) in win_times {
            if in_rect(x, y, bx, 264, 60, 26) {
                state.draft.quick_lock_window_ms = ms;
                redraw(hwnd);
                return;
            }
        }

        // Consecutive toggle: (x: 40..420, y: 300..322)
        if in_rect(x, y, 40, 300, 400, 24) {
            state.draft.quick_lock_consecutive = !state.draft.quick_lock_consecutive;
            redraw(hwnd);
            return;
        }

        // Chord Key 1 Badge (x: 160..240, y: 382..414)
        if in_rect(x, y, 160, 382, 80, 32) {
            state.capture_target = Some(CaptureTarget::ChordKey1);
            state.status_msg = Some(("Press ANY key to assign Chord Key 1...".to_string(), false));
            redraw(hwnd);
            return;
        }

        // Chord Key 2 Badge (x: 270..350, y: 382..414)
        if in_rect(x, y, 270, 382, 80, 32) {
            state.capture_target = Some(CaptureTarget::ChordKey2);
            state.status_msg = Some(("Press ANY key to assign Chord Key 2...".to_string(), false));
            redraw(hwnd);
            return;
        }

        // Hold Duration buttons: 1s, 2s, 3s, 4s, 5s (y: 426..452)
        let durations = [(1, 135), (2, 200), (3, 265), (4, 330), (5, 395)];
        for (secs, bx) in durations {
            if in_rect(x, y, bx, 426, 56, 26) {
                state.draft.unlock_hold_seconds = secs;
                redraw(hwnd);
                return;
            }
        }

        // Modifier toggles: Ctrl, Alt, Shift, Win (y: 518..542)
        if in_rect(x, y, 150, 518, 65, 24) {
            toggle_modifier(&mut state.draft.hotkey_modifiers, "ctrl");
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 225, 518, 65, 24) {
            toggle_modifier(&mut state.draft.hotkey_modifiers, "alt");
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 300, 518, 75, 24) {
            toggle_modifier(&mut state.draft.hotkey_modifiers, "shift");
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 385, 518, 65, 24) {
            toggle_modifier(&mut state.draft.hotkey_modifiers, "win");
            redraw(hwnd);
            return;
        }

        // Hotkey Key badge (x: 470..550, y: 514..546)
        if in_rect(x, y, 470, 514, 80, 32) {
            state.capture_target = Some(CaptureTarget::HotkeyKey);
            state.status_msg = Some(("Press ANY key for standard hotkey...".to_string(), false));
            redraw(hwnd);
            return;
        }

        // Passphrase toggle (x: 40..250, y: 606..630)
        if in_rect(x, y, 40, 606, 210, 24) {
            state.draft.passphrase_enabled = !state.draft.passphrase_enabled;
            redraw(hwnd);
            return;
        }

        // Passphrase preset cycle button (x: 260..360, y: 604..630)
        if in_rect(x, y, 260, 604, 100, 26) {
            let presets = ["baby", "safe", "open", "mama", "papa", "1234"];
            let cur = state.draft.passphrase.to_lowercase();
            let next_idx = presets.iter().position(|&p| p == cur).map(|i| (i + 1) % presets.len()).unwrap_or(0);
            state.draft.passphrase = presets[next_idx].to_string();
            redraw(hwnd);
            return;
        }

        // Mouse escape toggle (x: 40..380, y: 638..662)
        if in_rect(x, y, 40, 638, 340, 24) {
            state.draft.mouse_escape_enabled = !state.draft.mouse_escape_enabled;
            redraw(hwnd);
            return;
        }

        // Lock Mode options (y: 670..694)
        if in_rect(x, y, 150, 670, 140, 24) {
            state.draft.lock_mode = "both".to_string();
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 300, 670, 130, 24) {
            state.draft.lock_mode = "keyboard_only".to_string();
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 440, 670, 110, 24) {
            state.draft.lock_mode = "mouse_only".to_string();
            redraw(hwnd);
            return;
        }

        // Sound toggle (x: 40..200, y: 702..726)
        if in_rect(x, y, 40, 702, 160, 24) {
            state.draft.sound_enabled = !state.draft.sound_enabled;
            redraw(hwnd);
            return;
        }

        // Indicator toggle (x: 220..380, y: 702..726)
        if in_rect(x, y, 220, 702, 180, 24) {
            state.draft.indicator_enabled = !state.draft.indicator_enabled;
            redraw(hwnd);
            return;
        }

        // Toddler companion toggle (x: 40..600, y: 730..756)
        if in_rect(x, y, 40, 730, 560, 26) {
            state.draft.toddler_companion_mode = !state.draft.toddler_companion_mode;
            redraw(hwnd);
            return;
        }
    }

    // --- TAB 2: LEARNING SUBSECTIONS (A to Z) ---
    if state.active_tab == SettingsTab::LearningSubsections {
        // Subsection Selector: 5 pills at y: 154..186
        if in_rect(x, y, 36, 154, 115, 32) {
            state.draft.play.category = "fruits".to_string();
            state.draft.play.mode = "fruits".to_string();
            state.draft.play.family_mode = false;
            state.family_cfg.enabled = false;
            state.draft.play.enabled = true;
            state.status_msg = Some(("Selected Subsection: Fruits (A-Z)!".to_string(), true));
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 160, 154, 130, 32) {
            state.draft.play.category = "vegetables".to_string();
            state.draft.play.mode = "vegetables".to_string();
            state.draft.play.family_mode = false;
            state.family_cfg.enabled = false;
            state.draft.play.enabled = true;
            state.status_msg = Some(("Selected Subsection: Vegetables (A-Z)!".to_string(), true));
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 300, 154, 115, 32) {
            state.draft.play.category = "animals".to_string();
            state.draft.play.mode = "animals".to_string();
            state.draft.play.family_mode = false;
            state.family_cfg.enabled = false;
            state.draft.play.enabled = true;
            state.status_msg = Some(("Selected Subsection: Animals (A-Z)!".to_string(), true));
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 425, 154, 130, 32) {
            state.draft.play.category = "body_parts".to_string();
            state.draft.play.mode = "body_parts".to_string();
            state.draft.play.family_mode = false;
            state.family_cfg.enabled = false;
            state.draft.play.enabled = true;
            state.status_msg = Some(("Selected Subsection: Body Parts (A-Z)!".to_string(), true));
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 565, 154, 100, 32) {
            state.draft.play.category = "alphabet".to_string();
            state.draft.play.mode = "letters".to_string();
            state.draft.play.family_mode = false;
            state.family_cfg.enabled = false;
            state.draft.play.enabled = true;
            state.status_msg = Some(("Selected Subsection: Alphabet Phonics (A-Z)!".to_string(), true));
            redraw(hwnd);
            return;
        }

        // Letter Grid (A to Z): 2 rows of 13 keys at y: 236..310
        for i in 0..26 {
            let letter = (b'A' + i as u8) as char;
            let col = i % 13;
            let row = i / 13;
            let kx = 27 + col * 50;
            let ky = 236 + row * 38;
            if in_rect(x, y, kx, ky, 46, 34) {
                state.selected_letter = letter;
                redraw(hwnd);
                return;
            }
        }

        // Test Live Button [ 👁️ Test Card & Voice ] (x: 36..240, y: 350..384)
        if in_rect(x, y, 36, 350, 204, 34) {
            let letter = state.selected_letter;
            unsafe {
                let _ = PostMessageW(
                    state.host_hwnd,
                    WM_APP_PLAY_KEY,
                    WPARAM(letter as usize),
                    LPARAM(1),
                );
            }
            state.status_msg = Some((format!("Triggered card & voice for '{}'!", letter), true));
            redraw(hwnd);
            return;
        }

        // Test Digit 1 Button [ 🔢 Test Digit 1 ] (x: 250..390, y: 350..384)
        if in_rect(x, y, 250, 350, 140, 34) {
            unsafe {
                let _ = PostMessageW(
                    state.host_hwnd,
                    WM_APP_PLAY_KEY,
                    WPARAM(0x31), // '1'
                    LPARAM(1),
                );
            }
            state.status_msg = Some(("Triggered animated 3D digit card for '1 — ONE'!".to_string(), true));
            redraw(hwnd);
            return;
        }

        // Test Digit 2 Button [ 🔢 Test Digit 2 ] (x: 400..540, y: 350..384)
        if in_rect(x, y, 400, 350, 140, 34) {
            unsafe {
                let _ = PostMessageW(
                    state.host_hwnd,
                    WM_APP_PLAY_KEY,
                    WPARAM(0x32), // '2'
                    LPARAM(1),
                );
            }
            state.status_msg = Some(("Triggered animated 3D digit card for '2 — TWO'!".to_string(), true));
            redraw(hwnd);
            return;
        }

        // Test Digit 3 Button [ 🔢 Test Digit 3 ] (x: 550..660, y: 350..384)
        if in_rect(x, y, 550, 350, 110, 34) {
            unsafe {
                let _ = PostMessageW(
                    state.host_hwnd,
                    WM_APP_PLAY_KEY,
                    WPARAM(0x33), // '3'
                    LPARAM(1),
                );
            }
            state.status_msg = Some(("Triggered animated 3D digit card for '3 — THREE'!".to_string(), true));
            redraw(hwnd);
            return;
        }

        // Voice Style Radio Options (y: 466..490)
        if in_rect(x, y, 40, 466, 140, 24) {
            state.draft.play.voice = "cute_girl".to_string();
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 190, 466, 140, 24) {
            state.draft.play.voice = "cute_boy".to_string();
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 340, 466, 140, 24) {
            state.draft.play.voice = "recorded".to_string();
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 490, 466, 160, 24) {
            state.draft.play.voice = "synth".to_string();
            redraw(hwnd);
            return;
        }

        // Voice Speed Radio Options (y: 494..518)
        if in_rect(x, y, 40, 494, 190, 24) {
            state.draft.play.voice_speed = "slow".to_string();
            state.status_msg = Some(("Voice Speed: Slow (Easy Phonics) enabled!".to_string(), true));
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 250, 494, 180, 24) {
            state.draft.play.voice_speed = "medium".to_string();
            state.status_msg = Some(("Voice Speed: Medium (Normal) enabled!".to_string(), true));
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 450, 494, 150, 24) {
            state.draft.play.voice_speed = "fast".to_string();
            state.status_msg = Some(("Voice Speed: Fast enabled!".to_string(), true));
            redraw(hwnd);
            return;
        }

        // Speech Mode Options (y: 522..544)
        if in_rect(x, y, 40, 522, 260, 24) {
            state.draft.play.speech_style = "simple".to_string();
            state.status_msg = Some(("Speech Mode: Simple Name (e.g. \"Apple\") enabled!".to_string(), true));
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 340, 522, 300, 24) {
            state.draft.play.speech_style = "full_phrase".to_string();
            state.status_msg = Some(("Speech Mode: Phonics Phrase (e.g. \"A is for Apple\") enabled!".to_string(), true));
            redraw(hwnd);
            return;
        }

        // Play Volume Options (y: 548..570)
        if in_rect(x, y, 40, 548, 190, 24) {
            state.draft.play.volume = "low".to_string();
            state.status_msg = Some(("Volume: Low (Safe) selected!".to_string(), true));
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 250, 548, 180, 24) {
            state.draft.play.volume = "medium".to_string();
            state.status_msg = Some(("Volume: Medium selected!".to_string(), true));
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 450, 548, 150, 24) {
            state.draft.play.volume = "high".to_string();
            state.status_msg = Some(("Volume: High (Capped) selected!".to_string(), true));
            redraw(hwnd);
            return;
        }

        // Toggles: Sound Effects & Visuals (y: 572..598)
        if in_rect(x, y, 40, 572, 180, 24) {
            state.draft.play.sounds = !state.draft.play.sounds;
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 230, 572, 200, 24) {
            state.draft.play.visuals = !state.draft.play.visuals;
            redraw(hwnd);
            return;
        }
        if in_rect(x, y, 450, 572, 180, 24) {
            state.draft.play.pet_mode = !state.draft.play.pet_mode;
            redraw(hwnd);
            return;
        }
    }

    // --- TAB 2: FAMILY PICTURES MODE ---
    if state.active_tab == SettingsTab::FamilyPictures {
        // Toggle Family Mode (x: 40..380, y: 122..150)
        if in_rect(x, y, 40, 122, 340, 28) {
            state.family_cfg.enabled = !state.family_cfg.enabled;
            state.draft.play.family_mode = state.family_cfg.enabled;
            redraw(hwnd);
            return;
        }

        // Letter Grid (A to Z): 2 rows of 13 keys
        for i in 0..26 {
            let letter = (b'A' + i as u8) as char;
            let col = i % 13;
            let row = i / 13;
            let kx = 27 + col * 50;
            let ky = 222 + row * 38;
            if in_rect(x, y, kx, ky, 46, 34) {
                state.selected_letter = letter;
                redraw(hwnd);
                return;
            }
        }

        // Action: [ + Add Picture... ] (x: 36..196, y: 350..384)
        if in_rect(x, y, 36, 350, 160, 34) {
            if let Some(picked_path) = open_picture_file_dialog(hwnd) {
                let path_str = picked_path.to_string_lossy().to_string();
                let letter = state.selected_letter;
                let stem = picked_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Family");
                let label = clean_filename_to_label(stem);

                state.family_cfg.add_picture(letter, path_str.clone(), Some(label.clone()));
                trigger_auto_pixar_generation(&path_str, letter, &label);

                state.status_msg = Some((
                    format!("✓ Attached '{}'! Generating 3D Pixar character in background...", label),
                    true,
                ));
                redraw(hwnd);
            }
            return;
        }

        // Action: [ 👁️ Test Live Pop-up ] (x: 206..366, y: 350..384)
        if in_rect(x, y, 206, 350, 160, 34) {
            let letter = state.selected_letter;
            unsafe {
                let _ = PostMessageW(
                    state.host_hwnd,
                    WM_APP_PLAY_KEY,
                    WPARAM(letter as usize),
                    LPARAM(1),
                );
            }
            state.status_msg = Some((format!("Pop-up preview triggered for key '{}'!", letter), true));
            redraw(hwnd);
            return;
        }

        // Action: [ 🗑️ Clear Letter ] (x: 376..496, y: 350..384)
        if in_rect(x, y, 376, 350, 120, 34) {
            let letter = state.selected_letter;
            state.family_cfg.clear_letter(letter);
            state.status_msg = Some((format!("Cleared pictures for letter '{}'.", letter), false));
            redraw(hwnd);
            return;
        }

        // Per-item actions: Rename and Remove (up to 4 items displayed)
        let num_items = state.family_cfg.count_for_letter(state.selected_letter);
        let letter = state.selected_letter;
        for idx in 0..num_items.min(4) {
            let sy = 398 + idx as i32 * 86;
            // 3D Pixar button: (x: WIN_WIDTH - 315, y: sy + 20, w: 95, h: 34)
            if in_rect(x, y, WIN_WIDTH - 315, sy + 20, 95, 34) {
                let pics = state.family_cfg.get_pictures(letter);
                if let Some(pic) = pics.get(idx) {
                    trigger_auto_pixar_generation(&pic.path, letter, &pic.label);
                    state.status_msg = Some((
                        format!("🎨 Generating 3D Pixar character for '{}' in background...", pic.label),
                        true,
                    ));
                    redraw(hwnd);
                }
                return;
            }

            // Rename button: (x: WIN_WIDTH - 210, y: sy + 20, w: 85, h: 34)
            if in_rect(x, y, WIN_WIDTH - 210, sy + 20, 85, 34) {
                let pics = state.family_cfg.get_pictures(letter);
                if let Some(pic) = pics.get(idx) {
                    if let Some(new_label) = prompt_rename_dialog(hwnd, letter, &pic.label) {
                        state.family_cfg.set_label(letter, idx, new_label.clone());
                        let voice_src = VoiceSource::from_str(&state.draft.play.voice);
                        let voice_speed = crate::audio::VoiceSpeed::from_str(&state.draft.play.voice_speed);
                        let _ = crate::phonics::load_family_voice_audio(letter, &new_label, voice_src, voice_speed);
                        state.status_msg = Some((format!("✓ Label updated to '{}' for key '{}'!", new_label, letter), true));
                        redraw(hwnd);
                    }
                }
                return;
            }

            // Remove button: (x: WIN_WIDTH - 115, y: sy + 20, w: 70, h: 34)
            if in_rect(x, y, WIN_WIDTH - 115, sy + 20, 70, 34) {
                state.family_cfg.remove_picture(letter, idx);
                state.status_msg = Some((format!("Removed picture from letter '{}'.", letter), false));
                redraw(hwnd);
                return;
            }
        }
    }

    // --- FOOTER BUTTONS (Common to both tabs) ---
    // [ Save & Apply Now ] (x: 40..220, y: 800..840)
    if in_rect(x, y, 40, 800, 180, 40) {
        if state.active_tab == SettingsTab::FamilyPictures {
            state.draft.play.family_mode = state.family_cfg.enabled;
            if state.family_cfg.enabled {
                state.draft.play.mode = "family".to_string();
            }
        } else if state.active_tab == SettingsTab::LearningSubsections {
            state.draft.play.family_mode = false;
            state.family_cfg.enabled = false;
        }
        state.family_cfg.save();
        state.draft.sanitize();
        state.draft.save();
        unsafe {
            let _ = PostMessageW(state.host_hwnd, WM_APP_RELOAD_CONFIG, WPARAM(0), LPARAM(0));
        }
        state.status_msg = Some(("✓ Configuration & family pictures saved live!".to_string(), true));
        redraw(hwnd);
        return;
    }

    // [ Reset Defaults ] (x: 240..380, y: 800..840)
    if in_rect(x, y, 240, 800, 140, 40) {
        state.draft = AppConfig::default();
        state.status_msg = Some(("Restored safe factory defaults.".to_string(), false));
        redraw(hwnd);
        return;
    }

    // [ Test Lock Now ] (x: 400..520, y: 800..840)
    if in_rect(x, y, 400, 800, 120, 40) {
        state.draft.play.family_mode = state.family_cfg.enabled;
        state.family_cfg.save();
        state.draft.sanitize();
        state.draft.save();
        unsafe {
            let _ = PostMessageW(state.host_hwnd, WM_APP_RELOAD_CONFIG, WPARAM(0), LPARAM(0));
            let _ = PostMessageW(state.host_hwnd, WM_APP_TRIGGER_LOCK, WPARAM(0), LPARAM(0));
        }
        return;
    }

    // [ Close ] (x: 540..640, y: 800..840)
    if in_rect(x, y, 540, 800, 100, 40) {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

#[allow(dead_code)]
fn cycle_friendly_label(cur_label: &str, letter: char) -> String {
    let presets: &[&str] = match letter.to_ascii_uppercase() {
        'A' => &["Ant", "Apple", "Alice", "Aunt"],
        'B' => &["Baby", "Brother", "Ball", "Bob"],
        'C' => &["Cat", "Cousin", "Charlie", "Car"],
        'D' => &["Dad", "Daddy", "Dog", "Daniel"],
        'E' => &["Emma", "Elephant", "Egg"],
        'F' => &["Father", "Dad", "Daddy", "Papa", "Family"],
        'G' => &["Grandma", "Grandpa", "Granny", "Gramps"],
        'H' => &["Harry", "Hat", "Horse"],
        'I' => &["Ice Cream", "Ian", "Island"],
        'J' => &["Jack", "Jam", "Joy"],
        'K' => &["Katie", "Kite", "Kitten"],
        'L' => &["Lily", "Lion", "Leo"],
        'M' => &["Mom", "Mommy", "Mother", "Mama", "Mum"],
        'N' => &["Noah", "Nest", "Nana"],
        'O' => &["Oliver", "Orange", "Owl"],
        'P' => &["Papa", "Puppy", "Peter"],
        'Q' => &["Queen", "Quinn"],
        'R' => &["Rain", "Riley", "Rabbit"],
        'S' => &["Sister", "Sam", "Sun", "Siblings"],
        'T' => &["Teddy", "Tree", "Train"],
        'U' => &["Uncle", "Umbrella"],
        'V' => &["Victor", "Violet", "Van"],
        'W' => &["Water", "William", "Whale"],
        'X' => &["Xavier", "Xylophone"],
        'Y' => &["Yo-yo", "Yellow"],
        'Z' => &["Zoe", "Zebra"],
        _ => &["Family", "Friend", "Photo"],
    };
    let cur_trim = cur_label.trim();
    if let Some(pos) = presets.iter().position(|&p| p.eq_ignore_ascii_case(cur_trim)) {
        presets[(pos + 1) % presets.len()].to_string()
    } else if let Some(first) = presets.first() {
        first.to_string()
    } else {
        format!("Picture {}", letter)
    }
}

fn truncate_path(path: &str, max_len: usize) -> String {
    if path.len() <= max_len {
        path.to_string()
    } else {
        let keep = max_len.saturating_sub(3);
        format!("...{}", &path[path.len() - keep..])
    }
}

const ES_LEFT: u32 = 0x0000;
const ES_AUTOHSCROLL: u32 = 0x0080;
const BS_PUSHBUTTON: u32 = 0x00000000;
const BS_DEFPUSHBUTTON: u32 = 0x00000001;
const EM_SETSEL: u32 = 0x00B1;

struct RenameDialogData {
    edit_hwnd: HWND,
    result: Option<String>,
    done: bool,
    bg_brush: HBRUSH,
    edit_brush: HBRUSH,
}

unsafe extern "system" fn rename_dialog_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RenameDialogData;

    match msg {
        WM_CTLCOLORDLG | WM_CTLCOLORSTATIC => {
            if !ptr.is_null() {
                let hdc = HDC(wparam.0 as *mut _);
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, COLOR_TEXT_WHITE);
                return LRESULT((*ptr).bg_brush.0 as isize);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CTLCOLOREDIT => {
            if !ptr.is_null() {
                let hdc = HDC(wparam.0 as *mut _);
                windows::Win32::Graphics::Gdi::SetBkColor(hdc, COLORREF(0x00162032));
                SetTextColor(hdc, COLORREF(0x00FFFFFF));
                return LRESULT((*ptr).edit_brush.0 as isize);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as u16;
            if id == 1 {
                if !ptr.is_null() {
                    let edit = (*ptr).edit_hwnd;
                    let len = GetWindowTextLengthW(edit);
                    let mut buf = vec![0u16; (len + 2) as usize];
                    let read_len = GetWindowTextW(edit, &mut buf);
                    let text = String::from_utf16_lossy(&buf[..read_len as usize]).trim().to_string();
                    if !text.is_empty() {
                        (*ptr).result = Some(text);
                    }
                    (*ptr).done = true;
                }
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            } else if id == 2 {
                if !ptr.is_null() {
                    (*ptr).done = true;
                }
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CLOSE => {
            if !ptr.is_null() {
                (*ptr).done = true;
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            if !ptr.is_null() {
                (*ptr).done = true;
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn prompt_rename_dialog(parent_hwnd: HWND, letter: char, initial_label: &str) -> Option<String> {
    let class_name = windows::core::w!("BABYLOCK_RENAME_INPUT");
    let hinstance = HINSTANCE::default();

    let bg_brush = unsafe { CreateSolidBrush(COLOR_BG) };
    let edit_brush = unsafe { CreateSolidBrush(COLORREF(0x00162032)) };

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(rename_dialog_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: Default::default(),
        hCursor: Default::default(),
        hbrBackground: bg_brush,
        lpszMenuName: PCWSTR::null(),
        lpszClassName: PCWSTR(class_name.as_ptr()),
        hIconSm: Default::default(),
    };

    unsafe {
        let _ = RegisterClassExW(&wc);
    }

    let mut pr = RECT::default();
    unsafe {
        let _ = GetWindowRect(parent_hwnd, &mut pr);
    }
    let dlg_w = 420;
    let dlg_h = 190;
    let dlg_x = pr.left + ((pr.right - pr.left) - dlg_w) / 2;
    let dlg_y = pr.top + ((pr.bottom - pr.top) - dlg_h) / 2;

    let title = format!("Rename Picture Label for Key '{}'\0", letter.to_ascii_uppercase());
    let title_wide: Vec<u16> = title.encode_utf16().collect();

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title_wide.as_ptr()),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            dlg_x,
            dlg_y,
            dlg_w,
            dlg_h,
            parent_hwnd,
            None,
            hinstance,
            None,
        )
    };

    let hwnd = match hwnd {
        Ok(h) => h,
        Err(_) => {
            unsafe {
                let _ = DeleteObject(bg_brush);
                let _ = DeleteObject(edit_brush);
            }
            return None;
        }
    };

    let prompt_text = format!("Enter label/name for key '{}' (e.g. Baba, Mom, Hamza):\0", letter.to_ascii_uppercase());
    let prompt_wide: Vec<u16> = prompt_text.encode_utf16().collect();
    unsafe {
        CreateWindowExW(
            Default::default(),
            windows::core::w!("STATIC"),
            PCWSTR(prompt_wide.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            24, 16, 360, 24,
            hwnd,
            None,
            hinstance,
            None,
        );
    }

    let initial_wide: Vec<u16> = format!("{}\0", initial_label).encode_utf16().collect();
    let edit_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_CLIENTEDGE,
            windows::core::w!("EDIT"),
            PCWSTR(initial_wide.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_LEFT | ES_AUTOHSCROLL),
            24, 46, 360, 30,
            hwnd,
            None,
            hinstance,
            None,
        )
    };

    let edit_hwnd = edit_hwnd.unwrap_or_default();

    unsafe {
        let _ = SendMessageW(edit_hwnd, EM_SETSEL, WPARAM(0), LPARAM(-1));
        let _ = SetFocus(edit_hwnd);
    }

    unsafe {
        CreateWindowExW(
            Default::default(),
            windows::core::w!("BUTTON"),
            windows::core::w!("OK"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_DEFPUSHBUTTON),
            195, 95, 90, 34,
            hwnd,
            HMENU(1 as *mut _),
            hinstance,
            None,
        );

        CreateWindowExW(
            Default::default(),
            windows::core::w!("BUTTON"),
            windows::core::w!("Cancel"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON),
            295, 95, 90, 34,
            hwnd,
            HMENU(2 as *mut _),
            hinstance,
            None,
        );
    }

    let mut dialog_data = RenameDialogData {
        edit_hwnd,
        result: None,
        done: false,
        bg_brush,
        edit_brush,
    };

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut dialog_data as *mut _ as isize);
        let _ = EnableWindow(parent_hwnd, false);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(hwnd);
    }

    let mut msg = MSG::default();
    unsafe {
        while !dialog_data.done && GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            if msg.message == WM_KEYDOWN {
                if msg.wParam.0 == 0x0D {
                    let len = GetWindowTextLengthW(edit_hwnd);
                    let mut buf = vec![0u16; (len + 2) as usize];
                    let read_len = GetWindowTextW(edit_hwnd, &mut buf);
                    let text = String::from_utf16_lossy(&buf[..read_len as usize]).trim().to_string();
                    if !text.is_empty() {
                        dialog_data.result = Some(text);
                    }
                    dialog_data.done = true;
                    let _ = DestroyWindow(hwnd);
                    break;
                } else if msg.wParam.0 == 0x1B {
                    dialog_data.done = true;
                    let _ = DestroyWindow(hwnd);
                    break;
                }
            }
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);
        }

        let _ = EnableWindow(parent_hwnd, true);
        let _ = SetForegroundWindow(parent_hwnd);
        let _ = SetFocus(parent_hwnd);
        let _ = DeleteObject(bg_brush);
        let _ = DeleteObject(edit_brush);
    }

    dialog_data.result
}

fn toggle_modifier(mods: &mut Vec<String>, name: &str) {
    if let Some(pos) = mods.iter().position(|m| m.eq_ignore_ascii_case(name)) {
        mods.remove(pos);
    } else {
        mods.push(name.to_string());
    }
}

fn in_rect(px: i32, py: i32, rx: i32, ry: i32, rw: i32, rh: i32) -> bool {
    px >= rx && px <= rx + rw && py >= ry && py <= ry + rh
}

fn redraw(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
}

unsafe fn render_settings_ui(hdc: HDC, width: i32, height: i32) {
    let state_opt = &*SETTINGS_STATE.0.get();
    let state = match state_opt.as_ref() {
        Some(s) => s,
        None => return,
    };

    // 1. Background fill
    let bg_brush = CreateSolidBrush(COLOR_BG);
    let all_rect = RECT { left: 0, top: 0, right: width, bottom: height };
    FillRect(hdc, &all_rect, bg_brush);
    DeleteObject(bg_brush);

    SetBkMode(hdc, TRANSPARENT);

    // Fonts
    let font_title = CreateFontW(-20, 0, 0, 0, FW_BOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, windows::core::w!("Segoe UI"));
    let font_subtitle = CreateFontW(-12, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, windows::core::w!("Segoe UI"));
    let font_card_title = CreateFontW(-15, 0, 0, 0, FW_BOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, windows::core::w!("Segoe UI"));
    let font_body = CreateFontW(-13, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, windows::core::w!("Segoe UI"));
    let font_badge = CreateFontW(-14, 0, 0, 0, FW_BOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, windows::core::w!("Consolas"));
    let font_btn = CreateFontW(-14, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, windows::core::w!("Segoe UI"));

    // --- Header ---
    SelectObject(hdc, font_title);
    SetTextColor(hdc, COLOR_ACCENT_CYAN);
    let mut header_rc = RECT { left: 24, top: 14, right: width - 24, bottom: 38 };
    draw_text_w(hdc, "BabyLock Keyboard Protection & Family Mode", &mut header_rc, DT_LEFT | DT_SINGLELINE);

    SelectObject(hdc, font_subtitle);
    SetTextColor(hdc, COLOR_TEXT_MUTED);
    let mut sub_rc = RECT { left: 24, top: 40, right: width - 24, bottom: 60 };
    draw_text_w(hdc, "Customize instant lock triggers, safety chords, and personalized family photo keys", &mut sub_rc, DT_LEFT | DT_SINGLELINE);

    // --- Tab Navigation Switcher ---
    let is_lock_tab = state.active_tab == SettingsTab::LockControls;
    let is_learn_tab = state.active_tab == SettingsTab::LearningSubsections;
    let is_fam_tab = state.active_tab == SettingsTab::FamilyPictures;

    draw_tab_button(hdc, 20, 68, 205, 34, "🔒 Lock Controls", is_lock_tab, font_btn);
    draw_tab_button(hdc, 235, 68, 225, 34, "🍎 Learning (A-Z)", is_learn_tab, font_btn);
    draw_tab_button(hdc, 470, 68, 210, 34, "👨‍👩‍👧 Family Pictures", is_fam_tab, font_btn);

    // =========================================================================
    // TAB 1: LOCK & PROTECTION CONTROLS
    // =========================================================================
    if is_lock_tab {
        // --- CARD 1: Emergency Quick Lock ---
        draw_card_box(hdc, 20, 114, width - 40, 220);

        SelectObject(hdc, font_card_title);
        SetTextColor(hdc, COLOR_ACCENT_CYAN);
        let mut c1_title = RECT { left: 36, top: 124, right: width - 36, bottom: 146 };
        draw_text_w(hdc, "⚡ Emergency Quick-Lock (Baby Approach Trigger)", &mut c1_title, DT_LEFT | DT_SINGLELINE);

        SelectObject(hdc, font_body);
        SetTextColor(hdc, COLOR_TEXT_WHITE);
        draw_checkbox_ui(hdc, 40, 154, "Enable Emergency Quick-Lock", state.draft.quick_lock_enabled);

        let mut lbl_trigger = RECT { left: 40, top: 194, right: 140, bottom: 216 };
        draw_text_w(hdc, "Trigger Key:", &mut lbl_trigger, DT_LEFT | DT_SINGLELINE);

        let is_ql_capturing = state.capture_target == Some(CaptureTarget::QuickLockKey);
        let ql_label = if is_ql_capturing { "[ Press key... ]" } else { &state.draft.quick_lock_key };
        draw_key_badge(hdc, 150, 188, 120, 32, ql_label, is_ql_capturing, font_badge);

        SetTextColor(hdc, COLOR_TEXT_MUTED);
        let mut hint_ql = RECT { left: 285, top: 194, right: width - 36, bottom: 216 };
        draw_text_w(hdc, "(Click badge, then press ANY key e.g. Space or L)", &mut hint_ql, DT_LEFT | DT_SINGLELINE);

        SetTextColor(hdc, COLOR_TEXT_WHITE);
        let mut lbl_taps = RECT { left: 40, top: 232, right: 140, bottom: 254 };
        draw_text_w(hdc, "Tap Count:", &mut lbl_taps, DT_LEFT | DT_SINGLELINE);
        draw_pill_button(hdc, 150, 228, 75, 26, "2 Taps", state.draft.quick_lock_taps == 2);
        draw_pill_button(hdc, 235, 228, 75, 26, "3 Taps", state.draft.quick_lock_taps == 3);

        let mut lbl_window = RECT { left: 40, top: 268, right: 140, bottom: 290 };
        draw_text_w(hdc, "Time Window:", &mut lbl_window, DT_LEFT | DT_SINGLELINE);
        draw_pill_button(hdc, 150, 264, 60, 26, "1.5s", state.draft.quick_lock_window_ms == 1500);
        draw_pill_button(hdc, 220, 264, 60, 26, "2.0s", state.draft.quick_lock_window_ms == 2000);
        draw_pill_button(hdc, 290, 264, 60, 26, "2.5s", state.draft.quick_lock_window_ms == 2500);
        draw_pill_button(hdc, 360, 264, 60, 26, "3.0s", state.draft.quick_lock_window_ms == 3000);
        draw_pill_button(hdc, 430, 264, 60, 26, "4.0s", state.draft.quick_lock_window_ms == 4000);

        draw_checkbox_ui(hdc, 40, 300, "Strict Consecutive (Typing other letters resets count — prevents false lock)", state.draft.quick_lock_consecutive);

        // --- CARD 2: Parent Unlock Hold Chord ---
        draw_card_box(hdc, 20, 344, width - 40, 122);

        SelectObject(hdc, font_card_title);
        SetTextColor(hdc, COLOR_ACCENT_CYAN);
        let mut c2_title = RECT { left: 36, top: 354, right: width - 36, bottom: 376 };
        draw_text_w(hdc, "🔓 Parent Unlock Hold Chord (Simultaneous Press)", &mut c2_title, DT_LEFT | DT_SINGLELINE);

        SelectObject(hdc, font_body);
        SetTextColor(hdc, COLOR_TEXT_WHITE);
        let mut lbl_chord = RECT { left: 40, top: 388, right: 150, bottom: 410 };
        draw_text_w(hdc, "Hold Keys:", &mut lbl_chord, DT_LEFT | DT_SINGLELINE);

        let (k1_name, k2_name) = if state.draft.unlock_hold_keys.len() >= 2 {
            (&state.draft.unlock_hold_keys[0], &state.draft.unlock_hold_keys[1])
        } else {
            (&"U".to_string(), &"K".to_string())
        };

        let is_c1_capturing = state.capture_target == Some(CaptureTarget::ChordKey1);
        let c1_label = if is_c1_capturing { "[ Press ]" } else { k1_name.as_str() };
        draw_key_badge(hdc, 160, 382, 80, 32, c1_label, is_c1_capturing, font_badge);

        SetTextColor(hdc, COLOR_TEXT_MUTED);
        let mut lbl_plus = RECT { left: 245, top: 388, right: 265, bottom: 410 };
        draw_text_w(hdc, "+", &mut lbl_plus, DT_CENTER | DT_SINGLELINE);

        let is_c2_capturing = state.capture_target == Some(CaptureTarget::ChordKey2);
        let c2_label = if is_c2_capturing { "[ Press ]" } else { k2_name.as_str() };
        draw_key_badge(hdc, 270, 382, 80, 32, c2_label, is_c2_capturing, font_badge);

        SetTextColor(hdc, COLOR_TEXT_MUTED);
        let mut hint_chord = RECT { left: 365, top: 388, right: width - 36, bottom: 410 };
        draw_text_w(hdc, "(Both keys must be held together)", &mut hint_chord, DT_LEFT | DT_SINGLELINE);

        SetTextColor(hdc, COLOR_TEXT_WHITE);
        let mut lbl_hold_secs = RECT { left: 40, top: 430, right: 130, bottom: 452 };
        draw_text_w(hdc, "Hold Time:", &mut lbl_hold_secs, DT_LEFT | DT_SINGLELINE);
        draw_pill_button(hdc, 135, 426, 56, 26, "1 sec", state.draft.unlock_hold_seconds == 1);
        draw_pill_button(hdc, 200, 426, 56, 26, "2 sec", state.draft.unlock_hold_seconds == 2);
        draw_pill_button(hdc, 265, 426, 56, 26, "3 sec", state.draft.unlock_hold_seconds == 3);
        draw_pill_button(hdc, 330, 426, 56, 26, "4 sec", state.draft.unlock_hold_seconds == 4);
        draw_pill_button(hdc, 395, 426, 56, 26, "5 sec", state.draft.unlock_hold_seconds == 5);

        // --- CARD 3: Standard Toggle Hotkey ---
        draw_card_box(hdc, 20, 476, width - 40, 84);

        SelectObject(hdc, font_card_title);
        SetTextColor(hdc, COLOR_ACCENT_CYAN);
        let mut c3_title = RECT { left: 36, top: 486, right: width - 36, bottom: 508 };
        draw_text_w(hdc, "⌨️ Standard Toggle Hotkey", &mut c3_title, DT_LEFT | DT_SINGLELINE);

        SelectObject(hdc, font_body);
        SetTextColor(hdc, COLOR_TEXT_WHITE);
        let mut lbl_hotkey = RECT { left: 40, top: 518, right: 140, bottom: 540 };
        draw_text_w(hdc, "Shortcut:", &mut lbl_hotkey, DT_LEFT | DT_SINGLELINE);

        let has_ctrl = state.draft.hotkey_modifiers.iter().any(|m| m.eq_ignore_ascii_case("ctrl"));
        let has_alt = state.draft.hotkey_modifiers.iter().any(|m| m.eq_ignore_ascii_case("alt"));
        let has_shift = state.draft.hotkey_modifiers.iter().any(|m| m.eq_ignore_ascii_case("shift"));
        let has_win = state.draft.hotkey_modifiers.iter().any(|m| m.eq_ignore_ascii_case("win"));

        draw_checkbox_ui(hdc, 150, 518, "Ctrl", has_ctrl);
        draw_checkbox_ui(hdc, 225, 518, "Alt", has_alt);
        draw_checkbox_ui(hdc, 300, 518, "Shift", has_shift);
        draw_checkbox_ui(hdc, 385, 518, "Win", has_win);

        let is_hk_capturing = state.capture_target == Some(CaptureTarget::HotkeyKey);
        let hk_label = if is_hk_capturing { "[ Press ]" } else { state.draft.hotkey_key.as_str() };
        draw_key_badge(hdc, 470, 514, 80, 32, hk_label, is_hk_capturing, font_badge);

        // --- CARD 4: Safety & Modes ---
        draw_card_box(hdc, 20, 570, width - 40, 195);

        SelectObject(hdc, font_card_title);
        SetTextColor(hdc, COLOR_ACCENT_CYAN);
        let mut c4_title = RECT { left: 36, top: 578, right: width - 36, bottom: 598 };
        draw_text_w(hdc, "🛡️ Safety Failsafes & Hardware Protections", &mut c4_title, DT_LEFT | DT_SINGLELINE);

        SelectObject(hdc, font_body);
        SetTextColor(hdc, COLOR_TEXT_WHITE);

        draw_checkbox_ui(hdc, 40, 606, "Passphrase Unlock:", state.draft.passphrase_enabled);
        draw_pill_button(hdc, 260, 604, 100, 26, &format!("\"{}\"", state.draft.passphrase), true);
        SetTextColor(hdc, COLOR_TEXT_MUTED);
        let mut hint_pw = RECT { left: 370, top: 608, right: width - 36, bottom: 630 };
        draw_text_w(hdc, "(Click to cycle preset)", &mut hint_pw, DT_LEFT | DT_SINGLELINE);

        SetTextColor(hdc, COLOR_TEXT_WHITE);
        draw_checkbox_ui(hdc, 40, 638, "Mouse Escape: Hold Left + Right Mouse Buttons for 5 sec", state.draft.mouse_escape_enabled);

        let mut lbl_mode = RECT { left: 40, top: 672, right: 140, bottom: 694 };
        draw_text_w(hdc, "Lock Mode:", &mut lbl_mode, DT_LEFT | DT_SINGLELINE);

        let is_both = state.draft.lock_mode == "both";
        let is_k_only = state.draft.lock_mode == "keyboard_only";
        let is_m_only = state.draft.lock_mode == "mouse_only";

        draw_radio_ui(hdc, 150, 672, "Keyboard & Mouse", is_both);
        draw_radio_ui(hdc, 300, 672, "Keyboard Only", is_k_only);
        draw_radio_ui(hdc, 440, 672, "Mouse Only", is_m_only);

        draw_checkbox_ui(hdc, 40, 704, "Sound Effects", state.draft.sound_enabled);
        draw_checkbox_ui(hdc, 220, 704, "Visual Lock Indicator Badge", state.draft.indicator_enabled);

        draw_checkbox_ui(hdc, 40, 734, "🧸 Toddler Companion Mode (Play & learn phonics without lock)", state.draft.toddler_companion_mode);
    }

    // =========================================================================
    // TAB 2: LEARNING SUBSECTIONS (A TO Z)
    // =========================================================================
    if is_learn_tab {
        // --- CARD 1: Learning Subsection Selector (A-Z) ---
        draw_card_box(hdc, 20, 114, width - 40, 80);

        SelectObject(hdc, font_card_title);
        SetTextColor(hdc, COLOR_ACCENT_CYAN);
        let mut c_sec_title = RECT { left: 36, top: 124, right: width - 36, bottom: 146 };
        draw_text_w(hdc, "📚 Select Active Learning Category (A \u{2014} Z):", &mut c_sec_title, DT_LEFT | DT_SINGLELINE);

        let cat_cur = state.draft.play.category.to_lowercase();
        let is_fruits = cat_cur == "fruits" || cat_cur == "fruit";
        let is_veg = cat_cur == "vegetables" || cat_cur == "veggies";
        let is_anim = cat_cur == "animals" || cat_cur == "animal";
        let is_body = cat_cur == "body_parts" || cat_cur == "body";
        let is_alpha = cat_cur == "alphabet" || cat_cur == "phonics";

        draw_pill_button(hdc, 36, 154, 115, 30, "🍎 Fruits", is_fruits);
        draw_pill_button(hdc, 160, 154, 130, 30, "🥕 Vegetables", is_veg);
        draw_pill_button(hdc, 300, 154, 115, 30, "🦁 Animals", is_anim);
        draw_pill_button(hdc, 425, 154, 130, 30, "🖐️ Body Parts", is_body);
        draw_pill_button(hdc, 565, 154, 100, 30, "🔤 Alphabet", is_alpha);

        // --- CARD 2: Interactive Letter Grid & Live Test ---
        draw_card_box(hdc, 20, 204, width - 40, 240);

        SelectObject(hdc, font_card_title);
        SetTextColor(hdc, COLOR_ACCENT_CYAN);
        let mut c_grid_title = RECT { left: 36, top: 212, right: width - 36, bottom: 232 };
        let active_cat_name = match state.draft.play.category.as_str() {
            "fruits" => "Fruits",
            "vegetables" => "Vegetables",
            "animals" => "Animals",
            "body_parts" => "Body Parts",
            _ => "Alphabet Phonics",
        };
        let g_title = format!("Browse & Test Letters for {}: (Click any letter)", active_cat_name);
        draw_text_w(hdc, &g_title, &mut c_grid_title, DT_LEFT | DT_SINGLELINE);

        SelectObject(hdc, font_badge);
        for i in 0..26 {
            let letter = (b'A' + i as u8) as char;
            let col = i % 13;
            let row = i / 13;
            let kx = 27 + col * 50;
            let ky = 236 + row * 38;

            let is_sel = letter == state.selected_letter;
            draw_alphabet_key_badge(hdc, kx, ky, 46, 34, &letter.to_string(), is_sel, true, font_badge);
        }

        // Details for selected letter
        let active_cat = crate::categories::LearningCategory::from_str(&state.draft.play.category);
        let cat_item = crate::categories::get_category_item(active_cat, state.selected_letter as u16);
        let item_desc = if let Some(item) = cat_item {
            format!("★ Letter '{}': {} \u{2014} \"{}\"", state.selected_letter, item.word, item.phrase)
        } else {
            format!("Letter '{}'", state.selected_letter)
        };

        SelectObject(hdc, font_btn);
        SetTextColor(hdc, COLOR_SUCCESS_GREEN);
        let mut desc_rc = RECT { left: 36, top: 320, right: width - 36, bottom: 344 };
        draw_text_w(hdc, &item_desc, &mut desc_rc, DT_LEFT | DT_SINGLELINE);

        // Action Buttons Row: Test letter & Test numbers
        draw_action_button(hdc, 36, 350, 204, 34, "👁️ Test Card & Voice", COLOR_BTN_BLUE, COLOR_TEXT_WHITE);
        draw_action_button(hdc, 250, 350, 140, 34, "🔢 Test Digit 1", COLOR_BTN_SLATE, COLOR_ACCENT_CYAN);
        draw_action_button(hdc, 400, 350, 140, 34, "🔢 Test Digit 2", COLOR_BTN_SLATE, COLOR_ACCENT_CYAN);
        draw_action_button(hdc, 550, 350, 110, 34, "🔢 Test 3", COLOR_CARD_BORDER, COLOR_TEXT_MUTED);

        // --- CARD 3: Voice & Output Settings ---
        draw_card_box(hdc, 20, 436, width - 40, 166);

        SelectObject(hdc, font_card_title);
        SetTextColor(hdc, COLOR_ACCENT_CYAN);
        let mut c_voice_title = RECT { left: 36, top: 444, right: width - 36, bottom: 464 };
        draw_text_w(hdc, "🎙️ Speech Voice, Speed & Volume Settings:", &mut c_voice_title, DT_LEFT | DT_SINGLELINE);

        SelectObject(hdc, font_body);
        SetTextColor(hdc, COLOR_TEXT_WHITE);
        let v_str = state.draft.play.voice.to_lowercase();
        let is_girl = v_str == "cute_girl" || v_str.is_empty();
        let is_boy = v_str == "cute_boy";
        let is_rec = v_str == "recorded";
        let is_syn = v_str == "synth";

        draw_radio_ui(hdc, 40, 468, "Cute Little Girl", is_girl);
        draw_radio_ui(hdc, 190, 468, "Cute Little Boy", is_boy);
        draw_radio_ui(hdc, 340, 468, "Recorded Pack", is_rec);
        draw_radio_ui(hdc, 490, 468, "Speech Synthesizer", is_syn);

        // Voice Speed options (Slow, Medium/Normal, Fast)
        let sp_str = state.draft.play.voice_speed.to_lowercase();
        let is_speed_slow = sp_str == "slow";
        let is_speed_fast = sp_str == "fast";
        let is_speed_med = !is_speed_slow && !is_speed_fast;

        draw_radio_ui(hdc, 40, 496, "🐢 Slow (Easy Phonics)", is_speed_slow);
        draw_radio_ui(hdc, 250, 496, "🐇 Medium (Normal)", is_speed_med);
        draw_radio_ui(hdc, 450, 496, "⚡ Fast", is_speed_fast);

        // Speech style options (Simple Name vs Phonics Phrase)
        let s_style = state.draft.play.speech_style.to_lowercase();
        let is_simple_style = s_style == "simple";
        let is_phrase_style = !is_simple_style;
        draw_radio_ui(hdc, 40, 524, "🗣️ Simple Name (e.g. \"Apple\")", is_simple_style);
        draw_radio_ui(hdc, 340, 524, "🗣️ Phonics Phrase (\"A is for Apple\")", is_phrase_style);

        // Volume options (Low, Medium, High)
        let vol_str = state.draft.play.volume.to_lowercase();
        let is_vol_med = vol_str == "medium";
        let is_vol_high = vol_str == "high";
        let is_vol_low = !is_vol_med && !is_vol_high;

        draw_radio_ui(hdc, 40, 550, "🔈 Volume: Low (Safe)", is_vol_low);
        draw_radio_ui(hdc, 250, 550, "🔉 Volume: Medium", is_vol_med);
        draw_radio_ui(hdc, 450, 550, "🔊 Volume: High (Capped)", is_vol_high);

        draw_checkbox_ui(hdc, 40, 574, "Sound Pronunciation", state.draft.play.sounds);
        draw_checkbox_ui(hdc, 230, 574, "Visual High-Res Animations", state.draft.play.visuals);
        draw_checkbox_ui(hdc, 450, 574, "Pet-Friendly Mode", state.draft.play.pet_mode);

        // --- CARD 4: Educational Features & Numbers Guarantee ---
        draw_card_box(hdc, 20, 610, width - 40, 168);

        SelectObject(hdc, font_card_title);
        SetTextColor(hdc, COLOR_ACCENT_CYAN);
        let mut c_num_title = RECT { left: 36, top: 618, right: width - 36, bottom: 638 };
        draw_text_w(hdc, "🌟 Numbers 0 \u{2014} 9 Animated Learning (Active in All Modes):", &mut c_num_title, DT_LEFT | DT_SINGLELINE);

        SelectObject(hdc, font_body);
        SetTextColor(hdc, COLOR_TEXT_WHITE);
        let mut num_exp1 = RECT { left: 40, top: 644, right: width - 40, bottom: 668 };
        draw_text_w(hdc, "• When your toddler presses 1, 2, 3... or any number key on the top row or numpad,", &mut num_exp1, DT_LEFT | DT_SINGLELINE);
        let mut num_exp2 = RECT { left: 52, top: 666, right: width - 40, bottom: 690 };
        SetTextColor(hdc, COLOR_ACCENT_CYAN);
        draw_text_w(hdc, "a high-definition 3D animated character digit with smiling face, big eyes, and speech will appear!", &mut num_exp2, DT_LEFT | DT_SINGLELINE);

        SetTextColor(hdc, COLOR_TEXT_WHITE);
        let mut cat_exp1 = RECT { left: 40, top: 700, right: width - 40, bottom: 724 };
        draw_text_w(hdc, "• Each of the 4 subsections (Fruits, Vegetables, Animals, Body Parts) has all 26 letters (A-Z)", &mut cat_exp1, DT_LEFT | DT_SINGLELINE);
        let mut cat_exp2 = RECT { left: 52, top: 722, right: width - 40, bottom: 746 };
        SetTextColor(hdc, COLOR_TEXT_MUTED);
        draw_text_w(hdc, "rendered in beautiful 512x512 Pixar cartoon style with crisp ribbon banners and spoken pronunciation.", &mut cat_exp2, DT_LEFT | DT_SINGLELINE);
    }

    // =========================================================================
    // TAB 3: FAMILY PICTURES MODE
    // =========================================================================
    if is_fam_tab {
        // --- CARD 1: Master Mode Enable & Stats ---
        draw_card_box(hdc, 20, 114, width - 40, 64);

        SelectObject(hdc, font_body);
        SetTextColor(hdc, COLOR_TEXT_WHITE);
        draw_checkbox_ui(hdc, 40, 126, "Enable Family Picture Mode (Active in Lock/Play Mode)", state.family_cfg.enabled);

        let tot_pics = state.family_cfg.total_pictures_count();
        let tot_keys = state.family_cfg.letters_with_pictures_count();
        let stats_str = format!("{} photos attached across {} letters", tot_pics, tot_keys);

        SelectObject(hdc, font_btn);
        SetTextColor(hdc, if state.family_cfg.enabled { COLOR_SUCCESS_GREEN } else { COLOR_TEXT_MUTED });
        let mut stats_rc = RECT { left: width - 340, top: 126, right: width - 40, bottom: 150 };
        draw_text_w(hdc, &stats_str, &mut stats_rc, DT_RIGHT | DT_SINGLELINE);

        // --- CARD 2: Alphabet Key Picker (A to Z) ---
        draw_card_box(hdc, 20, 186, width - 40, 116);

        SelectObject(hdc, font_card_title);
        SetTextColor(hdc, COLOR_ACCENT_CYAN);
        let mut c_keys_title = RECT { left: 36, top: 194, right: width - 36, bottom: 216 };
        draw_text_w(hdc, "Select Letter Key to Configure (A \u{2014} Z):", &mut c_keys_title, DT_LEFT | DT_SINGLELINE);

        SelectObject(hdc, font_badge);
        for i in 0..26 {
            let letter = (b'A' + i as u8) as char;
            let col = i % 13;
            let row = i / 13;
            let kx = 27 + col * 50;
            let ky = 222 + row * 38;

            let is_sel = letter == state.selected_letter;
            let cnt = state.family_cfg.count_for_letter(letter);

            let key_text = if cnt > 0 {
                format!("{}-{}", letter, cnt)
            } else {
                format!("{}", letter)
            };

            draw_alphabet_key_badge(hdc, kx, ky, 46, 34, &key_text, is_sel, cnt > 0, font_badge);
        }

        // --- CARD 3: Photo Manager for selected_letter ---
        draw_card_box(hdc, 20, 310, width - 40, 468);

        SelectObject(hdc, font_card_title);
        SetTextColor(hdc, COLOR_ACCENT_CYAN);
        let count_for_sel = state.family_cfg.count_for_letter(state.selected_letter);
        let mut sel_title = RECT { left: 36, top: 320, right: width - 36, bottom: 342 };
        let title_text = format!("📸 Photos for Key '{}' ({} attached):", state.selected_letter, count_for_sel);
        draw_text_w(hdc, &title_text, &mut sel_title, DT_LEFT | DT_SINGLELINE);

        // Action Buttons Row
        SelectObject(hdc, font_btn);
        draw_action_button(hdc, 36, 350, 160, 34, "+ Add Picture...", COLOR_BTN_BLUE, COLOR_TEXT_WHITE);
        draw_action_button(hdc, 206, 350, 160, 34, "👁️ Test Live Pop-up", COLOR_BTN_SLATE, COLOR_ACCENT_CYAN);
        draw_action_button(hdc, 376, 350, 120, 34, "🗑️ Clear Letter", COLOR_CARD_BORDER, COLOR_TEXT_MUTED);

        // Photos List or Empty State
        let pics = state.family_cfg.get_pictures(state.selected_letter);
        if pics.is_empty() {
            // Friendly Empty State Box
            draw_card_box(hdc, 36, 400, width - 72, 330);

            SelectObject(hdc, font_card_title);
            SetTextColor(hdc, COLOR_TEXT_WHITE);
            let mut empty_title = RECT { left: 60, top: 440, right: width - 60, bottom: 470 };
            let e_text = format!("No pictures attached for '{}' yet", state.selected_letter);
            draw_text_w(hdc, &e_text, &mut empty_title, DT_CENTER | DT_SINGLELINE);

            SelectObject(hdc, font_body);
            SetTextColor(hdc, COLOR_TEXT_MUTED);
            let mut empty_desc1 = RECT { left: 60, top: 480, right: width - 60, bottom: 510 };
            draw_text_w(hdc, "Click '+ Add Picture...' above to select any photo (PNG, JPG, BMP) from your PC.", &mut empty_desc1, DT_CENTER | DT_SINGLELINE);

            SetTextColor(hdc, COLOR_ACCENT_CYAN);
            let mut empty_desc2 = RECT { left: 60, top: 520, right: width - 60, bottom: 550 };
            let suggestion = format!("💡 Suggestion: Attach photos of {}!", get_example_for_letter(state.selected_letter));
            draw_text_w(hdc, &suggestion, &mut empty_desc2, DT_CENTER | DT_SINGLELINE);

            SetTextColor(hdc, COLOR_TEXT_WHITE);
            let mut empty_desc3 = RECT { left: 60, top: 580, right: width - 60, bottom: 640 };
            let loop_expl = format!(
                "You can add MULTIPLE pictures for '{}'!\nWhen your child presses '{}', the first photo pops up. Pressing again shows the next photo,\nlooping continuously with smooth bouncing animations, glowing sparkles, and speech!",
                state.selected_letter, state.selected_letter
            );
            draw_text_w(hdc, &loop_expl, &mut empty_desc3, DT_CENTER);
        } else {
            // Render list of pictures (up to 4 items displayed cleanly)
            for (idx, item) in pics.iter().enumerate().take(4) {
                let sy = 398 + idx as i32 * 82;
                draw_card_box(hdc, 36, sy, width - 72, 74);

                // Index badge
                let index_str = format!("#{}", idx + 1);
                draw_pill_button(hdc, 50, sy + 18, 44, 28, &index_str, true);

                // Label & path text
                SelectObject(hdc, font_btn);
                SetTextColor(hdc, COLOR_ACCENT_CYAN);
                let mut label_rc = RECT { left: 106, top: sy + 14, right: width - 325, bottom: sy + 38 };
                let lbl_display = format!("Label: \"{}\"", item.label);
                draw_text_w(hdc, &lbl_display, &mut label_rc, DT_LEFT | DT_SINGLELINE);

                SelectObject(hdc, font_subtitle);
                SetTextColor(hdc, COLOR_TEXT_MUTED);
                let mut path_rc = RECT { left: 106, top: sy + 42, right: width - 325, bottom: sy + 64 };
                let p_display = format!("Path: {}", truncate_path(&item.path, 32));
                draw_text_w(hdc, &p_display, &mut path_rc, DT_LEFT | DT_SINGLELINE);

                // 3D Pixar, Rename & Remove buttons
                SelectObject(hdc, font_btn);
                draw_action_button(hdc, width - 315, sy + 20, 95, 34, "🎨 3D Pixar", COLOR_BTN_BLUE, COLOR_TEXT_WHITE);
                draw_action_button(hdc, width - 210, sy + 20, 85, 34, "✏️ Rename", COLOR_CARD_BORDER, COLOR_ACCENT_CYAN);
                draw_action_button(hdc, width - 115, sy + 20, 70, 34, "✕ Remove", COLOR_BTN_SLATE, COLOR_TEXT_WHITE);
            }

            // Looping Explanation footer note
            SelectObject(hdc, font_subtitle);
            SetTextColor(hdc, COLOR_TEXT_MUTED);
            let mut loop_rc = RECT { left: 40, top: 742, right: width - 40, bottom: 766 };
            let loop_hint = format!(
                "💡 Sequence: Pressing '{}' shows Picture #1. Pressing again shows Picture #2, looping continuously.",
                state.selected_letter
            );
            draw_text_w(hdc, &loop_hint, &mut loop_rc, DT_LEFT | DT_SINGLELINE);
        }
    }

    // --- Status Message / Banner ---
    if let Some((msg, is_ok)) = &state.status_msg {
        SelectObject(hdc, font_btn);
        let color = if *is_ok { COLOR_SUCCESS_GREEN } else { COLOR_CAPTURING_BG };
        SetTextColor(hdc, color);
        let mut stat_rc = RECT { left: 24, top: 772, right: width - 24, bottom: 796 };
        draw_text_w(hdc, msg, &mut stat_rc, DT_CENTER | DT_SINGLELINE);
    }

    // --- Action Buttons ---
    SelectObject(hdc, font_btn);
    draw_action_button(hdc, 40, 800, 180, 40, "✓ Save & Apply", COLOR_BTN_BLUE, COLOR_TEXT_WHITE);
    draw_action_button(hdc, 240, 800, 140, 40, "Reset Defaults", COLOR_BADGE_BG, COLOR_TEXT_MUTED);
    draw_action_button(hdc, 400, 800, 120, 40, "🔒 Test Lock", COLOR_CARD_BORDER, COLOR_ACCENT_CYAN);
    draw_action_button(hdc, 540, 800, 100, 40, "Close", COLOR_BTN_SLATE, COLOR_TEXT_WHITE);

    // Cleanup GDI objects
    DeleteObject(font_title);
    DeleteObject(font_subtitle);
    DeleteObject(font_card_title);
    DeleteObject(font_body);
    DeleteObject(font_badge);
    DeleteObject(font_btn);
}

unsafe fn draw_tab_button(hdc: HDC, x: i32, y: i32, w: i32, h: i32, text: &str, is_selected: bool, font: windows::Win32::Graphics::Gdi::HFONT) {
    let bg = if is_selected { COLOR_BTN_BLUE } else { COLOR_CARD_BG };
    let border = if is_selected { COLOR_ACCENT_CYAN } else { COLOR_CARD_BORDER };
    let text_color = if is_selected { COLOR_TEXT_WHITE } else { COLOR_TEXT_MUTED };

    let brush = CreateSolidBrush(bg);
    let pen = CreatePen(PS_SOLID, if is_selected { 2 } else { 1 }, border);
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);

    let _ = RoundRect(hdc, x, y, x + w, y + h, 8, 8);

    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);

    let old_font = SelectObject(hdc, font);
    SetTextColor(hdc, text_color);
    let mut rc = RECT { left: x, top: y, right: x + w, bottom: y + h };
    draw_text_w(hdc, text, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(hdc, old_font);
}

unsafe fn draw_alphabet_key_badge(hdc: HDC, x: i32, y: i32, w: i32, h: i32, text: &str, is_selected: bool, has_pictures: bool, font: windows::Win32::Graphics::Gdi::HFONT) {
    let (bg, border, text_color) = if is_selected {
        (COLOR_BTN_BLUE, COLOR_ACCENT_CYAN, COLOR_TEXT_WHITE)
    } else if has_pictures {
        (COLOR_BADGE_BG, COLOR_AMBER_BORDER, COLOR_ACCENT_CYAN)
    } else {
        (COLOR_CARD_BG, COLOR_CARD_BORDER, COLOR_TEXT_MUTED)
    };

    let brush = CreateSolidBrush(bg);
    let pen = CreatePen(PS_SOLID, if is_selected { 2 } else { 1 }, border);
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);

    let _ = RoundRect(hdc, x, y, x + w, y + h, 6, 6);

    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);

    let old_font = SelectObject(hdc, font);
    SetTextColor(hdc, text_color);
    let mut rc = RECT { left: x, top: y, right: x + w, bottom: y + h };
    draw_text_w(hdc, text, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(hdc, old_font);
}

unsafe fn draw_card_box(hdc: HDC, x: i32, y: i32, w: i32, h: i32) {
    let brush = CreateSolidBrush(COLOR_CARD_BG);
    let pen = CreatePen(PS_SOLID, 1, COLOR_CARD_BORDER);
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);

    let _ = RoundRect(hdc, x, y, x + w, y + h, 12, 12);

    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);
}

unsafe fn draw_key_badge(hdc: HDC, x: i32, y: i32, w: i32, h: i32, text: &str, is_capturing: bool, font: windows::Win32::Graphics::Gdi::HFONT) {
    let bg_color = if is_capturing { COLOR_CAPTURING_BG } else { COLOR_BADGE_BG };
    let border_color = if is_capturing { rgb(245, 158, 11) } else { COLOR_BADGE_BORDER };
    let text_color = if is_capturing { COLOR_CAPTURING_TEXT } else { COLOR_ACCENT_CYAN };

    let brush = CreateSolidBrush(bg_color);
    let pen = CreatePen(PS_SOLID, 1, border_color);
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);

    let _ = RoundRect(hdc, x, y, x + w, y + h, 8, 8);

    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);

    let old_font = SelectObject(hdc, font);
    SetTextColor(hdc, text_color);
    let mut rc = RECT { left: x, top: y, right: x + w, bottom: y + h };
    draw_text_w(hdc, text, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(hdc, old_font);
}

unsafe fn draw_pill_button(hdc: HDC, x: i32, y: i32, w: i32, h: i32, text: &str, is_selected: bool) {
    let bg = if is_selected { COLOR_BTN_BLUE } else { COLOR_BADGE_BG };
    let border = if is_selected { COLOR_ACCENT_CYAN } else { COLOR_BADGE_BORDER };
    let text_color = if is_selected { COLOR_TEXT_WHITE } else { COLOR_TEXT_MUTED };

    let brush = CreateSolidBrush(bg);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);

    let _ = RoundRect(hdc, x, y, x + w, y + h, 6, 6);

    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);

    SetTextColor(hdc, text_color);
    let mut rc = RECT { left: x, top: y, right: x + w, bottom: y + h };
    draw_text_w(hdc, text, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
}

unsafe fn draw_checkbox_ui(hdc: HDC, x: i32, y: i32, label: &str, is_checked: bool) {
    let box_bg = if is_checked { COLOR_BTN_BLUE } else { COLOR_BADGE_BG };
    let box_border = if is_checked { COLOR_ACCENT_CYAN } else { COLOR_BADGE_BORDER };

    let brush = CreateSolidBrush(box_bg);
    let pen = CreatePen(PS_SOLID, 1, box_border);
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);

    let _ = RoundRect(hdc, x, y + 2, x + 16, y + 18, 4, 4);

    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);

    if is_checked {
        SetTextColor(hdc, COLOR_TEXT_WHITE);
        let mut mark_rc = RECT { left: x, top: y + 2, right: x + 16, bottom: y + 18 };
        draw_text_w(hdc, "✓", &mut mark_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }

    SetTextColor(hdc, COLOR_TEXT_WHITE);
    let mut lbl_rc = RECT { left: x + 24, top: y, right: x + 500, bottom: y + 20 };
    draw_text_w(hdc, label, &mut lbl_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
}

unsafe fn draw_radio_ui(hdc: HDC, x: i32, y: i32, label: &str, is_selected: bool) {
    let circle_bg = if is_selected { COLOR_BTN_BLUE } else { COLOR_BADGE_BG };
    let circle_border = if is_selected { COLOR_ACCENT_CYAN } else { COLOR_BADGE_BORDER };

    let brush = CreateSolidBrush(circle_bg);
    let pen = CreatePen(PS_SOLID, 1, circle_border);
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);

    let _ = RoundRect(hdc, x, y + 2, x + 16, y + 18, 8, 8);

    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);

    if is_selected {
        let dot_brush = CreateSolidBrush(COLOR_TEXT_WHITE);
        let old_dot = SelectObject(hdc, dot_brush);
        let _ = RoundRect(hdc, x + 5, y + 7, x + 11, y + 13, 3, 3);
        SelectObject(hdc, old_dot);
        DeleteObject(dot_brush);
    }

    SetTextColor(hdc, COLOR_TEXT_WHITE);
    let mut lbl_rc = RECT { left: x + 24, top: y, right: x + 200, bottom: y + 20 };
    draw_text_w(hdc, label, &mut lbl_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
}

unsafe fn draw_action_button(hdc: HDC, x: i32, y: i32, w: i32, h: i32, text: &str, bg: COLORREF, fg: COLORREF) {
    let brush = CreateSolidBrush(bg);
    let pen = CreatePen(PS_SOLID, 1, bg);
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);

    let _ = RoundRect(hdc, x, y, x + w, y + h, 8, 8);

    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);

    SetTextColor(hdc, fg);
    let mut rc = RECT { left: x, top: y, right: x + w, bottom: y + h };
    draw_text_w(hdc, text, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
}

unsafe fn draw_text_w(hdc: HDC, text: &str, rect: &mut RECT, flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT) {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let _ = DrawTextW(hdc, &mut wide.clone(), rect, flags | DT_NOPREFIX);
}
