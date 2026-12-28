use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;

#[allow(dead_code)]
#[path = "../../../crates/larp-game/src/settings.rs"]
mod title;
pub use title::{Page, SETTINGS};

pub type Values = BTreeMap<String, String>;
pub const DEFAULT: &str = "default";

// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.
// 0.6.0: changes graphics options only (`apply_ps5_pro_preset_for`).
const PS5_PRO_PRESET: &[(&str, &str)] = &[
    ("upscaler", "dlss"),
    ("upscaler_mode", "quality"),
    ("ray_reconstruction", "on"),
    // Max Ray Tracing goes with Ray Reconstruction (`ps5_pro_values_for`): without it the
    // edges of car windows fray and reflections smear while the camera turns.
    ("beer_rr", "on"),
    ("frame_generation", "off"),
    ("frame_generator", "dlss"),
    ("frame_rate", "60"),
    ("first_person", "off"),
    ("motion_blur", "off"),
    ("reflex", "on"),
    ("draw_scale", "100%"),
    // 0.5.1: as VODKA and LMB ship it (ultra structures, ray-traced shadows of distant
    // lights, long shadows below); the guarded options stay off (screen-space sun
    // shadows 0, VRS, tree tessellation, unclamped volumetrics: larp-hle clamps them).
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    // Ultra GI produces white outdoor fog (see larp-hle's clamp_gi_ultra).
    ("global_illumination_quality", "high"),
    ("reflection_quality", "high"),
    ("mirror_quality", "high"),
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "high"),
    ("shadow_soft_shadows", "high"),
    ("directional_screen_space_shadow_quality", "0"),
    ("desired_fps", "60"),
    // Leave the aggregate graphics_quality_preset at the title default, as
    // in PS5 Pro.ini. Select the individual quality levels explicitly.
    ("lighting_quality", "high"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"),
    ("texture_quality", "high"),
    ("volumetrics_quality", "medium"),
    ("water_quality", "high"),
    ("async_compute_enabled", "off"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "high"),
    ("decoration_resolution_shift", "0"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"),
    ("hair_gpu_memory_budget", "high"),
    ("hair_simulation_quality", "high"),
    ("texture_streaming_quality", "high"),
    // The console's own value for both. "high", as before, was a step below it.
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("pom_quality", "high"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("tree_tessellation_enabled", "off"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "2"),
    ("volumetrics_lighting_quality", "medium"),
    // Keep the raymarch grid aligned with interior occlusion under DLSS.
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    ("weapon_max_texture_quality", "high"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
    ("timecycle_quality", "medium"),
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Definition {
    key: &'static str,
    label: &'static str,
    description: &'static str,
    choices: Vec<&'static str>,
    default_detail: Option<&'static str>,
    advanced: bool,
    launch_only: bool,
}

pub fn definitions() -> Vec<Definition> {
    SETTINGS
        .iter()
        .filter(|def| !def.ini_only())
        .map(|def| Definition {
            key: def.key,
            label: def.label,
            description: def.about,
            choices: def.choices.iter().map(|choice| choice.text).collect(),
            default_detail: def.target.layer_default(),
            advanced: def.page == Page::Untested,
            launch_only: def.at_launch(),
        })
        .collect()
}

fn entry(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    Some((key.trim(), value.split([';', '#']).next()?.trim()))
}

fn parse_value(def: &title::Setting, value: &str) -> Option<&'static str> {
    if value.eq_ignore_ascii_case(DEFAULT) {
        return Some(DEFAULT);
    }
    def.choices
        .iter()
        .find(|choice| choice.text.eq_ignore_ascii_case(value))
        .or_else(|| {
            let number = value.parse::<f64>().ok()?;
            def.choices
                .iter()
                .find(|choice| (choice.value - number).abs() < 1e-4)
        })
        .map(|choice| choice.text)
}

fn parse(text: &str) -> Values {
    let mut values = Values::new();
    for (key, value) in text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(entry)
    {
        if let Some(def) = SETTINGS
            .iter()
            .find(|def| !def.at_launch() && !def.ini_only() && def.key == key)
            && let Some(value) = parse_value(def, value)
        {
            if value == DEFAULT {
                values.remove(key);
            } else {
                values.insert(key.into(), value.into());
            }
        }
    }
    values
}

pub fn read_optional(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error).with_context(|| format!("Reading {}", path.display())),
    }
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let parent = path
        .parent()
        .context("Destination has no parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    file.persist(path)
        .with_context(|| format!("Replacing {}", path.display()))?;
    Ok(())
}

pub fn path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("7952987A").join("settings.ini")
}

pub fn load(data_dir: &Path) -> Result<Values> {
    Ok(parse(&read_optional(&path(data_dir))?))
}

fn backup_path(data_dir: &Path) -> std::path::PathBuf {
    path(data_dir).with_file_name("settings-old.ini")
}

pub fn has_settings_backup(data_dir: &Path) -> Result<bool> {
    let backup = backup_path(data_dir);
    match fs::metadata(&backup) {
        Ok(info) => Ok(info.is_file()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("Checking {}", backup.display())),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GpuPresetProfile {
    pub(crate) vendor_id: u32,
    pub(crate) vram_bytes: u64,
    pub(crate) name: String,
}

const VENDOR_NVIDIA: u32 = 0x10de;
const VENDOR_AMD: u32 = 0x1002;
const VENDOR_INTEL: u32 = 0x8086;
/// Minimum dedicated VRAM before the PS5 Pro preset enables DLSS Ray Reconstruction
/// automatically (~11 GiB floor to cover 12 GB-class cards with WDDM/GiB rounding
/// while keeping 8–10 GB cards protected from NGX RR weight + guide VRAM pressure).
const RR_PRESET_MIN_VRAM_BYTES: u64 = 11 * 1024 * 1024 * 1024;

pub(crate) fn nvidia_supports_dlss(gpu_name: &str) -> bool {
    let lower = gpu_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    !lower.contains("gtx")
}

/// Parses a `"WxH"` resolution string (case-insensitive `'x'`).
pub(crate) fn parse_resolution_dims(res: &str) -> Option<(u32, u32)> {
    let (w, h) = res.trim().split_once(['x', 'X'])?;
    let w = w.trim().parse::<u32>().ok()?;
    let h = h.trim().parse::<u32>().ok()?;
    (w > 0 && h > 0).then_some((w, h))
}

/// Clamps oversized output resolutions on 4–6 GB Legacy GPUs so GTX 1060 / 1660 SUPER
/// cards never crash with `0xC0000409` at `2160x1440` or 4K.
pub(crate) fn clamp_legacy_resolution_for_vram(
    resolution: &str,
    vram_bytes: u64,
) -> Option<&'static str> {
    if vram_bytes == 0 || vram_bytes >= SMALL_6G_VRAM_MAX_BYTES {
        return None;
    }
    let trimmed = resolution.trim();
    if vram_bytes < TINY_4G_VRAM_MAX_BYTES {
        if trimmed.eq_ignore_ascii_case(DEFAULT)
            || parse_resolution_dims(trimmed)
                .is_some_and(|(w, h)| u64::from(w) * u64::from(h) > 1280 * 720)
        {
            return Some("1280x720");
        }
        return None;
    }
    if trimmed.eq_ignore_ascii_case(DEFAULT)
        || parse_resolution_dims(trimmed)
            .is_some_and(|(w, h)| u64::from(w) * u64::from(h) > 1920 * 1080)
    {
        return Some("1920x1080");
    }
    None
}

/// Whether an NVIDIA adapter name has Ada Lovelace (RTX 40) or Blackwell (RTX 50)
/// hardware Optical Flow support required for native DLSS Frame Generation and
/// MFG-Unlocker. Turing (RTX 20 / Quadro RTX / TITAN RTX), Ampere (RTX 30 / RTX A),
/// and GTX cards lack DLSS-G hardware — loading MFGUnlocker on them halves FPS and
/// adds >1 GiB VRAM overhead, so they must use XeSS Frame Generation instead.
pub(crate) fn nvidia_supports_dlss_fg(gpu_name: &str) -> bool {
    let lower = gpu_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    if lower.contains("ada generation") || lower.contains("blackwell") {
        return true;
    }
    if lower.contains("gtx")
        || lower.contains("quadro")
        || lower.contains("titan")
        || lower.contains("rtx a")
    {
        return false;
    }
    if let Some(pos) = lower.find("rtx") {
        let rest = lower[pos + 3..].trim_start_matches([' ', '-', '_']);
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(model) = digits.parse::<u32>() {
            if (2000..4000).contains(&model) {
                return false;
            }
            if model >= 4000 {
                return true;
            }
        }
    }
    false
}

/// Whether the primary detected GPU on this PC supports native NVIDIA DLSS Frame
/// Generation (RTX 40 / RTX 50 Ada/Blackwell). Returns `false` for RTX 20/30, GTX,
/// AMD, Intel, or unidentified adapters.
pub(crate) fn detected_gpu_supports_dlss_fg() -> bool {
    detect_gpu().is_some_and(|gpu| {
        gpu.vendor_id == VENDOR_NVIDIA && nvidia_supports_dlss_fg(&gpu.name)
    })
}

// Match the host's DXGI order where available. Legacy enumeration is in
// display order, so a laptop's display adapter can precede the discrete GPU.
#[cfg(any(windows, test))]
fn pick_gpu(
    adapters: &[GpuPresetProfile],
    high_performance_order: bool,
) -> Option<GpuPresetProfile> {
    if high_performance_order {
        adapters
            .iter()
            .find(|gpu| gpu.vram_bytes > 0)
            .or(adapters.first())
            .cloned()
    } else {
        adapters
            .iter()
            .min_by_key(|gpu| std::cmp::Reverse(gpu.vram_bytes))
            .cloned()
    }
}

/// The card the presets go by. Windows is asked once: listing the cards takes a moment (a laptop wakes its second one
/// for it), and every preset button asked again.
fn detect_gpu() -> Option<GpuPresetProfile> {
    static GPU: std::sync::OnceLock<GpuPresetProfile> = std::sync::OnceLock::new();
    match GPU.get() {
        Some(gpu) => Some(gpu.clone()),
        None => find_gpu().map(|gpu| GPU.get_or_init(|| gpu).clone()),
    }
}

#[cfg(windows)]
fn find_gpu() -> Option<GpuPresetProfile> {
    use windows::{
        Win32::Graphics::Dxgi::{
            CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
            DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1, IDXGIFactory1, IDXGIFactory6,
        },
        core::Interface,
    };

    // SAFETY: plain DXGI adapter enumeration; descriptors are filled by DXGI.
    unsafe {
        let factory = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
        let preferred = factory.cast::<IDXGIFactory6>().ok();
        let enumerate = |preferred: Option<&IDXGIFactory6>| {
            let adapters: Vec<_> = (0..)
                .map_while(|index| {
                    match preferred {
                        Some(f6) => f6.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                            index,
                            DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                        ),
                        None => factory.EnumAdapters1(index),
                    }
                    .ok()
                })
                .filter_map(|adapter| adapter.GetDesc1().ok())
                .filter(|desc| {
                    desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0
                        && (desc.VendorId, desc.DeviceId) != (0x1414, 0x8c)
                        && (desc.DedicatedVideoMemory > 0
                            || matches!(desc.VendorId, VENDOR_NVIDIA | VENDOR_AMD | VENDOR_INTEL))
                })
                .map(|desc| GpuPresetProfile {
                    vendor_id: desc.VendorId,
                    vram_bytes: desc.DedicatedVideoMemory as u64,
                    name: String::from_utf16_lossy(&desc.Description)
                        .trim_end_matches('\0')
                        .trim()
                        .to_owned(),
                })
                .collect();
            pick_gpu(&adapters, preferred.is_some())
        };
        preferred
            .as_ref()
            .and_then(|f6| enumerate(Some(f6)))
            .or_else(|| enumerate(None))
    }
}

#[cfg(not(windows))]
fn find_gpu() -> Option<GpuPresetProfile> {
    None
}

fn ps5_pro_values() -> Values {
    PS5_PRO_PRESET
        .iter()
        .map(|&(key, value)| (key.into(), value.into()))
        .collect()
}

/// Minimum dedicated VRAM required for the enlarged stream pool (`pager.rs`
/// unlocks past 6.09 GiB only at >= 14 GiB), so PS5 Pro lowers texture
/// streaming from `high` to `medium` below 14 GiB (e.g. 12 GB GPUs).
const HIGH_STREAMING_MIN_VRAM_BYTES: u64 = 14 << 30;
/// Dedicated VRAM ceiling for 4 GB-class GPUs (~3.85–4.0 GiB DXGI, e.g. RTX 3050 4GB / GTX 1650 4GB).
const TINY_4G_VRAM_MAX_BYTES: u64 = 5_500 << 20;
/// Dedicated VRAM ceiling for 6 GB-class GPUs (~5.8–6.0 GiB DXGI; matches Native PC `small_card` `< 7 GiB`).
const SMALL_6G_VRAM_MAX_BYTES: u64 = 7 << 30;
/// Dedicated VRAM ceiling for 8 GB-class GPUs (~7.7–8.0 GiB DXGI, cleanly below 10 GB RTX 3080 ~9.8 GiB).
const MID_8G_VRAM_MAX_BYTES: u64 = 9_500 << 20;

/// Picks the default community Legacy profile matching the detected GPU VRAM tier.
pub fn recommended_profile_for_vram(vram_bytes: u64) -> &'static str {
    if vram_bytes > 0 && vram_bytes < SMALL_6G_VRAM_MAX_BYTES {
        "low"
    } else if vram_bytes > 0 && vram_bytes < MID_8G_VRAM_MAX_BYTES {
        "medium"
    } else {
        "ps5_pro"
    }
}

/// Tightens in-game VRAM-heavy graphics knobs for 4 GB (`< 5.37 GiB`), 6 GB (`5.37–7 GiB`),
/// and 8 GB (`7–9.3 GiB`) GPUs across every hardware preset so dense downtown scenes never
/// spill into shared system RAM or OOM.
fn clamp_graphics_for_low_vram(values: &mut Values, profile_id: &str, vram_bytes: u64) {
    if vram_bytes == 0 {
        return;
    }
    if vram_bytes < TINY_4G_VRAM_MAX_BYTES {
        values.insert("texture_detail".into(), "2 levels down".into());
        values.insert("texture_streaming_quality".into(), "low".into());
        values.insert("texture_quality".into(), "medium".into());
        values.insert("ped_max_texture_quality".into(), "medium".into());
        values.insert("ped_prop_max_texture_quality".into(), "low".into());
        values.insert("vehicle_max_texture_quality".into(), "medium".into());
        values.insert("weapon_max_texture_quality".into(), "medium".into());
        values.insert("vehicle_hd_count".into(), "0".into());
        values.insert("bvh_quality".into(), "low".into());
        values.insert("rt_directional_shadows".into(), "low".into());
        values.insert("rt_local_shadows".into(), "low".into());
        values.insert("rt_lod_light_shadows".into(), "off".into());
        values.insert("rt_dynamic_shadows".into(), "off".into());
        values.insert("hair_gpu_memory_budget".into(), "low".into());
        values.insert("reflection_quality".into(), "low".into());
        values.insert("mirror_quality".into(), "low".into());
        values.insert("volumetrics_quality".into(), "low".into());
        values.insert("volumetrics_lighting_quality".into(), "low".into());
        values.insert("water_reflection_res_x".into(), "256".into());
        values.insert("water_reflection_res_y".into(), "128".into());
        values.insert("shadow_long_shadows".into(), "off".into());
        values.insert("shadow_particle_shadows".into(), "off".into());
        values.insert("motion_blur".into(), "off".into());
        values.insert("depth_of_field".into(), "off".into());
        values.insert("map_msaa".into(), "off".into());
        values.insert("ray_reconstruction".into(), "off".into());
        values.insert("beer_rr".into(), "off".into());
        values.insert("upscaler_mode".into(), "performance".into());
        values.insert("frame_generation".into(), "off".into());
        values.insert("draw_scale".into(), "70%".into());
        values.insert("crowd_density".into(), "65%".into());
        values.insert("traffic_density".into(), "65%".into());
        return;
    }
    if vram_bytes < SMALL_6G_VRAM_MAX_BYTES {
        values.insert("texture_detail".into(), "1 level down".into());
        values.insert("texture_streaming_quality".into(), "low".into());
        values.insert("texture_quality".into(), "high".into());
        values.insert("ped_max_texture_quality".into(), "medium".into());
        values.insert("ped_prop_max_texture_quality".into(), "low".into());
        values.insert("vehicle_max_texture_quality".into(), "medium".into());
        values.insert("weapon_max_texture_quality".into(), "medium".into());
        values.insert("vehicle_hd_count".into(), "0".into());
        values.insert("bvh_quality".into(), "low".into());
        values.insert("rt_directional_shadows".into(), "low".into());
        values.insert("rt_local_shadows".into(), "low".into());
        values.insert("rt_lod_light_shadows".into(), "off".into());
        values.insert("rt_dynamic_shadows".into(), "off".into());
        values.insert("hair_gpu_memory_budget".into(), "low".into());
        values.insert("reflection_quality".into(), "low".into());
        values.insert("mirror_quality".into(), "low".into());
        values.insert("volumetrics_quality".into(), "low".into());
        values.insert("volumetrics_lighting_quality".into(), "low".into());
        values.insert("water_reflection_res_x".into(), "256".into());
        values.insert("water_reflection_res_y".into(), "128".into());
        values.insert("shadow_long_shadows".into(), "off".into());
        values.insert("shadow_particle_shadows".into(), "off".into());
        values.insert("motion_blur".into(), "off".into());
        values.insert("depth_of_field".into(), "off".into());
        values.insert("map_msaa".into(), "off".into());
        values.insert("ray_reconstruction".into(), "off".into());
        values.insert("beer_rr".into(), "off".into());
        values.insert("upscaler_mode".into(), "balanced".into());
        values.insert("frame_generation".into(), "2x".into());
        values.insert(
            "draw_scale".into(),
            if profile_id == "low" { "80%" } else { "90%" }.into(),
        );
        values.insert("crowd_density".into(), "75%".into());
        values.insert("traffic_density".into(), "75%".into());
        return;
    }
    if vram_bytes < MID_8G_VRAM_MAX_BYTES {
        values.insert("texture_detail".into(), "full".into());
        values.insert("texture_quality".into(), "high".into());
        values.insert("texture_streaming_quality".into(), "low".into());
        values.insert("vehicle_hd_count".into(), "1".into());
        values.insert("hair_gpu_memory_budget".into(), "low".into());
        values.insert("rt_dynamic_shadows".into(), "off".into());
        values.insert("motion_blur".into(), "off".into());
        values.insert("depth_of_field".into(), "off".into());
        values.insert("map_msaa".into(), "off".into());
        values.insert("ray_reconstruction".into(), "off".into());
        values.insert("beer_rr".into(), "off".into());
        match profile_id {
            "medium" => {
                values.insert("ped_max_texture_quality".into(), "high".into());
                values.insert("vehicle_max_texture_quality".into(), "high".into());
                values.insert("shadow_particle_shadows".into(), "off".into());
            }
            "ps5_pro" | "ultra" => {
                values.insert("bvh_quality".into(), "medium".into());
                values.insert("ped_max_texture_quality".into(), "high".into());
                values.insert("ped_prop_max_texture_quality".into(), "high".into());
                values.insert("vehicle_max_texture_quality".into(), "high".into());
                values.insert("reflection_quality".into(), "medium".into());
                values.insert("mirror_quality".into(), "medium".into());
                values.insert("upscaler_mode".into(), "quality".into());
            }
            _ => {}
        }
    }
}

/// Adapts the PS5 Pro preset to the detected GPU vendor and VRAM so non-NVIDIA
/// GPUs get native upscalers (`fsr` / `xess`), `ray_reconstruction = on` is
/// only enabled on NVIDIA GPUs with >= 12 GB class VRAM, and GPUs under 14 GiB
/// lower `texture_streaming_quality`, `bvh_quality`, and ped/vehicle texture
/// caps to prevent >10.7 GiB WDDM VRAM overflow in dense 15k-draw districts.
fn ps5_pro_values_for(gpu: Option<GpuPresetProfile>) -> Values {
    let mut values = ps5_pro_values();
    let vram_bytes = gpu.as_ref().map(|g| g.vram_bytes).unwrap_or(0);
    if vram_bytes < HIGH_STREAMING_MIN_VRAM_BYTES {
        values.insert("texture_streaming_quality".into(), "medium".into());
        values.insert("bvh_quality".into(), "high".into());
        values.insert("ped_max_texture_quality".into(), "high".into());
        values.insert("ped_prop_max_texture_quality".into(), "high".into());
        values.insert("vehicle_max_texture_quality".into(), "high".into());
    }
    clamp_graphics_for_low_vram(&mut values, "ps5_pro", vram_bytes);
    match gpu.as_ref() {
        Some(g) if g.vendor_id == VENDOR_NVIDIA => {
            if !nvidia_supports_dlss(&g.name) {
                values.insert("upscaler".into(), "fsr".into());
                values.insert("frame_generator".into(), "mvfg".into());
                values.insert("ray_reconstruction".into(), "off".into());
                values.insert("beer_rr".into(), "off".into());
            } else {
                if !nvidia_supports_dlss_fg(&g.name) {
                    values.insert("frame_generator".into(), "xess".into());
                }
                if vram_bytes < RR_PRESET_MIN_VRAM_BYTES {
                    values.insert("ray_reconstruction".into(), "off".into());
                }
            }
        }
        Some(g) => {
            let backend = if g.vendor_id == VENDOR_INTEL {
                "xess"
            } else {
                "fsr"
            };
            values.insert("upscaler".into(), backend.into());
            values.insert("frame_generator".into(), backend.into());
            values.insert("reflex".into(), "off".into());
            values.insert("ray_reconstruction".into(), "off".into());
        }
        None => {
            // Auto tries available DLSS, then FSR. Forcing an unavailable
            // backend would bypass that fallback on an unidentified GPU.
            values.remove("upscaler");
            values.remove("frame_generator");
            values.insert("ray_reconstruction".into(), "off".into());
        }
    }
    if values.get("ray_reconstruction").map(String::as_str) != Some("on") {
        values.insert("beer_rr".into(), "off".into());
    }
    values
}

/// Keys of the preset that are no graphics quality but the player's own choice. PS5 Pro gives
/// them a value only where the player has none; the console presets leave them alone.
const PLAYERS_OWN: &[&str] = &[
    "frame_generation",
    "frame_generator",
    "frame_rate",
    "first_person",
    "motion_blur",
    "reflex",
    "draw_scale",
];

/// The graphics options among the picture settings. The others there are the player's: the
/// screen and HDR, screen effects, crowds and traffic, sharpening, the overlay.
const PICTURE_QUALITY: &[&str] = &[
    "upscaler",
    "upscaler_mode",
    "ray_reconstruction",
    "rr_mode",
    "rr_preset",
    "beer_rr",
    "neural_rendering",
    "neural_rendering_scale",
    "texture_detail",
    "scaling_mode",
    "taa",
];

/// Graphics options of the native version alone: they are in the player's file once chosen in
/// its menu, and no preset names them.
const NATIVE_QUALITY: &[&str] = &["rr_preset"];

/// `text` without the lines of [`NATIVE_QUALITY`] (their comments stay), so that a preset
/// puts these back to the title's own too.
fn without_native_quality(text: &str) -> String {
    text.split_inclusive('\n')
        .filter_map(|line| {
            if !entry(line).is_some_and(|(key, _)| NATIVE_QUALITY.contains(&key)) {
                return Some(line.to_owned());
            }
            comment_only(line)
        })
        .collect()
}

/// Saves the current settings.ini to settings-old.ini, then sets the graphics options: each
/// one the preset does not name goes back to the title's own, so none stays from another
/// preset or card. Every other line of the file is the player's and is kept.
fn apply_ps5_pro_preset_for(data_dir: &Path, gpu: Option<GpuPresetProfile>) -> Result<Values> {
    let own = load(data_dir)?;
    let mut values: Values = SETTINGS
        .iter()
        .filter(|def| !def.ini_only() && !def.at_launch())
        .filter(|def| def.page == Page::Untested || PICTURE_QUALITY.contains(&def.key))
        .map(|def| (def.key.into(), DEFAULT.into()))
        .collect();
    values.extend(ps5_pro_values_for(gpu));
    values.retain(|key, _| !PLAYERS_OWN.contains(&key.as_str()) || !own.contains_key(key));
    backup_and_write(data_dir, |text| rewrite(&without_native_quality(text), &values))
}

/// Keys a settings file may carry between PCs: every key the launcher
/// writes, except the ones set at launch.
pub fn shareable_keys() -> impl Iterator<Item = &'static str> {
    SETTINGS.iter().filter(|def| !def.ini_only() && !def.at_launch()).map(|def| def.key)
}

/// Whether `value` is one of `key`'s choices (or `default`).
pub fn valid_choice(key: &str, value: &str) -> bool {
    SETTINGS
        .iter()
        .find(|def| def.key == key && !def.ini_only() && !def.at_launch())
        .is_some_and(|def| value == DEFAULT || def.choices.iter().any(|choice| choice.text == value))
}

/// Saves the current settings.ini to settings-old.ini, then applies `changes`
/// like [`save`] (other lines of the file are kept).
pub fn save_with_backup(data_dir: &Path, changes: &Values) -> Result<Values> {
    backup_and_write(data_dir, |text| rewrite(text, changes))
}

fn backup_and_write(data_dir: &Path, new: impl FnOnce(&str) -> Result<String>) -> Result<Values> {
    let current = path(data_dir);
    let before = match fs::read(&current) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error).with_context(|| format!("Reading {}", current.display())),
    };
    let after = new(&String::from_utf8_lossy(&before))?;
    atomic_write(&backup_path(data_dir), &before)?;
    atomic_write(&current, after.as_bytes())?;
    Ok(parse(&after))
}

/// What Series X keeps above the console on a PC: the finest textures of cars, people
/// and decals (memory, not GPU time; Series X runs with the 6236 MiB texture pool).
const SERIES_X_TEXTURES: &[(&str, &str)] = &[
    ("texture_quality", "high"),
    ("vehicle_max_texture_quality", "ultra"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("decal_quality", "high"),
];

/// The console presets (Tequila 0.5.1, after VODKA's console profiles and
/// larp-more-better's `series-s` / `series-x`, GPL-3.0-or-later): every graphics
/// quality the PS5 Pro preset sets goes back to the title's own default, which the
/// title picks for the console it runs as, so the three choices differ.
/// - Series S: DLSS Balanced, no Ray Reconstruction: really asks less of the GPU.
/// - Series X: DLSS Quality and the finest textures of cars, people and decals.
///
/// Merged into the player's file (`save_with_backup`), so the ↺ button restores it.
fn console_values(console: &str) -> Values {
    let mut values: Values = PS5_PRO_PRESET
        .iter()
        .filter(|(key, _)| *key != "upscaler" && !PLAYERS_OWN.contains(key))
        .map(|&(key, _)| (key.into(), DEFAULT.into()))
        .collect();
    if console == "series-x" {
        values.insert("upscaler_mode".into(), "quality".into());
        values.extend(SERIES_X_TEXTURES.iter().map(|&(key, value)| (key.into(), value.into())));
    } else {
        values.insert("upscaler_mode".into(), "balanced".into());
        values.insert("ray_reconstruction".into(), "off".into());
    }
    values
}

pub fn apply_console_preset(data_dir: &Path, console: &str) -> Result<Values> {
    ensure!(matches!(console, "series-s" | "series-x"), "Choose a console");
    let values = console_values(console);
    backup_and_write(data_dir, |text| rewrite(&without_native_quality(text), &values))
}

/// Whether a card with `vram_bytes` of dedicated memory starts on Series X: from
/// 12 GB-class cards (the same ~11 GiB floor as Ray Reconstruction in the PS5 Pro
/// preset). Smaller ones start on Series S, whose texture pool (3977 MiB instead
/// of 6236) leaves an 8-10 GB card room for the rest.
pub fn series_x_for_vram(vram_bytes: u64) -> bool {
    vram_bytes >= RR_PRESET_MIN_VRAM_BYTES
}

/// The dedicated memory of the card the presets go by; 0 when unknown.
pub fn detected_vram() -> u64 {
    static VRAM: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *VRAM.get_or_init(|| detect_gpu().map_or(0, |gpu| gpu.vram_bytes))
}

/// The graphics options the PS5 Pro preset sets on this PC, as `load` reads them back: the
/// launcher shows the preset as the active one while the settings have them all.
pub fn ps5_pro_preset_values() -> Result<Values> {
    let mut values = ps5_pro_values_for(detect_gpu());
    values.retain(|key, _| !PLAYERS_OWN.contains(&key.as_str()));
    Ok(parse(&rewrite("", &values)?))
}

pub fn apply_ps5_pro_preset(data_dir: &Path) -> Result<Values> {
    apply_ps5_pro_preset_for(data_dir, detect_gpu())
}

pub fn restore_settings_backup(data_dir: &Path) -> Result<Values> {
    let backup = backup_path(data_dir);
    let before = fs::read(&backup).with_context(|| format!("Reading {}", backup.display()))?;
    atomic_write(&path(data_dir), &before)?;
    fs::remove_file(&backup).with_context(|| format!("Removing {}", backup.display()))?;
    load(data_dir)
}

// ---------------------------------------------------------------------------
// R&S Studio 4 Deep Hardware Graphics Profiles (Low / Medium / PS5 Pro / Ultra)
// Every key and value is strictly validated against `crates/larp-game/src/settings.rs`.
// Safety clamps preserved: global_illumination_quality <= "high",
// volumetrics_raymarch_resolution_unclamped = "off", tree_tessellation_enabled = "off",
// vrs_enabled = "off", directional_screen_space_shadow_quality = "0",
// async_compute_enabled = "off".
// ---------------------------------------------------------------------------

pub const LOW_PROFILE_PRESET: &[(&str, &str)] = &[
    ("upscaler_mode", "balanced"),
    ("upscaler_sharpening", "0.3"),
    ("upscaler_sharpener", "rcas"),
    ("ray_reconstruction", "off"),
    ("beer_rr", "off"),
    ("frame_generation", "2x"),
    ("frame_rate", "60"),
    ("motion_blur", "off"),
    ("depth_of_field", "off"),
    ("draw_scale", "80%"),
    ("crowd_density", "75%"),
    ("traffic_density", "75%"),
    ("texture_detail", "full"),
    ("texture_quality", "high"),
    ("texture_streaming_quality", "low"),
    ("ped_max_texture_quality", "high"),
    ("ped_prop_max_texture_quality", "high"),
    ("vehicle_max_texture_quality", "high"),
    ("weapon_max_texture_quality", "high"),
    ("decal_quality", "medium"),
    ("vehicle_hd_count", "1"),
    ("bvh_quality", "low"),
    ("rt_directional_shadows", "low"),
    ("rt_local_shadows", "low"),
    ("rt_lod_light_shadows", "off"),
    ("rt_dynamic_shadows", "off"),
    ("global_illumination_quality", "medium"),
    ("lighting_quality", "medium"),
    ("reflection_quality", "low"),
    ("mirror_quality", "low"),
    ("directional_shadow_quality", "medium"),
    ("local_shadow_quality", "low"),
    ("shadow_soft_shadows", "low"),
    ("shadow_alpha_shadow_quality", "low"),
    ("shadow_alpha_tinted_shadows", "off"),
    ("shadow_grass_shadows", "low"),
    ("shadow_long_shadows", "off"),
    ("shadow_particle_shadows", "off"),
    ("directional_screen_space_shadow_quality", "0"),
    ("volumetrics_quality", "low"),
    ("volumetrics_lighting_quality", "low"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_quality", "medium"),
    ("water_lighting_quality", "low"),
    ("water_simulation_quality", "low"),
    ("water_surface_wave_sim_quality", "medium"),
    ("particle_quality", "medium"),
    ("subsurface_scatter_quality", "medium"),
    ("tessellation", "low"),
    ("pom_quality", "low"),
    ("deepsurface_quality", "low"),
    ("fur_display_quality", "low"),
    ("hair_gpu_memory_budget", "low"),
    ("hair_simulation_quality", "low"),
    ("tree_tessellation_enabled", "off"),
    ("async_compute_enabled", "off"),
    ("vrs_enabled", "off"),
    ("map_msaa", "off"),
    ("timecycle_quality", "low"),
    ("desired_fps", "60"),
];

pub const MEDIUM_PROFILE_PRESET: &[(&str, &str)] = &[
    ("upscaler_mode", "quality"),
    ("upscaler_sharpening", "0.2"),
    ("upscaler_sharpener", "rcas"),
    ("ray_reconstruction", "off"),
    ("beer_rr", "off"),
    ("frame_generation", "2x"),
    ("frame_rate", "60"),
    ("motion_blur", "off"),
    ("draw_scale", "100%"),
    ("crowd_density", "100%"),
    ("traffic_density", "100%"),
    ("texture_detail", "full"),
    ("texture_quality", "high"),
    ("texture_streaming_quality", "medium"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "high"),
    ("vehicle_max_texture_quality", "ultra"),
    ("weapon_max_texture_quality", "high"),
    ("decal_quality", "high"),
    ("vehicle_hd_count", "2"),
    ("bvh_quality", "medium"),
    ("rt_directional_shadows", "low"),
    ("rt_local_shadows", "medium"),
    ("rt_lod_light_shadows", "off"),
    ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"),
    ("lighting_quality", "high"),
    ("reflection_quality", "medium"),
    ("mirror_quality", "medium"),
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "medium"),
    ("shadow_soft_shadows", "medium"),
    ("shadow_alpha_shadow_quality", "medium"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "medium"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("directional_screen_space_shadow_quality", "0"),
    ("volumetrics_quality", "medium"),
    ("volumetrics_lighting_quality", "low"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_quality", "high"),
    ("water_lighting_quality", "medium"),
    ("water_simulation_quality", "medium"),
    ("water_surface_wave_sim_quality", "high"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "medium"),
    ("pom_quality", "medium"),
    ("deepsurface_quality", "medium"),
    ("fur_display_quality", "medium"),
    ("hair_gpu_memory_budget", "medium"),
    ("hair_simulation_quality", "medium"),
    ("tree_tessellation_enabled", "off"),
    ("async_compute_enabled", "off"),
    ("vrs_enabled", "off"),
    ("map_msaa", "on"),
    ("timecycle_quality", "medium"),
    ("desired_fps", "60"),
];

pub const ULTRA_PROFILE_PRESET: &[(&str, &str)] = &[
    ("upscaler_mode", "quality"),
    ("upscaler_sharpening", "0.2"),
    ("upscaler_sharpener", "rcas"),
    ("ray_reconstruction", "on"),
    ("beer_rr", "on"),
    ("frame_generation", "2x"),
    ("frame_rate", "120"),
    ("motion_blur", "off"),
    ("draw_scale", "100%"),
    ("crowd_density", "100%"),
    ("traffic_density", "100%"),
    ("texture_detail", "full"),
    ("texture_quality", "ultra"),
    ("texture_streaming_quality", "ultra"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("vehicle_max_texture_quality", "ultra"),
    ("weapon_max_texture_quality", "ultra"),
    ("decal_quality", "ultra"),
    ("vehicle_hd_count", "6"),
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "high"),
    ("rt_local_shadows", "high"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    // Keep GI at high: ultra GI causes white outdoor fog in this engine build.
    ("global_illumination_quality", "high"),
    ("lighting_quality", "ultra"),
    ("reflection_quality", "ultra"),
    ("mirror_quality", "ultra"),
    ("directional_shadow_quality", "ultra"),
    ("local_shadow_quality", "high"),
    ("shadow_soft_shadows", "ultra"),
    ("shadow_alpha_shadow_quality", "ultra"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("directional_screen_space_shadow_quality", "0"),
    ("volumetrics_quality", "high"),
    ("volumetrics_lighting_quality", "high"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_quality", "ultra"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "ultra"),
    ("particle_quality", "ultra"),
    ("subsurface_scatter_quality", "ultra"),
    ("tessellation", "high"),
    ("pom_quality", "ultra"),
    ("deepsurface_quality", "ultra"),
    ("fur_display_quality", "high"),
    ("hair_gpu_memory_budget", "ultra"),
    ("hair_simulation_quality", "high"),
    ("tree_tessellation_enabled", "off"),
    ("async_compute_enabled", "off"),
    ("vrs_enabled", "off"),
    ("map_msaa", "on"),
    ("timecycle_quality", "high"),
    ("desired_fps", "60"),
];

pub(crate) fn hardware_profile_values_for(id: &str, gpu: Option<GpuPresetProfile>) -> Result<(Values, &'static str)> {
    let vram_bytes = gpu.as_ref().map(|g| g.vram_bytes).unwrap_or(0);
    let (table, default_console) = match id {
        "low" => (LOW_PROFILE_PRESET, "series-s"),
        "medium" => (MEDIUM_PROFILE_PRESET, "series-s"),
        "ps5_pro" => (MEDIUM_PROFILE_PRESET, "series-s"),
        "ultra" => (ULTRA_PROFILE_PRESET, "series-s"),
        _ => anyhow::bail!("Unknown hardware profile: {id}"),
    };
    let mut values: Values = table.iter().map(|&(k, v)| (k.into(), v.into())).collect();
    // Legacy / GTX Edition defaults: never force DLSS / Ray Reconstruction / DLSS 5 on non-RTX cards.
    values.insert("ray_reconstruction".into(), "off".into());
    values.insert("beer_rr".into(), "off".into());
    values.insert("neural_rendering".into(), "off".into());
    values.insert("motion_blur".into(), "off".into());
    values.insert("depth_of_field".into(), "off".into());
    values.insert("heat_haze".into(), "off".into());
    values.insert("upscaler_sharpening".into(), "0.7".into());
    values.insert("upscaler_sharpener".into(), "rcas".into());
    match gpu.as_ref() {
        Some(g) if g.vendor_id == VENDOR_INTEL => {
            values.insert("upscaler".into(), "xess".into());
            values.insert("frame_generator".into(), "xess".into());
            values.insert("reflex".into(), "off".into());
        }
        Some(g) if g.vendor_id == VENDOR_AMD => {
            values.insert("upscaler".into(), "fsr".into());
            values.insert("frame_generator".into(), "mvfg".into());
            values.insert("reflex".into(), "off".into());
        }
        _ => {
            // NVIDIA GTX 10 / GTX 16 / Volta: FSR + MVFG (verified on GTX 1080 Ti at 30 base / 60–90 presented).
            values.insert("upscaler".into(), "fsr".into());
            values.insert("frame_generator".into(), "mvfg".into());
            values.insert("reflex".into(), "boost".into());
        }
    }
    match id {
        "low" => {
            values.insert("upscaler_mode".into(), "balanced".into());
            values.insert("frame_generation".into(), "2x".into());
            values.insert("frame_rate".into(), "60".into());
        }
        "medium" => {
            values.insert("upscaler_mode".into(), "balanced".into());
            values.insert("frame_generation".into(), "2x".into());
            values.insert("frame_rate".into(), "60".into());
        }
        "ps5_pro" => {
            // Tuned GTX 1080 Ti / 8–11 GB+ Legacy preset (verified PascalVODKA 3x MVFG + high visuals).
            values.insert("upscaler_mode".into(), "quality".into());
            values.insert(
                "frame_generation".into(),
                if vram_bytes == 0 || vram_bytes >= SMALL_6G_VRAM_MAX_BYTES {
                    "3x"
                } else {
                    "2x"
                }
                .into(),
            );
            values.insert("frame_rate".into(), "60".into());
            values.insert("texture_quality".into(), "high".into());
            values.insert("lighting_quality".into(), "high".into());
            values.insert("shadow_soft_shadows".into(), "high".into());
            values.insert("water_quality".into(), "high".into());
        }
        "ultra" => {
            values.insert("upscaler_mode".into(), "quality".into());
            values.insert(
                "frame_generation".into(),
                if vram_bytes == 0 || vram_bytes >= MID_8G_VRAM_MAX_BYTES {
                    "3x"
                } else {
                    "2x"
                }
                .into(),
            );
            values.insert("frame_rate".into(), "60".into());
        }
        _ => {}
    }
    clamp_graphics_for_low_vram(&mut values, id, vram_bytes);
    Ok((values, default_console))
}

pub(crate) fn apply_hardware_profile_for(
    data_dir: &Path,
    config: &mut crate::config::Config,
    profile_id: &str,
    gpu: Option<GpuPresetProfile>,
) -> Result<(Values, &'static str)> {
    let vram_bytes = gpu.as_ref().map_or(0, |g| g.vram_bytes);
    let is_4g = vram_bytes > 0 && vram_bytes < TINY_4G_VRAM_MAX_BYTES;
    let is_6g = vram_bytes >= TINY_4G_VRAM_MAX_BYTES && vram_bytes < SMALL_6G_VRAM_MAX_BYTES;
    let is_8g = vram_bytes >= SMALL_6G_VRAM_MAX_BYTES && vram_bytes < MID_8G_VRAM_MAX_BYTES;
    let is_10g = vram_bytes >= MID_8G_VRAM_MAX_BYTES && vram_bytes < RR_PRESET_MIN_VRAM_BYTES;
    let (profile_vals, console) = hardware_profile_values_for(profile_id, gpu)?;
    let mut full: Values = SETTINGS
        .iter()
        .filter(|def| !def.ini_only() && !def.at_launch())
        .filter(|def| def.page == Page::Untested || PICTURE_QUALITY.contains(&def.key))
        .map(|def| (def.key.into(), DEFAULT.into()))
        .collect();
    full.extend(profile_vals);
    let saved = backup_and_write(data_dir, |text| rewrite(&without_native_quality(text), &full))?;

    config.hardware_profile = profile_id.into();
    config.launch.engine = crate::config::ENGINE_CLASSIC.into();
    config.launch.console = console.into();
    config.launch.mip_bias = Some(if is_4g {
        -0.5
    } else if is_6g || matches!(profile_id, "low" | "medium") {
        -0.75
    } else {
        -0.58
    });
    config.launch.mip_bias_mode = "stable".into();
    config.launch.weather_fix = true;
    config.launch.use_mfg_unlocker = false;
    config.launch.pascal_lighting = true;
    config.launch.lighting_split = "off".into();
    config.launch.raw_shadows = "off".into();
    config.launch.sun_leaf_shadows = false;
    config.launch.rt_ultra = "off".into();
    config.launch.aniso_all = !is_4g;
    config.launch.rcas_tiled = true;
    config.launch.async_bvh_builds = "off".into();
    if config.launch.cpu_profile.trim().is_empty()
        || !crate::cpu_profile::is_known(&config.launch.cpu_profile)
    {
        config.launch.cpu_profile = "auto".into();
    }
    config.launch.texture_policy = Some("vram".into());
    if is_4g {
        config.launch.kept_mips_mb = Some(32);
        config.launch.stream_budget = Some(1280);
    } else if is_6g {
        config.launch.kept_mips_mb = Some(64);
        config.launch.stream_budget = Some(1792);
    } else if is_8g {
        config.launch.kept_mips_mb = Some(192);
        config.launch.stream_budget = Some(match profile_id {
            "low" => 3072,
            "medium" => 3200,
            _ => 3400,
        });
    } else if is_10g {
        config.launch.kept_mips_mb = Some(224);
        config.launch.stream_budget = Some(4096);
    } else {
        config.launch.kept_mips_mb = Some(256);
        config.launch.stream_budget = Some(4608);
    }
    if let Some(clamped) = clamp_legacy_resolution_for_vram(&config.launch.resolution, vram_bytes) {
        config.launch.resolution = clamped.into();
    }
    Ok((saved, console))
}

pub fn apply_hardware_profile(
    data_dir: &Path,
    config: &mut crate::config::Config,
    profile_id: &str,
) -> Result<(Values, &'static str)> {
    apply_hardware_profile_for(data_dir, config, profile_id, detect_gpu())
}

/// Auto-seeds a community-tuned Legacy `settings.ini` when a fresh install has none
/// (or an empty file) so users never boot into blurry 544p FSR with MVFG Off.
pub(crate) fn ensure_initial_legacy_settings_for(
    data_dir: &Path,
    config: &mut crate::config::Config,
    gpu: Option<GpuPresetProfile>,
) -> Result<Option<&'static str>> {
    if !load(data_dir)?.is_empty() {
        return Ok(None);
    }
    let profile = recommended_profile_for_vram(gpu.as_ref().map_or(0, |g| g.vram_bytes));
    apply_hardware_profile_for(data_dir, config, profile, gpu)?;
    Ok(Some(profile))
}

pub fn ensure_initial_legacy_settings(
    data_dir: &Path,
    config: &mut crate::config::Config,
) -> Result<Option<&'static str>> {
    ensure_initial_legacy_settings_for(data_dir, config, detect_gpu())
}

fn comment_only(line: &str) -> Option<String> {
    let (_, value) = line.split_once('=')?;
    let i = value.find([';', '#'])?;
    let leading = &line[..line.len() - line.trim_start().len()];
    Some(format!("{leading}{}", &value[i..]))
}

fn rewrite(text: &str, changes: &Values) -> Result<String> {
    let defs: HashMap<_, _> = SETTINGS.iter().filter(|def| !def.ini_only()).map(|def| (def.key, def)).collect();
    for (key, value) in changes {
        let def = defs
            .get(key.as_str())
            .with_context(|| format!("Unknown setting {key}"))?;
        ensure!(!def.at_launch(), "{key} is a launch setting");
        ensure!(
            value == DEFAULT || def.choices.iter().any(|choice| choice.text == value),
            "Invalid value for {}",
            def.label
        );
    }

    let (bom, source) = text
        .strip_prefix('\u{feff}')
        .map_or(("", text), |source| ("\u{feff}", source));
    let newline = if source.contains("\r\n") || source.is_empty() {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<_> = source.lines().collect();
    let last: HashMap<_, _> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| entry(line).map(|(key, _)| (key, i)))
        .collect();
    let mut explicit_defaults = HashSet::new();
    for (key, value) in lines.iter().filter_map(|line| entry(line)) {
        if let Some(def) = defs.get(key)
            && let Some(value) = parse_value(def, value)
        {
            if value == DEFAULT {
                explicit_defaults.insert(key);
            } else {
                explicit_defaults.remove(key);
            }
        }
    }
    let mut written = HashSet::new();
    let mut out = Vec::with_capacity(lines.len() + changes.len());
    for (i, line) in lines.into_iter().enumerate() {
        let Some((key, value)) = entry(line) else {
            out.push(line.to_owned());
            continue;
        };
        let Some(def) = defs.get(key) else {
            out.push(line.to_owned());
            continue;
        };

        if let Some(new) = changes.get(key) {
            if new != DEFAULT && last.get(key) == Some(&i) {
                let (prefix, value) = line.split_once('=').unwrap();
                let after_indent = value.trim_start();
                let whitespace = &value[..value.len() - after_indent.len()];
                let suffix = after_indent.find([';', '#']).map_or("", |pos| {
                    let start = after_indent[..pos].trim_end().len();
                    &after_indent[start..]
                });
                let suffix = if suffix.starts_with([';', '#']) {
                    format!(" {suffix}")
                } else {
                    suffix.to_owned()
                };
                out.push(format!("{prefix}={whitespace}{new}{suffix}"));
                written.insert(key);
            } else if let Some(comment) = comment_only(line) {
                out.push(comment);
            }
        } else if def.at_launch()
            || explicit_defaults.contains(key)
            || value.eq_ignore_ascii_case(DEFAULT)
        {
            if let Some(comment) = comment_only(line) {
                out.push(comment);
            }
        } else {
            out.push(line.to_owned());
        }
    }

    for (page, section) in [(Page::Picture, "picture"), (Page::Untested, "untested")] {
        let additions: Vec<_> = SETTINGS
            .iter()
            .filter_map(|def| {
                let value = changes.get(def.key)?;
                (def.page == page && value != DEFAULT && !written.contains(def.key))
                    .then(|| format!("{} = {value}", def.key))
            })
            .collect();
        if additions.is_empty() {
            continue;
        }
        let header = format!("[{section}]");
        if let Some(start) = out
            .iter()
            .rposition(|line| line.trim().eq_ignore_ascii_case(&header))
        {
            let end = out[start + 1..]
                .iter()
                .position(|line| line.trim_start().starts_with('['))
                .map_or(out.len(), |next| start + 1 + next);
            let after = (start + 1..end)
                .rev()
                .find(|i| entry(&out[*i]).is_some())
                .unwrap_or(start);
            out.splice(after + 1..after + 1, additions);
        } else {
            if out.last().is_some_and(|line| !line.is_empty()) {
                out.push(String::new());
            }
            out.push(header);
            out.extend(additions);
        }
    }

    if out.is_empty() {
        return Ok(bom.to_owned());
    }
    Ok(format!("{bom}{}{newline}", out.join(newline)))
}

pub fn save(data_dir: &Path, changes: &Values) -> Result<Values> {
    let path = path(data_dir);
    let before = read_optional(&path)?;
    let after = rewrite(&before, changes)?;
    if before != after || !path.exists() {
        atomic_write(&path, after.as_bytes())?;
    }
    Ok(parse(&after))
}

#[cfg(test)]
mod tests {
    #[test]
    fn console_presets_reset_quality_and_keep_display_choices() {
        let values = console_values("series-s");
        assert_eq!(values["upscaler_mode"], "balanced");
        assert_eq!(values["ray_reconstruction"], "off");
        assert_eq!(values["vehicle_max_texture_quality"], DEFAULT);
        assert_eq!(values["bvh_quality"], DEFAULT);
        let x = console_values("series-x");
        assert_eq!(x["upscaler_mode"], "quality");
        assert_eq!(x["ray_reconstruction"], DEFAULT);
        assert_eq!(x["vehicle_max_texture_quality"], "ultra");
        assert_eq!(x["bvh_quality"], DEFAULT);
        for key in PLAYERS_OWN.iter().chain(&["upscaler"]) {
            assert!(!values.contains_key(*key) && !x.contains_key(*key), "{key}");
        }
        // Every key and value is one rewrite accepts, and the three presets differ.
        rewrite("", &values).unwrap();
        rewrite("", &x).unwrap();
        assert_ne!(parse(&rewrite("", &x).unwrap()), parse(&rewrite("", &ps5_pro_values()).unwrap()));
        // Merged into a player's file: quality overrides go, other lines stay.
        let before = "hdr = on\r\nbvh_quality = ultra\r\nupscaler_mode = quality\r\n";
        let after = parse(&rewrite(before, &values).unwrap());
        assert_eq!(after.get("hdr").map(String::as_str), Some("on"));
        assert_eq!(after.get("upscaler_mode").map(String::as_str), Some("balanced"));
        assert!(after.get("bvh_quality").is_none_or(|v| v == DEFAULT));
        assert!(series_x_for_vram(12 << 30) && series_x_for_vram(11 << 30));
        assert!(!series_x_for_vram(10 << 30) && !series_x_for_vram(8 << 30) && !series_x_for_vram(0));
    }

    use super::*;

    fn make_gpu(vendor_id: u32, vram_bytes: u64, name: &str) -> GpuPresetProfile {
        GpuPresetProfile {
            vendor_id,
            vram_bytes,
            name: name.into(),
        }
    }

    #[test]
    fn all_four_hardware_profiles_validate_and_round_trip() {
        let gpu_nv_16 = Some(make_gpu(VENDOR_NVIDIA, 16 << 30, "NVIDIA GeForce RTX 4080"));
        let gpu_nv_8 = Some(make_gpu(VENDOR_NVIDIA, 8 << 30, "NVIDIA GeForce RTX 3070"));
        for id in ["low", "medium", "ps5_pro", "ultra"] {
            for gpu in [&gpu_nv_8, &gpu_nv_16, &None] {
                let (vals, console) = hardware_profile_values_for(id, gpu.clone()).unwrap();
                assert!(matches!(console, "series-s" | "series-x"));
                assert_ne!(vals.get("global_illumination_quality").map(String::as_str), Some("ultra"), "{id}: GI ultra causes white fog");
                assert_eq!(vals.get("volumetrics_raymarch_resolution_unclamped").map(String::as_str), Some("off"), "{id}");
                assert_eq!(vals.get("tree_tessellation_enabled").map(String::as_str), Some("off"), "{id}");
                assert_eq!(vals.get("vrs_enabled").map(String::as_str), Some("off"), "{id}");
                assert_eq!(vals.get("directional_screen_space_shadow_quality").map(String::as_str), Some("0"), "{id}");
                let written = rewrite("", &vals).unwrap();
                let parsed = parse(&written);
                for (k, v) in &vals {
                    assert_eq!(parsed.get(k), Some(v), "{id} key {k} mismatch");
                }
            }
        }
    }

    #[test]
    fn nvidia_dlss_fg_detection_separates_rtx_20_30_from_40_50() {
        for supported in [
            "NVIDIA GeForce RTX 4060",
            "NVIDIA GeForce RTX 4070 SUPER",
            "NVIDIA GeForce RTX 4080 Laptop GPU",
            "NVIDIA GeForce RTX 4090",
            "NVIDIA GeForce RTX 5070 Ti",
            "NVIDIA GeForce RTX 5090",
            "NVIDIA RTX 4000 Ada Generation",
            "NVIDIA RTX 2000 Ada Generation",
            "NVIDIA RTX PRO 6000 Blackwell",
        ] {
            assert!(nvidia_supports_dlss_fg(supported), "expected DLSS FG support for {supported}");
        }
        for unsupported in [
            "NVIDIA GeForce RTX 2060 SUPER",
            "NVIDIA GeForce RTX 2080 Ti",
            "NVIDIA GeForce RTX 3060 Laptop GPU",
            "NVIDIA GeForce RTX 3080 Ti",
            "NVIDIA GeForce RTX 3090 Ti",
            "NVIDIA GeForce GTX 1080 Ti",
            "NVIDIA TITAN RTX",
            "NVIDIA Quadro RTX 6000",
            "NVIDIA RTX A6000",
        ] {
            assert!(!nvidia_supports_dlss_fg(unsupported), "expected NO DLSS FG support for {unsupported}");
        }
    }

    #[test]
    fn apply_hardware_profile_uses_fsr_and_mvfg_for_legacy_gpus_and_preserves_cpu_profile() {
        let dir = tempfile::tempdir().unwrap();
        let gtx1080ti = Some(make_gpu(VENDOR_NVIDIA, 11 << 30, "NVIDIA GeForce GTX 1080 Ti"));
        let rx5700xt = Some(make_gpu(VENDOR_AMD, 8 << 30, "AMD Radeon RX 5700 XT"));

        let mut cfg = crate::config::Config::default();
        cfg.launch.cpu_profile = "hybrid".into();
        cfg.launch.use_mfg_unlocker = true;

        for profile in ["low", "medium", "ps5_pro", "ultra"] {
            let (vals, _) = apply_hardware_profile_for(dir.path(), &mut cfg, profile, gtx1080ti.clone()).unwrap();
            assert_eq!(vals.get("upscaler").map(String::as_str), Some("fsr"), "{profile}");
            assert_eq!(vals.get("frame_generator").map(String::as_str), Some("mvfg"), "{profile} on GTX 1080 Ti uses MVFG");
            assert_eq!(vals.get("ray_reconstruction").map(String::as_str), Some("off"), "{profile}");
            assert_eq!(vals.get("neural_rendering").map(String::as_str), Some("off"), "{profile}");
            assert!(!cfg.launch.use_mfg_unlocker, "{profile} must disable MFG-Unlocker");
            assert!(cfg.launch.pascal_lighting, "{profile} enables Pascal ambient lighting");
            assert_eq!(cfg.launch.lighting_split, "off", "{profile} keeps lighting_split off");
            assert_eq!(cfg.launch.cpu_profile, "hybrid", "{profile} must preserve cpu_profile");
        }

        for profile in ["low", "medium", "ps5_pro", "ultra"] {
            let (vals, _) = apply_hardware_profile_for(dir.path(), &mut cfg, profile, rx5700xt.clone()).unwrap();
            assert_eq!(vals.get("upscaler").map(String::as_str), Some("fsr"), "{profile}");
            assert_eq!(vals.get("frame_generator").map(String::as_str), Some("mvfg"), "{profile}");
            assert!(!cfg.launch.use_mfg_unlocker, "{profile}");
            assert_eq!(cfg.launch.cpu_profile, "hybrid", "{profile}");
        }
    }

    #[test]
    fn ps5_pro_preset_matches_title_choices_and_round_trips() {
        let changes = ps5_pro_values();
        assert_eq!(changes.len(), PS5_PRO_PRESET.len(), "duplicate preset key");
        assert!(!changes.contains_key("hdr"));
        assert_eq!(changes["global_illumination_quality"], "high");
        assert_eq!(changes["timecycle_quality"], "medium");
        assert_eq!(changes["volumetrics_quality"], "medium");
        assert_eq!(changes["volumetrics_lighting_quality"], "medium");
        assert!(!changes.contains_key("graphics_quality_preset"));
        assert_eq!(changes["draw_scale"], "100%");
        assert_eq!(changes["directional_screen_space_shadow_quality"], "0");
        assert_eq!(changes["local_shadow_quality"], "high");
        assert_eq!(changes["directional_shadow_quality"], "high");
        assert_eq!(changes["shadow_soft_shadows"], "high");
        assert_eq!(changes["async_compute_enabled"], "off");
        assert_eq!(changes["vrs_enabled"], "off");
        assert_eq!(changes["tree_tessellation_enabled"], "off");
        assert_eq!(changes["volumetrics_raymarch_resolution_unclamped"], "off");
        for &(key, value) in PS5_PRO_PRESET {
            let def = SETTINGS.iter().find(|def| def.key == key).unwrap();
            assert!(
                def.choices.iter().any(|choice| choice.text == value),
                "{key} = {value}"
            );
        }
        assert_eq!(parse(&rewrite("", &changes).unwrap()), changes);
    }

    #[test]
    fn ps5_pro_uses_dxgi_preference_and_recovers_from_display_order() {
        let integrated = make_gpu(VENDOR_INTEL, 0, "Intel UHD Graphics");
        let amd = make_gpu(VENDOR_AMD, 8 << 30, "AMD Radeon RX 6600 XT");
        let nv = make_gpu(VENDOR_NVIDIA, 16 << 30, "NVIDIA GeForce RTX 4080");
        assert_eq!(pick_gpu(&[], false), None);
        assert_eq!(pick_gpu(&[integrated.clone()], true), Some(integrated.clone()));
        assert_eq!(pick_gpu(&[integrated.clone(), amd.clone(), nv.clone()], true), Some(amd.clone()));
        assert_eq!(pick_gpu(&[integrated, amd, nv.clone()], false), Some(nv));
    }

    #[test]
    fn ps5_pro_replaces_stale_graphics_settings_at_vram_boundaries() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let stale = concat!(
            "[picture]\nhdr = on\nhdr_brightness = 100\nhdr_paper_white = 500\n",
            "hdr_peak_brightness = 4000\nhdr_black_level = 100\ngamma = 30\nexposure = 10\n",
            "neural_rendering = on\nupscaler = dlss\nray_reconstruction = on\n",
            "[untested]\nhdr = 1\nray_reconstruction = 1\ngraphics_quality_preset = 3\n",
            "global_illumination_quality = ultra\nvolumetrics_raymarch_resolution_unclamped = on\n",
        );
        for (vendor_id, vram_bytes, backend, rr, streaming) in [
            (VENDOR_NVIDIA, 0, "dlss", "off", "medium"),
            (VENDOR_NVIDIA, 10 << 30, "dlss", "off", "medium"),
            (VENDOR_NVIDIA, (11 << 30) - 1, "dlss", "off", "medium"),
            (VENDOR_NVIDIA, 11 << 30, "dlss", "on", "medium"),
            (VENDOR_NVIDIA, 12 << 30, "dlss", "on", "medium"),
            (VENDOR_INTEL, (14 << 30) - 1, "xess", "off", "medium"),
            (VENDOR_AMD, 14 << 30, "fsr", "off", "high"),
            (0xffff, 16 << 30, "fsr", "off", "high"),
        ] {
            atomic_write(&path(dir), stale.as_bytes()).unwrap();
            let gpu = Some(make_gpu(vendor_id, vram_bytes, ""));
            let values = apply_ps5_pro_preset_for(dir, gpu.clone()).unwrap();
            assert_eq!(values, load(dir).unwrap());
            // The player's HDR with its calibration, gamma and exposure are kept.
            let screen =
                ["hdr", "hdr_peak_brightness", "hdr_black_level", "hdr_brightness", "hdr_paper_white", "gamma", "exposure"];
            let kept = parse(stale);
            for key in screen {
                assert_eq!(values.get(key), kept.get(key), "{key}");
            }
            let mut graphics = values.clone();
            graphics.retain(|key, _| !screen.contains(&key.as_str()));
            assert_eq!(graphics, ps5_pro_values_for(gpu));
            assert_eq!(values["upscaler"], backend);
            assert_eq!(values["frame_generator"], backend);
            assert_eq!(values["ray_reconstruction"], rr);
            assert_eq!(values["texture_streaming_quality"], streaming);
            assert_eq!(
                values["reflex"],
                if vendor_id == VENDOR_NVIDIA {
                    "on"
                } else {
                    "off"
                }
            );
            let text = read_optional(&path(dir)).unwrap();
            for key in graphics.keys() {
                assert_eq!(text.lines().filter_map(entry).filter(|(k, _)| k == key).count(), 1, "{key}");
            }
            for key in ["neural_rendering", "graphics_quality_preset"] {
                assert!(!text.contains(key), "{key}");
            }
            assert_eq!(fs::read(backup_path(dir)).unwrap(), stale.as_bytes());
        }
    }

    #[test]
    fn ps5_pro_preset_guards_upscaler_and_ray_reconstruction_by_gpu_and_vram() {
        let gib = 1024 * 1024 * 1024u64;
        // 16 GB RTX 40 NVIDIA keeps DLSS + DLSS FG + Ray Reconstruction
        let nv16 = ps5_pro_values_for(Some(make_gpu(VENDOR_NVIDIA, 16 * gib, "NVIDIA GeForce RTX 4080")));
        assert_eq!(nv16["draw_scale"], "100%");
        assert_eq!(nv16["upscaler"], "dlss");
        assert_eq!(nv16["frame_generator"], "dlss");
        assert_eq!(nv16["ray_reconstruction"], "on");

        // 12 GB RTX 3080 Ti keeps DLSS upscaler + Ray Reconstruction, switches frame_generator to XeSS
        let rtx3080ti = ps5_pro_values_for(Some(make_gpu(VENDOR_NVIDIA, 12 * gib, "NVIDIA GeForce RTX 3080 Ti")));
        assert_eq!(rtx3080ti["upscaler"], "dlss");
        assert_eq!(rtx3080ti["frame_generator"], "xess");
        assert_eq!(rtx3080ti["ray_reconstruction"], "on");

        // 8 GB RTX 3070 keeps DLSS upscaler, switches frame_generator to XeSS and turns Ray Reconstruction off
        let nv8 = ps5_pro_values_for(Some(make_gpu(VENDOR_NVIDIA, 8 * gib, "NVIDIA GeForce RTX 3070")));
        assert_eq!(nv8["upscaler"], "dlss");
        assert_eq!(nv8["frame_generator"], "xess");
        assert_eq!(nv8["ray_reconstruction"], "off");

        // AMD switches to FSR and turns Ray Reconstruction off
        let amd16 = ps5_pro_values_for(Some(make_gpu(VENDOR_AMD, 16 * gib, "AMD Radeon RX 7900 XTX")));
        assert_eq!(amd16["upscaler"], "fsr");
        assert_eq!(amd16["frame_generator"], "fsr");
        assert_eq!(amd16["ray_reconstruction"], "off");

        // Intel switches to XeSS and turns Ray Reconstruction off
        let intel12 = ps5_pro_values_for(Some(make_gpu(VENDOR_INTEL, 12 * gib, "Intel Arc B580")));
        assert_eq!(intel12["upscaler"], "xess");
        assert_eq!(intel12["frame_generator"], "xess");
        assert_eq!(intel12["ray_reconstruction"], "off");

        // Unknown / undetected GPU never forces Ray Reconstruction on blindly
        let unknown = ps5_pro_values_for(None);
        assert!(!unknown.contains_key("upscaler"));
        assert!(!unknown.contains_key("frame_generator"));
        assert_eq!(unknown["ray_reconstruction"], "off");
        assert_eq!(unknown["texture_streaming_quality"], "medium");
        assert_eq!(parse(&rewrite("", &unknown).unwrap()), unknown);
    }

    #[test]
    fn ps5_pro_has_max_ray_tracing_beside_ray_reconstruction() {
        let card = |vendor_id, vram_bytes| Some(make_gpu(vendor_id, vram_bytes, ""));
        for vram in [11 << 30, 16 << 30, 32 << 30] {
            let pro = ps5_pro_values_for(card(VENDOR_NVIDIA, vram));
            let picked = ["upscaler", "ray_reconstruction", "beer_rr"].map(|key| pro[key].as_str());
            assert_eq!(picked, ["dlss", "on", "on"]);
            assert!(pro.iter().all(|(key, value)| valid_choice(key, value)), "{pro:?}");
        }
        for gpu in [None, card(VENDOR_NVIDIA, 8 << 30), card(VENDOR_AMD, 24 << 30), card(VENDOR_INTEL, 16 << 30)] {
            let pro = ps5_pro_values_for(gpu);
            assert_eq!((pro["ray_reconstruction"].as_str(), pro["beer_rr"].as_str()), ("off", "off"));
        }
        for console in ["series-s", "series-x"] {
            assert_eq!(console_values(console)["beer_rr"], DEFAULT);
        }
    }

    #[test]
    fn ps5_pro_changes_graphics_options_only() {
        let nv16 = Some(make_gpu(VENDOR_NVIDIA, 16 << 30, "NVIDIA GeForce RTX 4080"));
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        // One line for every option that is no graphics quality, none of them the preset's own.
        let own: Values = SETTINGS
            .iter()
            .filter(|def| !def.ini_only() && !def.at_launch())
            .filter(|def| def.page == Page::Picture && !PICTURE_QUALITY.contains(&def.key))
            .map(|def| {
                let preset = PS5_PRO_PRESET.iter().find(|(key, _)| *key == def.key).map(|&(_, value)| value);
                let choice = def.choices.iter().find(|choice| Some(choice.text) != preset).unwrap();
                (def.key.into(), choice.text.into())
            })
            .collect();
        for key in PLAYERS_OWN.iter().chain(&["hdr", "dark_edges", "vignette", "depth_of_field", "crowd_density"]) {
            assert!(own.contains_key(*key), "{key}");
        }
        let mut before = own.clone();
        before.extend([("tree_quality", "high"), ("upscaler", "fsr")].map(|(key, value)| (key.into(), value.into())));
        atomic_write(&path(dir), rewrite("; mine\r\nnewer_key = 1\r\n", &before).unwrap().as_bytes()).unwrap();
        let applied = apply_ps5_pro_preset_for(dir, nv16.clone()).unwrap();
        for (key, value) in &own {
            assert_eq!(applied.get(key), Some(value), "{key} is the player's");
        }
        for (key, value) in ps5_pro_values_for(nv16.clone()) {
            assert!(PLAYERS_OWN.contains(&key.as_str()) || applied[&key] == value, "{key}");
        }
        assert!(!applied.contains_key("tree_quality"), "a graphics quality the preset does not name");
        let text = read_optional(&path(dir)).unwrap();
        assert!(text.contains("; mine") && text.contains("newer_key = 1"));
        // A player without choices of their own gets the preset's: 60 FPS, Reflex on.
        atomic_write(&path(dir), b"").unwrap();
        assert_eq!(apply_ps5_pro_preset_for(dir, nv16.clone()).unwrap(), ps5_pro_values_for(nv16));
        assert!(ps5_pro_preset_values().unwrap().keys().all(|key| !PLAYERS_OWN.contains(&key.as_str())));
    }

    #[test]
    fn ps5_pro_preset_replaces_overrides_and_restores_exact_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let original = concat!(
            "\u{feff}; custom settings\r\n[picture]\r\nhdr = on ; keep this\n",
            "frame_rate = 30\r\n[untested]\r\nalpha_transmission = ultra\r\n",
            "volumetrics_raymarch_resolution_unclamped = on\r\n",
            "unknown_key = untouched",
        );
        atomic_write(&path(dir), original.as_bytes()).unwrap();
        let backup = dir.join("7952987A/settings-old.ini");
        atomic_write(&backup, b"older backup").unwrap();
        let nv16 = Some(make_gpu(VENDOR_NVIDIA, 16 * 1024 * 1024 * 1024, "NVIDIA GeForce RTX 4080"));
        // The player's HDR and frame rate, and every line that is no graphics option, are kept.
        let mut expected = ps5_pro_values();
        expected.extend([("hdr", "on"), ("frame_rate", "30")].map(|(key, value)| (key.into(), value.into())));
        assert_eq!(apply_ps5_pro_preset_for(dir, nv16).unwrap(), expected);
        assert!(has_settings_backup(dir).unwrap());
        assert_eq!(fs::read(&backup).unwrap(), original.as_bytes());
        let text = fs::read_to_string(path(dir)).unwrap();
        for line in ["; custom settings", "hdr = on ; keep this", "unknown_key = untouched"] {
            assert!(text.contains(line), "{line}");
        }
        assert!(!text.contains("alpha_transmission"));
        let (picture, untested) = text.split_once("[untested]").unwrap();
        for (key, value) in &expected {
            let def = SETTINGS.iter().find(|def| def.key == key).unwrap();
            let section = if def.page == Page::Picture { picture } else { untested };
            assert!(section.lines().filter_map(entry).any(|line| line == (key.as_str(), value.as_str())), "{key}");
        }

        assert_eq!(restore_settings_backup(dir).unwrap(), parse(original));
        assert_eq!(fs::read(path(dir)).unwrap(), original.as_bytes());
        assert!(!backup.exists());
        assert!(!has_settings_backup(dir).unwrap());
    }

    #[test]
    fn presets_put_the_native_rr_model_back_and_restore_brings_it_again() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(dir.path());
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let own = "[picture]\r\nrr_preset = f ; sharper\r\nhdr = on\r\n";
        for console in [None, Some("series-s"), Some("series-x")] {
            fs::write(&file, own).unwrap();
            match console {
                Some(console) => apply_console_preset(dir.path(), console),
                None => apply_ps5_pro_preset_for(dir.path(), None),
            }
            .unwrap();
            let text = fs::read_to_string(&file).unwrap();
            assert!(!text.contains("rr_preset"), "{console:?}: {text}");
            assert!(text.contains("; sharper\r\n") && text.contains("hdr = on\r\n"), "{console:?}: {text}");
            restore_settings_backup(dir.path()).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), own);
        }
        // Any other change leaves it alone.
        save(dir.path(), &Values::from([("hdr".into(), "off".into())])).unwrap();
        assert!(fs::read_to_string(&file).unwrap().contains("rr_preset = f ; sharper\r\n"));
    }

    #[test]
    fn ps5_pro_preset_restores_defaults_when_no_settings_existed() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        assert!(!has_settings_backup(dir).unwrap());
        apply_ps5_pro_preset(dir).unwrap();
        assert!(has_settings_backup(dir).unwrap());
        assert!(fs::read(backup_path(dir)).unwrap().is_empty());
        assert!(restore_settings_backup(dir).unwrap().is_empty());
        assert!(fs::read(path(dir)).unwrap().is_empty());
        assert!(!has_settings_backup(dir).unwrap());
    }

    #[test]
    fn ps5_pro_preset_leaves_settings_intact_if_backup_fails() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        atomic_write(&path(dir), b"original").unwrap();
        assert!(restore_settings_backup(dir).is_err());
        fs::create_dir(backup_path(dir)).unwrap();
        assert!(apply_ps5_pro_preset(dir).is_err());
        assert_eq!(fs::read(path(dir)).unwrap(), b"original");
    }

    #[test]
    fn failed_restore_keeps_the_backup() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        atomic_write(&backup_path(dir), b"original").unwrap();
        fs::create_dir(path(dir)).unwrap();
        assert!(restore_settings_backup(dir).is_err());
        assert_eq!(fs::read(backup_path(dir)).unwrap(), b"original");
    }

    #[test]
    fn upscaler_mode_native_loads_by_text_and_number() {
        for line in ["upscaler_mode = native\r\n", "upscaler_mode = 1.0\r\n"] {
            let temp = tempfile::tempdir().unwrap();
            let text = format!("[picture]\r\n{line}");
            atomic_write(&path(temp.path()), text.as_bytes()).unwrap();
            assert_eq!(load(temp.path()).unwrap()["upscaler_mode"], "native", "{line}");
        }
    }

    #[test]
    fn round_trip_preserves_comments_sections_and_f10_edits() {
        let temp = tempfile::tempdir().unwrap();
        let original = concat!(
            "\u{feff}; header\r\n[picture]\r\n",
            "frame_rate = 40 ; cap\r\n",
            "frame_rate = 60 # active\r\n",
            "resolution = 1280x720 ; launch only\r\n",
            "taa = default ; existing note\r\n",
            "upscaler_mode = 0.5\r\n",
            "newer_key = setting\r\n",
            "[untested]\r\n",
            "water_quality = high\r\n",
        );
        atomic_write(&path(temp.path()), original.as_bytes()).unwrap();
        assert_eq!(load(temp.path()).unwrap()["upscaler_mode"], "performance");
        let edits = Values::from([
            ("frame_rate".into(), "30".into()),
            ("motion_blur".into(), "off".into()),
            ("vehicle_hd_count".into(), "4".into()),
        ]);
        let loaded = save(temp.path(), &edits).unwrap();
        let updated = fs::read_to_string(path(temp.path())).unwrap();
        assert!(updated.starts_with("\u{feff}; header\r\n[picture]"));
        for comment in ["; cap", "# active", "; launch only", "; existing note"] {
            assert!(updated.contains(comment));
        }
        assert!(updated.contains("newer_key = setting"));
        assert_eq!(loaded["water_quality"], "high");
        assert_eq!(loaded["frame_rate"], "30");
        assert_eq!(loaded, load(temp.path()).unwrap());
        assert!(!updated.contains("resolution ="));
        assert!(!updated.contains(" = default"));
        assert_eq!(rewrite(&updated, &edits).unwrap(), updated);
    }

    #[test]
    fn removing_a_default_override_does_not_reactivate_a_duplicate() {
        let text = "taa = 1\ntaa = default\n";
        let cleaned = rewrite(text, &Values::new()).unwrap();
        assert!(parse(&cleaned).is_empty());
    }

    #[test]
    fn screen_effect_toggles_round_trip_through_settings_ini() {
        let temp = tempfile::tempdir().unwrap();
        let edits = Values::from([
            ("depth_of_field".into(), "off".into()),
            ("vignette".into(), "off".into()),
            ("aim_vignette".into(), "off".into()),
            ("dark_edges".into(), "off".into()),
            ("heat_haze".into(), "off".into()),
        ]);
        let loaded = save(temp.path(), &edits).unwrap();
        for key in ["depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"] {
            assert_eq!(loaded.get(key).map(String::as_str), Some("off"), "{key}");
        }
        assert!(rewrite("", &Values::from([("resolution".into(), "1920x1080".into())])).is_err());
    }

    #[test]
    fn legacy_profiles_enforce_safe_vram_budgets_and_no_rtx_features() {
        let rtx3050_4g = Some(make_gpu(VENDOR_NVIDIA, 4 << 30, "NVIDIA GeForce RTX 3050 Laptop GPU"));
        let gtx1060_6g = Some(make_gpu(VENDOR_NVIDIA, 6 << 30, "NVIDIA GeForce GTX 1060 6GB"));
        let gtx1080_8g = Some(make_gpu(VENDOR_NVIDIA, 8 << 30, "NVIDIA GeForce GTX 1080"));
        let gtx1080ti_dxgi = Some(make_gpu(VENDOR_NVIDIA, 10_900 << 20, "NVIDIA GeForce GTX 1080 Ti"));
        let temp = tempfile::tempdir().unwrap();

        // 4 GB card: tightest VRAM budget (1280 MiB / 32 MiB), 2 levels down, Performance FSR, FG Off.
        for profile in ["low", "medium", "ps5_pro", "ultra"] {
            let mut cfg = crate::config::Config::default();
            let (vals, console) = apply_hardware_profile_for(temp.path(), &mut cfg, profile, rtx3050_4g.clone()).unwrap();
            assert_eq!(console, "series-s", "4GB {profile}");
            assert_eq!(cfg.launch.stream_budget, Some(1280), "4GB {profile}");
            assert_eq!(cfg.launch.kept_mips_mb, Some(32), "4GB {profile}");
            assert!(!cfg.launch.aniso_all, "4GB {profile}");
            assert_eq!(vals["texture_detail"], "2 levels down", "4GB {profile}");
            assert_eq!(vals["upscaler"], "fsr", "4GB {profile}");
            assert_eq!(vals["upscaler_mode"], "performance", "4GB {profile}");
            assert_eq!(vals["frame_generation"], "off", "4GB {profile}");
            assert_eq!(vals["draw_scale"], "70%", "4GB {profile}");
            assert_eq!(vals["motion_blur"], "off", "4GB {profile}");
            assert_eq!(vals["depth_of_field"], "off", "4GB {profile}");
            assert_eq!(vals["heat_haze"], "off", "4GB {profile}");
            assert_eq!(vals["upscaler_sharpening"], "0.7", "4GB {profile}");
            assert_eq!(cfg.launch.mip_bias, Some(-0.5), "4GB {profile}");
            assert!(vals.iter().all(|(k, v)| valid_choice(k, v)), "4GB {profile}: {vals:?}");
        }

        // 6 GB GTX 1060: always series-s, 1792 MiB / 64 MiB, 1 level down, Balanced FSR + 2x MVFG + 16x AF.
        for profile in ["low", "medium", "ps5_pro", "ultra"] {
            let mut cfg = crate::config::Config::default();
            let (vals, console) = apply_hardware_profile_for(temp.path(), &mut cfg, profile, gtx1060_6g.clone()).unwrap();
            assert_eq!(console, "series-s", "6GB {profile}");
            assert_eq!(cfg.launch.engine, crate::config::ENGINE_CLASSIC);
            assert_eq!(cfg.launch.stream_budget, Some(1792), "6GB {profile}");
            assert_eq!(cfg.launch.kept_mips_mb, Some(64), "6GB {profile}");
            assert!(cfg.launch.aniso_all, "6GB {profile}");
            assert_eq!(cfg.launch.raw_shadows, "off", "6GB {profile}");
            assert!(!cfg.launch.sun_leaf_shadows, "6GB {profile}");
            assert_eq!(vals["texture_detail"], "1 level down", "6GB {profile}");
            assert_eq!(vals["upscaler"], "fsr", "6GB {profile}");
            assert_eq!(vals["upscaler_mode"], "balanced", "6GB {profile}");
            assert_eq!(vals["frame_generator"], "mvfg", "6GB {profile}");
            assert_eq!(vals["frame_generation"], "2x", "6GB {profile}");
            assert_eq!(vals["ray_reconstruction"], "off", "6GB {profile}");
            assert_eq!(vals["neural_rendering"], "off", "6GB {profile}");
            assert_eq!(vals["heat_haze"], "off", "6GB {profile}");
            assert_eq!(vals["upscaler_sharpening"], "0.7", "6GB {profile}");
            assert_eq!(cfg.launch.mip_bias, Some(-0.75), "6GB {profile}");
            assert!(vals.iter().all(|(k, v)| valid_choice(k, v)), "6GB {profile}: {vals:?}");
        }

        // 8 GB GTX 1080: series-s across profiles, 3072/3200/3400 MiB stream caps, full texture detail.
        for (profile, expected_stream, expected_kept, expected_fg) in [
            ("low", 3072u64, 192u64, "2x"),
            ("medium", 3200, 192, "2x"),
            ("ps5_pro", 3400, 192, "3x"),
            ("ultra", 3400, 192, "2x"),
        ] {
            let mut cfg = crate::config::Config::default();
            let (vals, console) = apply_hardware_profile_for(temp.path(), &mut cfg, profile, gtx1080_8g.clone()).unwrap();
            assert_eq!(console, "series-s", "8GB {profile}");
            assert_eq!(cfg.launch.stream_budget, Some(expected_stream), "8GB {profile}");
            assert_eq!(cfg.launch.kept_mips_mb, Some(expected_kept), "8GB {profile}");
            assert!(cfg.launch.aniso_all, "8GB {profile}");
            assert_eq!(vals["texture_detail"], "full", "8GB {profile}");
            assert_eq!(vals["frame_generation"], expected_fg, "8GB {profile}");
            assert_eq!(vals["ray_reconstruction"], "off", "8GB {profile}");
            assert_eq!(vals["heat_haze"], "off", "8GB {profile}");
            assert_eq!(vals["upscaler_sharpening"], "0.7", "8GB {profile}");
            assert_eq!(
                cfg.launch.mip_bias,
                Some(if matches!(profile, "low" | "medium") { -0.75 } else { -0.58 }),
                "8GB {profile}"
            );
            assert!(vals.iter().all(|(k, v)| valid_choice(k, v)), "8GB {profile}: {vals:?}");
        }

        // 11 GB GTX 1080 Ti (~10,900 MiB DXGI) on PS5 Pro (Legacy Tuned): FSR Quality + 3x MVFG + 4096 MiB stream cap + 16x AF.
        let mut cfg = crate::config::Config::default();
        let (vals, console) = apply_hardware_profile_for(temp.path(), &mut cfg, "ps5_pro", gtx1080ti_dxgi.clone()).unwrap();
        assert_eq!(console, "series-s");
        assert_eq!(cfg.hardware_profile, "ps5_pro");
        assert_eq!(vals["upscaler"], "fsr");
        assert_eq!(vals["upscaler_mode"], "quality");
        assert_eq!(vals["frame_generator"], "mvfg");
        assert_eq!(vals["frame_generation"], "3x");
        assert_eq!(vals["motion_blur"], "off");
        assert_eq!(vals["depth_of_field"], "off");
        assert!(cfg.launch.aniso_all);
        assert_eq!(cfg.launch.kept_mips_mb, Some(224));
        assert_eq!(cfg.launch.stream_budget, Some(4096));
        assert!(vals.iter().all(|(k, v)| valid_choice(k, v)));

        // Auto-seed test: fresh empty dir gets recommended profile; non-empty settings.ini is preserved.
        let fresh = tempfile::tempdir().unwrap();
        let mut fresh_cfg = crate::config::Config::default();
        assert_eq!(recommended_profile_for_vram(4 << 30), "low");
        assert_eq!(recommended_profile_for_vram(6 << 30), "low");
        assert_eq!(recommended_profile_for_vram(8 << 30), "medium");
        assert_eq!(recommended_profile_for_vram(10_900 << 20), "ps5_pro");
        assert_eq!(recommended_profile_for_vram(0), "ps5_pro");
        let seeded = ensure_initial_legacy_settings_for(fresh.path(), &mut fresh_cfg, gtx1080ti_dxgi.clone()).unwrap();
        assert_eq!(seeded, Some("ps5_pro"));
        assert_eq!(load(fresh.path()).unwrap().get("frame_generation").map(String::as_str), Some("3x"));
        assert_eq!(ensure_initial_legacy_settings_for(fresh.path(), &mut fresh_cfg, rtx3050_4g).unwrap(), None);
        assert_eq!(load(fresh.path()).unwrap().get("frame_generation").map(String::as_str), Some("3x"));
    }

    #[test]
    fn legacy_vram_guard_clamps_gtx_6gb_high_resolution_and_4gb_720p() {
        assert_eq!(clamp_legacy_resolution_for_vram("2160x1440", 6 << 30), Some("1920x1080"));
        assert_eq!(clamp_legacy_resolution_for_vram(DEFAULT, 6 << 30), Some("1920x1080"));
        assert_eq!(clamp_legacy_resolution_for_vram("1920x1080", 6 << 30), None);
        assert_eq!(clamp_legacy_resolution_for_vram("1920x1080", 4 << 30), Some("1280x720"));
        assert_eq!(clamp_legacy_resolution_for_vram(DEFAULT, 4 << 30), Some("1280x720"));
        assert_eq!(clamp_legacy_resolution_for_vram("1280x720", 4 << 30), None);
        assert_eq!(clamp_legacy_resolution_for_vram("2560x1440", 8 << 30), None);
        assert_eq!(clamp_legacy_resolution_for_vram("2160x1440", 0), None);

        let gtx = ps5_pro_values_for(Some(make_gpu(VENDOR_NVIDIA, 6 << 30, "NVIDIA GeForce GTX 1660 SUPER")));
        assert_eq!(gtx["upscaler"], "fsr");
        assert_eq!(gtx["frame_generator"], "mvfg");
        assert_eq!(gtx["ray_reconstruction"], "off");
        assert_eq!(gtx["beer_rr"], "off");
    }
}
