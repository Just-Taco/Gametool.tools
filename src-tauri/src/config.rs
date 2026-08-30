//! On-disk state: colour profile, crosshair, presets, preferences.
//!
//! One small JSON file under the app config dir. Written on every mutation -
//! it is a few kilobytes, so there is nothing to debounce.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::color::ColorSettings;
use crate::crosshair::Crosshair;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub apply_color_on_start: bool,
    pub crosshair_on_start: bool,
    /// put the gamma ramp back to neutral when GameTool exits
    pub reset_color_on_exit: bool,
    /// closing the window hides to the tray instead of quitting
    pub minimize_to_tray: bool,
    pub hotkey_crosshair: String,
    pub hotkey_color: String,
}

impl Default for General {
    fn default() -> Self {
        Self {
            apply_color_on_start: true,
            crosshair_on_start: false,
            reset_color_on_exit: true,
            minimize_to_tray: true,
            hotkey_crosshair: "Alt+X".into(),
            hotkey_color: "Alt+C".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrosshairPreset {
    pub name: String,
    pub crosshair: Crosshair,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ColorPreset {
    pub name: String,
    pub color: ColorSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppConfig {
    pub color: ColorSettings,
    pub crosshair: Crosshair,
    pub crosshair_presets: Vec<CrosshairPreset>,
    pub color_presets: Vec<ColorPreset>,
    pub general: General,
}

impl AppConfig {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("config.json");
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(dir), json);
        }
    }

    pub fn path(dir: &Path) -> PathBuf {
        dir.join("config.json")
    }
}

// ------------------------------------------------------------- share codes
//
// A crosshair as a copy-pasteable string, so setups can be traded in chat.
// Base64 of the compact JSON with a version tag, no dependency needed.

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        let idx = [
            (n >> 18) & 63,
            (n >> 12) & 63,
            (n >> 6) & 63,
            n & 63,
        ];
        for (i, v) in idx.iter().enumerate() {
            if i <= chunk.len() {
                out.push(ALPHABET[*v as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn b64_decode(text: &str) -> Option<Vec<u8>> {
    let mut bits = 0u32;
    let mut have = 0u32;
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for ch in text.bytes() {
        if ch == b'=' || ch.is_ascii_whitespace() {
            continue;
        }
        let v = ALPHABET.iter().position(|c| *c == ch)? as u32;
        bits = (bits << 6) | v;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
        }
    }
    Some(out)
}

pub fn export_crosshair(c: &Crosshair) -> String {
    let json = serde_json::to_vec(c).unwrap_or_default();
    format!("GT1-{}", b64_encode(&json))
}

pub fn import_crosshair(code: &str) -> Result<Crosshair, String> {
    let body = code
        .trim()
        .strip_prefix("GT1-")
        .ok_or_else(|| "Not a GameTool crosshair code (should start with GT1-)".to_string())?;
    let bytes = b64_decode(body).ok_or_else(|| "Code contains invalid characters".to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("Code is damaged: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_code_roundtrips() {
        let mut c = Crosshair::new();
        c.size = 13.0;
        c.color = [255, 0, 128];
        c.circle = true;
        let decoded = import_crosshair(&export_crosshair(&c)).unwrap();
        assert_eq!(decoded.size, 13.0);
        assert_eq!(decoded.color, [255, 0, 128]);
        assert!(decoded.circle);
    }

    #[test]
    fn rejects_garbage() {
        assert!(import_crosshair("hello").is_err());
    }
}
