//! R&S Color Studio persistence & custom preset storage (`<data>/7952987A/color_studio.json`).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::{config, settings};

const MAX_JSON_BYTES: u64 = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ColorStudioProfile {
    pub enabled: bool,
    pub preset: String,
    pub strength: f32,
    // Lightroom Basic
    pub exposure_ev: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
    pub temp: f32,
    pub tint: f32,
    pub vibrance: f32,
    pub saturation: f32,
    pub skin_protect: f32,
    // DaVinci 3-Way Wheels
    pub lift: [f32; 3],
    pub gamma: [f32; 3],
    pub gain: [f32; 3],
    // Split Toning
    pub split_shadow: [f32; 3],
    pub split_shadow_strength: f32,
    pub split_highlight: [f32; 3],
    pub split_highlight_strength: f32,
    pub split_balance: f32,
    // Filmic Curve
    pub pivot: f32,
    pub toe: f32,
    pub shoulder: f32,
    // Cinema Optics & Wipe
    pub clarity: f32,
    pub halation: f32,
    pub vignette: f32,
    pub film_grain: f32,
    pub wipe: f32,
}

impl Default for ColorStudioProfile {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: "default".into(),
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
        }
    }
}

impl ColorStudioProfile {
    pub fn clamp_all(&mut self) {
        let cf = |v: f32, lo: f32, hi: f32, fb: f32| {
            if v.is_finite() { v.clamp(lo, hi) } else { fb }
        };
        let cf3 = |a: [f32; 3], lo: f32, hi: f32, fb: f32| {
            [cf(a[0], lo, hi, fb), cf(a[1], lo, hi, fb), cf(a[2], lo, hi, fb)]
        };
        if self.preset.trim().is_empty() || self.preset.len() > 64 {
            self.preset = "default".into();
        }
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedColorPreset {
    pub name: String,
    pub profile: ColorStudioProfile,
}

fn active_path(data_dir: &Path) -> PathBuf {
    data_dir.join("7952987A").join("color_studio.json")
}

fn presets_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("7952987A").join("color_presets")
}

fn sanitize_preset_name(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    ensure!(!trimmed.is_empty(), "Preset name cannot be empty");
    ensure!(trimmed.len() <= 48, "Preset name is too long (max 48 characters)");
    ensure!(
        !trimmed.contains("..") && !trimmed.contains('/') && !trimmed.contains('\\') && !trimmed.contains(':'),
        "Preset name contains disallowed path characters"
    );
    let safe: String = trimmed
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
        .collect();
    let safe = safe.trim().trim_end_matches('.').to_owned();
    ensure!(!safe.is_empty(), "Preset name has no valid characters");
    Ok(safe)
}

fn read_json_capped(path: &Path) -> Result<String> {
    let meta = fs::metadata(path).with_context(|| format!("Reading {}", path.display()))?;
    ensure!(meta.len() <= MAX_JSON_BYTES, "Color Studio file exceeds 256 KiB limit");
    fs::read_to_string(path).with_context(|| format!("Reading {}", path.display()))
}

fn load_from_dir(data_dir: &Path) -> Result<ColorStudioProfile> {
    let path = active_path(data_dir);
    if !path.is_file() {
        return Ok(ColorStudioProfile::default());
    }
    let raw = read_json_capped(&path)?;
    let mut profile: ColorStudioProfile = serde_json::from_str(&raw).context("Parsing color_studio.json")?;
    profile.clamp_all();
    Ok(profile)
}

fn save_to_dir(data_dir: &Path, mut profile: ColorStudioProfile) -> Result<ColorStudioProfile> {
    profile.clamp_all();
    let path = active_path(data_dir);
    let mut bytes = serde_json::to_vec_pretty(&profile)?;
    bytes.push(b'\n');
    settings::atomic_write(&path, &bytes)?;
    Ok(profile)
}

fn list_in_dir(data_dir: &Path) -> Result<Vec<SavedColorPreset>> {
    let dir = presets_dir(data_dir);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let p = entry.path();
        if p.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = read_json_capped(&p) else { continue };
        let Ok(mut profile) = serde_json::from_str::<ColorStudioProfile>(&raw) else { continue };
        profile.clamp_all();
        let name = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Preset")
            .to_owned();
        out.push(SavedColorPreset { name, profile });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

#[tauri::command(async)]
pub fn load_color_studio(data_dir: PathBuf) -> Result<ColorStudioProfile, String> {
    config::data_dir(&data_dir)
        .and_then(|dir| load_from_dir(&dir))
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
pub fn save_color_studio(data_dir: PathBuf, profile: ColorStudioProfile) -> Result<ColorStudioProfile, String> {
    config::data_dir(&data_dir)
        .and_then(|dir| save_to_dir(&dir, profile))
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
pub fn list_color_presets(data_dir: PathBuf) -> Result<Vec<SavedColorPreset>, String> {
    config::data_dir(&data_dir)
        .and_then(|dir| list_in_dir(&dir))
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
pub fn save_color_preset(
    data_dir: PathBuf,
    name: String,
    mut profile: ColorStudioProfile,
) -> Result<Vec<SavedColorPreset>, String> {
    (|| -> Result<Vec<SavedColorPreset>> {
        let dir = config::data_dir(&data_dir)?;
        let safe = sanitize_preset_name(&name)?;
        profile.clamp_all();
        let mut bytes = serde_json::to_vec_pretty(&profile)?;
        bytes.push(b'\n');
        settings::atomic_write(&presets_dir(&dir).join(format!("{safe}.json")), &bytes)?;
        list_in_dir(&dir)
    })()
    .map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
pub fn delete_color_preset(data_dir: PathBuf, name: String) -> Result<Vec<SavedColorPreset>, String> {
    (|| -> Result<Vec<SavedColorPreset>> {
        let dir = config::data_dir(&data_dir)?;
        let safe = sanitize_preset_name(&name)?;
        let target = presets_dir(&dir).join(format!("{safe}.json"));
        if target.is_file() {
            fs::remove_file(&target)?;
        }
        list_in_dir(&dir)
    })()
    .map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
pub fn export_color_preset(path: PathBuf, mut profile: ColorStudioProfile) -> Result<(), String> {
    (|| -> Result<()> {
        if path.as_os_str().is_empty() {
            bail!("Export path is empty");
        }
        profile.clamp_all();
        let mut bytes = serde_json::to_vec_pretty(&profile)?;
        bytes.push(b'\n');
        settings::atomic_write(&path, &bytes)
    })()
    .map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
pub fn import_color_preset(path: PathBuf) -> Result<ColorStudioProfile, String> {
    (|| -> Result<ColorStudioProfile> {
        let raw = read_json_capped(&path)?;
        let mut profile: ColorStudioProfile = serde_json::from_str(&raw).context("Invalid Color Studio JSON file")?;
        profile.clamp_all();
        Ok(profile)
    })()
    .map_err(|e| format!("{e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_clamping() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = ColorStudioProfile::default();
        p.enabled = true;
        p.exposure_ev = 5.0;
        p.gain = [2.0, 0.2, 1.1];
        let saved = save_to_dir(dir.path(), p).unwrap();
        assert_eq!(saved.exposure_ev, 2.0);
        assert_eq!(saved.gain, [1.5, 0.5, 1.1]);
        assert_eq!(load_from_dir(dir.path()).unwrap(), saved);
    }

    #[test]
    fn sanitize_rejects_path_traversal() {
        assert!(sanitize_preset_name("../evil").is_err());
        assert!(sanitize_preset_name("a/b").is_err());
        assert!(sanitize_preset_name("a\\b").is_err());
        assert!(sanitize_preset_name("C:bad").is_err());
        assert!(sanitize_preset_name("   ").is_err());
        assert_eq!(sanitize_preset_name("My Kodak 2383").unwrap(), "My Kodak 2383");
    }
}
