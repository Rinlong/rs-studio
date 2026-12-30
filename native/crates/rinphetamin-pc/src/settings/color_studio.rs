//! R&S Color Studio: Lightroom / DaVinci 3-Way color grading profile (`<data>/7952987A/color_studio.json`).
//! Hot-reloaded live (<= 2 Hz mtime poll) and updated in-place by F10 Color Studio controls.
//! Uses `serde_json::Value` only so `rinphetamin-pc` requires no extra `serde` derive dependency.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Instant, SystemTime};

use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColorStudio {
    pub(crate) enabled: bool,
    pub(crate) strength: f32,
    // Lightroom Basic
    pub(crate) exposure_ev: f32,
    pub(crate) contrast: f32,
    pub(crate) highlights: f32,
    pub(crate) shadows: f32,
    pub(crate) whites: f32,
    pub(crate) blacks: f32,
    pub(crate) temp: f32,
    pub(crate) tint: f32,
    pub(crate) vibrance: f32,
    pub(crate) saturation: f32,
    pub(crate) skin_protect: f32,
    // DaVinci 3-Way Wheels
    pub(crate) lift: [f32; 3],
    pub(crate) gamma: [f32; 3],
    pub(crate) gain: [f32; 3],
    // Split Toning
    pub(crate) split_shadow: [f32; 3],
    pub(crate) split_shadow_strength: f32,
    pub(crate) split_highlight: [f32; 3],
    pub(crate) split_highlight_strength: f32,
    pub(crate) split_balance: f32,
    // Filmic Curve
    pub(crate) pivot: f32,
    pub(crate) toe: f32,
    pub(crate) shoulder: f32,
    // Cinema Optics & Preview
    pub(crate) clarity: f32,
    pub(crate) halation: f32,
    pub(crate) vignette: f32,
    pub(crate) film_grain: f32,
    pub(crate) wipe: f32,
}

impl Default for ColorStudio {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

impl ColorStudio {
    pub(crate) const NEUTRAL: Self = Self {
        enabled: false,
        strength: 1.0,
        exposure_ev: 0.0,
        contrast: 0.0,
        highlights: 0.0,
        shadows: 0.0,
        whites: 0.0,
        blacks: 0.0,
        temp: 0.0,
        tint: 0.0,
        vibrance: 0.0,
        saturation: 0.0,
        skin_protect: 0.65,
        lift: [0.0; 3],
        gamma: [0.0; 3],
        gain: [1.0; 3],
        split_shadow: [0.5, 0.5, 0.5],
        split_shadow_strength: 0.0,
        split_highlight: [0.5, 0.5, 0.5],
        split_highlight_strength: 0.0,
        split_balance: 0.0,
        pivot: 0.18,
        toe: 0.0,
        shoulder: 0.0,
        clarity: 0.0,
        halation: 0.0,
        vignette: 0.0,
        film_grain: 0.0,
        wipe: 0.0,
    };

    pub(crate) fn is_active(&self) -> bool {
        if !self.enabled || self.strength <= 0.001 {
            return false;
        }
        let d = |a: f32, b: f32| (a - b).abs() > 0.0005;
        let d3 = |a: [f32; 3], b: [f32; 3]| d(a[0], b[0]) || d(a[1], b[1]) || d(a[2], b[2]);
        d(self.exposure_ev, 0.0)
            || d(self.contrast, 0.0)
            || d(self.highlights, 0.0)
            || d(self.shadows, 0.0)
            || d(self.whites, 0.0)
            || d(self.blacks, 0.0)
            || d(self.temp, 0.0)
            || d(self.tint, 0.0)
            || d(self.vibrance, 0.0)
            || d(self.saturation, 0.0)
            || d3(self.lift, [0.0; 3])
            || d3(self.gamma, [0.0; 3])
            || d3(self.gain, [1.0; 3])
            || self.split_shadow_strength > 0.001
            || self.split_highlight_strength > 0.001
            || d(self.toe, 0.0)
            || d(self.shoulder, 0.0)
            || d(self.clarity, 0.0)
            || d(self.halation, 0.0)
            || d(self.vignette, 0.0)
            || d(self.film_grain, 0.0)
    }

    pub(crate) fn clamp_all(&mut self) {
        let cf = |v: f32, lo: f32, hi: f32, fallback: f32| {
            if v.is_finite() { v.clamp(lo, hi) } else { fallback }
        };
        let cf3 = |a: [f32; 3], lo: f32, hi: f32, fb: f32| [cf(a[0], lo, hi, fb), cf(a[1], lo, hi, fb), cf(a[2], lo, hi, fb)];
        self.strength = cf(self.strength, 0.0, 1.5, 1.0);
        self.exposure_ev = cf(self.exposure_ev, -2.0, 2.0, 0.0);
        self.contrast = cf(self.contrast, -1.0, 1.0, 0.0);
        self.highlights = cf(self.highlights, -1.0, 1.0, 0.0);
        self.shadows = cf(self.shadows, -1.0, 1.0, 0.0);
        self.whites = cf(self.whites, -1.0, 1.0, 0.0);
        self.blacks = cf(self.blacks, -1.0, 1.0, 0.0);
        self.temp = cf(self.temp, -1.0, 1.0, 0.0);
        self.tint = cf(self.tint, -1.0, 1.0, 0.0);
        self.vibrance = cf(self.vibrance, -1.0, 1.0, 0.0);
        self.saturation = cf(self.saturation, -1.0, 1.0, 0.0);
        self.skin_protect = cf(self.skin_protect, 0.0, 1.0, 0.65);
        self.lift = cf3(self.lift, -0.25, 0.25, 0.0);
        self.gamma = cf3(self.gamma, -0.5, 0.5, 0.0);
        self.gain = cf3(self.gain, 0.5, 1.5, 1.0);
        self.split_shadow = cf3(self.split_shadow, 0.0, 1.0, 0.5);
        self.split_shadow_strength = cf(self.split_shadow_strength, 0.0, 1.0, 0.0);
        self.split_highlight = cf3(self.split_highlight, 0.0, 1.0, 0.5);
        self.split_highlight_strength = cf(self.split_highlight_strength, 0.0, 1.0, 0.0);
        self.split_balance = cf(self.split_balance, -1.0, 1.0, 0.0);
        self.pivot = cf(self.pivot, 0.05, 0.50, 0.18);
        self.toe = cf(self.toe, 0.0, 1.0, 0.0);
        self.shoulder = cf(self.shoulder, 0.0, 1.0, 0.0);
        self.clarity = cf(self.clarity, -1.0, 1.0, 0.0);
        self.halation = cf(self.halation, 0.0, 1.0, 0.0);
        self.vignette = cf(self.vignette, 0.0, 1.0, 0.0);
        self.film_grain = cf(self.film_grain, 0.0, 1.0, 0.0);
        self.wipe = cf(self.wipe, 0.0, 1.0, 0.0);
    }

    pub(crate) fn from_json(raw: &str) -> Self {
        let mut s = Self::NEUTRAL;
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(raw) else {
            return s;
        };
        let f = |k: &str, fb: f32| map.get(k).and_then(Value::as_f64).map_or(fb, |v| v as f32);
        let f3 = |k: &str, fb: [f32; 3]| -> [f32; 3] {
            match map.get(k).and_then(Value::as_array) {
                Some(arr) if arr.len() == 3 => [
                    arr[0].as_f64().map_or(fb[0], |v| v as f32),
                    arr[1].as_f64().map_or(fb[1], |v| v as f32),
                    arr[2].as_f64().map_or(fb[2], |v| v as f32),
                ],
                _ => fb,
            }
        };
        s.enabled = map.get("enabled").and_then(Value::as_bool).unwrap_or(false);
        s.strength = f("strength", s.strength);
        s.exposure_ev = f("exposureEv", s.exposure_ev);
        s.contrast = f("contrast", s.contrast);
        s.highlights = f("highlights", s.highlights);
        s.shadows = f("shadows", s.shadows);
        s.whites = f("whites", s.whites);
        s.blacks = f("blacks", s.blacks);
        s.temp = f("temp", s.temp);
        s.tint = f("tint", s.tint);
        s.vibrance = f("vibrance", s.vibrance);
        s.saturation = f("saturation", s.saturation);
        s.skin_protect = f("skinProtect", s.skin_protect);
        s.lift = f3("lift", s.lift);
        s.gamma = f3("gamma", s.gamma);
        s.gain = f3("gain", s.gain);
        s.split_shadow = f3("splitShadow", s.split_shadow);
        s.split_shadow_strength = f("splitShadowStrength", s.split_shadow_strength);
        s.split_highlight = f3("splitHighlight", s.split_highlight);
        s.split_highlight_strength = f("splitHighlightStrength", s.split_highlight_strength);
        s.split_balance = f("splitBalance", s.split_balance);
        s.pivot = f("pivot", s.pivot);
        s.toe = f("toe", s.toe);
        s.shoulder = f("shoulder", s.shoulder);
        s.clarity = f("clarity", s.clarity);
        s.halation = f("halation", s.halation);
        s.vignette = f("vignette", s.vignette);
        s.film_grain = f("filmGrain", s.film_grain);
        s.wipe = f("wipe", s.wipe);
        s.clamp_all();
        s
    }

    pub(crate) fn to_json(&self) -> String {
        let mut s = *self;
        s.clamp_all();
        let val = json!({
            "enabled": s.enabled,
            "strength": s.strength,
            "exposureEv": s.exposure_ev,
            "contrast": s.contrast,
            "highlights": s.highlights,
            "shadows": s.shadows,
            "whites": s.whites,
            "blacks": s.blacks,
            "temp": s.temp,
            "tint": s.tint,
            "vibrance": s.vibrance,
            "saturation": s.saturation,
            "skinProtect": s.skin_protect,
            "lift": s.lift,
            "gamma": s.gamma,
            "gain": s.gain,
            "splitShadow": s.split_shadow,
            "splitShadowStrength": s.split_shadow_strength,
            "splitHighlight": s.split_highlight,
            "splitHighlightStrength": s.split_highlight_strength,
            "splitBalance": s.split_balance,
            "pivot": s.pivot,
            "toe": s.toe,
            "shoulder": s.shoulder,
            "clarity": s.clarity,
            "halation": s.halation,
            "vignette": s.vignette,
            "filmGrain": s.film_grain,
            "wipe": s.wipe,
        });
        serde_json::to_string_pretty(&val).unwrap_or_default()
    }
}

struct Store {
    path: Option<PathBuf>,
    stamp: Option<(SystemTime, u64)>,
    current: ColorStudio,
}

static STORE: Mutex<Store> = Mutex::new(Store {
    path: None,
    stamp: None,
    current: ColorStudio::NEUTRAL,
});
static LAST_POLL_MS: AtomicU64 = AtomicU64::new(0);
static POLL_ORIGIN: OnceLock<Instant> = OnceLock::new();

fn stamp_of(path: &Path) -> Option<(SystemTime, u64)> {
    let m = fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

pub(crate) fn set_path(path: PathBuf) {
    let mut g = STORE.lock().unwrap_or_else(PoisonError::into_inner);
    g.stamp = stamp_of(&path);
    if let Ok(raw) = fs::read_to_string(&path) {
        g.current = ColorStudio::from_json(&raw);
    }
    g.path = Some(path);
}

fn maybe_reload() {
    let origin = POLL_ORIGIN.get_or_init(Instant::now);
    let now_ms = origin.elapsed().as_millis() as u64;
    let last = LAST_POLL_MS.load(Relaxed);
    if now_ms.saturating_sub(last) < 500 {
        return;
    }
    if LAST_POLL_MS.compare_exchange(last, now_ms, Relaxed, Relaxed).is_err() {
        return;
    }
    let mut g = STORE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(path) = g.path.clone() else { return };
    let now_stamp = stamp_of(&path);
    if now_stamp == g.stamp {
        return;
    }
    g.stamp = now_stamp;
    g.current = match fs::read_to_string(&path) {
        Ok(raw) => ColorStudio::from_json(&raw),
        Err(_) => ColorStudio::NEUTRAL,
    };
}

pub(crate) fn current() -> ColorStudio {
    maybe_reload();
    STORE.lock().unwrap_or_else(PoisonError::into_inner).current
}

#[allow(dead_code)]
pub(crate) fn update_and_save(f: impl FnOnce(&mut ColorStudio)) {
    let (path, json) = {
        let mut g = STORE.lock().unwrap_or_else(PoisonError::into_inner);
        f(&mut g.current);
        g.current.clamp_all();
        (g.path.clone(), g.current.to_json())
    };
    if let Some(path) = path {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json.as_bytes()).is_ok() {
            if fs::rename(&tmp, &path).is_err() {
                let _ = fs::write(&path, json.as_bytes());
                let _ = fs::remove_file(&tmp);
            }
            let mut g = STORE.lock().unwrap_or_else(PoisonError::into_inner);
            g.stamp = stamp_of(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_is_inactive_and_changes_activate_it() {
        let mut s = ColorStudio::default();
        assert!(!s.is_active());
        s.enabled = true;
        assert!(!s.is_active(), "enabled with neutral values stays bypassed");
        s.contrast = 0.25;
        assert!(s.is_active());
        s.strength = 0.0;
        assert!(!s.is_active(), "zero strength bypasses grading");
    }

    #[test]
    fn json_round_trip_and_clamping() {
        let mut s = ColorStudio::default();
        s.enabled = true;
        s.exposure_ev = 9.0;
        s.contrast = -5.0;
        s.lift = [f32::NAN, 0.9, -0.9];
        s.gain = [2.5, 0.1, 1.15];
        s.halation = 0.35;
        s.wipe = 0.5;
        s.clamp_all();
        assert_eq!(s.exposure_ev, 2.0);
        assert_eq!(s.contrast, -1.0);
        assert_eq!(s.lift, [0.0, 0.25, -0.25]);
        assert_eq!(s.gain, [1.5, 0.5, 1.15]);

        let raw = s.to_json();
        let back = ColorStudio::from_json(&raw);
        assert_eq!(back, s);
    }
}
