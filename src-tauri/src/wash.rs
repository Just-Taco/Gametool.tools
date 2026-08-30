//! Screen wash: a real, click-through, always-on-top window filled with a flat
//! colour at a chosen alpha, stretched over every display.
//!
//! Why this exists alongside the colour matrix in `color.rs`: the matrix is a
//! *post-composition* effect. Screenshots and OBS display capture see it, but
//! Discord's screen share reads the desktop before that pass and does not. A
//! window, on the other hand, is part of the composition itself, so every
//! capture path that shows your other apps also shows this.
//!
//! The trade is honest and worth stating plainly: alpha blending computes
//!     out = screen * (1 - a) + colour * a
//! which is a convex blend toward one colour. It can add a cast, warm or cool
//! the picture, and darken or lighten it. It can only ever pull channels
//! *together*, so it cannot raise saturation or contrast - no stack of
//! overlays can, because the coefficient on `screen` is never above 1.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// Packed 0x00RRGGBB, so colour and strength can be read without a lock.
static COLOR: AtomicU32 = AtomicU32::new(0x00FF_FFFF);
/// 0..255
static ALPHA: AtomicU32 = AtomicU32::new(0);
static HWND_SLOT: AtomicUsize = AtomicUsize::new(0);
static THREAD_UP: AtomicBool = AtomicBool::new(false);

/// `strength` is 0..1; anything at or below zero takes the wash off screen.
pub fn set(color: [u8; 3], strength: f32) {
    let packed =
        ((color[0] as u32) << 16) | ((color[1] as u32) << 8) | color[2] as u32;
    COLOR.store(packed, Ordering::Relaxed);
    ALPHA.store(
        (strength.clamp(0.0, 0.95) * 255.0).round() as u32,
        Ordering::Relaxed,
    );
    if strength > 0.0 {
        platform::ensure_thread();
    }
    platform::wake();
}

pub fn shutdown() {
    ALPHA.store(0, Ordering::Relaxed);
    platform::wake();
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect,
        PAINTSTRUCT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetSystemMetrics,
        PostMessageW, RegisterClassW, SetLayeredWindowAttributes, SetWindowPos,
        ShowWindow, TranslateMessage, LWA_ALPHA, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
        SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, WM_APP,
        WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_EX_TRANSPARENT, WS_POPUP,
    };

    const MSG_UPDATE: u32 = WM_APP + 1;
    const HWND_TOPMOST_PTR: HWND = -1isize as HWND;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn wake() {
        let hwnd = HWND_SLOT.load(Ordering::Relaxed);
        if hwnd != 0 {
            unsafe {
                PostMessageW(hwnd as HWND, MSG_UPDATE, 0, 0);
            }
        }
    }

    unsafe fn refresh(hwnd: HWND) {
        let alpha = ALPHA.load(Ordering::Relaxed);
        if alpha == 0 {
            ShowWindow(hwnd, SW_HIDE);
            return;
        }
        // Cover the whole virtual desktop, so multi-monitor is one window.
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        SetWindowPos(hwnd, HWND_TOPMOST_PTR, x, y, w, h, SWP_NOACTIVATE);
        SetLayeredWindowAttributes(hwnd, 0, alpha as u8, LWA_ALPHA);
        InvalidateRect(hwnd, null(), 1);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            MSG_UPDATE => {
                refresh(hwnd);
                0
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let packed = COLOR.load(Ordering::Relaxed);
                // GDI wants 0x00BBGGRR, our packed value is 0x00RRGGBB.
                let bgr = ((packed & 0xFF) << 16) | (packed & 0xFF00) | ((packed >> 16) & 0xFF);
                let brush = CreateSolidBrush(bgr as COLORREF);
                let mut rect: RECT = std::mem::zeroed();
                rect.right = GetSystemMetrics(SM_CXVIRTUALSCREEN);
                rect.bottom = GetSystemMetrics(SM_CYVIRTUALSCREEN);
                FillRect(hdc, &rect, brush);
                DeleteObject(brush as _);
                EndPaint(hwnd, &ps);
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
            let class = wide("GameToolScreenWash");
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
                16,
                16,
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
            refresh(hwnd);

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
    pub fn wake() {}
    pub fn ensure_thread() {}
}
