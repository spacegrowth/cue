//! The window's own colour as it opens (#1079): your theme's ground (Settings → Appearance, light or dark, and
//! Settings → General → Color), set on the window and its web view before anything is drawn, so the first frame is
//! your colour rather than a blank white or Moss. The page itself starts in the same colours (ui/start_look.js) and
//! shows the Cue mark and a loader on it until the Desk is drawn.

use serde_json::Value;
use tauri::Manager;

/// The ten swatches (ui/core/colors.js SWATCHES), as saved → (hue, strength); Moss (0) has neither.
const SWATCHES: &[(u64, f64, f64)] = &[(4, 67.0, 0.37), (3, 87.0, 0.75), (1, 107.0, 0.3), (5, 157.0, 0.33), (6, 194.0, 0.48), (7, 276.0, 0.64), (2, 301.0, 0.57), (8, 353.0, 0.44), (9, 271.0, 0.1)];

/// Moss's ground, light and dark (ui/styles/base.css --bg).
const MOSS_LIGHT: [u8; 3] = [0x3F, 0x4A, 0x22];
const MOSS_DARK: [u8; 3] = [0x14, 0x17, 0x0D];

/// Set the main window's colour from the settings, before its first frame.
pub(super) fn apply(app: &tauri::App) {
    let Some(w) = app.get_webview_window("main") else { return };
    let c = crate::config::load();
    let mode = c.pointer("/appearance/mode").and_then(Value::as_str).unwrap_or("system");
    let dark = match mode {
        "dark" => true,
        "light" => false,
        _ => matches!(w.theme(), Ok(tauri::Theme::Dark)),
    };
    let [r, g, b] = ground(&c, dark);
    let _ = w.set_background_color(Some(tauri::window::Color(r, g, b, 255)));
}

/// The window's ground for these settings, light or dark: Moss's own, else the Color's (base.css .proj-theme --bg).
pub(crate) fn ground(c: &Value, dark: bool) -> [u8; 3] {
    match hue(c) {
        None if dark => MOSS_DARK,
        None => MOSS_LIGHT,
        Some((h, k)) if dark => oklch(0.25, 0.05 * k, h),
        Some((h, k)) => oklch(0.385, 0.072 * k, h),
    }
}

/// The Color picked: your own (project.hue) first, else one of the ten (project.all); None for Moss.
fn hue(c: &Value) -> Option<(f64, f64)> {
    if let Some(o) = c.pointer("/project/hue") {
        if let (Some(h), Some(k)) = (o.get("h").and_then(Value::as_f64), o.get("k").and_then(Value::as_f64)) {
            return Some((h, k));
        }
    }
    let i = c.pointer("/project/all").and_then(Value::as_u64)?;
    SWATCHES.iter().find(|s| s.0 == i).map(|s| (s.1, s.2))
}

/// OKLCH → sRGB, clipped (as ui/core/colors.js ownToHex, at any lightness).
fn oklch(l: f64, c: f64, h: f64) -> [u8; 3] {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let lc = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let mc = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let sc = (l - 0.0894841775 * a - 1.291485548 * b).powi(3);
    let lin = [4.0767416621 * lc - 3.3077115913 * mc + 0.2309699292 * sc, -1.2684380046 * lc + 2.6097574011 * mc - 0.3413193965 * sc, -0.0041960863 * lc - 0.7034186147 * mc + 1.707614701 * sc];
    lin.map(|v| {
        let g = if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (g.clamp(0.0, 1.0) * 255.0).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn moss_until_a_color_is_picked() {
        assert_eq!(ground(&json!({}), false), MOSS_LIGHT);
        assert_eq!(ground(&json!({}), true), MOSS_DARK);
        assert_eq!(ground(&json!({"project": {"all": 0}}), true), MOSS_DARK);
    }

    #[test]
    fn a_color_gives_its_hue_and_your_own_comes_first() {
        let swatch = ground(&json!({"project": {"all": 7}}), false);
        assert_ne!(swatch, MOSS_LIGHT);
        assert!(swatch[2] > swatch[1], "periwinkle is bluer than green: {swatch:?}");
        let own = ground(&json!({"project": {"all": 7, "hue": {"h": 30.0, "k": 1.0}}}), false);
        assert!(own[0] > own[2], "your own warm hue, not the swatch: {own:?}");
        // Graphite, nearly grey: the three channels close together.
        let [r, g, b] = ground(&json!({"project": {"all": 9}}), true);
        assert!(r.abs_diff(g) < 8 && g.abs_diff(b) < 8);
    }
}
