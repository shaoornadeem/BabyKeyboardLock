use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, EndPaint,
    RoundRect, SelectObject, SetBkMode, SetTextColor,
    TextOutW, FW_BOLD, FW_SEMIBOLD, HBRUSH, HDC, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics,
    RegisterClassExW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
    CS_HREDRAW, CS_VREDRAW, HTTRANSPARENT, LWA_ALPHA, MA_NOACTIVATE,
    SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_ERASEBKGND, WM_MOUSEACTIVATE,
    WM_NCHITTEST, WM_PAINT, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use crate::config::AppConfig;

const BADGE_WIDTH: i32 = 280;
const BADGE_HEIGHT: i32 = 64;

static INDICATOR_HWND: AtomicIsize = AtomicIsize::new(0);

const CLASS_NAME: &[u16] = &[
    b'B' as u16, b'a' as u16, b'b' as u16, b'y' as u16, b'L' as u16, b'o' as u16,
    b'c' as u16, b'k' as u16, b'_' as u16, b'B' as u16, b'a' as u16, b'd' as u16,
    b'g' as u16, b'e' as u16, 0,
];

pub fn init_indicator_window() -> HWND {
    let hinstance = HINSTANCE::default();

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(indicator_wnd_proc),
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

    let ex_style = WS_EX_LAYERED
        | WS_EX_TRANSPARENT
        | WS_EX_NOACTIVATE
        | WS_EX_TOOLWINDOW
        | WS_EX_TOPMOST;

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            PCWSTR(CLASS_NAME.as_ptr()),
            PCWSTR(CLASS_NAME.as_ptr()),
            WS_POPUP,
            -1000,
            -1000,
            BADGE_WIDTH,
            BADGE_HEIGHT,
            HWND::default(),
            None,
            hinstance,
            None,
        )
    };

    if let Ok(h) = hwnd {
        INDICATOR_HWND.store(h.0 as isize, Ordering::SeqCst);
        h
    } else {
        HWND::default()
    }
}

pub fn show_indicator(config: &AppConfig) {
    if !config.indicator_enabled {
        return;
    }

    let raw_hwnd = INDICATOR_HWND.load(Ordering::SeqCst);
    let hwnd = if raw_hwnd == 0 {
        init_indicator_window()
    } else {
        HWND(raw_hwnd as *mut _)
    };

    if hwnd.0.is_null() {
        return;
    }

    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };

    let (x, y) = match config.indicator_corner.to_lowercase().as_str() {
        "top-left" => (24, 24),
        "bottom-left" => (24, screen_h - BADGE_HEIGHT - 48),
        "bottom-right" => (screen_w - BADGE_WIDTH - 24, screen_h - BADGE_HEIGHT - 48),
        _ => (screen_w - BADGE_WIDTH - 24, 24), // default top-right
    };

    unsafe {
        let _ = SetWindowPos(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST,
            x,
            y,
            BADGE_WIDTH,
            BADGE_HEIGHT,
            SWP_NOACTIVATE,
        );
        let _ = SetLayeredWindowAttributes(
            hwnd,
            COLORREF(0),
            config.indicator_opacity,
            LWA_ALPHA,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

pub fn hide_indicator() {
    let raw_hwnd = INDICATOR_HWND.load(Ordering::SeqCst);
    if raw_hwnd != 0 {
        unsafe {
            let _ = ShowWindow(HWND(raw_hwnd as *mut _), SW_HIDE);
        }
    }
}

pub fn destroy_indicator() {
    let raw_hwnd = INDICATOR_HWND.swap(0, Ordering::SeqCst);
    if raw_hwnd != 0 {
        unsafe {
            let _ = DestroyWindow(HWND(raw_hwnd as *mut _));
        }
    }
}

unsafe extern "system" fn indicator_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1), // prevent flicker
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize), // 100% click-through
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize), // never focus
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            if !hdc.0.is_null() {
                paint_badge(hdc);
                unsafe {
                    let _ = EndPaint(hwnd, &ps);
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn paint_badge(hdc: HDC) {
    unsafe {
        // Dark background #18181B (24, 24, 27)
        let bg_brush = CreateSolidBrush(COLORREF(0x001B1818));
        // Glowing coral border #EF4444 (68, 68, 239 in BGR)
        let border_pen = CreatePen(PS_SOLID, 2, COLORREF(0x002C44EF));

        let old_brush = SelectObject(hdc, bg_brush);
        let old_pen = SelectObject(hdc, border_pen);

        let _ = RoundRect(hdc, 1, 1, BADGE_WIDTH - 1, BADGE_HEIGHT - 1, 14, 14);

        let _ = SelectObject(hdc, old_brush);
        let _ = SelectObject(hdc, old_pen);
        let _ = DeleteObject(bg_brush);
        let _ = DeleteObject(border_pen);

        let _ = SetBkMode(hdc, TRANSPARENT);

        // Title: [LOCKED] BABYLOCK ACTIVE
        let title_font = CreateFontW(
            16,
            0,
            0,
            0,
            FW_BOLD.0 as i32,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            windows::core::w!("Segoe UI"),
        );
        let old_font = SelectObject(hdc, title_font);
        let _ = SetTextColor(hdc, COLORREF(0x004550F8)); // vibrant amber/coral

        let title_text = windows::core::w!("LOCKED \u{2014} BABYLOCK ACTIVE");
        let title_slice = title_text.as_wide();
        let _ = TextOutW(hdc, 16, 12, title_slice);

        // Subtitle: Hold U + K for 3s to unlock
        let sub_font = CreateFontW(
            13,
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            windows::core::w!("Segoe UI"),
        );
        let _ = SelectObject(hdc, sub_font);
        let _ = SetTextColor(hdc, COLORREF(0x00D4D4D8)); // light silver

        let sub_text = windows::core::w!("Hold U + K for 3s to unlock");
        let sub_slice = sub_text.as_wide();
        let _ = TextOutW(hdc, 16, 34, sub_slice);

        let _ = SelectObject(hdc, old_font);
        let _ = DeleteObject(title_font);
        let _ = DeleteObject(sub_font);
    }
}
