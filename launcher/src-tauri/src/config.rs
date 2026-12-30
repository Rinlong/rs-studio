use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::settings::{self, DEFAULT, SETTINGS};

pub const GAME_EXE: &str = "game_scarlett_master.exe";
/// The game as a Windows program of its own (`native.rs`), or the console's program run by `rinphetamin.exe`.
/// The words `LARP_ENGINE` takes.
pub const ENGINE_NATIVE: &str = "native";
pub const ENGINE_CLASSIC: &str = "classic";
/// What new profiles, and those from before the choice, start with.
pub const DEFAULT_ENGINE: &str = ENGINE_NATIVE;
/// What DLSS Frame Generation is told of the camera, in the words `LARP_FG_CAMERA` takes: the game's own, or one that
/// never moves. Both engines read it while they run: no shader is made again for it.
pub const FG_CAMERA_REAL: &str = "real";
pub const FG_CAMERA_PROJECTION: &str = "projection";
pub const THEME_TOKENS: &[&str] = &[
    "bg",
    "bg-elevated",
    "surface",
    "surface-hover",
    "border",
    "border-strong",
    "fg",
    "fg-muted",
    "fg-subtle",
    "accent",
    "accent-fg",
    "ok",
    "warn",
    "danger",
];

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Paths {
    pub game_dir: PathBuf,
    pub larp_exe: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub bindings: PathBuf,
    pub shader_replace: PathBuf,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
// Serde's remote derive lets the trait implementations below combine the
// numeric import field and named modes into a single wire value.
#[serde(remote = "Self", default, rename_all = "camelCase")]
pub struct LaunchOptions {
    /// Which version of the game Play starts: [`ENGINE_NATIVE`] or [`ENGINE_CLASSIC`].
    pub engine: String,
    pub console: String,
    pub resolution: String,
    pub skip_intro: bool,
    pub stream_budget: Option<u64>,
    pub card_budget: Option<u64>,
    pub kept_mips_mb: Option<u64>,
    pub texture_policy: Option<String>,
    pub quad_prewarm: bool,
    /// Set once quad prewarm was checked against the 0.4.1 RAM threshold.
    /// Missing in older files: those are checked once by [`review_prewarm`].
    #[serde(default)]
    pub prewarm_reviewed: bool,
    pub rain_barriers: Option<String>,
    pub ultimate_edition: bool,
    pub vice_city_pack: bool,
    pub dlss_preset: String,
    pub dlss_int8: String,
    pub rt: String,
    // The profile importer constructs and reads this numeric override directly.
    // Both forms share one JSON key and only one value reaches the engine.
    #[serde(skip)]
    pub mip_bias: Option<f32>,
    #[serde(
        rename = "mipBias",
        deserialize_with = "deserialize_mip_bias",
        getter = "LaunchOptions::mip_bias_value"
    )]
    pub mip_bias_mode: String,
    pub prepare_mode: String,
    pub subrender_workers: u8,
    /// Experimental CPU profile (`cpu_profile.rs`). "custom" keeps the manual
    /// worker / async compute settings; missing in older files means custom.
    pub cpu_profile: String,
    /// Set once the worker count was checked against async compute (0.3.0).
    /// Missing in older files: those are checked once by [`review_workers`].
    #[serde(default)]
    pub workers_reviewed: bool,
    pub lazy_pipelines: bool,
    pub perf_overlay: bool,
    /// Hides the "Compiling pipelines" bar of the game (`LARP_HIDE_PIPELINE_BANNER`).
    pub hide_pipeline_banner: bool,
    /// Off leaves the game to controllers alone and the cursor free (`LARP_MNK=0`).
    pub keyboard_mouse: bool,
    pub ultrawide: bool,
    pub allow_tearing: bool,
    pub vsync: bool,
    pub async_compute: bool,
    /// The dynamic weather fix (`LARP_WEATHER_FIX`), on by default from 0.4.4.
    pub weather_fix: bool,
    /// Set once the weather fix was checked against the 0.4.4 default.
    /// Missing in older files: those are checked once by [`review_weather_fix`].
    #[serde(default)]
    pub weather_fix_reviewed: bool,
    /// Set once the console was checked against the 0.5.1 default (Series X from
    /// 12 GB cards). Missing in older files: those are checked once by [`review_console`].
    #[serde(default)]
    pub console_reviewed: bool,
    pub ds_triggers: bool,
    pub ds_trigger_strength: String,
    pub ds_lightbar: String,
    pub xbox_led: String,
    pub ds_haptics: bool,
    pub ds_speaker: bool,
    /// Set once the DualSense speaker was checked against the post-0.6.0
    /// opt-in default. Missing in 0.6.0 files: checked once by [`review_ds_speaker`].
    #[serde(default)]
    pub ds_speaker_reviewed: bool,
    pub ds_police_radio: bool,
    pub ds_ps5_feel: String,
    pub ds_haptics_gain_db: Option<i32>,
    pub ds_speaker_gain_db: Option<i32>,
    pub ds_haptics_log: bool,
    pub dstorage_cache_gb: Option<u64>,
    pub use_mfg_unlocker: bool,
    pub mfg_unlocker: PathBuf,
    /// The MFG Unlocker makes its pictures with Intel's XeSS ("XeMFG standalone", `xemfg.rs`). Off by default.
    #[serde(default)]
    pub xemfg_standalone: bool,
    /// OptiScaler v10 + `dlssg-to-xefg` + Intel XeSS Multi-Frame Generation (2x–6x) for RTX 20/30 (`optiscaler_xefg.rs`).
    /// Mutually exclusive with MFG-Unlocker and XeMFG standalone. Off by default.
    #[serde(default)]
    pub optiscaler_xefg: bool,
    /// Chosen multiplier for OptiScaler + `dlssg-to-xefg` (2..=6).
    #[serde(default = "default_optiscaler_mult")]
    pub optiscaler_xefg_multiplier: u32,
    /// [`FG_CAMERA_REAL`] or [`FG_CAMERA_PROJECTION`]. Missing in files from before 0.7.0: real.
    pub fg_camera: String,
    /// Raw shadow reconstruction mode (`LARP_RAW_SHADOWS`): `"off"`, `"sun"`, or `"both"`.
    pub raw_shadows: String,
    /// High-resolution sun leaf shadows (`LARP_SUN_LEAF_SHADOWS`).
    pub sun_leaf_shadows: bool,
    /// RT Ultra quality preset (`LARP_RT_ULTRA`): `"off"`, `"crisp"`, `"max"`, or `"raw"`.
    pub rt_ultra: String,
    /// Upgrade plain trilinear mip samplers to 16x anisotropic (`LARP_ANISO_ALL`).
    pub aniso_all: bool,
    /// Tile-aware RCAS sharpening (`LARP_SHARPEN_RCAS_TILE`). Default on in launcher profiles.
    pub rcas_tiled: bool,
    /// Lighting split pass mode (`LARP_LIGHTING_SPLIT`): `"auto"`, `"on"`, or `"off"`.
    pub lighting_split: String,
    /// Async BVH builds mode (`LARP_T4_P78_BUILDS`): `"auto"`, `"on"`, or `"off"`.
    pub async_bvh_builds: String,
    /// Performance & GPU timing telemetry mode: `"off"`, `"standard"`, or `"detailed"`.
    pub perf_telemetry: String,
    /// Keep CPU job-system optimizations (`LARP_MODS_KEEP_JOB_HOOKS=1`) even when third-party mods are enabled.
    pub keep_mod_job_hooks: bool,
    /// Set once legacy/upgraded profiles were migrated to the v0.9.5 anti-bottleneck optimization defaults.
    /// Missing in older files: checked once by [`review_optimizations`].
    #[serde(default)]
    pub optimizations_reviewed: bool,
    /// Enforces pre-launch safe VRAM, worker, and `settings.ini` healing guards.
    /// Defaults to `true` (locked on) for stability; dev/pro users can unlock from Settings.
    #[serde(default = "default_core_lock")]
    pub core_lock: bool,
    /// Native: include moving objects in far ray-traced reflections (`LARP_RT_FAR_OBJECTS`). Opt-in (off by default).
    #[serde(default)]
    pub rt_far_objects: bool,
    /// Native: Steady Indirect Light (`LARP_STEADY_INDIRECT_LIGHT`). Opt-in (off by default in v1.0.0 / R&S Studio v0.8.1).
    #[serde(default)]
    pub steady_light: bool,
    /// Tracks one-time migration resetting `steady_light` to off on upgrade from older profiles.
    #[serde(default)]
    pub steady_light_reviewed: bool,
    /// Sharp Sun & Night Shadows (`LARP_SHADOW_FIX`). Off by default.
    #[serde(default)]
    pub sharp_shadows: bool,
    /// Classic AMD RX 6000 foliage outline fix (`LARP_KILLS_GO_ON=all`). Off by default.
    #[serde(default)]
    pub amd_foliage_fix: bool,
    /// Fog filter override (`LARP_FOG_FILTER`): `"default"`, `"off"`, or `"on"`.
    #[serde(default = "default_str")]
    pub fog_filter: String,
    /// Force Ray Reconstruction & Max Ray Tracing even below 10 GB VRAM (`LARP_RR_FORCE=1`).
    #[serde(default)]
    pub rr_force: bool,
    /// DLSS Ray Reconstruction preset (`LARP_DLSS_RR_PRESET` / `LARP_RR_PRESET`): `"default"`, `"D"`, `"E"`, or `"F"`.
    #[serde(default = "default_str")]
    pub rr_preset: String,
    /// The Debug tab's text ([`crate::debug_vars`]), one variable to a line (`LARP_*` or `RS_*` only).
    #[serde(default)]
    pub debug_vars: String,
    /// Fast startup (`LARP_FAST_STARTUP`). On by default.
    #[serde(default = "default_true")]
    pub fast_startup: bool,
    /// RDNA2 shadow fix (`LARP_RDNA2_BENT_CONES`, `LARP_RDNA2_NIGHT_SHADOWS`). On by default.
    #[serde(default = "default_true")]
    pub rdna2_shadow_fix: bool,
    /// Which FG engine `dlssg_sm86.dll` uses when active (`LARP_DLSS_INT8_FG_ENGINE`): `"default"`, `"dlss"`, or `"xess"`.
    #[serde(default = "default_str")]
    pub dlss_int8_fg_engine: String,
    /// Optional explicit frame cap (`LARP_FRAME_CAP`), `None` = follow settings.ini / off.
    #[serde(default)]
    pub frame_cap: Option<u32>,
    /// Xbox impulse triggers (`LARP_IMPULSE_TRIGGERS`). On by default.
    #[serde(default = "default_true")]
    pub xbox_triggers: bool,
    /// Controller menu chord toggle (`"off"` or `"on"`).
    #[serde(default = "default_off")]
    pub pad_menu: String,
    /// Allow pre-release / dev launcher updates.
    #[serde(default)]
    pub allow_dev_updates: bool,
    /// Record in-game achievements and show unlock popups (`LARP_ACHIEVEMENTS=1`).
    #[serde(default = "default_true")]
    pub trophies: bool,
    /// Achievement popup size (`LARP_ACHIEVEMENT_SIZE`): `"small"`, `"normal"`, or `"large"`.
    #[serde(default = "default_trophy_size")]
    pub trophy_size: String,
    /// Achievement popup screen position (`LARP_ACHIEVEMENT_PLACE`).
    #[serde(default = "default_trophy_place")]
    pub trophy_place: String,
    /// Achievement unlock chime volume (`LARP_ACHIEVEMENT_VOLUME`): `"off"`, `"low"`, `"normal"`, or `"high"`.
    #[serde(default = "default_trophy_volume")]
    pub trophy_volume: String,
    /// Show 25%/50%/75% milestone popups (`LARP_ACHIEVEMENT_PROGRESS=1`).
    #[serde(default)]
    pub trophy_progress: bool,
}

fn default_str() -> String {
    DEFAULT.into()
}

fn default_off() -> String {
    "off".into()
}

fn default_true() -> bool {
    true
}

fn default_trophy_size() -> String {
    "normal".into()
}

fn default_trophy_place() -> String {
    "top".into()
}

fn default_trophy_volume() -> String {
    "normal".into()
}

fn default_core_lock() -> bool {
    true
}

fn default_optiscaler_mult() -> u32 {
    crate::optiscaler_xefg::DEFAULT_MULTIPLIER
}

fn deserialize_mip_bias<'de, D: serde::Deserializer<'de>>(input: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Bias {
        Text(String),
        Number(f32),
    }
    Ok(match Option::<Bias>::deserialize(input)? {
        Some(Bias::Text(value)) => value.trim().to_owned(),
        Some(Bias::Number(value)) => value.to_string(),
        None => "stable".into(),
    })
}

impl<'de> Deserialize<'de> for LaunchOptions {
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        let mut options = LaunchOptions::deserialize(input)?;
        if let Ok(offset) = options.mip_bias_mode.parse::<f32>() {
            options.mip_bias = Some(offset);
            options.mip_bias_mode = "stable".into();
        }
        Ok(options)
    }
}

impl Serialize for LaunchOptions {
    fn serialize<S: serde::Serializer>(&self, output: S) -> Result<S::Ok, S::Error> {
        LaunchOptions::serialize(self, output)
    }
}

impl LaunchOptions {
    pub fn mip_bias_value(&self) -> String {
        self.mip_bias
            .map_or_else(|| self.mip_bias_mode.clone(), |v| v.to_string())
    }
}

/// Quad prewarm doubles the startup quad-mask pipelines. At 32 GiB that
/// pushed the driver cache and the title's working set into paging while the
/// list compiled, so the default is on only above 32 GiB (40 GiB and up).
fn prewarm_for_ram(bytes: u64) -> bool {
    bytes >= 40 * (1 << 30)
}

#[cfg(windows)]
pub(crate) fn host_ram() -> u64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut memory = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: the writable buffer has the size recorded in dwLength.
    unsafe { GlobalMemoryStatusEx(&mut memory) }.map_or(0, |_| memory.ullTotalPhys)
}

#[cfg(not(windows))]
pub(crate) fn host_ram() -> u64 {
    0
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            engine: DEFAULT_ENGINE.into(),
            console: default_console().into(),
            resolution: DEFAULT.into(),
            skip_intro: true,
            stream_budget: None,
            card_budget: None,
            kept_mips_mb: None,
            texture_policy: None,
            quad_prewarm: prewarm_for_ram(host_ram()),
            prewarm_reviewed: true,
            rain_barriers: None,
            ultimate_edition: false,
            vice_city_pack: false,
            dlss_preset: DEFAULT.into(),
            dlss_int8: "off".into(),
            rt: "hardware".into(),
            mip_bias: None,
            mip_bias_mode: "stable".into(),
            prepare_mode: "full".into(),
            cpu_profile: "auto".into(),
            subrender_workers: 0, // Auto. Keep explicit 5..=8 choices in existing profiles.
            workers_reviewed: true,
            lazy_pipelines: false,
            perf_overlay: false,
            hide_pipeline_banner: false,
            keyboard_mouse: true,
            ultrawide: false,
            allow_tearing: true,
            vsync: false,
            async_compute: true,
            weather_fix: true,
            weather_fix_reviewed: true,
            console_reviewed: true,
            ds_triggers: true,
            ds_trigger_strength: "strong".into(),
            ds_lightbar: "dynamic".into(),
            xbox_led: "auto".into(),
            ds_haptics: true,
            ds_speaker: false,
            ds_speaker_reviewed: true,
            ds_police_radio: true,
            ds_ps5_feel: "auto".into(),
            ds_haptics_gain_db: None,
            ds_speaker_gain_db: None,
            ds_haptics_log: false,
            dstorage_cache_gb: None,
            use_mfg_unlocker: true,
            mfg_unlocker: PathBuf::new(),
            xemfg_standalone: false,
            optiscaler_xefg: false,
            optiscaler_xefg_multiplier: crate::optiscaler_xefg::DEFAULT_MULTIPLIER,
            fg_camera: FG_CAMERA_REAL.into(),
            raw_shadows: "sun".into(),
            sun_leaf_shadows: true,
            rt_ultra: "off".into(),
            aniso_all: true,
            rcas_tiled: true,
            lighting_split: "on".into(),
            async_bvh_builds: "on".into(),
            perf_telemetry: "standard".into(),
            keep_mod_job_hooks: true,
            optimizations_reviewed: true,
            core_lock: true,
            rt_far_objects: false,
            steady_light: false,
            steady_light_reviewed: true,
            sharp_shadows: false,
            amd_foliage_fix: false,
            fog_filter: DEFAULT.into(),
            rr_force: false,
            rr_preset: DEFAULT.into(),
            debug_vars: String::new(),
            fast_startup: true,
            rdna2_shadow_fix: true,
            dlss_int8_fg_engine: DEFAULT.into(),
            frame_cap: None,
            xbox_triggers: true,
            pad_menu: "off".into(),
            allow_dev_updates: false,
            trophies: true,
            trophy_size: default_trophy_size(),
            trophy_place: default_trophy_place(),
            trophy_volume: default_trophy_volume(),
            trophy_progress: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Theme {
    pub preset: String,
    pub colors: settings::Values,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            preset: "ps5pro".into(),
            colors: Default::default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DiscordRpc {
    pub enabled: bool,
    /// Optional local override for the Discord Application ID (blank uses the
    /// build-time or server-provided ID).
    pub client_id: String,
    /// Optional HTTPS URL returning `{ "clientId": "...", "largeImage": "...", "largeText": "..." }`.
    /// When blank, uses `RSSTUDIO_DISCORD_CONFIG_URL` or the repository's `discord-rpc.json`.
    pub config_url: String,
    pub show_activity: bool,
}

impl Default for DiscordRpc {
    fn default() -> Self {
        Self {
            enabled: true,
            client_id: String::new(),
            config_url: String::new(),
            show_activity: true,
        }
    }
}

fn default_language() -> String {
    "auto".into()
}

pub fn language_supported(value: &str) -> bool {
    matches!(
        value,
        "auto"
            | "en"
            | "vi"
            | "ar"
            | "zh-CN"
            | "zh-TW"
            | "es"
            | "pt-BR"
            | "pt-PT"
            | "fr"
            | "de"
            | "ru"
            | "it"
            | "pl"
            | "tr"
            | "ja"
            | "ko"
    )
}

fn default_home_mode() -> String {
    "easy".into()
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Config {
    pub paths: Paths,
    pub launch: LaunchOptions,
    pub theme: Theme,
    pub discord: DiscordRpc,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default, rename = "hardwareProfile")]
    pub hardware_profile: String,
    /// Play home screen view mode: `"easy"` (default) or `"advanced"`.
    #[serde(default = "default_home_mode", rename = "homeMode")]
    pub home_mode: String,
    /// Set once the launcher checked or auto-initialized `settings.ini` for the detected GPU/VRAM on first run.
    #[serde(default, rename = "initialProfileApplied")]
    pub initial_profile_applied: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            paths: Paths::default(),
            launch: LaunchOptions::default(),
            theme: Theme::default(),
            discord: DiscordRpc::default(),
            language: default_language(),
            hardware_profile: String::new(),
            home_mode: default_home_mode(),
            initial_profile_applied: false,
        }
    }
}

/// Maps any BCP-47 / POSIX locale tag to one of the 16 launcher locales.
pub fn normalize_language_tag(tag: &str) -> Option<&'static str> {
    let cleaned = tag.trim().split(['.', '@']).next().unwrap_or_default().replace('_', "-");
    if cleaned.is_empty() {
        return None;
    }
    let lower = cleaned.to_ascii_lowercase();
    if lower == "vi" || lower.starts_with("vi-") {
        Some("vi")
    } else if lower == "zh-tw"
        || lower == "zh-hk"
        || lower == "zh-mo"
        || lower.starts_with("zh-hant")
    {
        Some("zh-TW")
    } else if lower == "zh" || lower.starts_with("zh-") {
        Some("zh-CN")
    } else if lower == "pt-pt" || lower.starts_with("pt-pt-") {
        Some("pt-PT")
    } else if lower == "pt" || lower.starts_with("pt-") {
        Some("pt-BR")
    } else if lower == "ru" || lower.starts_with("ru-") {
        Some("ru")
    } else if lower == "ja" || lower.starts_with("ja-") {
        Some("ja")
    } else if lower == "ko" || lower.starts_with("ko-") {
        Some("ko")
    } else if lower == "es" || lower.starts_with("es-") {
        Some("es")
    } else if lower == "fr" || lower.starts_with("fr-") {
        Some("fr")
    } else if lower == "de" || lower.starts_with("de-") {
        Some("de")
    } else if lower == "it" || lower.starts_with("it-") {
        Some("it")
    } else if lower == "pl" || lower.starts_with("pl-") {
        Some("pl")
    } else if lower == "tr" || lower.starts_with("tr-") {
        Some("tr")
    } else if lower == "ar" || lower.starts_with("ar-") {
        Some("ar")
    } else if lower == "en" || lower.starts_with("en-") {
        Some("en")
    } else {
        None
    }
}

#[cfg(windows)]
fn system_preferred_languages() -> Vec<String> {
    unsafe extern "system" {
        fn GetUserPreferredUILanguages(
            flags: u32,
            num_languages: *mut u32,
            languages_buffer: *mut u16,
            languages_buffer_size: *mut u32,
        ) -> i32;
    }
    const MUI_LANGUAGE_NAME: u32 = 8;
    let (mut count, mut size) = (0u32, 0u32);
    if unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, std::ptr::null_mut(), &mut size) } == 0
        || size == 0
    {
        return Vec::new();
    }
    let mut buf = vec![0u16; size as usize];
    if unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, buf.as_mut_ptr(), &mut size) } == 0 {
        return Vec::new();
    }
    buf.split(|&u| u == 0)
        .take_while(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

#[cfg(not(windows))]
fn system_preferred_languages() -> Vec<String> {
    Vec::new()
}

impl Config {
    /// Language code passed to both game engines (`LARP_LANGUAGE`) for in-game F10/F9 localization.
    pub fn effective_language(&self) -> &'static str {
        let lang = self.language.trim();
        if !lang.is_empty() && !lang.eq_ignore_ascii_case("auto") {
            if let Some(code) = normalize_language_tag(lang) {
                return code;
            }
            return "en";
        }
        for tag in system_preferred_languages() {
            if let Some(code) = normalize_language_tag(&tag) {
                return code;
            }
        }
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(env_lang) = env::var(key)
                && let Some(code) = normalize_language_tag(&env_lang)
            {
                return code;
            }
        }
        "en"
    }
    pub fn initial(base: &Path) -> Self {
        let from_env = |key| {
            env::var_os(key)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let cwd = env::current_dir().ok();
        let launcher = env::current_exe().ok();
        let beside = launcher.as_deref().and_then(Path::parent);
        let game_dir = from_env("LARP_GAME_DIR")
            .or_else(|| {
                [cwd.as_deref(), beside, beside.and_then(Path::parent)]
                    .into_iter()
                    .flatten()
                    .find(|dir| dir.join(GAME_EXE).is_file())
                    .map(Path::to_owned)
            })
            .unwrap_or_default();
        let larp_exe = [beside, cwd.as_deref(), Some(game_dir.as_path())]
            .into_iter()
            .flatten()
            .filter(|dir| !dir.as_os_str().is_empty())
            .flat_map(|dir| {
                [
                    dir.join("rinphetamin.exe"),
                    dir.join("bin").join("rinphetamin.exe"),
                    dir.join("vodka.exe"),
                    dir.join("bin").join("vodka.exe"),
                    dir.join("larp.exe"),
                    dir.join("bin").join("larp.exe"),
                ]
            })
            .find(|file| file.is_file())
            .unwrap_or_default();
        let bindings = from_env("LARP_MNK_BINDINGS").unwrap_or_else(|| {
            let file = game_dir.join("bindings.ini");
            if file.is_absolute() && file.is_file() {
                file
            } else {
                PathBuf::new()
            }
        });
        let data_dir = from_env("LARP_DATA_DIR").unwrap_or_else(|| {
            let packaged = game_dir.join("data");
            if packaged.is_absolute() && packaged.is_dir() {
                packaged
            } else {
                base.join("data")
            }
        });
        Self {
            paths: Paths {
                game_dir,
                larp_exe,
                data_dir,
                bindings,
                cache_dir: from_env("LARP_CACHE_DIR").unwrap_or_else(|| base.join("cache")),
                shader_replace: from_env("LARP_SHADER_REPLACE").unwrap_or_default(),
            },
            ..Self::default()
        }
    }

    pub fn load(base: &Path) -> Result<Self> {
        let path = base.join("launcher-config.json");
        match fs::read(&path) {
            Ok(bytes) => {
                let mut config = Self::parse_saved(&bytes)
                    .with_context(|| format!("Reading {}", path.display()))?;
                let beside = env::current_exe()
                    .ok()
                    .and_then(|exe| exe.parent().map(Path::to_owned));
                let mut dirty = migrate_core_exe(&mut config.paths, beside.as_deref());
                if let Some(dir) = beside.as_deref()
                    && follow_matching_engine(
                        &mut config.paths,
                        dir,
                        env!("RSSTUDIO_BUILD_ID"),
                        crate::updater::installed_build_id,
                    )
                {
                    eprintln!(
                        "launcher: the saved rinphetamin.exe is from another release; using the one beside this launcher ({})",
                        config.paths.larp_exe.display()
                    );
                    dirty = true;
                }
                if migrate_vodka_cache_dir(&mut config.paths, base) {
                    eprintln!(
                        "launcher: shader cache directory moved from VODKA's profile to {} \
                         (VODKA's own cache is left untouched)",
                        config.paths.cache_dir.display()
                    );
                    dirty = true;
                }
                let clamped = match config.launch.subrender_workers {
                    0 => 0,
                    n => n.clamp(5, 8),
                };
                if clamped != config.launch.subrender_workers {
                    config.launch.subrender_workers = clamped;
                    dirty = true;
                }
                if !config.launch.workers_reviewed {
                    if review_workers(&mut config.launch) {
                        eprintln!(
                            "launcher: subrender workers moved from an inherited explicit count to Auto: \
                             more than 5 workers turn the game's async compute off (1 + 2n > 12 context slots); \
                             Auto still runs 8 when async_compute_enabled is off in settings.ini"
                        );
                    }
                    dirty = true;
                }
                if !config.launch.prewarm_reviewed {
                    if review_prewarm(&mut config.launch, host_ram()) {
                        eprintln!(
                            "launcher: quad prewarm turned off: profiles before 0.4.1 enabled it from 24 GiB, \
                             it now defaults on only above 32 GiB of RAM; it can be turned back on in Settings"
                        );
                    }
                    dirty = true;
                }
                if !config.launch.weather_fix_reviewed {
                    if review_weather_fix(&mut config.launch) {
                        eprintln!(
                            "launcher: dynamic weather fix turned on: profiles before 0.4.4 saved it off by default,                              it is now on by default; it can be turned back off in Settings"
                        );
                    }
                    dirty = true;
                }
                if !config.launch.console_reviewed {
                    if review_console(&mut config.launch, crate::settings::detected_vram()) {
                        eprintln!(
                            "launcher: console moved from Series S to Series X: before 0.5.1 Series S only \
                             shrank the game's texture pool (blurry cars and faces) without lowering its \
                             graphics; it can be chosen again, and now applies a lighter preset"
                        );
                    }
                    dirty = true;
                }
                if !config.launch.ds_speaker_reviewed {
                    if review_ds_speaker(&mut config.launch) {
                        eprintln!(
                            "launcher: DualSense speaker turned off by default: phone and UI sounds now \
                             stay on your main output or headphones instead of routing to the controller \
                             speaker; turn it back on in Controls"
                        );
                    }
                    dirty = true;
                }
                if !config.launch.optimizations_reviewed {
                    if review_optimizations(&mut config.launch, crate::settings::detected_gpu_needs_mfg_unlocker()) {
                        eprintln!(
                            "launcher: upgraded legacy profile once to v0.9.5 anti-bottleneck defaults \
                             (Native PC, full shader prep, lighting split, async BVH, tiled RCAS, 16x aniso, mod job hooks)"
                        );
                    }
                    dirty = true;
                }
                if config.launch.rt != "hardware" {
                    config.launch.rt = "hardware".into();
                    dirty = true;
                }
                if config.launch.cpu_profile == crate::cpu_profile::RETIRED_HYBRID_LARGE {
                    config.launch.cpu_profile = "hybrid".into();
                    dirty = true;
                }
                dirty |= config.repair_values();
                if dirty && let Err(error) = config.save(base) {
                    eprintln!("launcher: could not save the repaired configuration: {error:#}");
                }
                Ok(config)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::initial(base)),
            Err(error) => Err(error).with_context(|| format!("Opening {}", path.display())),
        }
    }

    pub fn save(&self, base: &Path) -> Result<()> {
        self.validate()?;
        let mut bytes = serde_json::to_vec_pretty(self)?;
        bytes.push(b'\n');
        let path = base.join("launcher-config.json");
        // A file that does not read made the launcher start on defaults: it is kept beside, before the first save
        // replaces it, so the player can still get their settings back.
        if let Ok(original) = fs::read(&path)
            && Self::parse_saved(&original).is_err()
        {
            backup_unreadable(&path, &original)?;
        }
        settings::atomic_write(&path, &bytes)
    }

    fn parse_saved(bytes: &[u8]) -> Result<Self> {
        // Windows editors may add a UTF-8 byte order mark on each save.
        let json = std::str::from_utf8(bytes)?;
        Ok(serde_json::from_str(json.trim_start_matches('\u{feff}'))?)
    }

    /// A file of another version, or one edited by hand, can hold values this build rejects. Each goes back to its
    /// default, so that one of them does not block every save and the Play button. Whether one did.
    /// (From VODKA v0.9.0 d601add, GPL-3.0-or-later.)
    fn repair_values(&mut self) -> bool {
        let before = self.clone();
        let defaults = LaunchOptions::default();
        let launch = &mut self.launch;
        if !engine_supported(&launch.engine) {
            launch.engine = defaults.engine;
        }
        if !console_supported(&launch.console) {
            launch.console = defaults.console;
        }
        if !resolution_supported(&launch.resolution) {
            launch.resolution = defaults.resolution;
        }
        if !dlss_preset_supported(&launch.dlss_preset) {
            launch.dlss_preset = defaults.dlss_preset;
        }
        if !dlss_int8_supported(&launch.dlss_int8) {
            launch.dlss_int8 = defaults.dlss_int8;
        }
        if !crate::optiscaler_xefg::valid_multiplier(launch.optiscaler_xefg_multiplier) {
            launch.optiscaler_xefg_multiplier = defaults.optiscaler_xefg_multiplier;
        }
        if !prepare_mode_supported(&launch.prepare_mode) {
            launch.prepare_mode = defaults.prepare_mode;
        }
        if !mip_bias_mode_supported(&launch.mip_bias_mode) {
            launch.mip_bias_mode = defaults.mip_bias_mode;
        }
        if !crate::cpu_profile::is_known(&launch.cpu_profile) {
            launch.cpu_profile = defaults.cpu_profile;
        }
        if !fg_camera_supported(&launch.fg_camera) {
            launch.fg_camera = defaults.fg_camera;
        }
        if !raw_shadows_supported(&launch.raw_shadows) {
            launch.raw_shadows = defaults.raw_shadows;
        }
        if !rt_ultra_supported(&launch.rt_ultra) {
            launch.rt_ultra = defaults.rt_ultra;
        }
        if !tri_mode_supported(&launch.lighting_split) {
            launch.lighting_split = defaults.lighting_split;
        }
        if !tri_mode_supported(&launch.async_bvh_builds) {
            launch.async_bvh_builds = defaults.async_bvh_builds;
        }
        if !perf_telemetry_supported(&launch.perf_telemetry) {
            launch.perf_telemetry = defaults.perf_telemetry;
        }
        if !rr_preset_supported(&launch.rr_preset) {
            launch.rr_preset = defaults.rr_preset;
        }
        if !fog_filter_supported(&launch.fog_filter) {
            launch.fog_filter = defaults.fog_filter;
        }
        if !trophy_size_supported(&launch.trophy_size) {
            launch.trophy_size = defaults.trophy_size;
        }
        if !trophy_place_supported(&launch.trophy_place) {
            launch.trophy_place = defaults.trophy_place;
        }
        if !trophy_volume_supported(&launch.trophy_volume) {
            launch.trophy_volume = defaults.trophy_volume;
        }
        launch.mip_bias = launch.mip_bias.filter(|value| value.is_finite());
        launch.texture_policy = launch.texture_policy.take().filter(|v| texture_policy_supported(v));
        launch.rain_barriers = launch.rain_barriers.take().filter(|v| rain_barriers_supported(v));
        for budget in [&mut launch.stream_budget, &mut launch.card_budget, &mut launch.kept_mips_mb] {
            *budget = budget.filter(|&amount| budget_mb_supported(amount));
        }
        if launch.core_lock
            && matches!(launch.card_budget, Some(4096 | 6656 | 8704 | 10240))
        {
            launch.card_budget = None;
        }
        launch.dstorage_cache_gb = launch.dstorage_cache_gb.filter(|&amount| dstorage_supported(amount));
        if !theme_preset_supported(&self.theme.preset) {
            self.theme.preset = Theme::default().preset;
        }
        if !language_supported(&self.language) {
            self.language = default_language();
        }
        if !matches!(
            self.hardware_profile.as_str(),
            "" | "low" | "medium" | "ps5_pro" | "ultra"
        ) {
            self.hardware_profile.clear();
        }
        if !matches!(self.home_mode.as_str(), "easy" | "advanced") {
            self.home_mode = default_home_mode();
        }
        self.theme.colors.retain(|key, value| theme_color_supported(key, value));
        *self != before
    }

    pub fn validate(&self) -> Result<()> {
        let options = &self.launch;
        ensure!(engine_supported(&options.engine), "Choose a game engine");
        ensure!(console_supported(&options.console), "Choose a console");
        ensure!(resolution_supported(&options.resolution), "Choose a supported resolution");
        ensure!(dlss_preset_supported(&options.dlss_preset), "Choose a supported DLSS preset");
        ensure!(dlss_int8_supported(&options.dlss_int8), "Choose a supported DLSS INT8 mode");
        ensure!(
            crate::optiscaler_xefg::valid_multiplier(options.optiscaler_xefg_multiplier),
            "Choose an OptiScaler XeFG multiplier between 2x and 6x"
        );
        ensure!(
            matches!(options.rt.as_str(), "hardware" | "off"),
            "Choose a ray tracing mode"
        );
        ensure!(
            options.mip_bias.is_none_or(f32::is_finite) && mip_bias_mode_supported(&options.mip_bias_mode),
            "Choose a mip bias mode or enter a finite offset"
        );
        ensure!(prepare_mode_supported(&options.prepare_mode), "Choose a shader preparation mode");
        ensure!(options.texture_policy.as_deref().is_none_or(texture_policy_supported), "Choose a supported texture policy");
        ensure!(options.rain_barriers.as_deref().is_none_or(rain_barriers_supported), "Choose a supported rain barrier mode");
        ensure!(
            matches!(options.subrender_workers, 0 | 5..=8),
            "Choose Auto or 5 to 8 subrender workers"
        );
        ensure!(
            crate::cpu_profile::is_known(&options.cpu_profile),
            "Choose a supported CPU profile"
        );
        ensure!(fg_camera_supported(&options.fg_camera), "Choose a supported Frame Generation camera");
        ensure!(raw_shadows_supported(&options.raw_shadows), "Choose a supported raw shadows mode");
        ensure!(rt_ultra_supported(&options.rt_ultra), "Choose a supported RT Ultra preset");
        ensure!(tri_mode_supported(&options.lighting_split), "Choose a supported lighting split mode");
        ensure!(tri_mode_supported(&options.async_bvh_builds), "Choose a supported async BVH build mode");
        ensure!(perf_telemetry_supported(&options.perf_telemetry), "Choose a supported performance telemetry mode");
        ensure!(rr_preset_supported(&options.rr_preset), "Choose a supported Ray Reconstruction preset");
        ensure!(fog_filter_supported(&options.fog_filter), "Choose a supported fog filter mode");
        ensure!(trophy_size_supported(&options.trophy_size), "Choose a supported trophy notice size");
        ensure!(trophy_place_supported(&options.trophy_place), "Choose a supported trophy notice position");
        ensure!(trophy_volume_supported(&options.trophy_volume), "Choose a supported trophy sound volume");
        for (label, value) in [
            ("Stream budget", options.stream_budget),
            ("Card budget", options.card_budget),
            ("Kept mips budget", options.kept_mips_mb),
        ] {
            ensure!(
                value.is_none_or(budget_mb_supported),
                "{label} must be a positive number of MB"
            );
        }
        ensure!(
            options.dstorage_cache_gb.is_none_or(dstorage_supported),
            "DirectStorage cache cap is too large"
        );
        ensure!(theme_preset_supported(&self.theme.preset), "Unknown theme");
        ensure!(
            matches!(self.home_mode.as_str(), "easy" | "advanced"),
            "Choose a valid home mode"
        );
        for (key, value) in &self.theme.colors {
            ensure!(theme_color_supported(key, value), "Invalid theme color {key}");
        }
        let client_id = self.discord.client_id.trim();
        ensure!(
            client_id.is_empty()
                || ((10..=24).contains(&client_id.len())
                    && client_id.bytes().all(|b| b.is_ascii_digit())),
            "Discord Application ID must be digits only (10–24 characters) or blank"
        );
        let config_url = self.discord.config_url.trim();
        ensure!(
            config_url.is_empty() || config_url.starts_with("https://"),
            "Discord RPC config URL must use https:// or be blank"
        );
        Ok(())
    }
}

// The values `Config::validate` takes, and `Config::repair_values` keeps.

fn engine_supported(engine: &str) -> bool {
    matches!(engine, ENGINE_NATIVE | ENGINE_CLASSIC)
}

fn fg_camera_supported(value: &str) -> bool {
    matches!(value, FG_CAMERA_REAL | FG_CAMERA_PROJECTION)
}

fn raw_shadows_supported(value: &str) -> bool {
    matches!(value, "off" | "sun" | "both")
}

fn rt_ultra_supported(value: &str) -> bool {
    matches!(value, "off" | "crisp" | "max" | "raw")
}

fn tri_mode_supported(value: &str) -> bool {
    matches!(value, "auto" | "on" | "off")
}

fn perf_telemetry_supported(value: &str) -> bool {
    matches!(value, "standard" | "detailed")
}

fn console_supported(value: &str) -> bool {
    matches!(value, "series-x" | "series-s")
}

fn resolution_supported(value: &str) -> bool {
    value == DEFAULT
        || SETTINGS
            .iter()
            .any(|def| def.key == "resolution" && def.choices.iter().any(|choice| choice.text == value))
}

fn dlss_preset_supported(value: &str) -> bool {
    matches!(value, "default" | "O" | "N" | "M" | "L" | "K" | "J" | "E" | "D" | "C" | "B" | "A")
}

fn rr_preset_supported(value: &str) -> bool {
    matches!(value, DEFAULT | "D" | "E" | "F")
}

fn fog_filter_supported(value: &str) -> bool {
    matches!(value, DEFAULT | "off" | "on")
}

fn trophy_size_supported(value: &str) -> bool {
    matches!(value, "small" | "normal" | "large")
}

fn trophy_place_supported(value: &str) -> bool {
    matches!(
        value,
        "top-left" | "top" | "top-right" | "bottom-left" | "bottom" | "bottom-right"
    )
}

fn trophy_volume_supported(value: &str) -> bool {
    matches!(value, "off" | "low" | "normal" | "high")
}

fn dlss_int8_supported(value: &str) -> bool {
    matches!(value, "off" | "auto-precision" | "auto-performance" | "m-int8" | "m-perf" | "l-int8" | "l-perf")
}

fn mip_bias_mode_supported(value: &str) -> bool {
    matches!(value, "stable" | "auto-soft" | "auto" | "off")
}

fn prepare_mode_supported(value: &str) -> bool {
    matches!(value, "fast" | "balanced" | "full")
}

fn texture_policy_supported(value: &str) -> bool {
    matches!(value, "vram" | "full")
}

fn rain_barriers_supported(value: &str) -> bool {
    value == "off"
}

fn budget_mb_supported(amount: u64) -> bool {
    (1..=(u64::MAX >> 20)).contains(&amount)
}

fn dstorage_supported(amount: u64) -> bool {
    amount <= (u64::MAX >> 30)
}

fn theme_preset_supported(value: &str) -> bool {
    matches!(value, "ps5pro" | "sunset" | "ember" | "obsidian" | "paper" | "zinc" | "chalk")
}

fn theme_color_supported(key: &str, value: &str) -> bool {
    let digits = value.strip_prefix('#').unwrap_or("");
    THEME_TOKENS.contains(&key) && digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
}

/// Keeps the bytes of a configuration that does not read, beside it: `launcher-config.json.bak`, then `.bak.1` and so
/// on, never over an earlier one. (From VODKA v0.9.0 4740ce7, GPL-3.0-or-later.)
fn backup_unreadable(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    for index in 0u64.. {
        let backup = path.with_file_name(match index {
            0 => "launcher-config.json.bak".to_owned(),
            n => format!("launcher-config.json.bak.{n}"),
        });
        let context = || format!("Keeping the unreadable {} as {}", path.display(), backup.display());
        let mut file = match fs::File::create_new(&backup) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error).with_context(context),
        };
        if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&backup);
            return Err(error).with_context(context);
        }
        eprintln!("launcher: kept the unreadable {} as {}", path.display(), backup.display());
        return Ok(());
    }
    unreachable!("a free backup name always exists")
}

pub fn absolute(path: &Path) -> Result<PathBuf> {
    ensure!(path.is_absolute(), "Choose an absolute path");
    // Keep the user-facing Windows path syntax for arguments and environment variables.
    Ok(path.to_owned())
}

fn is_in_source_tree(path: &Path) -> bool {
    path.ancestors().any(|dir| {
        dir.join(".larp-root").is_file()
            && (dir.join("Cargo.toml").is_file() || dir.join(".git").exists())
    })
}

#[test]
fn stray_larp_root_without_repo_markers_is_not_source_tree() {
    let temp = tempfile::tempdir().unwrap();
    let stray = temp.path().join("stray");
    fs::create_dir_all(&stray).unwrap();
    fs::write(stray.join(".larp-root"), b"").unwrap();
    assert!(!is_in_source_tree(&stray));
    assert!(!is_in_source_tree(&stray.join("sub")));

    let repo = temp.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    fs::write(repo.join(".larp-root"), b"").unwrap();
    fs::write(repo.join("Cargo.toml"), b"").unwrap();
    assert!(is_in_source_tree(&repo));
    assert!(is_in_source_tree(&repo.join("sub")));

    let git_repo = temp.path().join("git-repo");
    fs::create_dir_all(git_repo.join(".git")).unwrap();
    fs::write(git_repo.join(".larp-root"), b"").unwrap();
    assert!(is_in_source_tree(&git_repo));
}

pub fn writable_dir(path: &Path) -> Result<PathBuf> {
    let path = absolute(path)?;
    let parent = path
        .ancestors()
        .find(|dir| dir.exists())
        .context("This drive does not exist")?;
    let resolved = parent.canonicalize()?;
    ensure!(resolved.is_dir(), "{} is a file", parent.display());
    ensure!(
        !is_in_source_tree(&resolved),
        "Choose a folder outside the LARP source tree"
    );
    Ok(path)
}

pub fn data_dir(path: &Path) -> Result<PathBuf> {
    let dir = writable_dir(path)?;
    writable_dir(&dir.join("7952987A"))?;
    Ok(dir)
}

pub fn is_launcher_exe(path: &Path) -> bool {
    let by_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| {
            n.eq_ignore_ascii_case("rinphetamin-launcher.exe")
                || n.eq_ignore_ascii_case("vodka-launcher.exe")
                || n.eq_ignore_ascii_case("larp-launcher.exe")
        });
    if by_name {
        return true;
    }
    if let (Ok(given), Ok(current)) = (path.canonicalize(), std::env::current_exe().and_then(|p| p.canonicalize())) {
        return given == current;
    }
    false
}

pub fn validate_path(key: &str, path: &Path) -> Result<()> {
    match key {
        "gameDir" => {
            let dir = absolute(path)?;
            if !dir.join(GAME_EXE).is_file() {
                match fs::read_dir(&dir) {
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        anyhow::bail!("This folder is not there: {}", dir.display())
                    }
                    Err(error) => {
                        anyhow::bail!("This folder cannot be read: {}. Windows says: {error}", dir.display())
                    }
                    Ok(_) => anyhow::bail!("Select the folder containing {GAME_EXE}"),
                }
            }
        }
        "larpExe" => {
            ensure!(
                absolute(path)?.is_file()
                    && path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe")),
                "Select the R&S Studio executable (rinphetamin.exe)"
            );
            ensure!(
                !is_launcher_exe(path),
                "That is the launcher itself (rinphetamin-launcher.exe). Select rinphetamin.exe instead."
            );
        }
        "dataDir" => {
            data_dir(path)?;
        }
        "cacheDir" => {
            writable_dir(path)?;
        }
        "shaderReplace" => {
            ensure!(
                path.as_os_str().is_empty() || absolute(path)?.is_dir(),
                "Select a shader replacement folder"
            );
        }
        "bindings" | "mfgUnlocker" => {
            let ext = if key == "bindings" { "ini" } else { "dll" };
            ensure!(
                path.as_os_str().is_empty()
                    || (absolute(path)?.is_file()
                        && path
                            .extension()
                            .is_some_and(|given| given.eq_ignore_ascii_case(ext))),
                "Select an existing .{ext} file"
            );
        }
        _ => anyhow::bail!("Unknown path field"),
    }
    Ok(())
}

pub fn migrate_core_exe(paths: &mut Paths, beside: Option<&Path>) -> bool {
    let is_legacy_name = paths
        .larp_exe
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| {
            n.eq_ignore_ascii_case("larp.exe")
                || n.eq_ignore_ascii_case("vodka.exe")
        });
    if is_legacy_name
        && let Some(parent) = paths.larp_exe.parent()
    {
        let sibling = parent.join("rinphetamin.exe");
        if sibling.is_file() {
            paths.larp_exe = sibling;
            return true;
        }
    }
    if (paths.larp_exe.as_os_str().is_empty() || !paths.larp_exe.is_file())
        && let Some(dir) = beside
    {
        let beside_core = dir.join("rinphetamin.exe");
        if beside_core.is_file() {
            paths.larp_exe = beside_core;
            return true;
        }
    }
    false
}

/// A release extracted into a new folder and started from its own launcher
/// kept running the engine of the old folder, whose path was saved. When the
/// `rinphetamin.exe` beside this launcher is from this launcher's release and the
/// saved one is not, the saved path moves to it. An engine of the same
/// release elsewhere, or one beside that is from another release, is kept.
pub fn follow_matching_engine(
    paths: &mut Paths,
    beside: &Path,
    own_id: &str,
    read_id: impl Fn(&Path) -> Option<String>,
) -> bool {
    let candidate = beside.join("rinphetamin.exe");
    if !candidate.is_file() || paths.larp_exe == candidate {
        return false;
    }
    if read_id(&candidate).as_deref() != Some(own_id) {
        return false;
    }
    if paths.larp_exe.is_file() && read_id(&paths.larp_exe).as_deref() == Some(own_id) {
        return false;
    }
    paths.larp_exe = candidate;
    true
}

/// Profiles imported from VODKA before 0.5 adopted VODKA's cache folder
/// (`%APPDATA%\app.skuza.vodka\cache`), so R&S Studio wrote its shaders into
/// VODKA's profile and clearing one cache cleared the other. Such a path goes
/// back to R&S Studio's own `<base>\cache`. Returns whether the path changed.
pub fn migrate_vodka_cache_dir(paths: &mut Paths, base: &Path) -> bool {
    let in_vodka_profile = paths.cache_dir.components().any(|c| {
        c.as_os_str()
            .to_str()
            .is_some_and(|n| n.eq_ignore_ascii_case(VODKA_PROFILE_DIR))
    });
    if !in_vodka_profile {
        return false;
    }
    paths.cache_dir = base.join("cache");
    true
}

pub const VODKA_PROFILE_DIR: &str = "app.skuza.vodka";

/// One-time check of profiles written before 0.3.0. R&S Studio 0.2.0 saved 8
/// subrender workers by default, indistinguishable from a choice; with async
/// compute requested, 1 render + 8x2 contexts exceed the title's 12 and its
/// async compute queue is switched off without a word. Such a profile goes to
/// Auto (5 with async compute, 8 when the game's own async compute is off).
/// Returns whether the count changed. A later explicit choice is kept.
fn review_workers(launch: &mut LaunchOptions) -> bool {
    launch.workers_reviewed = true;
    if launch.subrender_workers > 5 && launch.async_compute {
        launch.subrender_workers = 0;
        return true;
    }
    false
}

/// One-time check of profiles written before 0.4.1, which saved quad prewarm
/// on from 24 GiB of RAM. The value is indistinguishable from a choice, so it
/// is set once to the new default for this machine; a later choice is kept.
/// Returns whether the value changed.
fn review_prewarm(launch: &mut LaunchOptions, ram: u64) -> bool {
    launch.prewarm_reviewed = true;
    let wanted = prewarm_for_ram(ram);
    let changed = launch.quad_prewarm != wanted;
    launch.quad_prewarm = wanted;
    changed
}

/// One-time check of profiles written before 0.4.4, which saved the weather
/// fix off by default. The value is indistinguishable from a choice, so it is
/// set once to the new default; a later choice to turn it off is kept.
/// Returns whether the value changed.
fn review_weather_fix(launch: &mut LaunchOptions) -> bool {
    launch.weather_fix_reviewed = true;
    let changed = !launch.weather_fix;
    launch.weather_fix = true;
    changed
}

/// The console a new profile starts on: Series X from 12 GB cards, as larp-more-better does
/// (it starts there on every card), Series S below, where its smaller texture pool fits.
fn default_console() -> &'static str {
    if crate::settings::series_x_for_vram(crate::settings::detected_vram()) { "series-x" } else { "series-s" }
}

/// One-time check of profiles written before 0.5.1, which started on Series S on every
/// card. There Series S changed no graphics setting and only gave the game the console's
/// smaller texture pool (3977 MiB instead of 6236): liveries and faces stayed coarse. Such
/// a profile goes to Series X on a card of 12 GB or more, once; a later choice is kept.
/// Returns whether the console changed.
fn review_console(launch: &mut LaunchOptions, vram: u64) -> bool {
    launch.console_reviewed = true;
    if launch.console == "series-s" && crate::settings::series_x_for_vram(vram) {
        launch.console = "series-x".into();
        return true;
    }
    false
}

/// One-time check of profiles written in 0.6.0, where the DualSense speaker
/// defaulted to on and routed phone calls and UI cues away from PC headphones
/// to the controller speaker. Moves back to opt-in once; a later choice to
/// turn it on is kept.
fn review_ds_speaker(launch: &mut LaunchOptions) -> bool {
    launch.ds_speaker_reviewed = true;
    let changed = launch.ds_speaker;
    launch.ds_speaker = false;
    changed
}

/// One-time upgrade for configs saved by older launcher versions (or imported from VODKA):
/// turns on the verified R&S Studio v0.9.5 anti-bottleneck defaults once so players who skip
/// banners still get Native PC, full shader preparation, tiled RCAS, lighting split, async BVH,
/// 16x aniso, mod CPU job hooks, low-latency tearing, and GPU-safe MFG-Unlocker.
/// Any later manual change the player confirms is preserved across reloads.
fn review_optimizations(launch: &mut LaunchOptions, gpu_allows_dlss_fg: bool) -> bool {
    launch.optimizations_reviewed = true;
    let before = launch.clone();
    if launch.engine != ENGINE_NATIVE {
        launch.engine = ENGINE_NATIVE.into();
    }
    if launch.prepare_mode != "full" {
        launch.prepare_mode = "full".into();
    }
    if launch.lighting_split != "on" {
        launch.lighting_split = "on".into();
    }
    if launch.async_bvh_builds != "on" {
        launch.async_bvh_builds = "on".into();
    }
    launch.rcas_tiled = true;
    launch.sun_leaf_shadows = true;
    launch.aniso_all = true;
    launch.keep_mod_job_hooks = true;
    launch.lazy_pipelines = false;
    launch.allow_tearing = true;
    launch.vsync = false;
    if launch.cpu_profile == "custom" && launch.subrender_workers == 0 {
        launch.cpu_profile = "auto".into();
    }
    launch.use_mfg_unlocker = gpu_allows_dlss_fg;
    *launch != before
}

#[cfg(test)]
mod tests {
    #[test]
    fn inherited_series_s_moves_to_series_x_once_on_roomy_cards() {
        use super::*;
        let mut old: Config = serde_json::from_str(r#"{"launch":{"console":"series-s"}}"#).unwrap();
        assert!(!old.launch.console_reviewed);
        assert!(review_console(&mut old.launch, 12 << 30));
        // 8 and 10 GB cards keep Series S.
        let mut ten: Config = serde_json::from_str(r#"{"launch":{"console":"series-s"}}"#).unwrap();
        assert!(!review_console(&mut ten.launch, 10 << 30));
        assert_eq!((old.launch.console.as_str(), old.launch.console_reviewed), ("series-x", true));
        // An 8 GB card keeps Series S.
        let mut small: Config = serde_json::from_str(r#"{"launch":{"console":"series-s"}}"#).unwrap();
        assert!(!review_console(&mut small.launch, 8 << 30));
        assert_eq!(small.launch.console, "series-s");
        // A later explicit Series S survives a save and reload.
        old.launch.console = "series-s".into();
        let reloaded: Config = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
        assert!(reloaded.launch.console_reviewed);
        assert_eq!(reloaded.launch.console, "series-s");
    }

    use super::*;

    #[test]
    fn profiles_from_before_the_engine_choice_take_the_default() {
        let old: Config = serde_json::from_str(r#"{"launch":{"console":"series-x"}}"#).unwrap();
        assert_eq!(old.launch.engine, DEFAULT_ENGINE);
        let mut chosen: Config = serde_json::from_str(r#"{"launch":{"engine":"native"}}"#).unwrap();
        chosen.validate().unwrap();
        assert!(!chosen.repair_values());
        let kept: Config = serde_json::from_str(&serde_json::to_string(&chosen).unwrap()).unwrap();
        assert_eq!(kept.launch.engine, ENGINE_NATIVE);
        chosen.launch.engine = "Native".into();
        assert!(chosen.validate().is_err());
        assert!(chosen.repair_values());
        assert_eq!(chosen.launch.engine, DEFAULT_ENGINE);
    }

    #[test]
    fn bias_and_preparation_round_trip_old_and_new_profiles() {
        let mut cfg = Config::default();
        assert_eq!(cfg.launch.prepare_mode, "full");
        assert_eq!(cfg.launch.mip_bias_value(), "stable");
        for (input, expected) in [
            ("null", "stable"),
            ("-0.6", "-0.6"),
            (r#""0.75""#, "0.75"),
            (r#""auto-soft""#, "auto-soft"),
            (r#""off""#, "off"),
            (r#""auto""#, "auto"),
        ] {
            cfg = serde_json::from_str(&format!(r#"{{"launch":{{"mipBias":{input}}}}}"#)).unwrap();
            cfg.validate().unwrap();
            assert_eq!(cfg.launch.mip_bias_value(), expected);
            assert_eq!(
                serde_json::to_value(&cfg).unwrap()["launch"]["mipBias"],
                expected
            );
        }
        for (mode, preset) in [("fast", "N"), ("balanced", "O"), ("full", "default")] {
            cfg.launch.prepare_mode = mode.into();
            cfg.launch.dlss_preset = preset.into();
            cfg.validate().unwrap();
            assert_eq!(
                serde_json::from_value::<Config>(serde_json::to_value(&cfg).unwrap()).unwrap(),
                cfg
            );
        }
        cfg.launch.prepare_mode = "other".into();
        assert!(cfg.validate().is_err());
        for invalid in ["NaN", "inf", "1e80", "unknown"] {
            let cfg: Config =
                serde_json::from_value(serde_json::json!({"launch":{"mipBias":invalid}})).unwrap();
            assert!(cfg.validate().is_err());
        }
    }

    #[test]
    fn quad_prewarm_respects_memory_and_explicit_preferences() {
        assert!(!prewarm_for_ram(0));
        assert!(!prewarm_for_ram(24 << 30));
        assert!(!prewarm_for_ram(32 << 30));
        assert!(!prewarm_for_ram((40 << 30) - 1));
        assert!(prewarm_for_ram(40 << 30));
        assert!(prewarm_for_ram(64 << 30));
        for enabled in [true, false] {
            let cfg: Config =
                serde_json::from_value(serde_json::json!({"launch":{"quadPrewarm":enabled}}))
                    .unwrap();
            assert_eq!(cfg.launch.quad_prewarm, enabled);
        }
    }

    #[test]
    fn inherited_quad_prewarm_follows_the_ram_threshold_once() {
        // A 0.4.0 profile on 32 GiB: prewarm saved on, no review marker.
        let mut old: Config =
            serde_json::from_str(r#"{"launch":{"quadPrewarm":true}}"#).unwrap();
        assert!(!old.launch.prewarm_reviewed);
        assert!(review_prewarm(&mut old.launch, 32 << 30));
        assert_eq!((old.launch.quad_prewarm, old.launch.prewarm_reviewed), (false, true));
        // 64 GiB keeps it on; an off profile there gets the new default once.
        let mut big: Config =
            serde_json::from_str(r#"{"launch":{"quadPrewarm":true}}"#).unwrap();
        assert!(!review_prewarm(&mut big.launch, 64 << 30));
        assert!(big.launch.quad_prewarm);
        // New profiles are reviewed already: a later explicit choice is kept.
        let new = LaunchOptions::default();
        assert!(new.prewarm_reviewed);
        let saved = serde_json::to_string(&Config::default()).unwrap();
        assert!(saved.contains("\"prewarmReviewed\":true"));
    }

    #[test]
    fn weather_fix_defaults_on_for_new_profiles() {
        let new = LaunchOptions::default();
        assert!(new.weather_fix);
        assert!(new.weather_fix_reviewed);
        let saved = serde_json::to_string(&Config::default()).unwrap();
        assert!(saved.contains("\"weatherFix\":true"));
        assert!(saved.contains("\"weatherFixReviewed\":true"));
        // A file without the key gets the new default.
        let cfg: Config = serde_json::from_str(r#"{"launch":{}}"#).unwrap();
        assert!(cfg.launch.weather_fix);
    }

    #[test]
    fn inherited_weather_fix_off_turns_on_once() {
        // A 0.4.3 profile: weatherFix saved off by default, no review marker.
        let mut old: Config =
            serde_json::from_str(r#"{"launch":{"weatherFix":false}}"#).unwrap();
        assert!(!old.launch.weather_fix_reviewed);
        assert!(review_weather_fix(&mut old.launch));
        assert_eq!((old.launch.weather_fix, old.launch.weather_fix_reviewed), (true, true));
        // An opted-in 0.4.3 profile stays on and is marked reviewed.
        let mut on: Config =
            serde_json::from_str(r#"{"launch":{"weatherFix":true}}"#).unwrap();
        assert!(!review_weather_fix(&mut on.launch));
        assert!(on.launch.weather_fix && on.launch.weather_fix_reviewed);
        // A later explicit choice to turn it off survives a save and reload.
        old.launch.weather_fix = false;
        let saved = serde_json::to_string(&old).unwrap();
        let reloaded: Config = serde_json::from_str(&saved).unwrap();
        assert!(reloaded.launch.weather_fix_reviewed);
        assert!(!reloaded.launch.weather_fix);
    }

    #[test]
    fn cpu_profile_defaults_to_auto_and_rejects_unknown_ids() {
        let mut cfg: Config =
            serde_json::from_str(r#"{"launch":{"subrenderWorkers":5}}"#).unwrap();
        assert_eq!(cfg.launch.cpu_profile, "auto");
        assert_eq!(cfg.launch.subrender_workers, 5);
        cfg.validate().unwrap();
        for id in ["auto", "x3d", "hybrid", "safe", "custom"] {
            cfg.launch.cpu_profile = id.into();
            cfg.validate().unwrap();
        }
        cfg.launch.cpu_profile = "turbo".into();
        assert!(cfg.validate().is_err());
        let saved = serde_json::to_string(&Config::default()).unwrap();
        assert!(saved.contains("\"cpuProfile\":\"auto\""));
    }

    #[test]
    fn inherited_worker_counts_that_disable_async_compute_move_to_auto_once() {
        // A 0.2.0 profile: 8 saved by default, async compute on, no review marker.
        let mut old: Config =
            serde_json::from_str(r#"{"launch":{"subrenderWorkers":8,"asyncCompute":true}}"#).unwrap();
        assert!(!old.launch.workers_reviewed);
        assert!(review_workers(&mut old.launch));
        assert_eq!((old.launch.subrender_workers, old.launch.workers_reviewed), (0, true));
        // Coherent combinations are left alone.
        for (workers, async_compute) in [(5u8, true), (0, true), (8, false), (6, false)] {
            let mut l: Config = serde_json::from_str(&format!(
                r#"{{"launch":{{"subrenderWorkers":{workers},"asyncCompute":{async_compute}}}}}"#
            ))
            .unwrap();
            assert!(!review_workers(&mut l.launch));
            assert_eq!(l.launch.subrender_workers, workers);
        }
        // New profiles are reviewed already: a later explicit 8 is the user's choice.
        let mut new: Config = serde_json::from_str(r#"{"launch":{}}"#).unwrap();
        new.launch.workers_reviewed = LaunchOptions::default().workers_reviewed;
        assert!(new.launch.workers_reviewed);
        let saved = serde_json::to_string(&new).unwrap();
        assert!(saved.contains("\"workersReviewed\":true"));
    }

    #[test]
    fn automatic_recording_is_only_the_default_for_new_profiles() {
        let mut config: Config = serde_json::from_str(r#"{"launch":{}}"#).unwrap();
        assert_eq!(config.launch.subrender_workers, 0);
        assert!(config.launch.async_compute);
        for n in 0..=9 {
            config.launch.subrender_workers = n;
            assert_eq!(config.validate().is_ok(), matches!(n, 0 | 5..=8));
        }
        let existing: Config = serde_json::from_str(r#"{"launch":{"subrenderWorkers":8}}"#).unwrap();
        assert_eq!(existing.launch.subrender_workers, 8);
    }

    #[test]
    fn the_frame_generation_camera_is_the_games_own_unless_chosen() {
        // An older file has no fgCamera.
        let mut config: Config = serde_json::from_str(r#"{"launch":{"useMfgUnlocker":true}}"#).unwrap();
        assert_eq!(config.launch.fg_camera, FG_CAMERA_REAL);
        for camera in [FG_CAMERA_REAL, FG_CAMERA_PROJECTION] {
            config.launch.fg_camera = camera.into();
            config.validate().unwrap();
            let saved = serde_json::to_string(&config).unwrap();
            assert!(saved.contains(&format!("\"fgCamera\":\"{camera}\"")), "{saved}");
            assert_eq!(serde_json::from_str::<Config>(&saved).unwrap().launch.fg_camera, camera);
        }
        config.launch.fg_camera = "synced".into();
        assert_eq!(config.validate().unwrap_err().to_string(), "Choose a supported Frame Generation camera");
    }

    #[test]
    fn dlss_int8_defaults_to_off_and_validates_modes() {
        let mut config: Config =
            serde_json::from_str(r#"{"launch": {"dlssPreset": "K"}}"#).unwrap();
        assert_eq!(config.launch.dlss_int8, "off");
        for mode in [
            "off",
            "auto-precision",
            "auto-performance",
            "m-int8",
            "m-perf",
            "l-int8",
            "l-perf",
        ] {
            config.launch.dlss_int8 = mode.into();
            config.validate().unwrap();
        }
        config.launch.dlss_int8 = "unsupported".into();
        assert_eq!(
            config.validate().unwrap_err().to_string(),
            "Choose a supported DLSS INT8 mode"
        );
    }

    #[test]
    fn the_retired_large_hybrid_profile_becomes_the_hybrid_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("launcher-config.json");
        std::fs::write(&path, r#"{"launch":{"cpuProfile":"hybrid_large","subrenderWorkers":6,"asyncCompute":false}}"#).unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        // The choice itself is kept, not reset to Custom, and so are the manual values under it.
        assert_eq!(loaded.launch.cpu_profile, "hybrid");
        assert_eq!((loaded.launch.subrender_workers, loaded.launch.async_compute), (6, false));
        assert!(!std::fs::read_to_string(&path).unwrap().contains("hybrid_large"));
    }

    #[test]
    fn ds_speaker_defaults_off_and_migrates_060_default_once() {
        let new = LaunchOptions::default();
        assert!(!new.ds_speaker);
        assert!(new.ds_speaker_reviewed);
        let saved = serde_json::to_string(&Config::default()).unwrap();
        assert!(saved.contains("\"dsSpeaker\":false"));
        assert!(saved.contains("\"dsSpeakerReviewed\":true"));

        let missing: Config = serde_json::from_str(r#"{"launch":{}}"#).unwrap();
        assert!(!missing.launch.ds_speaker);

        // A 0.6.0 profile with dsSpeaker=true and no review marker turns off once.
        let mut old: Config = serde_json::from_str(r#"{"launch":{"dsSpeaker":true}}"#).unwrap();
        assert!(!old.launch.ds_speaker_reviewed);
        assert!(review_ds_speaker(&mut old.launch));
        assert_eq!((old.launch.ds_speaker, old.launch.ds_speaker_reviewed), (false, true));

        // Enabling it later is kept across save/load.
        old.launch.ds_speaker = true;
        let reloaded: Config =
            serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
        assert!(reloaded.launch.ds_speaker_reviewed);
        assert!(reloaded.launch.ds_speaker);
    }

    #[test]
    fn invalid_saved_values_are_repaired_before_they_block_saves() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("launcher-config.json");
        // (With the byte order mark a Windows editor adds.)
        std::fs::write(
            &path,
            concat!(
                "\u{feff}",
                r##"{"launch":{"console":"series-z","consoleReviewed":true,"resolution":"9999x9999","prepareMode":"weird","dlssPreset":"Q","dlssInt8":"m-int4","mipBias":"blurry","cpuProfile":"warp","fgCamera":"sideways","texturePolicy":"tiny","rainBarriers":"on","streamBudget":0,"cardBudget":18446744073709551615,"keptMipsMb":512,"dstorageCacheGb":18446744073709551615,"skipIntro":false},"theme":{"preset":"neon","colors":{"accent":"#xyzxyz","bg":"#123abc","obsolete":"#abcdef"}}}"##
            ),
        )
        .unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        loaded.validate().unwrap();
        let (launch, defaults) = (&loaded.launch, LaunchOptions::default());
        assert_eq!(launch.console, defaults.console);
        assert_eq!(launch.resolution, DEFAULT);
        assert_eq!(launch.prepare_mode, defaults.prepare_mode);
        assert_eq!(launch.dlss_preset, DEFAULT);
        assert_eq!(launch.dlss_int8, "off");
        assert_eq!((launch.mip_bias, launch.mip_bias_mode.as_str()), (None, "stable"));
        assert_eq!(launch.cpu_profile, "auto");
        assert_eq!(launch.fg_camera, FG_CAMERA_REAL);
        assert_eq!((&launch.texture_policy, &launch.rain_barriers), (&None, &None));
        assert_eq!((launch.stream_budget, launch.card_budget, launch.dstorage_cache_gb), (None, None, None));
        // What was right stays.
        assert_eq!((launch.kept_mips_mb, launch.skip_intro), (Some(512), false));
        assert_eq!(loaded.theme.preset, "ps5pro");
        assert_eq!(loaded.theme.colors.iter().collect::<Vec<_>>(), [(&"bg".to_owned(), &"#123abc".to_owned())]);
        // The repair is in the file, and no copy was needed: the file did read.
        let text = std::fs::read_to_string(&path).unwrap();
        for stale in ["series-z", "9999x9999", "weird", "m-int4", "blurry", "warp", "sideways", "tiny", "18446744073709551615", "xyzxyz", "obsolete"] {
            assert!(!text.contains(stale), "{stale} left in {text}");
        }
        assert_eq!(Config::load(dir.path()).unwrap(), loaded);
        assert!(!dir.path().join("launcher-config.json.bak").exists());
    }

    #[test]
    fn an_unreadable_config_is_kept_beside_before_a_save_replaces_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("launcher-config.json");
        let backup = dir.path().join("launcher-config.json.bak");
        // No file: nothing to keep.
        Config::default().save(dir.path()).unwrap();
        assert!(!backup.exists());
        // One comma too many makes every path in it unreadable.
        let corrupt = br#"{"paths":{"gameDir":"D:\\Game"},}"#;
        std::fs::write(&path, corrupt).unwrap();
        assert!(Config::load(dir.path()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), corrupt, "a load alone changes nothing");
        // Keep engine discovery in the shared Cargo target out of this backup test.
        let mut config = Config::default();
        config.paths.larp_exe = dir.path().join("rinphetamin.exe");
        fs::write(&config.paths.larp_exe, b"fixture").unwrap();
        config.save(dir.path()).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), corrupt);
        assert_eq!(Config::load(dir.path()).unwrap(), config);
        // It reads now: no copy more. Broken again (here no text at all), a second one, beside the first.
        config.save(dir.path()).unwrap();
        assert!(!dir.path().join("launcher-config.json.bak.1").exists());
        std::fs::write(&path, [0xff, 0xfe, b'{', 0x80]).unwrap();
        config.save(dir.path()).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), corrupt);
        assert_eq!(std::fs::read(dir.path().join("launcher-config.json.bak.1")).unwrap(), [0xff, 0xfe, b'{', 0x80]);
    }

    #[test]
    fn migrates_legacy_rt_off_to_hardware() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("launcher-config.json"),
            r#"{"launch": {"rt": "off"}}"#,
        )
        .unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        assert_eq!(loaded.launch.rt, "hardware");
    }

    #[test]
    fn follows_the_engine_of_this_launchers_release() {
        let tmp = tempfile::tempdir().unwrap();
        let old_dir = tmp.path().join("old");
        let new_dir = tmp.path().join("new");
        fs::create_dir_all(&old_dir).unwrap();
        fs::create_dir_all(&new_dir).unwrap();
        let old = old_dir.join("rinphetamin.exe");
        let new = new_dir.join("rinphetamin.exe");
        fs::write(&old, b"old").unwrap();
        fs::write(&new, b"new").unwrap();
        let ids = |p: &Path| Some(if p.starts_with(&new_dir) { "NEW".to_owned() } else { "OLD".to_owned() });
        let mut paths = Paths { larp_exe: old.clone(), ..Paths::default() };
        assert!(follow_matching_engine(&mut paths, &new_dir, "NEW", ids));
        assert_eq!(paths.larp_exe, new);
        // Already on it: nothing to do.
        assert!(!follow_matching_engine(&mut paths, &new_dir, "NEW", ids));
        // The engine beside is from another release than the launcher: keep the saved one.
        let mut paths = Paths { larp_exe: old.clone(), ..Paths::default() };
        assert!(!follow_matching_engine(&mut paths, &new_dir, "OTHER", ids));
        assert_eq!(paths.larp_exe, old);
        // The saved engine already matches this launcher: keep it.
        let same = |_: &Path| Some("NEW".to_owned());
        let mut paths = Paths { larp_exe: old.clone(), ..Paths::default() };
        assert!(!follow_matching_engine(&mut paths, &new_dir, "NEW", same));
        assert_eq!(paths.larp_exe, old);
    }

    #[test]
    fn moves_cache_dir_out_of_vodka_profile() {
        let dir = tempfile::tempdir().unwrap();
        let vodka_cache = dir.path().join("App.Skuza.Vodka").join("cache");
        fs::write(
            dir.path().join("launcher-config.json"),
            serde_json::to_vec(&serde_json::json!({"paths": {"cacheDir": vodka_cache}})).unwrap(),
        )
        .unwrap();
        let loaded = Config::load(dir.path()).unwrap();
        assert_eq!(loaded.paths.cache_dir, dir.path().join("cache"));
        // Persisted, so the next start does not move it again.
        assert_eq!(Config::load(dir.path()).unwrap().paths.cache_dir, dir.path().join("cache"));

        let mut own = Paths {
            cache_dir: PathBuf::from(r"D:\shaders\rsstudio-cache"),
            ..Paths::default()
        };
        assert!(!migrate_vodka_cache_dir(&mut own, dir.path()));
        assert_eq!(own.cache_dir, PathBuf::from(r"D:\shaders\rsstudio-cache"));
    }

    #[test]
    fn migrates_legacy_larp_exe_to_rinphetamin_exe() {
        let dir = tempfile::tempdir().unwrap();
        let legacy = dir.path().join("larp.exe");
        let core = dir.path().join("rinphetamin.exe");
        fs::write(&legacy, b"old").unwrap();
        fs::write(&core, b"new").unwrap();
        let mut paths = Paths {
            larp_exe: legacy,
            ..Paths::default()
        };
        assert!(migrate_core_exe(&mut paths, None));
        assert_eq!(paths.larp_exe, core);
    }

    #[test]
    fn config_round_trips_paths_launch_and_palette() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = Config::initial(dir.path());
        config.launch.resolution = "2560x1440".into();
        config.launch.card_budget = Some(6144);
        config.theme.preset = "paper".into();
        config
            .theme
            .colors
            .insert("accent".into(), "#333333".into());
        config.save(dir.path()).unwrap();
        assert_eq!(Config::load(dir.path()).unwrap(), config);
        config
            .theme
            .colors
            .insert("accent".into(), "#xyzxyz".into());
        assert!(config.save(dir.path()).is_err());
        assert_eq!(
            Config::load(dir.path()).unwrap().theme.colors["accent"],
            "#333333"
        );
    }

    #[test]
    fn repair_values_clears_legacy_static_card_budgets_only_when_core_lock_is_on() {
        for legacy in [4096, 6656, 8704, 10240] {
            let mut locked = Config::default();
            locked.launch.core_lock = true;
            locked.launch.card_budget = Some(legacy);
            assert!(locked.repair_values());
            assert_eq!(locked.launch.card_budget, None, "legacy {legacy} should clear");
        }

        let mut unlocked = Config::default();
        unlocked.launch.core_lock = false;
        unlocked.launch.card_budget = Some(10240);
        unlocked.repair_values();
        assert_eq!(unlocked.launch.card_budget, Some(10240));

        let mut custom = Config::default();
        custom.launch.core_lock = true;
        custom.launch.card_budget = Some(6144);
        custom.repair_values();
        assert_eq!(custom.launch.card_budget, Some(6144));
    }

    #[test]
    fn discord_rpc_defaults_and_validates_client_id() {
        let mut config: Config = serde_json::from_str(r#"{}"#).unwrap();
        assert!(config.discord.enabled);
        assert!(config.discord.show_activity);
        assert_eq!(config.discord.client_id, "");
        config.validate().unwrap();

        config.discord.client_id = "123456789012345678".into();
        config.validate().unwrap();

        config.discord.client_id = "not-a-snowflake".into();
        assert!(config.validate().is_err());

        config.discord.client_id = "12345".into();
        assert!(config.validate().is_err());

        config.discord.client_id.clear();
        config.discord.config_url = "http://insecure.example/discord-rpc.json".into();
        assert!(config.validate().is_err());

        config.discord.config_url = "https://example.com/discord-rpc.json".into();
        config.validate().unwrap();
    }

    #[test]
    fn effective_language_resolves_all_sixteen_launcher_locales() {
        let cases = [
            ("vi", "vi"),
            ("vi-VN", "vi"),
            ("en", "en"),
            ("en-US", "en"),
            ("zh-CN", "zh-CN"),
            ("zh_Hans_CN.UTF-8", "zh-CN"),
            ("zh-TW", "zh-TW"),
            ("zh-HK", "zh-TW"),
            ("zh-Hant", "zh-TW"),
            ("ru", "ru"),
            ("ru-RU", "ru"),
            ("ja", "ja"),
            ("ko", "ko"),
            ("es", "es"),
            ("pt-BR", "pt-BR"),
            ("pt", "pt-BR"),
            ("pt-PT", "pt-PT"),
            ("fr", "fr"),
            ("de", "de"),
            ("it", "it"),
            ("pl", "pl"),
            ("tr", "tr"),
            ("ar", "ar"),
        ];
        let mut cfg = Config::default();
        for (input, expected) in cases {
            cfg.language = input.into();
            assert_eq!(cfg.effective_language(), expected, "input={input}");
        }
        assert_eq!(normalize_language_tag("xx-YY"), None);
    }

    #[test]
    fn new_perf_visual_options_round_trip_validate_and_repair() {
        let dir = tempfile::tempdir().unwrap();
        let defaults = LaunchOptions::default();
        assert_eq!(defaults.engine, ENGINE_NATIVE);
        assert_eq!(defaults.raw_shadows, "sun");
        assert!(defaults.sun_leaf_shadows);
        assert_eq!(defaults.rt_ultra, "off");
        assert!(defaults.aniso_all);
        assert!(defaults.rcas_tiled);
        assert_eq!(defaults.lighting_split, "on");
        assert_eq!(defaults.async_bvh_builds, "on");
        assert_eq!(defaults.perf_telemetry, "standard");
        assert!(defaults.keep_mod_job_hooks);

        let mut cfg = Config::initial(dir.path());
        cfg.launch.raw_shadows = "both".into();
        cfg.launch.sun_leaf_shadows = false;
        cfg.launch.rt_ultra = "crisp".into();
        cfg.launch.aniso_all = false;
        cfg.launch.rcas_tiled = false;
        cfg.launch.lighting_split = "off".into();
        cfg.launch.async_bvh_builds = "off".into();
        cfg.launch.perf_telemetry = "detailed".into();
        cfg.launch.keep_mod_job_hooks = false;
        cfg.save(dir.path()).unwrap();
        assert_eq!(Config::load(dir.path()).unwrap().launch, cfg.launch);

        // Invalid enum values fail validate() and are repaired to defaults on load.
        let mut bad = cfg.clone();
        bad.launch.raw_shadows = "bogus".into();
        assert!(bad.validate().is_err());
        bad.launch.raw_shadows = "sun".into();
        bad.launch.rt_ultra = "bogus".into();
        assert!(bad.validate().is_err());
        bad.launch.rt_ultra = "max".into();
        bad.launch.lighting_split = "maybe".into();
        assert!(bad.validate().is_err());
        bad.launch.lighting_split = "auto".into();
        bad.launch.async_bvh_builds = "maybe".into();
        assert!(bad.validate().is_err());
        bad.launch.async_bvh_builds = "auto".into();
        bad.launch.perf_telemetry = "verbose".into();
        assert!(bad.validate().is_err());

        fs::write(
            dir.path().join("launcher-config.json"),
            serde_json::to_vec(&serde_json::json!({
                "launch": {
                    "rawShadows": "bogus",
                    "rtUltra": "bogus",
                    "lightingSplit": "maybe",
                    "asyncBvhBuilds": "maybe",
                    "perfTelemetry": "verbose"
                }
            }))
            .unwrap(),
        )
        .unwrap();
        let repaired = Config::load(dir.path()).unwrap().launch;
        assert_eq!(repaired.raw_shadows, "sun");
        assert_eq!(repaired.rt_ultra, "off");
        assert_eq!(repaired.lighting_split, "on");
        assert_eq!(repaired.async_bvh_builds, "on");
        assert_eq!(repaired.perf_telemetry, "standard");
    }

    #[test]
    fn legacy_profiles_upgrade_to_anti_bottleneck_defaults_once_then_keep_user_choices() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("launcher-config.json"),
            r#"{"launch":{"engine":"classic","prepareMode":"fast","lightingSplit":"off","asyncBvhBuilds":"off","rcasTiled":false,"anisoAll":false,"sunLeafShadows":false,"keepModJobHooks":false,"lazyPipelines":true,"vsync":true,"allowTearing":false,"cpuProfile":"custom","subrenderWorkers":0,"useMfgUnlocker":true}}"#,
        )
        .unwrap();
        let mut legacy: Config = serde_json::from_str(&fs::read_to_string(dir.path().join("launcher-config.json")).unwrap()).unwrap();
        assert!(!legacy.launch.optimizations_reviewed);
        assert!(review_optimizations(&mut legacy.launch, false));
        assert!(legacy.launch.optimizations_reviewed);
        assert_eq!(legacy.launch.engine, ENGINE_NATIVE);
        assert_eq!(legacy.launch.prepare_mode, "full");
        assert_eq!(legacy.launch.lighting_split, "on");
        assert_eq!(legacy.launch.async_bvh_builds, "on");
        assert!(legacy.launch.rcas_tiled);
        assert!(legacy.launch.aniso_all);
        assert!(legacy.launch.sun_leaf_shadows);
        assert!(legacy.launch.keep_mod_job_hooks);
        assert!(!legacy.launch.lazy_pipelines);
        assert!(legacy.launch.allow_tearing);
        assert!(!legacy.launch.vsync);
        assert_eq!(legacy.launch.cpu_profile, "auto");
        assert!(!legacy.launch.use_mfg_unlocker);

        // Once reviewed, deliberate downgrades survive save + reload untouched.
        legacy.launch.engine = ENGINE_CLASSIC.into();
        legacy.launch.lighting_split = "off".into();
        legacy.launch.keep_mod_job_hooks = false;
        legacy.save(dir.path()).unwrap();
        let reloaded = Config::load(dir.path()).unwrap();
        assert!(reloaded.launch.optimizations_reviewed);
        assert_eq!(reloaded.launch.engine, ENGINE_CLASSIC);
        assert_eq!(reloaded.launch.lighting_split, "off");
        assert!(!reloaded.launch.keep_mod_job_hooks);
    }

    #[test]
    fn trophy_options_default_on_and_repair_invalid_values() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("launcher-config.json"), r#"{"launch":{}}"#).unwrap();
        let cfg = Config::load(dir.path()).unwrap();
        assert!(cfg.launch.trophies);
        assert_eq!(cfg.launch.trophy_size, "normal");
        assert_eq!(cfg.launch.trophy_place, "top");
        assert_eq!(cfg.launch.trophy_volume, "normal");
        assert!(!cfg.launch.trophy_progress);

        fs::write(
            dir.path().join("launcher-config.json"),
            r#"{"launch":{"trophies":false,"trophySize":"huge","trophyPlace":"middle","trophyVolume":"max","trophyProgress":true}}"#,
        )
        .unwrap();
        let repaired = Config::load(dir.path()).unwrap().launch;
        assert!(!repaired.trophies);
        assert_eq!(repaired.trophy_size, "normal");
        assert_eq!(repaired.trophy_place, "top");
        assert_eq!(repaired.trophy_volume, "normal");
        assert!(repaired.trophy_progress);
    }
}
