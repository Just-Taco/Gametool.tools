//! Screen colour pipeline. Three stages, and which capture paths see each one
//! is the entire point:
//!
//!   1. **Colour matrix**, via the Windows Magnification API's full-screen
//!      colour effect. Saturation, hue, tint, brightness, contrast, channel
//!      gain and invert. This is a *post-composition* pass: screenshots, OBS
//!      display capture and capture cards see it, but Discord's screen share
//!      reads the desktop earlier and does not. Verified on this machine.
//!   2. **Overlay wash** (`wash.rs`), a real click-through window over every
//!      display. Being a window, it is part of the composition, so *every*
//!      capture path shows it - Discord included. It can only blend toward a
//!      colour, so it adds a cast and darkens or lightens; it cannot raise
//!      saturation.
//!   3. **GDI gamma ramp**, gamma only. Applied at scanout, past the point
//!      anything can capture, so it changes your monitor and nothing else.
//!
//! There is deliberately no vendor SDK here. NVIDIA digital vibrance is a
//! scanout-stage effect like gamma, so it never reaches a viewer at all.

use serde::{Deserialize, Serialize};

use crate::wash;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorSettings {
    /// master switch - when false everything is reset to neutral
    pub enabled: bool,

    // ---- colour matrix, visible to capture ----
    /// 0.0 grey .. 1.0 untouched .. 3.0 very punchy
    pub saturation: f32,
    /// -0.5 .. 0.5, 0 = untouched
    pub brightness: f32,
    /// 0.5 .. 2.0, 1 = untouched
    pub contrast: f32,
    /// degrees, -180 .. 180, 0 = untouched
    pub hue: f32,
    /// 3000 .. 10000 Kelvin, 6500 = untouched
    pub temperature: f32,
    /// colour mixed into the whole picture
    pub tint: [u8; 3],
    /// 0 .. 1, how much of `tint` to mix in
    pub tint_strength: f32,
    /// per-channel gain, 1 = untouched
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub invert: bool,

    // ---- overlay wash: a real window, so EVERY capture path sees it ----
    /// colour blended over the whole desktop
    pub wash: [u8; 3],
    /// 0 .. 0.95, 0 = off
    pub wash_strength: f32,

    // ---- scanout only, NOT visible to capture ----
    /// 0.3 .. 3.0, 1 = untouched
    pub gamma: f32,
}

impl Default for ColorSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            saturation: 1.0,
            brightness: 0.0,
            contrast: 1.0,
            hue: 0.0,
            temperature: 6500.0,
            tint: [255, 255, 255],
            tint_strength: 0.0,
            red: 1.0,
            green: 1.0,
            blue: 1.0,
            invert: false,
            wash: [255, 255, 255],
            wash_strength: 0.0,
            gamma: 1.0,
        }
    }
}

// ------------------------------------------------------------- 5x5 matrices
//
// Row-vector convention, matching MAGCOLOREFFECT:
//     [r g b a 1] * M = [r' g' b' a' 1]
// so M[i * 5 + j] is how much input channel `i` contributes to output `j`,
// and row 4 is the constant offset added to every pixel.

pub type Matrix = [f32; 25];

pub const IDENTITY: Matrix = [
    1.0, 0.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 0.0, 1.0,
];

fn mul(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [0.0f32; 25];
    for row in 0..5 {
        for col in 0..5 {
            let mut sum = 0.0;
            for k in 0..5 {
                sum += a[row * 5 + k] * b[k * 5 + col];
            }
            out[row * 5 + col] = sum;
        }
    }
    out
}

fn gain(r: f32, g: f32, b: f32) -> Matrix {
    let mut m = IDENTITY;
    m[0] = r;
    m[6] = g;
    m[12] = b;
    m
}

/// Luminance-preserving saturation. s = 0 is greyscale, 1 is untouched, and
/// above 1 pushes colour apart - the thing digital vibrance does, except this
/// one survives a capture.
fn saturation(s: f32) -> Matrix {
    const LR: f32 = 0.2126;
    const LG: f32 = 0.7152;
    const LB: f32 = 0.0722;
    let inv = 1.0 - s;
    let mut m = IDENTITY;
    m[0] = inv * LR + s;
    m[1] = inv * LR;
    m[2] = inv * LR;
    m[5] = inv * LG;
    m[6] = inv * LG + s;
    m[7] = inv * LG;
    m[10] = inv * LB;
    m[11] = inv * LB;
    m[12] = inv * LB + s;
    m
}

fn hue_rotate(degrees: f32) -> Matrix {
    let a = degrees.to_radians();
    let (sin, cos) = a.sin_cos();
    let third: f32 = 1.0 / 3.0;
    let sq = third.sqrt();
    let mut m = IDENTITY;
    m[0] = cos + (1.0 - cos) * third;
    m[1] = third * (1.0 - cos) - sq * sin;
    m[2] = third * (1.0 - cos) + sq * sin;
    m[5] = third * (1.0 - cos) + sq * sin;
    m[6] = cos + third * (1.0 - cos);
    m[7] = third * (1.0 - cos) - sq * sin;
    m[10] = third * (1.0 - cos) - sq * sin;
    m[11] = third * (1.0 - cos) + sq * sin;
    m[12] = cos + third * (1.0 - cos);
    m
}

/// Scale around mid grey so contrast does not also shift brightness.
fn contrast(c: f32) -> Matrix {
    let mut m = gain(c, c, c);
    let offset = 0.5 - 0.5 * c;
    m[20] = offset;
    m[21] = offset;
    m[22] = offset;
    m
}

fn invert() -> Matrix {
    let mut m = gain(-1.0, -1.0, -1.0);
    m[20] = 1.0;
    m[21] = 1.0;
    m[22] = 1.0;
    m
}

/// Brightness plus a flat colour mixed into every pixel.
fn offset(brightness: f32, tint: [u8; 3], strength: f32) -> Matrix {
    let mut m = IDENTITY;
    for ch in 0..3 {
        // Tint is centred on white, so a white tint at any strength is a no-op
        // and picking a colour pushes the picture toward it.
        let t = (tint[ch] as f32 / 255.0 - 1.0) * strength;
        m[20 + ch] = brightness + t;
    }
    m
}

/// Tanner Helland's black-body approximation, normalised so 6500K is a no-op.
fn kelvin_rgb(kelvin: f32) -> [f32; 3] {
    fn raw(kelvin: f32) -> [f32; 3] {
        let t = kelvin.clamp(1000.0, 40000.0) / 100.0;
        let r = if t <= 66.0 {
            255.0
        } else {
            329.698_73 * (t - 60.0).powf(-0.133_204_76)
        };
        let g = if t <= 66.0 {
            99.470_802 * t.ln() - 161.119_57
        } else {
            288.122_16 * (t - 60.0).powf(-0.075_514_85)
        };
        let b = if t >= 66.0 {
            255.0
        } else if t <= 19.0 {
            0.0
        } else {
            138.517_73 * (t - 10.0).ln() - 305.044_79
        };
        [
            r.clamp(0.0, 255.0) / 255.0,
            g.clamp(0.0, 255.0) / 255.0,
            b.clamp(0.0, 255.0) / 255.0,
        ]
    }
    let c = raw(kelvin);
    let n = raw(6500.0);
    [
        (c[0] / n[0]).min(1.0),
        (c[1] / n[1]).min(1.0),
        (c[2] / n[2]).min(1.0),
    ]
}

pub fn build_matrix(s: &ColorSettings) -> Matrix {
    let temp = kelvin_rgb(s.temperature);
    let mut m = gain(
        (s.red * temp[0]).clamp(0.0, 4.0),
        (s.green * temp[1]).clamp(0.0, 4.0),
        (s.blue * temp[2]).clamp(0.0, 4.0),
    );
    m = mul(&m, &saturation(s.saturation.clamp(0.0, 4.0)));
    if s.hue.abs() > 0.01 {
        m = mul(&m, &hue_rotate(s.hue));
    }
    m = mul(&m, &contrast(s.contrast.clamp(0.1, 4.0)));
    if s.invert {
        m = mul(&m, &invert());
    }
    m = mul(
        &m,
        &offset(s.brightness, s.tint, s.tint_strength.clamp(0.0, 1.0)),
    );
    m
}

// ------------------------------------------------------------- gamma ramp

pub fn build_ramp(gamma: f32) -> [u16; 768] {
    let g = gamma.clamp(0.30, 3.0);
    let mut ramp = [0u16; 768];
    for ch in 0..3usize {
        for i in 0..256usize {
            let v = (i as f32 / 255.0).powf(1.0 / g).clamp(0.0, 1.0);
            ramp[ch * 256 + i] = (v * 65535.0).round() as u16;
        }
    }
    ramp
}

// ------------------------------------------------------------------- apply

#[derive(Clone, Debug, Serialize)]
pub struct ApplyReport {
    /// the compositor colour-matrix stage took effect
    pub matrix_ok: bool,
    /// the monitor-only gamma stage took effect
    pub ramp_ok: bool,
    pub displays: u32,
    pub message: String,
}

pub fn apply(s: &ColorSettings) -> ApplyReport {
    let matrix = if s.enabled { build_matrix(s) } else { IDENTITY };
    let matrix_ok = platform::set_color_matrix(matrix);

    let gamma = if s.enabled { s.gamma } else { 1.0 };
    let displays = platform::set_gamma_ramp(&build_ramp(gamma));

    let strength = if s.enabled { s.wash_strength } else { 0.0 };
    wash::set(s.wash, strength);

    let mut message = String::new();
    if !matrix_ok {
        message.push_str(
            "Windows refused the colour matrix, so saturation and tint are not \
             being applied.",
        );
    }
    if displays == 0 && (gamma - 1.0).abs() > 0.001 {
        if !message.is_empty() {
            message.push(' ');
        }
        message.push_str("Windows clamped the gamma ramp.");
    }
    ApplyReport {
        matrix_ok,
        ramp_ok: displays > 0,
        displays,
        message,
    }
}

pub fn reset() -> ApplyReport {
    apply(&ColorSettings::default())
}

pub fn matrix_available() -> bool {
    platform::matrix_available()
}

// ---------------------------------------------------------------- platform

#[cfg(windows)]
mod platform {
    use super::Matrix;
    use std::sync::mpsc::{self, Sender, SyncSender};
    use std::sync::OnceLock;
    use std::time::Duration;

    use windows_sys::Win32::Graphics::Gdi::{
        CreateDCW, DeleteDC, EnumDisplayDevicesW, DISPLAY_DEVICEW,
    };
    use windows_sys::Win32::UI::ColorSystem::SetDeviceGammaRamp;
    use windows_sys::Win32::UI::Magnification::{
        MagInitialize, MagSetFullscreenColorEffect, MagUninitialize, MAGCOLOREFFECT,
    };

    const DISPLAY_DEVICE_ATTACHED_TO_DESKTOP: u32 = 0x0000_0001;

    type Job = (Matrix, SyncSender<bool>);

    /// The Magnification API is documented as single-threaded: initialise and
    /// use it from one thread for the life of the process. Everything else
    /// talks to it through this channel.
    fn worker() -> &'static Sender<Job> {
        static TX: OnceLock<Sender<Job>> = OnceLock::new();
        TX.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            std::thread::spawn(move || unsafe {
                let ready = MagInitialize() != 0;
                while let Ok((matrix, reply)) = rx.recv() {
                    let ok = if ready {
                        let effect = MAGCOLOREFFECT { transform: matrix };
                        MagSetFullscreenColorEffect(&effect) != 0
                    } else {
                        false
                    };
                    let _ = reply.send(ok);
                }
                if ready {
                    MagUninitialize();
                }
            });
            tx
        })
    }

    pub fn set_color_matrix(matrix: Matrix) -> bool {
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        if worker().send((matrix, reply_tx)).is_err() {
            return false;
        }
        reply_rx
            .recv_timeout(Duration::from_millis(750))
            .unwrap_or(false)
    }

    pub fn matrix_available() -> bool {
        set_color_matrix(super::IDENTITY)
    }

    /// Push the ramp onto every display attached to the desktop.
    /// Returns the number of displays that accepted it.
    pub fn set_gamma_ramp(ramp: &[u16; 768]) -> u32 {
        let mut ok = 0u32;
        unsafe {
            let driver: Vec<u16> = "DISPLAY\0".encode_utf16().collect();
            let mut index = 0u32;
            while index < 32 {
                let mut dd: DISPLAY_DEVICEW = std::mem::zeroed();
                dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
                if EnumDisplayDevicesW(std::ptr::null_mut(), index, &mut dd, 0) == 0 {
                    break;
                }
                index += 1;
                if dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
                    continue;
                }
                let hdc = CreateDCW(
                    driver.as_ptr(),
                    dd.DeviceName.as_ptr(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
                if hdc.is_null() {
                    continue;
                }
                if SetDeviceGammaRamp(hdc, ramp.as_ptr() as *const _) != 0 {
                    ok += 1;
                }
                DeleteDC(hdc);
            }
        }
        ok
    }
}

#[cfg(not(windows))]
mod platform {
    use super::Matrix;
    pub fn set_color_matrix(_m: Matrix) -> bool {
        false
    }
    pub fn matrix_available() -> bool {
        false
    }
    pub fn set_gamma_ramp(_ramp: &[u16; 768]) -> u32 {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply_to(m: &Matrix, rgb: [f32; 3]) -> [f32; 3] {
        let v = [rgb[0], rgb[1], rgb[2], 1.0, 1.0];
        let mut out = [0.0f32; 3];
        for (col, slot) in out.iter_mut().enumerate() {
            let mut sum = 0.0;
            for (row, value) in v.iter().enumerate() {
                sum += value * m[row * 5 + col];
            }
            *slot = sum;
        }
        out
    }

    #[test]
    fn neutral_settings_are_a_no_op() {
        let m = build_matrix(&ColorSettings::default());
        let out = apply_to(&m, [0.2, 0.6, 0.9]);
        for (got, want) in out.iter().zip([0.2, 0.6, 0.9]) {
            assert!((got - want).abs() < 1e-4, "{got} vs {want}");
        }
    }

    #[test]
    fn zero_saturation_is_greyscale() {
        let s = ColorSettings {
            saturation: 0.0,
            ..Default::default()
        };
        let out = apply_to(&build_matrix(&s), [0.2, 0.6, 0.9]);
        assert!((out[0] - out[1]).abs() < 1e-4);
        assert!((out[1] - out[2]).abs() < 1e-4);
    }

    #[test]
    fn saturation_pushes_channels_apart() {
        let s = ColorSettings {
            saturation: 2.0,
            ..Default::default()
        };
        let out = apply_to(&build_matrix(&s), [0.2, 0.6, 0.9]);
        let plain = 0.9 - 0.2;
        assert!(out[2] - out[0] > plain, "{out:?}");
    }
}
