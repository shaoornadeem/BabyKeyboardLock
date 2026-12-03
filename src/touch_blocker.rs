//! Touch & Trackpad Gesture Blocker Window for BabyLock
//! - Invisible fullscreen topmost layered barrier window covering all monitors
//! - Intercepts and swallows WM_TOUCH, WM_GESTURE, WM_POINTER*, and mouse clicks
//! - Prevents trackpad multi-finger swipes, 2-finger scrolling, and edge gestures
//! - Active ONLY while mouse is locked; destroyed on unlock for zero resource usage

use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics,
    RegisterClassExW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
    HTCLIENT, HWND_TOPMOST, LWA_ALPHA, MA_NOACTIVATE,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SWP_NOACTIVATE, SW_SHOWNOACTIVATE, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP, WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST,
    WM_RBUTTONDOWN, WM_RBUTTONUP,
};

static BLOCKER_HWND: AtomicIsize = AtomicIsize::new(0);

const WM_MOUSEHWHEEL: u32 = 0x020E;
const WM_GESTURE: u32 = 0x0119;
const WM_GESTURENOTIFY: u32 = 0x011A;
const WM_TOUCH: u32 = 0x0240;
const WM_POINTERDOWN: u32 = 0x0246;
const WM_POINTERUPDATE: u32 = 0x0245;
const WM_POINTERUP: u32 = 0x0247;
const WM_POINTERWHEEL: u32 = 0x024E;
const WM_POINTERHWHEEL: u32 = 0x024F;

const TWF_WANTPALM: u32 = 0x00000002;

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterTouchWindow(hwnd: HWND, ulFlags: u32) -> windows::Win32::Foundation::BOOL;
}

unsafe extern "system" fn touch_blocker_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_TOUCH | WM_GESTURE | WM_GESTURENOTIFY => LRESULT(0),
        WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERWHEEL | WM_POINTERHWHEEL => {
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN
        | WM_MBUTTONUP | WM_MOUSEMOVE | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => LRESULT(0),
        WM_DESTROY => LRESULT(0),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn start_touch_blocker() {
    if BLOCKER_HWND.load(Ordering::SeqCst) != 0 {
        return;
    }

    let class_name = windows::core::w!("BABYLOCK_TOUCH_BLOCKER");
    let hinstance = HINSTANCE::default();

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: Default::default(),
        lpfnWndProc: Some(touch_blocker_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: Default::default(),
        hCursor: Default::default(),
        hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: PCWSTR(class_name.as_ptr()),
        hIconSm: Default::default(),
    };

    unsafe {
        let _ = RegisterClassExW(&wc);
    }

    // Cover all connected monitors across the virtual desktop
    let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
    let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
    let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };

    let ex_style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(class_name.as_ptr()),
            WS_POPUP,
            vx,
            vy,
            vw,
            vh,
            HWND::default(),
            None,
            hinstance,
            None,
        )
    };

    if let Ok(h) = hwnd {
        unsafe {
            // Alpha = 1: virtually 100% invisible visually, but a solid hit-test target for Windows!
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA);
            let _ = RegisterTouchWindow(h, TWF_WANTPALM);
            let _ = SetWindowPos(
                h,
                HWND_TOPMOST,
                vx,
                vy,
                vw,
                vh,
                SWP_NOACTIVATE,
            );
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        }
        BLOCKER_HWND.store(h.0 as isize, Ordering::SeqCst);
    }
}

pub fn stop_touch_blocker() {
    let raw = BLOCKER_HWND.swap(0, Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = DestroyWindow(HWND(raw as *mut _));
        }
    }
}

pub fn is_touch_blocker_active() -> bool {
    BLOCKER_HWND.load(Ordering::SeqCst) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_touch_blocker_lifecycle() {
        assert!(!is_touch_blocker_active());
        start_touch_blocker();
        assert!(is_touch_blocker_active());
        // Duplicate start is idempotent
        start_touch_blocker();
        assert!(is_touch_blocker_active());
        stop_touch_blocker();
        assert!(!is_touch_blocker_active());
        // Duplicate stop is idempotent
        stop_touch_blocker();
        assert!(!is_touch_blocker_active());
    }
}
