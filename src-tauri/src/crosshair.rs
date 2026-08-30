//! Always-on-top crosshair overlay.
//!
//! Deliberately *not* a second WebView: this is a plain Win32 layered window
//! with a software-rasterised ARGB bitmap pushed through UpdateLayeredWindow.
//! That costs about a megabyte and no compositor work when idle, where a second
//! WebView2 instance would cost 50-80 MB and an extra render process.
//!
//! Capture behaviour (the part that matters for streaming):
//!   * default  - WDA_NONE, so OBS display-capture / window-capture and any
//!     capture card see the crosshair exactly like your monitor does.
//!   * optional - WDA_EXCLUDEFROMCAPTURE, so it stays on your monitor but is
//!     stripped from every capture path, for people who do not want it on VODs.
//! Either way it is drawn by the desktop compositor, so it survives borderless
//! and windowed fullscreen. Exclusive fullscreen bypasses the compositor and
//! hides every overlay; the Settings tab says so.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Crosshair {
    pub arms: bool,
    /// false = "T" style, the top arm is dropped
    pub top_arm: bool,
    pub dot: bool,
    pub circle: bool,

    /// arm length in physical pixels
    pub size: f32,
    pub thickness: f32,
    /// distance from centre to the inner end of each arm
    pub gap: f32,
    pub dot_size: f32,
    pub circle_radius: f32,
    pub circle_thickness: f32,

    pub color: [u8; 3],
    /// 0..1
    pub opacity: f32,
    pub outline: bool,
    pub outline_thickness: f32,
    pub outline_color: [u8; 3],
    pub outline_opacity: f32,

    pub offset_x: f32,
    pub offset_y: f32,
    /// -1 = primary display, otherwise an index into monitors()
    pub monitor: i32,
    /// true = visible to OBS / capture cards, false = excluded from capture
    pub visible_to_capture: bool,
}

impl Crosshair {
    pub const fn new() -> Self {
        Self {
            arms: true,
            top_arm: true,
            dot: true,
            circle: false,
            size: 7.0,
            thickness: 2.0,
            gap: 4.0,
            dot_size: 2.0,
            circle_radius: 14.0,
            circle_thickness: 2.0,
            color: [0, 255, 140],
            opacity: 1.0,
            outline: true,
            outline_thickness: 1.0,
            outline_color: [0, 0, 0],
            outline_opacity: 0.65,
            offset_x: 0.0,
            offset_y: 0.0,
            monitor: -1,
            visible_to_capture: true,
        }
    }
}

impl Default for Crosshair {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------- rasteriser

#[derive(Clone, Copy)]
enum Prim {
    Rect { cx: f32, cy: f32, hw: f32, hh: f32 },
    Ring { cx: f32, cy: f32, r: f32, hw: f32 },
    Disc { cx: f32, cy: f32, r: f32 },
}

impl Prim {
    fn contains(&self, x: f32, y: f32) -> bool {
        match *self {
            Prim::Rect { cx, cy, hw, hh } => (x - cx).abs() <= hw && (y - cy).abs() <= hh,
            Prim::Ring { cx, cy, r, hw } => {
                let d = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
                (d - r).abs() <= hw
            }
            Prim::Disc { cx, cy, r } => (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r,
        }
    }

    fn grow(&self, o: f32) -> Prim {
        match *self {
            Prim::Rect { cx, cy, hw, hh } => Prim::Rect { cx, cy, hw: hw + o, hh: hh + o },
            Prim::Ring { cx, cy, r, hw } => Prim::Ring { cx, cy, r, hw: hw + o },
            Prim::Disc { cx, cy, r } => Prim::Disc { cx, cy, r: r + o },
        }
    }

    fn reach(&self) -> f32 {
        match *self {
            Prim::Rect { cx, cy, hw, hh } => (cx.abs() + hw).max(cy.abs() + hh),
            Prim::Ring { r, hw, .. } => r + hw,
            Prim::Disc { r, .. } => r,
        }
    }
}

fn shape(c: &Crosshair) -> Vec<Prim> {
    let mut prims = Vec::with_capacity(6);
    if c.arms && c.size > 0.0 && c.thickness > 0.0 {
        let half_t = c.thickness / 2.0;
        let half_len = c.size / 2.0;
        let centre = c.gap + half_len;
        prims.push(Prim::Rect { cx: centre, cy: 0.0, hw: half_len, hh: half_t });
        prims.push(Prim::Rect { cx: -centre, cy: 0.0, hw: half_len, hh: half_t });
        prims.push(Prim::Rect { cx: 0.0, cy: centre, hw: half_t, hh: half_len });
        if c.top_arm {
            prims.push(Prim::Rect { cx: 0.0, cy: -centre, hw: half_t, hh: half_len });
        }
    }
    if c.dot && c.dot_size > 0.0 {
        prims.push(Prim::Disc { cx: 0.0, cy: 0.0, r: c.dot_size / 2.0 });
    }
    if c.circle && c.circle_radius > 0.0 && c.circle_thickness > 0.0 {
        prims.push(Prim::Ring {
            cx: 0.0,
            cy: 0.0,
            r: c.circle_radius,
            hw: c.circle_thickness / 2.0,
        });
    }
    prims
}

const SUB: u32 = 4; // 4x4 supersampling -> cheap antialiasing

/// Render the crosshair into a premultiplied BGRA buffer.
/// Returns (pixels, side) where the buffer is side * side.
pub fn rasterize(c: &Crosshair) -> (Vec<u32>, u32) {
    let prims = shape(c);
    let outline_w = if c.outline { c.outline_thickness.max(0.0) } else { 0.0 };
    let reach = prims.iter().fold(0.0f32, |m, p| m.max(p.reach())) + outline_w;
    let side = (((reach.ceil() as i32 + 2) * 2).clamp(8, 1024)) as u32;

    let mut buf = vec![0u32; (side * side) as usize];
    if prims.is_empty() {
        return (buf, side);
    }

    let grown: Vec<Prim> = if outline_w > 0.0 {
        prims.iter().map(|p| p.grow(outline_w)).collect()
    } else {
        Vec::new()
    };

    let centre = side as f32 / 2.0;
    let step = 1.0 / SUB as f32;
    let total = (SUB * SUB) as f32;
    let fill_a = c.opacity.clamp(0.0, 1.0);
    let out_a = c.outline_opacity.clamp(0.0, 1.0);

    for py in 0..side {
        for px in 0..side {
            let mut fill_hits = 0u32;
            let mut out_hits = 0u32;
            for sy in 0..SUB {
                let y = py as f32 + (sy as f32 + 0.5) * step - centre;
                for sx in 0..SUB {
                    let x = px as f32 + (sx as f32 + 0.5) * step - centre;
                    if prims.iter().any(|p| p.contains(x, y)) {
                        fill_hits += 1;
                        out_hits += 1;
                    } else if !grown.is_empty() && grown.iter().any(|p| p.contains(x, y)) {
                        out_hits += 1;
                    }
                }
            }
            if out_hits == 0 {
                continue;
            }
            let a_fill = fill_hits as f32 / total * fill_a;
            let a_out = out_hits as f32 / total * out_a;
            // fill composited over outline
            let alpha = a_fill + a_out * (1.0 - a_fill);
            if alpha <= 0.0006 {
                continue;
            }
            let mut rgb = [0f32; 3];
            for i in 0..3 {
                let f = c.color[i] as f32 / 255.0;
                let o = c.outline_color[i] as f32 / 255.0;
                // left premultiplied by coverage, which is what ULW_ALPHA wants
                rgb[i] = f * a_fill + o * a_out * (1.0 - a_fill);
            }
            let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
            buf[(py * side + px) as usize] =
                (to8(alpha) << 24) | (to8(rgb[0]) << 16) | (to8(rgb[1]) << 8) | to8(rgb[2]);
        }
    }
    (buf, side)
}

// ------------------------------------------------------------------ monitors

#[derive(Clone, Debug, Serialize)]
pub struct MonitorInfo {
    pub index: i32,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub primary: bool,
}

// -------------------------------------------------------------- shared state

static STATE: Mutex<Crosshair> = Mutex::new(Crosshair::new());
static ENABLED: AtomicBool = AtomicBool::new(false);
static HWND_SLOT: AtomicUsize = AtomicUsize::new(0);
static THREAD_UP: AtomicBool = AtomicBool::new(false);

pub fn config() -> Crosshair {
    *STATE.lock().unwrap()
}

pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set_config(c: Crosshair) {
    *STATE.lock().unwrap() = c;
    platform::wake(platform::MSG_UPDATE);
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    if on {
        platform::ensure_thread();
    }
    platform::wake(platform::MSG_VISIBILITY);
}

pub fn shutdown() {
    ENABLED.store(false, Ordering::Relaxed);
    platform::wake(platform::MSG_VISIBILITY);
}

pub fn monitors() -> Vec<MonitorInfo> {
    platform::monitors()
}

// ------------------------------------------------------------------ platform

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC,
        GetMonitorInfoW, ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HDC, HMONITOR, MONITORINFO,
        MONITORINFOEXW,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PostMessageW,
        RegisterClassW, SetTimer, SetWindowDisplayAffinity, SetWindowPos, ShowWindow,
        TranslateMessage, UpdateLayeredWindow, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_APP, WM_DISPLAYCHANGE, WM_TIMER, WNDCLASSW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        WS_POPUP,
    };

    pub const MSG_UPDATE: u32 = WM_APP + 1;
    pub const MSG_VISIBILITY: u32 = WM_APP + 2;

    const HWND_TOPMOST_PTR: HWND = -1isize as HWND;
    const WDA_NONE: u32 = 0x0000_0000;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
    const MONITORINFOF_PRIMARY: u32 = 1;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn wake(msg: u32) {
        let hwnd = HWND_SLOT.load(Ordering::Relaxed);
        if hwnd != 0 {
            unsafe {
                PostMessageW(hwnd as HWND, msg, 0, 0);
            }
        }
    }

    unsafe extern "system" fn monitor_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = &mut *(data as *mut Vec<MonitorInfo>);
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut info as *mut _ as *mut MONITORINFO) != 0 {
            let r = info.monitorInfo.rcMonitor;
            let name = String::from_utf16_lossy(&info.szDevice)
                .trim_end_matches(char::from(0))
                .to_string();
            list.push(MonitorInfo {
                index: list.len() as i32,
                name,
                x: r.left,
                y: r.top,
                width: r.right - r.left,
                height: r.bottom - r.top,
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        1
    }

    pub fn monitors() -> Vec<MonitorInfo> {
        let mut list: Vec<MonitorInfo> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                null_mut(),
                null(),
                Some(monitor_cb),
                &mut list as *mut _ as LPARAM,
            );
        }
        list
    }

    /// Centre of the display the crosshair belongs on, in virtual-screen pixels.
    fn target_centre(cfg: &Crosshair) -> (i32, i32) {
        let all = monitors();
        let chosen = if cfg.monitor >= 0 {
            all.get(cfg.monitor as usize)
        } else {
            all.iter().find(|m| m.primary).or_else(|| all.first())
        };
        match chosen {
            Some(m) => (m.x + m.width / 2, m.y + m.height / 2),
            None => (0, 0),
        }
    }

    unsafe fn redraw(hwnd: HWND) {
        let cfg = super::config();
        let (pixels, side) = super::rasterize(&cfg);
        let side_i = side as i32;

        let (cx, cy) = target_centre(&cfg);
        let left = cx - side_i / 2 + cfg.offset_x.round() as i32;
        let top = cy - side_i / 2 + cfg.offset_y.round() as i32;

        let screen_dc = GetDC(null_mut());
        let mem_dc = CreateCompatibleDC(screen_dc);

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = side_i;
        bmi.bmiHeader.biHeight = -side_i; // top-down rows
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bits: *mut c_void = null_mut();
        let bitmap = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            DeleteDC(mem_dc);
            ReleaseDC(null_mut(), screen_dc);
            return;
        }
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u32, pixels.len());
        let old = SelectObject(mem_dc, bitmap);

        let mut dst = POINT { x: left, y: top };
        let mut size = SIZE { cx: side_i, cy: side_i };
        let mut src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };

        UpdateLayeredWindow(
            hwnd, screen_dc, &mut dst, &mut size, mem_dc, &mut src, 0, &blend, ULW_ALPHA,
        );

        SetWindowDisplayAffinity(
            hwnd,
            if cfg.visible_to_capture { WDA_NONE } else { WDA_EXCLUDEFROMCAPTURE },
        );

        SelectObject(mem_dc, old);
        DeleteObject(bitmap);
        DeleteDC(mem_dc);
        ReleaseDC(null_mut(), screen_dc);
    }

    unsafe fn apply_visibility(hwnd: HWND) {
        if ENABLED.load(Ordering::Relaxed) {
            redraw(hwnd);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST_PTR,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        } else {
            ShowWindow(hwnd, SW_HIDE);
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            MSG_UPDATE => {
                if ENABLED.load(Ordering::Relaxed) {
                    redraw(hwnd);
                }
                0
            }
            MSG_VISIBILITY => {
                apply_visibility(hwnd);
                0
            }
            WM_DISPLAYCHANGE => {
                if ENABLED.load(Ordering::Relaxed) {
                    redraw(hwnd);
                }
                0
            }
            // Games and launchers steal the topmost slot; take it back cheaply.
            WM_TIMER => {
                if ENABLED.load(Ordering::Relaxed) {
                    SetWindowPos(
                        hwnd,
                        HWND_TOPMOST_PTR,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }

    pub fn ensure_thread() {
        if THREAD_UP.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(|| unsafe {
            let class = wide("GameToolCrosshairOverlay");
            let title = wide("GameTool");
            let hinstance = GetModuleHandleW(null());
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(wndproc);
            wc.hInstance = hinstance;
            wc.lpszClassName = class.as_ptr();
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                64,
                64,
                null_mut(),
                null_mut(),
                hinstance,
                null_mut(),
            );
            if hwnd.is_null() {
                THREAD_UP.store(false, Ordering::SeqCst);
                return;
            }
            HWND_SLOT.store(hwnd as usize, Ordering::Relaxed);
            SetTimer(hwnd, 1, 1000, None);
            apply_visibility(hwnd);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }
}

#[cfg(not(windows))]
mod platform {
    use super::MonitorInfo;
    pub const MSG_UPDATE: u32 = 0;
    pub const MSG_VISIBILITY: u32 = 1;
    pub fn wake(_msg: u32) {}
    pub fn ensure_thread() {}
    pub fn monitors() -> Vec<MonitorInfo> {
        Vec::new()
    }
}
