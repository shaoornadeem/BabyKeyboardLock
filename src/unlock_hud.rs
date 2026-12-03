#![allow(unsafe_op_in_unsafe_fn)]
#![allow(unused_must_use)]

//! High-Aesthetic Glassmorphism Unlocking Loading Indicator for BabyLock
//! - Topmost, transparent, click-through HUD centered on screen
//! - Real-time 60 FPS animated gradient progress bar
//! - Displays active keys being held (e.g. U + N + K or U + K)
//! - Color shifts dynamically from Electric Cyan to Vivid Emerald Green on completion
//! - Double-buffered GDI rendering for 100% flicker-free presentation

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
    CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint,
    InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor,
    DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
    FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HDC, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics,
    RegisterClassExW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
    CS_HREDRAW, CS_VREDRAW, HTTRANSPARENT, LWA_ALPHA, MA_NOACTIVATE,
    SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_NCHITTEST,
    WM_PAINT, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

pub const HUD_WIDTH: i32 = 460;
pub const HUD_HEIGHT: i32 = 140;

static HUD_HWND: AtomicIsize = AtomicIsize::new(0);

const HUD_CLASS_NAME: &[u16] = &[
    b'B' as u16, b'a' as u16, b'b' as u16, b'y' as u16, b'L' as u16, b'o' as u16,
    b'c' as u16, b'k' as u16, b'_' as u16, b'U' as u16, b'n' as u16, b'l' as u16,
    b'o' as u16, b'c' as u16, b'k' as u16, b'H' as u16, b'U' as u16, b'D' as u16, 0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnlockHudStatus {
    InProgress,
    Success,
    Cancelled,
}

pub struct UnlockHudState {
    pub title: String,
    pub keys_hint: String,
    pub progress: f32,
    pub elapsed_ms: u32,
    pub total_ms: u32,
    pub status: UnlockHudStatus,
}

struct HudStateWrapper(UnsafeCell<UnlockHudState>);
unsafe impl Sync for HudStateWrapper {}

static HUD_STATE: HudStateWrapper = HudStateWrapper(UnsafeCell::new(UnlockHudState {
    title: String::new(),
    keys_hint: String::new(),
    progress: 0.0,
    elapsed_ms: 0,
    total_ms: 3000,
    status: UnlockHudStatus::InProgress,
}));

pub fn init_unlock_hud() -> HWND {
    let hinstance = HINSTANCE::default();

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(hud_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: Default::default(),
        hCursor: Default::default(),
        hbrBackground: Default::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: PCWSTR(HUD_CLASS_NAME.as_ptr()),
        hIconSm: Default::default(),
    };

    unsafe {
        let _ = RegisterClassExW(&wc);
    }

    let ex_style = WS_EX_LAYERED
        | WS_EX_TRANSPARENT
        | WS_EX_NOACTIVATE
        | WS_EX_TOOLWINDOW
        | WS_EX_TOPMOST;

    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let x = (screen_w - HUD_WIDTH) / 2;
    let y = (screen_h - HUD_HEIGHT) * 38 / 100;

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            PCWSTR(HUD_CLASS_NAME.as_ptr()),
            PCWSTR(HUD_CLASS_NAME.as_ptr()),
            WS_POPUP,
            x,
            y,
            HUD_WIDTH,
            HUD_HEIGHT,
            HWND::default(),
            None,
            hinstance,
            None,
        )
    };

    if let Ok(h) = hwnd {
        HUD_HWND.store(h.0 as isize, Ordering::SeqCst);
        unsafe {
            // Set 96% opacity for modern frosted glass feel
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 246, LWA_ALPHA);
        }
        h
    } else {
        HWND::default()
    }
}

pub fn show_unlock_hud(title: &str, keys_hint: &str, total_ms: u32) {
    let raw_hwnd = HUD_HWND.load(Ordering::SeqCst);
    let hwnd = if raw_hwnd == 0 {
        init_unlock_hud()
    } else {
        HWND(raw_hwnd as *mut _)
    };

    if hwnd.0.is_null() {
        return;
    }

    unsafe {
        let state = &mut *HUD_STATE.0.get();
        state.title = title.to_string();
        state.keys_hint = keys_hint.to_string();
        state.progress = 0.0;
        state.elapsed_ms = 0;
        state.total_ms = total_ms.max(1);
        state.status = UnlockHudStatus::InProgress;

        // Position dynamically in the upper-center of the screen
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let x = (screen_w - HUD_WIDTH) / 2;
        let y = (screen_h - HUD_HEIGHT) * 38 / 100;

        let _ = SetWindowPos(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST,
            x,
            y,
            HUD_WIDTH,
            HUD_HEIGHT,
            SWP_NOACTIVATE,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = InvalidateRect(hwnd, None, false);
    }
}

pub fn update_unlock_hud_progress(progress: f32, elapsed_ms: u32, total_ms: u32) {
    let raw_hwnd = HUD_HWND.load(Ordering::SeqCst);
    if raw_hwnd == 0 {
        return;
    }

    unsafe {
        let state = &mut *HUD_STATE.0.get();
        if state.status == UnlockHudStatus::InProgress {
            state.progress = progress.clamp(0.0, 1.0);
            state.elapsed_ms = elapsed_ms;
            state.total_ms = total_ms.max(1);
            let hwnd = HWND(raw_hwnd as *mut _);
            let _ = InvalidateRect(hwnd, None, false);
        }
    }
}

pub fn show_unlock_hud_success() {
    let raw_hwnd = HUD_HWND.load(Ordering::SeqCst);
    if raw_hwnd == 0 {
        return;
    }

    unsafe {
        let state = &mut *HUD_STATE.0.get();
        state.progress = 1.0;
        state.status = UnlockHudStatus::Success;
        let hwnd = HWND(raw_hwnd as *mut _);
        let _ = InvalidateRect(hwnd, None, false);
    }
}

pub fn show_unlock_hud_cancelled() {
    let raw_hwnd = HUD_HWND.load(Ordering::SeqCst);
    if raw_hwnd == 0 {
        return;
    }

    unsafe {
        let state = &mut *HUD_STATE.0.get();
        state.status = UnlockHudStatus::Cancelled;
        let hwnd = HWND(raw_hwnd as *mut _);
        let _ = InvalidateRect(hwnd, None, false);
    }
}

pub fn hide_unlock_hud() {
    let raw_hwnd = HUD_HWND.load(Ordering::SeqCst);
    if raw_hwnd != 0 {
        unsafe {
            let hwnd = HWND(raw_hwnd as *mut _);
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

pub fn destroy_unlock_hud() {
    let raw_hwnd = HUD_HWND.swap(0, Ordering::SeqCst);
    if raw_hwnd != 0 {
        unsafe {
            let hwnd = HWND(raw_hwnd as *mut _);
            let _ = DestroyWindow(hwnd);
        }
    }
}

unsafe extern "system" fn hud_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.0.is_null() {
                paint_hud(hdc);
                EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint_hud(hdc: HDC) {
    let state = &*HUD_STATE.0.get();
    let width = HUD_WIDTH;
    let height = HUD_HEIGHT;

    // Double-buffered rendering for 100% flicker-free updates
    let mem_dc = CreateCompatibleDC(hdc);
    let mem_bmp = CreateCompatibleBitmap(hdc, width, height);
    let old_bmp = SelectObject(mem_dc, mem_bmp);

    SetBkMode(mem_dc, TRANSPARENT);

    // Color definitions (BGR in COLORREF)
    let color_bg = COLORREF(0x00241A11); // Deep slate #111A24

    let (border_color, title_color) = match state.status {
        UnlockHudStatus::InProgress => (
            COLORREF(0x00E9A50E), // Electric Sky Blue #0EA5E9
            COLORREF(0x00F8BD38), // Glowing Cyan #38BDF8
        ),
        UnlockHudStatus::Success => (
            COLORREF(0x0081B910), // Vivid Emerald Green #10B981
            COLORREF(0x0099D334), // Bright Emerald #34D399
        ),
        UnlockHudStatus::Cancelled => (
            COLORREF(0x004444EF), // Coral / Red #EF4444
            COLORREF(0x007171F8), // Soft Coral #F87171
        ),
    };

    // 1. Draw rounded outer card
    let bg_brush = CreateSolidBrush(color_bg);
    let border_pen = CreatePen(PS_SOLID, 2, border_color);
    let old_brush = SelectObject(mem_dc, bg_brush);
    let old_pen = SelectObject(mem_dc, border_pen);

    let _ = RoundRect(mem_dc, 1, 1, width - 1, height - 1, 18, 18);

    SelectObject(mem_dc, old_brush);
    SelectObject(mem_dc, old_pen);
    DeleteObject(bg_brush);
    DeleteObject(border_pen);

    // 2. Header Row
    // Fonts
    let font_title = CreateFontW(
        -18, 0, 0, 0, FW_BOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0,
        windows::core::w!("Segoe UI"),
    );
    let font_sub = CreateFontW(
        -13, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0,
        windows::core::w!("Segoe UI"),
    );
    let font_hint = CreateFontW(
        -11, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0,
        windows::core::w!("Segoe UI"),
    );

    // Title & Status
    let old_font = SelectObject(mem_dc, font_title);
    SetTextColor(mem_dc, title_color);

    let title_str = match state.status {
        UnlockHudStatus::InProgress => "UNLOCKING KEYBOARD...",
        UnlockHudStatus::Success => "KEYBOARD UNLOCKED!",
        UnlockHudStatus::Cancelled => "UNLOCK CANCELLED",
    };

    let mut title_rc = RECT {
        left: 24,
        top: 16,
        right: width - 150,
        bottom: 42,
    };
    draw_text_w(mem_dc, title_str, &mut title_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    // Right-side Percentage / Timer indicator
    SelectObject(mem_dc, font_sub);
    SetTextColor(mem_dc, COLORREF(0x00B8A394)); // Slate text #94A3B8

    let time_str = match state.status {
        UnlockHudStatus::InProgress => {
            let pct = (state.progress * 100.0).round() as u32;
            let elap_sec = state.elapsed_ms as f32 / 1000.0;
            let tot_sec = state.total_ms as f32 / 1000.0;
            format!("{:.1}s / {:.1}s ({}%)", elap_sec, tot_sec, pct)
        }
        UnlockHudStatus::Success => "100% Complete".to_string(),
        UnlockHudStatus::Cancelled => "Hold Released".to_string(),
    };

    let mut time_rc = RECT {
        left: width - 180,
        top: 16,
        right: width - 24,
        bottom: 42,
    };
    draw_text_w(mem_dc, &time_str, &mut time_rc, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);

    // 3. Subtitle / Keys instruction
    SetTextColor(mem_dc, COLORREF(0x00E1D5CB)); // Light silver #CBD5E1
    let sub_str = match state.status {
        UnlockHudStatus::InProgress => format!("Keep holding {} to unlock", state.keys_hint),
        UnlockHudStatus::Success => "Keyboard & mouse controls are now active".to_string(),
        UnlockHudStatus::Cancelled => "Hold keys continuously for 3s to unlock".to_string(),
    };

    let mut sub_rc = RECT {
        left: 24,
        top: 44,
        right: width - 24,
        bottom: 66,
    };
    draw_text_w(mem_dc, &sub_str, &mut sub_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    // 4. Progress Bar
    let track_x = 24;
    let track_y = 74;
    let track_w = width - 48;
    let track_h = 16;

    // Track Background
    let track_bg = CreateSolidBrush(COLORREF(0x0033241C)); // Track dark #1C2433
    let track_pen = CreatePen(PS_SOLID, 1, COLORREF(0x00473527)); // Border #273547
    let old_track_brush = SelectObject(mem_dc, track_bg);
    let old_track_pen = SelectObject(mem_dc, track_pen);

    let _ = RoundRect(mem_dc, track_x, track_y, track_x + track_w, track_y + track_h, 8, 8);

    SelectObject(mem_dc, old_track_brush);
    SelectObject(mem_dc, old_track_pen);
    DeleteObject(track_bg);
    DeleteObject(track_pen);

    // Progress Bar Fill
    let fill_w = ((track_w as f32) * state.progress).round() as i32;
    if fill_w > 0 {
        let clamped_w = 4.max(fill_w).min(track_w);

        // Dynamic color transition as hold progresses: Sky Blue -> Vibrant Cyan -> Emerald Green
        let fill_color = match state.status {
            UnlockHudStatus::Success => COLORREF(0x0081B910), // Emerald
            UnlockHudStatus::Cancelled => COLORREF(0x004444EF), // Coral
            UnlockHudStatus::InProgress => {
                if state.progress < 0.5 {
                    COLORREF(0x00E9A50E) // Sky Blue
                } else if state.progress < 0.85 {
                    COLORREF(0x00D4B606) // Cyan
                } else {
                    COLORREF(0x0081B910) // Emerald Green
                }
            }
        };

        let fill_brush = CreateSolidBrush(fill_color);
        let fill_pen = CreatePen(PS_SOLID, 1, fill_color);
        let old_fill_brush = SelectObject(mem_dc, fill_brush);
        let old_fill_pen = SelectObject(mem_dc, fill_pen);

        let _ = RoundRect(
            mem_dc,
            track_x + 1,
            track_y + 1,
            track_x + clamped_w,
            track_y + track_h - 1,
            6,
            6,
        );

        SelectObject(mem_dc, old_fill_brush);
        SelectObject(mem_dc, old_fill_pen);
        DeleteObject(fill_brush);
        DeleteObject(fill_pen);
    }

    // 5. Micro-hint footer
    SelectObject(mem_dc, font_hint);
    SetTextColor(mem_dc, COLORREF(0x008B7464)); // Slate-500 #64748B
    let hint_str = match state.status {
        UnlockHudStatus::InProgress => "Release keys at any time to cancel",
        UnlockHudStatus::Success => "Ready to use",
        UnlockHudStatus::Cancelled => "Try again: press and hold the unlock keys",
    };

    let mut hint_rc = RECT {
        left: 24,
        top: 98,
        right: width - 24,
        bottom: 120,
    };
    draw_text_w(mem_dc, hint_str, &mut hint_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    // Cleanup fonts
    SelectObject(mem_dc, old_font);
    DeleteObject(font_title);
    DeleteObject(font_sub);
    DeleteObject(font_hint);

    // Blit back buffer to screen HDC
    let _ = BitBlt(hdc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);

    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp);
    DeleteDC(mem_dc);
}

unsafe fn draw_text_w(
    hdc: HDC,
    text: &str,
    rect: &mut RECT,
    flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
) {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let _ = DrawTextW(hdc, &mut wide.clone(), rect, flags | DT_NOPREFIX);
}
