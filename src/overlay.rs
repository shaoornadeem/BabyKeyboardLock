#![allow(unsafe_op_in_unsafe_fn)]

//! Visual Overlay Window for BabyLock Play Mode
//! - Borderless, topmost, transparent, click-through overlay window
//! - WS_EX_LAYERED with 32-bit ARGB per-pixel alpha blending (UpdateLayeredWindow)
//! - Multi-monitor coverage (GetSystemMetrics virtual screen)
//! - Dynamic GDI+ loading (zero MinGW/MSVC linker library dependencies)
//! - Hardware-accelerated anti-aliased images, text, trails, particles
//! - Scale-pop and gentle fade-out over ~1.5s (capped at 3-5 images)
//! - Single animation timer active ONLY while visuals are animating -> 0% idle CPU!

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HDC, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, KillTimer,
    RegisterClassExW, SetTimer, SetWindowPos, ShowWindow, UpdateLayeredWindow,
    CS_HREDRAW, CS_VREDRAW, HTTRANSPARENT, MA_NOACTIVATE,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SWP_NOACTIVATE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_DESTROY,
    WM_MOUSEACTIVATE, WM_NCHITTEST, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::drawing::DrawingState;

const OVERLAY_CLASS_NAME: &[u16] = &[
    b'B' as u16, b'a' as u16, b'b' as u16, b'y' as u16, b'L' as u16, b'o' as u16,
    b'c' as u16, b'k' as u16, b'_' as u16, b'P' as u16, b'l' as u16, b'a' as u16,
    b'y' as u16, b'_' as u16, b'O' as u16, b'v' as u16, b'e' as u16, b'r' as u16,
    b'l' as u16, b'a' as u16, b'y' as u16, 0,
];

const TIMER_ANIMATION: usize = 701;
const AC_SRC_OVER: u8 = 0x00;
const AC_SRC_ALPHA: u8 = 0x01;

// ==============================================================================
// Dynamic GDI+ Loader (Zero External Linker Libs Required)
// ==============================================================================

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: usize,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[repr(C)]
struct GdipRectF {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryW(lpLibFileName: *const u16) -> *mut std::ffi::c_void;
    fn FreeLibrary(hLibModule: *mut std::ffi::c_void) -> i32;
    fn GetProcAddress(hModule: *mut std::ffi::c_void, lpProcName: *const u8) -> *mut std::ffi::c_void;
}

#[derive(Clone, Copy)]
struct GdiplusApi {
    startup: unsafe extern "system" fn(*mut usize, *const GdiplusStartupInput, *mut std::ffi::c_void) -> i32,
    shutdown: unsafe extern "system" fn(usize),
    create_bitmap_from_file: unsafe extern "system" fn(*const u16, *mut *mut std::ffi::c_void) -> i32,
    dispose_image: unsafe extern "system" fn(*mut std::ffi::c_void) -> i32,
    get_image_width: unsafe extern "system" fn(*mut std::ffi::c_void, *mut u32) -> i32,
    get_image_height: unsafe extern "system" fn(*mut std::ffi::c_void, *mut u32) -> i32,
    create_from_hdc: unsafe extern "system" fn(HDC, *mut *mut std::ffi::c_void) -> i32,
    delete_graphics: unsafe extern "system" fn(*mut std::ffi::c_void) -> i32,
    set_smoothing_mode: unsafe extern "system" fn(*mut std::ffi::c_void, i32) -> i32,
    set_interpolation_mode: unsafe extern "system" fn(*mut std::ffi::c_void, i32) -> i32,
    graphics_clear: unsafe extern "system" fn(*mut std::ffi::c_void, u32) -> i32,
    draw_image_rect_rect_i: unsafe extern "system" fn(
        *mut std::ffi::c_void, *mut std::ffi::c_void,
        i32, i32, i32, i32,
        i32, i32, i32, i32,
        i32, *mut std::ffi::c_void, *mut std::ffi::c_void, *mut std::ffi::c_void,
    ) -> i32,
    create_solid_fill: unsafe extern "system" fn(u32, *mut *mut std::ffi::c_void) -> i32,
    delete_brush: unsafe extern "system" fn(*mut std::ffi::c_void) -> i32,
    create_pen1: unsafe extern "system" fn(u32, f32, i32, *mut *mut std::ffi::c_void) -> i32,
    delete_pen: unsafe extern "system" fn(*mut std::ffi::c_void) -> i32,
    draw_line_i: unsafe extern "system" fn(*mut std::ffi::c_void, *mut std::ffi::c_void, i32, i32, i32, i32) -> i32,
    fill_ellipse_i: unsafe extern "system" fn(*mut std::ffi::c_void, *mut std::ffi::c_void, i32, i32, i32, i32) -> i32,
    create_font_family_from_name: unsafe extern "system" fn(*const u16, *mut std::ffi::c_void, *mut *mut std::ffi::c_void) -> i32,
    delete_font_family: unsafe extern "system" fn(*mut std::ffi::c_void) -> i32,
    create_font: unsafe extern "system" fn(*mut std::ffi::c_void, f32, i32, i32, *mut *mut std::ffi::c_void) -> i32,
    delete_font: unsafe extern "system" fn(*mut std::ffi::c_void) -> i32,
    draw_string: unsafe extern "system" fn(*mut std::ffi::c_void, *const u16, i32, *mut std::ffi::c_void, *const GdipRectF, *mut std::ffi::c_void, *mut std::ffi::c_void) -> i32,
    create_string_format: unsafe extern "system" fn(i32, u16, *mut *mut std::ffi::c_void) -> i32,
    set_string_format_align: unsafe extern "system" fn(*mut std::ffi::c_void, i32) -> i32,
    set_string_format_line_align: unsafe extern "system" fn(*mut std::ffi::c_void, i32) -> i32,
    delete_string_format: unsafe extern "system" fn(*mut std::ffi::c_void) -> i32,
    fill_rectangle_i: unsafe extern "system" fn(*mut std::ffi::c_void, *mut std::ffi::c_void, i32, i32, i32, i32) -> i32,
    draw_rectangle_i: unsafe extern "system" fn(*mut std::ffi::c_void, *mut std::ffi::c_void, i32, i32, i32, i32) -> i32,
    draw_ellipse_i: unsafe extern "system" fn(*mut std::ffi::c_void, *mut std::ffi::c_void, i32, i32, i32, i32) -> i32,
    translate_world_transform: unsafe extern "system" fn(*mut std::ffi::c_void, f32, f32, i32) -> i32,
    rotate_world_transform: unsafe extern "system" fn(*mut std::ffi::c_void, f32, i32) -> i32,
    reset_world_transform: unsafe extern "system" fn(*mut std::ffi::c_void) -> i32,
}

impl GdiplusApi {
    unsafe fn load(h: *mut std::ffi::c_void) -> Option<Self> {
        macro_rules! get_proc {
            ($name:expr) => {{
                let p = GetProcAddress(h, $name.as_ptr());
                if p.is_null() {
                    return None;
                }
                std::mem::transmute(p)
            }};
        }

        Some(Self {
            startup: get_proc!(b"GdiplusStartup\0"),
            shutdown: get_proc!(b"GdiplusShutdown\0"),
            create_bitmap_from_file: get_proc!(b"GdipCreateBitmapFromFile\0"),
            dispose_image: get_proc!(b"GdipDisposeImage\0"),
            get_image_width: get_proc!(b"GdipGetImageWidth\0"),
            get_image_height: get_proc!(b"GdipGetImageHeight\0"),
            create_from_hdc: get_proc!(b"GdipCreateFromHDC\0"),
            delete_graphics: get_proc!(b"GdipDeleteGraphics\0"),
            set_smoothing_mode: get_proc!(b"GdipSetSmoothingMode\0"),
            set_interpolation_mode: get_proc!(b"GdipSetInterpolationMode\0"),
            graphics_clear: get_proc!(b"GdipGraphicsClear\0"),
            draw_image_rect_rect_i: get_proc!(b"GdipDrawImageRectRectI\0"),
            create_solid_fill: get_proc!(b"GdipCreateSolidFill\0"),
            delete_brush: get_proc!(b"GdipDeleteBrush\0"),
            create_pen1: get_proc!(b"GdipCreatePen1\0"),
            delete_pen: get_proc!(b"GdipDeletePen\0"),
            draw_line_i: get_proc!(b"GdipDrawLineI\0"),
            fill_ellipse_i: get_proc!(b"GdipFillEllipseI\0"),
            create_font_family_from_name: get_proc!(b"GdipCreateFontFamilyFromName\0"),
            delete_font_family: get_proc!(b"GdipDeleteFontFamily\0"),
            create_font: get_proc!(b"GdipCreateFont\0"),
            delete_font: get_proc!(b"GdipDeleteFont\0"),
            draw_string: get_proc!(b"GdipDrawString\0"),
            create_string_format: get_proc!(b"GdipCreateStringFormat\0"),
            set_string_format_align: get_proc!(b"GdipSetStringFormatAlign\0"),
            set_string_format_line_align: get_proc!(b"GdipSetStringFormatLineAlign\0"),
            delete_string_format: get_proc!(b"GdipDeleteStringFormat\0"),
            fill_rectangle_i: get_proc!(b"GdipFillRectangleI\0"),
            draw_rectangle_i: get_proc!(b"GdipDrawRectangleI\0"),
            draw_ellipse_i: get_proc!(b"GdipDrawEllipseI\0"),
            translate_world_transform: get_proc!(b"GdipTranslateWorldTransform\0"),
            rotate_world_transform: get_proc!(b"GdipRotateWorldTransform\0"),
            reset_world_transform: get_proc!(b"GdipResetWorldTransform\0"),
        })
    }
}

// ==============================================================================
// Visual Item State & Particle Physics
// ==============================================================================

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VisualMotionType {
    ScrollHorizontal, // Smooth horizontal scrolling across screen for vehicles / running animals
    FloatUpward,      // Gentle balloon/bubble floating upward with pendulum sway for letters/shapes
    PlayfulPet,       // Kinetic bouncing pet sprites
}

#[derive(Clone, Debug)]
pub struct SparkleParticle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub size: f32,
    pub color_argb: u32,
    pub spawn_time_ms: u64,
    pub lifetime_ms: u64,
}

#[derive(Clone)]
pub struct ActiveVisual {
    pub image_path: PathBuf,
    pub label: String,
    pub motion_type: VisualMotionType,
    pub start_x: f32,
    pub start_y: f32,
    pub current_x: f32,
    pub current_y: f32,
    pub target_size: f32,
    pub spawn_time_ms: u64,
    pub duration_ms: u64,
    pub is_pet_sprite: bool,
    pub vx: f32,
    pub vy: f32,
    pub sway_phase: f32,
    pub theme_color: (u8, u8, u8),
    pub particles: Vec<SparkleParticle>,
}

static OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);

pub struct OverlayManager {
    hwnd: HWND,
    gdi: GdiplusApi,
    gdiplus_module: *mut std::ffi::c_void,
    gdiplus_token: usize,
    screen_x: i32,
    screen_y: i32,
    pub screen_w: i32,
    pub screen_h: i32,
    mem_dc: HDC,
    dib_bmp: windows::Win32::Graphics::Gdi::HBITMAP,
    old_bmp: HGDIOBJ,
    _bits_ptr: *mut u8,
    active_visuals: Vec<ActiveVisual>,
    max_visuals: usize,
    image_cache: HashMap<PathBuf, *mut std::ffi::c_void>,
    timer_active: bool,
}

impl OverlayManager {
    pub fn new(max_visuals: usize) -> Option<Self> {
        let gdi_mod = unsafe { LoadLibraryW(windows::core::w!("gdiplus.dll").as_ptr()) };
        if gdi_mod.is_null() {
            return None;
        }

        let gdi = unsafe { GdiplusApi::load(gdi_mod)? };

        let mut gdiplus_token = 0;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: 0,
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        unsafe {
            if (gdi.startup)(&mut gdiplus_token, &input, std::ptr::null_mut()) != 0 {
                FreeLibrary(gdi_mod);
                return None;
            }
        }

        // Virtual desktop metrics spanning multiple monitors
        let screen_x = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let screen_y = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let screen_w = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
        let screen_h = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };

        let hinstance = HINSTANCE::default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(overlay_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: Default::default(),
            hCursor: Default::default(),
            hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR(OVERLAY_CLASS_NAME.as_ptr()),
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
                PCWSTR(OVERLAY_CLASS_NAME.as_ptr()),
                PCWSTR(OVERLAY_CLASS_NAME.as_ptr()),
                WS_POPUP,
                screen_x,
                screen_y,
                screen_w,
                screen_h,
                HWND::default(),
                None,
                hinstance,
                None,
            )
        };

        let hwnd = match hwnd {
            Ok(h) => h,
            Err(_) => {
                unsafe {
                    (gdi.shutdown)(gdiplus_token);
                    FreeLibrary(gdi_mod);
                }
                return None;
            }
        };

        OVERLAY_HWND.store(hwnd.0 as isize, Ordering::SeqCst);

        // Create 32-bit ARGB DIBSection for per-pixel alpha blending
        let (mem_dc, dib_bmp, old_bmp, bits_ptr) = unsafe {
            let screen_dc = GetDC(HWND::default());
            let mem_dc = CreateCompatibleDC(screen_dc);

            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = screen_w;
            bmi.bmiHeader.biHeight = -screen_h; // top-down DIB
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB.0;

            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(
                screen_dc,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                None,
                0,
            );
            let dib = dib.unwrap_or_default();
            let old_bmp = SelectObject(mem_dc, dib);
            let _ = ReleaseDC(HWND::default(), screen_dc);

            (mem_dc, dib, old_bmp, bits as *mut u8)
        };

        let mut manager = Self {
            hwnd,
            gdi,
            gdiplus_module: gdi_mod,
            gdiplus_token,
            screen_x,
            screen_y,
            screen_w,
            screen_h,
            mem_dc,
            dib_bmp,
            old_bmp,
            _bits_ptr: bits_ptr,
            active_visuals: Vec::with_capacity(max_visuals),
            max_visuals,
            image_cache: HashMap::new(),
            timer_active: false,
        };

        // Immediately initialize layered window to 100% transparent surface before showing
        // to prevent any uninitialized DWM desktop or accent color blink!
        manager.clear_layered_window();

        unsafe {
            let _ = SetWindowPos(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST,
                screen_x,
                screen_y,
                screen_w,
                screen_h,
                SWP_NOACTIVATE,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }

        Some(manager)
    }

    pub fn spawn_visual(
        &mut self,
        image_path: PathBuf,
        label: String,
        is_pet_mode: bool,
        now_ms: u64,
    ) {
        // Bulky hero card size: 520px - 650px (responsive to monitor height, commanding full screen presence)
        let hero_size = (self.screen_h as f32 * 0.48).clamp(520.0, 650.0);

        let lower_label = label.to_lowercase();
        let path_str = image_path.to_string_lossy().to_lowercase();

        let is_card = path_str.contains("phonics")
            || path_str.contains("fruits")
            || path_str.contains("vegetables")
            || path_str.contains("animals")
            || path_str.contains("body_parts")
            || path_str.contains("numbers")
            || path_str.contains("family")
            || lower_label.contains(" is for ");

        let is_vehicle_or_runner = !is_card && (
            lower_label.contains("train")
            || lower_label.contains("truck")
            || lower_label.contains("firetruck")
            || lower_label.contains("car")
            || lower_label.contains("airplane")
            || lower_label.contains("plane")
            || lower_label.contains("boat")
            || lower_label.contains("tugboat")
            || path_str.contains("vehicle")
        );

        let motion_type = if is_pet_mode {
            VisualMotionType::PlayfulPet
        } else if is_vehicle_or_runner {
            VisualMotionType::ScrollHorizontal
        } else {
            VisualMotionType::FloatUpward
        };

        let duration_ms = match motion_type {
            VisualMotionType::ScrollHorizontal => 3600,
            VisualMotionType::FloatUpward => 3000,
            VisualMotionType::PlayfulPet => 2600,
        };

        let sway_phase = (now_ms % 3141) as f32 / 1000.0;

        // Curated vibrant theme colors for glowing auras and sparkles
        let theme_colors: &[(u8, u8, u8)] = &[
            (255, 193, 7),   // Bright Warm Amber
            (255, 112, 67),  // Warm Coral
            (79, 195, 247),  // Sky Cyan
            (186, 104, 200), // Soft Lavender
            (129, 199, 132), // Mint Green
            (255, 138, 128), // Soft Rose
            (255, 213, 79),  // Golden Glow
        ];
        let theme_color = theme_colors[((now_ms / 150) as usize) % theme_colors.len()];

        let (start_x, start_y, vx, vy) = match motion_type {
            VisualMotionType::ScrollHorizontal => {
                let start_x = -hero_size * 0.45;
                let start_y = (self.screen_h as f32 * 0.28) + (((now_ms / 13) % 150) as f32);
                let vx = (self.screen_w as f32 + hero_size * 0.8) / (duration_ms as f32 / 1000.0);
                (start_x, start_y, vx, 0.0)
            }
            VisualMotionType::FloatUpward => {
                // Majestic center placement with subtle organic offset
                let center_x = self.screen_w as f32 * 0.5 + (((now_ms / 19) % 161) as f32 - 80.0);
                let start_x = center_x - hero_size * 0.5;
                let start_y = (self.screen_h as f32 * 0.40) - (hero_size * 0.45);
                (start_x, start_y, 0.0, -36.0)
            }
            VisualMotionType::PlayfulPet => {
                let rx = (now_ms % 997) as f32 / 997.0;
                let ry = ((now_ms / 17) % 997) as f32 / 997.0;
                let margin_x = hero_size + 60.0;
                let margin_y = hero_size + 60.0;
                let max_w = (self.screen_w as f32 - margin_x).max(100.0);
                let max_h = (self.screen_h as f32 - margin_y).max(100.0);
                let spawn_x = 60.0 + rx * (max_w - 60.0);
                let spawn_y = 60.0 + ry * (max_h - 60.0);
                let ang = rx * std::f32::consts::PI * 2.0;
                (spawn_x, spawn_y, ang.cos() * 2.2, ang.sin() * 2.2)
            }
        };

        let visual = ActiveVisual {
            image_path,
            label,
            motion_type,
            start_x,
            start_y,
            current_x: start_x,
            current_y: start_y,
            target_size: hero_size,
            spawn_time_ms: now_ms,
            duration_ms,
            is_pet_sprite: is_pet_mode,
            vx,
            vy,
            sway_phase,
            theme_color,
            particles: Vec::with_capacity(16),
        };

        // Pre-load the image into cache immediately so there is zero disk decode lag or blank frame
        let resolved = crate::assets::resolve_asset_path(&visual.image_path)
            .unwrap_or_else(|| visual.image_path.clone());
        let _ = self.get_or_load_image(&resolved);

        // Guarantee single bulky hero card on screen when not in pet mode
        if !is_pet_mode {
            self.active_visuals.clear();
        } else if self.active_visuals.len() >= self.max_visuals {
            self.active_visuals.remove(0);
        }
        self.active_visuals.push(visual);

        // Immediately render first frame so there is no 25ms timer lag or unpainted gap
        self.render_frame(now_ms, None);
        self.ensure_timer_started();
    }

    /// Check if any visual is currently showing on screen and has not yet vanished.
    pub fn has_active_visuals(&self, now_ms: u64) -> bool {
        self.active_visuals.iter().any(|v| {
            now_ms.saturating_sub(v.spawn_time_ms) < v.duration_ms
        })
    }

    fn ensure_timer_started(&mut self) {
        if !self.timer_active {
            unsafe {
                let _ = SetTimer(self.hwnd, TIMER_ANIMATION, 25, None);
            }
            self.timer_active = true;
        }
    }

    pub fn stop_timer(&mut self) {
        if self.timer_active {
            unsafe {
                let _ = KillTimer(self.hwnd, TIMER_ANIMATION);
            }
            self.timer_active = false;
        }
    }

    pub fn render_frame(&mut self, now_ms: u64, drawing_state: Option<&mut DrawingState>) {
        self.active_visuals.retain(|v| {
            now_ms.saturating_sub(v.spawn_time_ms) < v.duration_ms
        });

        let dt = 0.025f32;
        for v in self.active_visuals.iter_mut() {
            let elapsed_ms = now_ms.saturating_sub(v.spawn_time_ms);
            let elapsed_sec = elapsed_ms as f32 / 1000.0;
            let progress = (elapsed_ms as f32 / v.duration_ms as f32).clamp(0.0, 1.0);

            match v.motion_type {
                VisualMotionType::ScrollHorizontal => {
                    let total_dist = self.screen_w as f32 + v.target_size * 0.9;
                    v.current_x = v.start_x + progress * total_dist;
                    v.current_y = v.start_y + (elapsed_sec * 6.0).sin() * 22.0;
                }
                VisualMotionType::FloatUpward => {
                    v.current_y = v.start_y - elapsed_sec * 45.0;
                    v.current_x = v.start_x + (elapsed_sec * 3.2 + v.sway_phase).sin() * 35.0;
                }
                VisualMotionType::PlayfulPet => {
                    v.current_x += v.vx * (dt * 60.0);
                    v.current_y += v.vy * (dt * 60.0);

                    if v.current_x < 40.0 || v.current_x > self.screen_w as f32 - v.target_size - 40.0 {
                        v.vx = -v.vx;
                    }
                    if v.current_y < 40.0 || v.current_y > self.screen_h as f32 - v.target_size - 40.0 {
                        v.vy = -v.vy;
                    }
                }
            }

            // Update particles
            v.particles.retain(|p| now_ms.saturating_sub(p.spawn_time_ms) <= p.lifetime_ms);
            for p in &mut v.particles {
                p.x += p.vx * (dt * 60.0);
                p.y += p.vy * (dt * 60.0);
            }

            // Emit trailing sparkles
            if v.particles.len() < 12 && progress < 0.85 {
                let emit_x = match v.motion_type {
                    VisualMotionType::ScrollHorizontal => v.current_x + v.target_size * 0.15,
                    _ => v.current_x + v.target_size * 0.5 + ((now_ms % 71) as f32 - 35.0),
                };
                let emit_y = v.current_y + v.target_size * 0.65 + ((now_ms % 47) as f32 - 23.0);
                let (r, g, b) = v.theme_color;
                let argb = 0xEE000000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                let p_vx = match v.motion_type {
                    VisualMotionType::ScrollHorizontal => -1.2 - ((now_ms % 23) as f32 * 0.05),
                    _ => ((now_ms % 41) as f32 - 20.0) * 0.06,
                };
                let p_vy = 0.5 - ((now_ms % 31) as f32 * 0.04);
                v.particles.push(SparkleParticle {
                    x: emit_x,
                    y: emit_y,
                    vx: p_vx,
                    vy: p_vy,
                    size: 14.0 + ((now_ms % 12) as f32),
                    color_argb: argb,
                    spawn_time_ms: now_ms,
                    lifetime_ms: 750,
                });
            }
        }

        let drawing_active = if let Some(ds) = &drawing_state {
            ds.trail_ring.iter().any(|s| s.is_some())
                || ds.particles.iter().any(|p| p.is_some())
                || ds.shapes.iter().any(|sh| sh.is_some())
        } else {
            false
        };

        if self.active_visuals.is_empty() && !drawing_active {
            self.clear_layered_window();
            self.stop_timer();
            return;
        }

        unsafe {
            let mut graphics: *mut std::ffi::c_void = std::ptr::null_mut();
            if (self.gdi.create_from_hdc)(self.mem_dc, &mut graphics) != 0 || graphics.is_null() {
                return;
            }

            let _ = (self.gdi.set_smoothing_mode)(graphics, 2);
            let _ = (self.gdi.set_interpolation_mode)(graphics, 7);
            let _ = (self.gdi.graphics_clear)(graphics, 0);

            // 1. Draw Drawing Mode trails & particles
            if let Some(ds) = drawing_state {
                self.draw_drawing_mode(graphics, ds, now_ms);
            }

            // 2. Draw Active Visuals
            let visuals = self.active_visuals.clone();
            for v in &visuals {
                self.draw_visual_item(graphics, v, now_ms);
            }

            let _ = (self.gdi.delete_graphics)(graphics);

            // 3. Composite layered window to desktop
            self.push_layered_surface();
        }
    }

    unsafe fn draw_visual_item(
        &mut self,
        graphics: *mut std::ffi::c_void,
        item: &ActiveVisual,
        now_ms: u64,
    ) {
        let elapsed_ms = now_ms.saturating_sub(item.spawn_time_ms);
        let elapsed_sec = elapsed_ms as f32 / 1000.0;
        let progress = (elapsed_ms as f32 / item.duration_ms as f32).clamp(0.0, 1.0);

        // 1. Scale with juicy spring bounce on pop-in and organic breathing sway
        let scale = if elapsed_ms < 320 {
            let t = elapsed_ms as f32 / 320.0;
            // Damped spring overshoot: smooth, punchy, elastic pop-in
            let spring = (-(t * 4.2)).exp() * (-((1.0 - t) * std::f32::consts::PI * 2.5).cos()) * 0.35;
            (0.25 + 0.75 * t + spring).max(0.1)
        } else if progress > 0.78 {
            // Gentle scale dissipation on fade-out
            1.0 + (progress - 0.78) * 0.12
        } else {
            // Lively organic breathing oscillation (keeps visual alive and animated)
            let breathe = (elapsed_sec * 3.4 + item.sway_phase).sin() * 0.028;
            1.0 + breathe
        };

        // 2. Smooth cubic smoothstep alpha fade
        let alpha = if progress < 0.72 {
            (elapsed_ms as f32 / 160.0).clamp(0.0, 1.0)
        } else {
            let fade_t = ((progress - 0.72) / 0.28).clamp(0.0, 1.0);
            let smooth = 1.0 - (fade_t * fade_t * (3.0 - 2.0 * fade_t));
            smooth.powf(1.2)
        };

        if alpha <= 0.01 {
            return;
        }

        // 3. Playful gentle sway & tilt
        let rotation_deg = match item.motion_type {
            VisualMotionType::ScrollHorizontal => (elapsed_sec * 6.5).sin() * 3.5,
            VisualMotionType::FloatUpward => (elapsed_sec * 3.5 + item.sway_phase).sin() * 4.8,
            VisualMotionType::PlayfulPet => (elapsed_sec * 4.5).sin() * 3.8,
        };

        let current_size = item.target_size * scale;
        let cx = item.current_x + item.target_size * 0.5;
        let cy = item.current_y + item.target_size * 0.5;
        let dst_x = (cx - current_size * 0.5) as i32;
        let dst_y = (cy - current_size * 0.5) as i32;
        let dst_w = current_size as i32;
        let dst_h = current_size as i32;

        // 4. Draw sparkle particles trail
        self.draw_sparkle_particles(graphics, &item.particles, now_ms);

        // 5. Apply world rotation around center (cx, cy)
        let _ = (self.gdi.translate_world_transform)(graphics, cx, cy, 0);
        let _ = (self.gdi.rotate_world_transform)(graphics, rotation_deg, 0);
        let _ = (self.gdi.translate_world_transform)(graphics, -cx, -cy, 0);

        let path_str = item.image_path.to_string_lossy().to_lowercase();
        let is_card = path_str.contains("phonics")
            || path_str.contains("fruits")
            || path_str.contains("vegetables")
            || path_str.contains("animals")
            || path_str.contains("body_parts")
            || path_str.contains("numbers")
            || path_str.contains("family")
            || item.label.contains(" is for ");

        let (tr, tg, tb) = item.theme_color;

        // 6. Radiant Glow Halo / Drop Shadow
        if !is_card {
            // Standalone floating sprite: draw multi-ring vibrant glow aura
            let halo1_alpha = ((alpha * 45.0) as u32).min(255);
            let halo1_argb = (halo1_alpha << 24) | ((tr as u32) << 16) | ((tg as u32) << 8) | (tb as u32);
            let mut h1_brush: *mut std::ffi::c_void = std::ptr::null_mut();
            if (self.gdi.create_solid_fill)(halo1_argb, &mut h1_brush) == 0 {
                let pad1 = (current_size * 0.16) as i32;
                let _ = (self.gdi.fill_ellipse_i)(
                    graphics, h1_brush,
                    dst_x - pad1, dst_y - pad1, dst_w + pad1 * 2, dst_h + pad1 * 2,
                );
                let _ = (self.gdi.delete_brush)(h1_brush);
            }

            let halo2_alpha = ((alpha * 85.0) as u32).min(255);
            let halo2_argb = (halo2_alpha << 24) | ((tr as u32) << 16) | ((tg as u32) << 8) | (tb as u32);
            let mut h2_brush: *mut std::ffi::c_void = std::ptr::null_mut();
            if (self.gdi.create_solid_fill)(halo2_argb, &mut h2_brush) == 0 {
                let pad2 = (current_size * 0.08) as i32;
                let _ = (self.gdi.fill_ellipse_i)(
                    graphics, h2_brush,
                    dst_x - pad2, dst_y - pad2, dst_w + pad2 * 2, dst_h + pad2 * 2,
                );
                let _ = (self.gdi.delete_brush)(h2_brush);
            }

            // Inner frosted disc
            let disc_alpha = ((alpha * 235.0) as u32).min(255);
            let disc_argb = (disc_alpha << 24) | 0x00FFFFFF;
            let mut disc_brush: *mut std::ffi::c_void = std::ptr::null_mut();
            if (self.gdi.create_solid_fill)(disc_argb, &mut disc_brush) == 0 {
                let pad_inner = (current_size * 0.02) as i32;
                let _ = (self.gdi.fill_ellipse_i)(
                    graphics, disc_brush,
                    dst_x - pad_inner, dst_y - pad_inner, dst_w + pad_inner * 2, dst_h + pad_inner * 2,
                );
                let _ = (self.gdi.delete_brush)(disc_brush);
            }

            // Inner glowing border ring
            let border_alpha = ((alpha * 190.0) as u32).min(255);
            let border_argb = (border_alpha << 24) | ((tr as u32) << 16) | ((tg as u32) << 8) | (tb as u32);
            let mut border_pen: *mut std::ffi::c_void = std::ptr::null_mut();
            if (self.gdi.create_pen1)(border_argb, 5.0, 2, &mut border_pen) == 0 {
                let pad_inner = (current_size * 0.02) as i32;
                let _ = (self.gdi.draw_ellipse_i)(
                    graphics, border_pen,
                    dst_x - pad_inner, dst_y - pad_inner, dst_w + pad_inner * 2, dst_h + pad_inner * 2,
                );
                let _ = (self.gdi.delete_pen)(border_pen);
            }
        }

        // 7. Draw Hero Graphic (or Procedural Fallback)
        let resolved = crate::assets::resolve_asset_path(&item.image_path)
            .unwrap_or_else(|| item.image_path.clone());
        let img = self.get_or_load_image(&resolved);

        if let Some(image_ptr) = img {
            let mut img_w: u32 = 0;
            let mut img_h: u32 = 0;
            let _ = (self.gdi.get_image_width)(image_ptr, &mut img_w);
            let _ = (self.gdi.get_image_height)(image_ptr, &mut img_h);

            if img_w > 0 && img_h > 0 {
                let scale_fit = (dst_w as f32 / img_w as f32).min(dst_h as f32 / img_h as f32);
                let draw_w = (img_w as f32 * scale_fit) as i32;
                let draw_h = (img_h as f32 * scale_fit) as i32;
                let draw_x = dst_x + (dst_w - draw_w) / 2;
                let draw_y = dst_y + (dst_h - draw_h) / 2;

                let _ = (self.gdi.draw_image_rect_rect_i)(
                    graphics,
                    image_ptr,
                    draw_x, draw_y, draw_w, draw_h,
                    0, 0, img_w as i32, img_h as i32,
                    2,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
            }
        } else {
            // Procedural High-Fidelity Vector Fallback (Never leave screen blank!)
            self.draw_procedural_vector_fallback(graphics, &item.label, dst_x, dst_y, dst_w, dst_h, alpha, item.theme_color);
        }

        // Specular Gloss Highlight (Curved glass reflection across top for standalone sprites)
        if !is_card {
            let gloss_alpha = ((alpha * 75.0) as u32).min(255);
            let gloss_argb = (gloss_alpha << 24) | 0x00FFFFFF;
            let mut gloss_brush: *mut std::ffi::c_void = std::ptr::null_mut();
            if (self.gdi.create_solid_fill)(gloss_argb, &mut gloss_brush) == 0 {
                let gloss_x = dst_x + (current_size * 0.14) as i32;
                let gloss_y = dst_y + (current_size * 0.05) as i32;
                let gloss_w = (current_size * 0.72) as i32;
                let gloss_h = (current_size * 0.36) as i32;
                let _ = (self.gdi.fill_ellipse_i)(graphics, gloss_brush, gloss_x, gloss_y, gloss_w, gloss_h);
                let _ = (self.gdi.delete_brush)(gloss_brush);
            }
        }

        // Reset world transform before drawing label banner
        let _ = (self.gdi.reset_world_transform)(graphics);

        // 8. Draw Glassmorphism Banner Pill for label
        if !item.label.is_empty() {
            let banner_y = (cy + current_size * 0.44 + 12.0).min(self.screen_h as f32 - 75.0);
            self.draw_glass_label_pill(graphics, &item.label, cx, banner_y, alpha, item.theme_color);
        }
    }

    unsafe fn draw_glass_label_pill(
        &self,
        graphics: *mut std::ffi::c_void,
        text: &str,
        cx: f32,
        y: f32,
        alpha: f32,
        accent_color: (u8, u8, u8),
    ) {
        let pill_w = ((text.len() as f32 * 18.0) + 70.0).clamp(240.0, 580.0);
        let pill_h = 58.0f32;
        let pill_x = (cx - pill_w * 0.5) as i32;
        let pill_y = y as i32;

        // Dark glass background: #0F172A at 88% alpha
        let bg_alpha = ((alpha * 220.0) as u32).min(255);
        let bg_argb = (bg_alpha << 24) | 0x000F172A;
        let mut bg_brush: *mut std::ffi::c_void = std::ptr::null_mut();
        if (self.gdi.create_solid_fill)(bg_argb, &mut bg_brush) == 0 {
            let _ = (self.gdi.fill_rectangle_i)(graphics, bg_brush, pill_x, pill_y, pill_w as i32, pill_h as i32);
            let _ = (self.gdi.delete_brush)(bg_brush);
        }

        // Accent border outline: 2.5px
        let (ar, ag, ab) = accent_color;
        let border_alpha = ((alpha * 200.0) as u32).min(255);
        let border_argb = (border_alpha << 24) | ((ar as u32) << 16) | ((ag as u32) << 8) | (ab as u32);
        let mut border_pen: *mut std::ffi::c_void = std::ptr::null_mut();
        if (self.gdi.create_pen1)(border_argb, 2.5, 2, &mut border_pen) == 0 {
            let _ = (self.gdi.draw_rectangle_i)(graphics, border_pen, pill_x, pill_y, pill_w as i32, pill_h as i32);
            let _ = (self.gdi.delete_pen)(border_pen);
        }

        // Bold Segoe UI Typography: 26pt bold centered
        let wide_str: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let font_family_name = windows::core::w!("Segoe UI");
        let mut font_family: *mut std::ffi::c_void = std::ptr::null_mut();
        if (self.gdi.create_font_family_from_name)(font_family_name.as_ptr(), std::ptr::null_mut(), &mut font_family) != 0 {
            return;
        }

        let mut font: *mut std::ffi::c_void = std::ptr::null_mut();
        // 26pt, Bold = 1, UnitPixel = 2
        if (self.gdi.create_font)(font_family, 26.0, 1, 2, &mut font) != 0 {
            let _ = (self.gdi.delete_font_family)(font_family);
            return;
        }

        let mut str_format: *mut std::ffi::c_void = std::ptr::null_mut();
        let _ = (self.gdi.create_string_format)(0, 0, &mut str_format);
        let _ = (self.gdi.set_string_format_align)(str_format, 1); // Center horizontal
        let _ = (self.gdi.set_string_format_line_align)(str_format, 1); // Center vertical

        // Shadow text
        let shadow_alpha = ((alpha * 160.0) as u32).min(255);
        let shadow_argb = (shadow_alpha << 24) | 0x00000000;
        let mut shadow_brush: *mut std::ffi::c_void = std::ptr::null_mut();
        if (self.gdi.create_solid_fill)(shadow_argb, &mut shadow_brush) == 0 {
            let shadow_layout = GdipRectF {
                x: pill_x as f32 + 2.0,
                y: pill_y as f32 + 2.0,
                width: pill_w,
                height: pill_h,
            };
            let _ = (self.gdi.draw_string)(
                graphics,
                wide_str.as_ptr(),
                (wide_str.len() - 1) as i32,
                font,
                &shadow_layout,
                str_format,
                shadow_brush,
            );
            let _ = (self.gdi.delete_brush)(shadow_brush);
        }

        // Crisp white text
        let text_alpha = ((alpha * 255.0) as u32).min(255);
        let text_argb = (text_alpha << 24) | 0x00FFFFFF;
        let mut text_brush: *mut std::ffi::c_void = std::ptr::null_mut();
        if (self.gdi.create_solid_fill)(text_argb, &mut text_brush) == 0 {
            let text_layout = GdipRectF {
                x: pill_x as f32,
                y: pill_y as f32,
                width: pill_w,
                height: pill_h,
            };
            let _ = (self.gdi.draw_string)(
                graphics,
                wide_str.as_ptr(),
                (wide_str.len() - 1) as i32,
                font,
                &text_layout,
                str_format,
                text_brush,
            );
            let _ = (self.gdi.delete_brush)(text_brush);
        }

        let _ = (self.gdi.delete_string_format)(str_format);
        let _ = (self.gdi.delete_font)(font);
        let _ = (self.gdi.delete_font_family)(font_family);
    }

    unsafe fn draw_procedural_vector_fallback(
        &self,
        graphics: *mut std::ffi::c_void,
        label: &str,
        dst_x: i32,
        dst_y: i32,
        dst_w: i32,
        dst_h: i32,
        alpha: f32,
        accent_color: (u8, u8, u8),
    ) {
        let display_char = label.chars().find(|c| c.is_ascii_alphanumeric()).unwrap_or('⭐');
        let wide_str: Vec<u16> = vec![display_char as u16, 0];

        let font_family_name = windows::core::w!("Arial Black");
        let mut font_family: *mut std::ffi::c_void = std::ptr::null_mut();
        if (self.gdi.create_font_family_from_name)(font_family_name.as_ptr(), std::ptr::null_mut(), &mut font_family) != 0 {
            return;
        }

        let mut font: *mut std::ffi::c_void = std::ptr::null_mut();
        let font_size = dst_w as f32 * 0.45;
        if (self.gdi.create_font)(font_family, font_size, 1, 2, &mut font) != 0 {
            let _ = (self.gdi.delete_font_family)(font_family);
            return;
        }

        let mut str_format: *mut std::ffi::c_void = std::ptr::null_mut();
        let _ = (self.gdi.create_string_format)(0, 0, &mut str_format);
        let _ = (self.gdi.set_string_format_align)(str_format, 1);
        let _ = (self.gdi.set_string_format_line_align)(str_format, 1);

        let layout = GdipRectF {
            x: dst_x as f32,
            y: dst_y as f32,
            width: dst_w as f32,
            height: dst_h as f32,
        };

        // 3D Drop shadow
        let s_alpha = ((alpha * 120.0) as u32).min(255);
        let s_argb = (s_alpha << 24) | 0x00000000;
        let mut s_brush: *mut std::ffi::c_void = std::ptr::null_mut();
        if (self.gdi.create_solid_fill)(s_argb, &mut s_brush) == 0 {
            let s_layout = GdipRectF {
                x: layout.x + 8.0,
                y: layout.y + 8.0,
                width: layout.width,
                height: layout.height,
            };
            let _ = (self.gdi.draw_string)(graphics, wide_str.as_ptr(), 1, font, &s_layout, str_format, s_brush);
            let _ = (self.gdi.delete_brush)(s_brush);
        }

        // Vibrant colored letter
        let (r, g, b) = accent_color;
        let t_alpha = ((alpha * 255.0) as u32).min(255);
        let t_argb = (t_alpha << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
        let mut t_brush: *mut std::ffi::c_void = std::ptr::null_mut();
        if (self.gdi.create_solid_fill)(t_argb, &mut t_brush) == 0 {
            let _ = (self.gdi.draw_string)(graphics, wide_str.as_ptr(), 1, font, &layout, str_format, t_brush);
            let _ = (self.gdi.delete_brush)(t_brush);
        }

        let _ = (self.gdi.delete_string_format)(str_format);
        let _ = (self.gdi.delete_font)(font);
        let _ = (self.gdi.delete_font_family)(font_family);
    }

    unsafe fn draw_sparkle_particles(
        &self,
        graphics: *mut std::ffi::c_void,
        particles: &[SparkleParticle],
        now_ms: u64,
    ) {
        for p in particles {
            let elapsed = now_ms.saturating_sub(p.spawn_time_ms) as f32;
            let life_ratio = (elapsed / p.lifetime_ms as f32).clamp(0.0, 1.0);
            let alpha = (1.0 - life_ratio).powf(1.2);
            let current_size = (p.size * (1.0 - life_ratio * 0.4)).max(2.0);

            let orig_argb = p.color_argb;
            let orig_a = (orig_argb >> 24) as f32 / 255.0;
            let p_alpha = ((alpha * orig_a * 255.0) as u32).min(255);
            let argb = (p_alpha << 24) | (orig_argb & 0x00FFFFFF);

            let mut brush: *mut std::ffi::c_void = std::ptr::null_mut();
            if (self.gdi.create_solid_fill)(argb, &mut brush) == 0 {
                let sz = current_size as i32;
                let _ = (self.gdi.fill_ellipse_i)(
                    graphics,
                    brush,
                    p.x as i32 - sz / 2,
                    p.y as i32 - sz / 2,
                    sz,
                    sz,
                );
                let _ = (self.gdi.delete_brush)(brush);
            }

            // Inner bright white specular sparkle center (glittering diamond shine)
            let white_alpha = ((alpha * 240.0) as u32).min(255);
            let white_argb = (white_alpha << 24) | 0x00FFFFFF;
            let mut white_brush: *mut std::ffi::c_void = std::ptr::null_mut();
            if (self.gdi.create_solid_fill)(white_argb, &mut white_brush) == 0 {
                let inner_sz = (current_size * 0.42).max(2.0) as i32;
                let _ = (self.gdi.fill_ellipse_i)(
                    graphics,
                    white_brush,
                    p.x as i32 - inner_sz / 2,
                    p.y as i32 - inner_sz / 2,
                    inner_sz,
                    inner_sz,
                );
                let _ = (self.gdi.delete_brush)(white_brush);
            }
        }
    }

    unsafe fn draw_drawing_mode(
        &self,
        graphics: *mut std::ffi::c_void,
        ds: &DrawingState,
        now_ms: u64,
    ) {
        for slot in &ds.trail_ring {
            if let Some(seg) = slot {
                let elapsed = now_ms.saturating_sub(seg.spawn_time_ms) as f32;
                let alpha = (1.0 - (elapsed / seg.lifetime_ms as f32)).clamp(0.0, 1.0);
                let (r, g, b) = seg.color_rgb;
                let argb = ((alpha * 255.0) as u32) << 24 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);

                let mut pen: *mut std::ffi::c_void = std::ptr::null_mut();
                if (self.gdi.create_pen1)(argb, seg.width, 2, &mut pen) == 0 {
                    let _ = (self.gdi.draw_line_i)(
                        graphics,
                        pen,
                        seg.x1 as i32, seg.y1 as i32,
                        seg.x2 as i32, seg.y2 as i32,
                    );
                    let _ = (self.gdi.delete_pen)(pen);
                }
            }
        }

        for slot in &ds.particles {
            if let Some(p) = slot {
                let elapsed = now_ms.saturating_sub(p.spawn_time_ms) as f32;
                let alpha = (1.0 - (elapsed / p.lifetime_ms as f32)).clamp(0.0, 1.0);
                let (r, g, b) = p.color_rgb;
                let argb = ((alpha * 255.0) as u32) << 24 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);

                let mut brush: *mut std::ffi::c_void = std::ptr::null_mut();
                if (self.gdi.create_solid_fill)(argb, &mut brush) == 0 {
                    let sz = (p.size * alpha) as i32;
                    let _ = (self.gdi.fill_ellipse_i)(graphics, brush, p.x as i32 - sz / 2, p.y as i32 - sz / 2, sz, sz);
                    let _ = (self.gdi.delete_brush)(brush);
                }
            }
        }

        let (br, bg, bb) = crate::drawing::RAINBOW_PALETTE[ds.color_idx % crate::drawing::RAINBOW_PALETTE.len()];
        let cursor_color = 0xEE000000 | ((br as u32) << 16) | ((bg as u32) << 8) | (bb as u32);
        let mut c_brush: *mut std::ffi::c_void = std::ptr::null_mut();
        if (self.gdi.create_solid_fill)(cursor_color, &mut c_brush) == 0 {
            let _ = (self.gdi.fill_ellipse_i)(graphics, c_brush, ds.brush_x as i32 - 12, ds.brush_y as i32 - 12, 24, 24);
            let _ = (self.gdi.delete_brush)(c_brush);
        }
    }

    fn get_or_load_image(&mut self, path: &Path) -> Option<*mut std::ffi::c_void> {
        if let Some(&ptr) = self.image_cache.get(path) {
            return Some(ptr);
        }

        let resolved_path = crate::assets::resolve_asset_path(path)
            .unwrap_or_else(|| path.to_path_buf());

        if let Some(&ptr) = self.image_cache.get(&resolved_path) {
            return Some(ptr);
        }

        if !resolved_path.exists() {
            return None;
        }

        let wide: Vec<u16> = resolved_path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        let mut img: *mut std::ffi::c_void = std::ptr::null_mut();
        unsafe {
            if (self.gdi.create_bitmap_from_file)(wide.as_ptr(), &mut img) == 0 && !img.is_null() {
                self.image_cache.insert(path.to_path_buf(), img);
                self.image_cache.insert(resolved_path, img);
                Some(img)
            } else {
                None
            }
        }
    }

    unsafe fn push_layered_surface(&self) {
        let mut pt_dst = POINT { x: self.screen_x, y: self.screen_y };
        let mut size = SIZE { cx: self.screen_w, cy: self.screen_h };
        let mut pt_src = POINT { x: 0, y: 0 };

        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA,
        };

        let _ = UpdateLayeredWindow(
            self.hwnd,
            HDC::default(),
            Some(&mut pt_dst),
            Some(&mut size),
            self.mem_dc,
            Some(&mut pt_src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
    }

    pub fn clear_layered_window(&mut self) {
        unsafe {
            let mut graphics: *mut std::ffi::c_void = std::ptr::null_mut();
            if (self.gdi.create_from_hdc)(self.mem_dc, &mut graphics) == 0 {
                let _ = (self.gdi.graphics_clear)(graphics, 0);
                let _ = (self.gdi.delete_graphics)(graphics);
                self.push_layered_surface();
            }
        }
    }

    pub fn unload_images(&mut self) {
        for (_, ptr) in self.image_cache.drain() {
            unsafe {
                let _ = (self.gdi.dispose_image)(ptr);
            }
        }
    }
}

impl Drop for OverlayManager {
    fn drop(&mut self) {
        self.stop_timer();
        self.unload_images();

        OVERLAY_HWND.store(0, Ordering::SeqCst);

        unsafe {
            if !self.mem_dc.0.is_null() {
                let _ = SelectObject(self.mem_dc, self.old_bmp);
                let _ = DeleteDC(self.mem_dc);
            }
            if !self.dib_bmp.0.is_null() {
                let _ = DeleteObject(self.dib_bmp);
            }
            if !self.hwnd.0.is_null() {
                let _ = DestroyWindow(self.hwnd);
            }
            if self.gdiplus_token != 0 {
                (self.gdi.shutdown)(self.gdiplus_token);
            }
            if !self.gdiplus_module.is_null() {
                FreeLibrary(self.gdiplus_module);
            }
        }
    }
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => {
            if wparam.0 == TIMER_ANIMATION {
                let main_hwnd = crate::hooks::get_message_hwnd();
                if !main_hwnd.0.is_null() {
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        main_hwnd,
                        crate::hooks::WM_APP_ANIMATION_TICK,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
