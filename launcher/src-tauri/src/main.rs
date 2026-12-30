#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod benchmark;
mod bindings;
mod budget;
mod color_studio;
mod config;
mod cpu_profile;
mod debug_vars;
mod discord_rpc;
mod foreground;
mod game_state;
mod hardware;
mod marketplace;
mod menyoo;
mod migrate;
mod mods;
mod native;
mod optiscaler_xefg;
mod pcsetup;
#[cfg(windows)]
mod platform {
    pub(crate) mod windows;
    pub(crate) use windows::dll_search;
}

#[cfg(not(test))]
mod process;
#[cfg(test)]
mod process {
    // Keep launch regressions next to the private command builder in test builds.
    include!("process.rs");
    mod tests_launch;
}
mod runtimes;
mod saves;
mod settings;
mod shaders;
mod share;
mod support;
mod telemetry;
mod trophies;
mod updater;
mod session;
mod viethoa;
mod xemfg;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, ensure};
use config::{Config, LaunchOptions, validate_path};
use serde::Serialize;
use settings::Values;
use tauri::{AppHandle, Manager, State, WindowEvent, async_runtime};

#[derive(Clone)]
struct Launcher {
    base: PathBuf,
    operations: Arc<Mutex<()>>,
    settings_io: Arc<Mutex<()>>,
    runner: process::Runner,
    discord: discord_rpc::DiscordRpcService,
}

type Reply<T> = std::result::Result<T, String>;

fn reply<T>(result: Result<T>) -> Reply<T> {
    result.map_err(|error| format!("{error:#}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    app_version: String,
    config: Config,
    config_path: PathBuf,
    default_launch: LaunchOptions,
    definitions: Vec<settings::Definition>,
    notice: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GameArtwork {
    splash: Option<String>,
    tile: Option<String>,
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn read_png_data_url(path: &Path) -> Option<String> {
    const MAX_BYTES: u64 = 8 * 1024 * 1024;
    const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_BYTES {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    if bytes.len() < PNG_MAGIC.len() || bytes[..8] != PNG_MAGIC {
        return None;
    }
    Some(format!("data:image/png;base64,{}", encode_base64(&bytes)))
}

#[tauri::command(async)]
fn load_game_artwork(game_dir: PathBuf) -> GameArtwork {
    if game_dir.as_os_str().is_empty() {
        return GameArtwork {
            splash: None,
            tile: None,
        };
    }
    GameArtwork {
        splash: read_png_data_url(&game_dir.join("xbs_splash.png")),
        tile: read_png_data_url(&game_dir.join("xbs_logo_480.png")),
    }
}

#[tauri::command]
fn bootstrap(state: State<'_, Launcher>) -> Bootstrap {
    let (config, notice) = match Config::load(&state.base) {
        Ok(config) => (config, None),
        Err(error) => (Config::initial(&state.base), Some(format!("{error:#}"))),
    };
    Bootstrap {
        app_version: updater::CURRENT_VERSION.to_owned(),
        config,
        config_path: state.base.join("launcher-config.json"),
        default_launch: LaunchOptions::default(),
        definitions: settings::definitions(),
        notice,
    }
}

// `(async)` = off the window's own thread, here and below. These read and write files (each save waits for the disk) or
// ask Windows about the card: on a busy PC that takes seconds, and the window did not move or close meanwhile. The page
// already waits for one save before it asks for the next.
#[tauri::command(async)]
fn hardware_info(state: State<'_, Launcher>) -> hardware::Hardware {
    let mut hw = hardware::detect();
    let _lock = state.settings_io.lock().unwrap();
    // Read a snapshot without running config migrations during hardware detection.
    let config = match fs::read(state.base.join("launcher-config.json")) {
        Ok(bytes) => serde_json::from_slice::<Config>(&bytes).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Config::initial(&state.base)),
        Err(_) => None,
    };
    if let Some(config) = config {
        let values = settings::load(&config.paths.data_dir).unwrap_or_default();
        hw.estimated_vram_mib = Some(budget::estimate(&hw, &config, &values));
    }
    hw
}

#[tauri::command]
fn estimate_vram(config: Config, values: Values) -> i64 {
    static HW: std::sync::OnceLock<hardware::Hardware> = std::sync::OnceLock::new();
    let hw = HW.get_or_init(hardware::detect);
    budget::estimate(hw, &config, &values)
}

#[tauri::command]
fn read_debug_vars(text: String) -> debug_vars::Read {
    process::debug_vars(&text)
}

#[tauri::command(async)]
fn reset_all_settings(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::reset_all_settings(&dir)))
}

#[tauri::command]
fn check_path(key: String, path: PathBuf) -> Reply<()> {
    reply(validate_path(&key, &path))
}

#[tauri::command(async)]
fn save_config(state: State<'_, Launcher>, config: Config) -> Reply<()> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config.save(&state.base))?;
    if let Ok(root) = process::runtime_dir(&config.paths.larp_exe) {
        if let Some(warning) = process::sync_optiscaler_xefg(&root, &config) {
            eprintln!("OptiScaler XeFG: {warning}");
        }
    }
    state.discord.update_config(config.discord);
    Ok(())
}

#[tauri::command]
fn discord_rpc_status(state: State<'_, Launcher>) -> discord_rpc::RpcStatus {
    state.discord.status()
}

#[tauri::command]
fn open_discord_regions(state: State<'_, Launcher>) -> Reply<()> {
    reply((|| {
        let path = state.base.join("discord-regions.json");
        if !path.is_file() {
            let template = "[\n  {\n    \"name\": \"Example District\",\n    \"parent\": \"Vice City\",\n    \"rect\": [-500.0, -500.0, 500.0, 500.0]\n  }\n]\n";
            fs::write(&path, template).context("Creating discord-regions.json")?;
        }
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .context("Opening discord-regions.json")?;
        Ok(())
    })())
}

#[tauri::command(async)]
fn ps5_pro_preset_values() -> Reply<Values> {
    reply(settings::ps5_pro_preset_values())
}

#[tauri::command(async)]
fn export_settings(state: State<'_, Launcher>, path: PathBuf, data_dir: PathBuf, launch: LaunchOptions) -> Reply<()> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| share::export(&path, &dir, &launch)))
}

#[tauri::command(async)]
fn import_settings(
    state: State<'_, Launcher>,
    path: PathBuf,
    data_dir: PathBuf,
    config: Config,
) -> Reply<share::Imported> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| share::import(&state.base, &path, &dir, config)))
}

#[tauri::command(async)]
fn load_settings(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::load(&dir)))
}

#[tauri::command(async)]
fn save_settings(state: State<'_, Launcher>, data_dir: PathBuf, changes: Values) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::save(&dir, &changes)))
}

#[tauri::command(async)]
fn has_settings_backup(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<bool> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::has_settings_backup(&dir)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OptimizeHeavyRtReply {
    values: Values,
    config: Config,
    changes: Vec<String>,
}

fn optiscaler_status_for(_state: &Launcher, cfg: &Config) -> Result<optiscaler_xefg::OptiScalerStatus> {
    let root = process::runtime_dir(&cfg.paths.larp_exe)?;
    let target = process::optiscaler_target_dir(&root, cfg);
    Ok(optiscaler_xefg::inspect_status(
        &root,
        &target,
        &cfg.paths.game_dir,
        cfg.launch.optiscaler_xefg,
        cfg.launch.optiscaler_xefg_multiplier,
    ))
}

#[tauri::command(async)]
fn optiscaler_status(state: State<'_, Launcher>) -> Reply<optiscaler_xefg::OptiScalerStatus> {
    reply((|| {
        let cfg = Config::load(&state.base)?;
        optiscaler_status_for(&state, &cfg)
    })())
}

#[tauri::command(async)]
fn optiscaler_backup_and_install(state: State<'_, Launcher>) -> Reply<optiscaler_xefg::OptiScalerStatus> {
    let _lock = state.settings_io.lock().unwrap();
    reply((|| {
        let cfg = Config::load(&state.base)?;
        let root = process::runtime_dir(&cfg.paths.larp_exe)?;
        let target = process::optiscaler_target_dir(&root, &cfg);
        let sources = optiscaler_xefg::find_sources(&root, &cfg.paths.game_dir)
            .context("Thiếu gói OptiScaler, dlssg-to-xefg hoặc Intel XeSS — hãy cài đủ trong tab Lõi trước.")?;
        let (upscaler, rr_active) = process::optiscaler_ini_options(&cfg);
        optiscaler_xefg::backup_foreign_and_install(
            &target,
            &sources,
            cfg.launch.optiscaler_xefg_multiplier,
            &upscaler,
            rr_active,
        )?;
        optiscaler_status_for(&state, &cfg)
    })())
}

#[tauri::command(async)]
fn optiscaler_restore_backup(state: State<'_, Launcher>) -> Reply<optiscaler_xefg::OptiScalerStatus> {
    let _lock = state.settings_io.lock().unwrap();
    reply((|| {
        let cfg = Config::load(&state.base)?;
        let root = process::runtime_dir(&cfg.paths.larp_exe)?;
        let target = process::optiscaler_target_dir(&root, &cfg);
        optiscaler_xefg::restore_foreign_backup(&target)?;
        optiscaler_status_for(&state, &cfg)
    })())
}

#[tauri::command(async)]
fn check_developer_mode() -> Reply<bool> {
    reply(Ok(pcsetup::is_windows_developer_mode_enabled()))
}

#[tauri::command]
fn open_developer_settings() -> Reply<()> {
    reply((|| {
        #[cfg(windows)]
        {
            process::command("cmd.exe")
                .args(["/C", "start", "", "ms-settings:developers"])
                .spawn()
                .context("Opening Windows Developer settings")?;
            Ok(())
        }
        #[cfg(not(windows))]
        {
            anyhow::bail!("Windows Developer settings are only available on Windows")
        }
    })())
}

#[tauri::command(async)]
fn optimize_heavy_rt_settings(
    state: State<'_, Launcher>,
    mut config: Config,
) -> Reply<OptimizeHeavyRtReply> {
    let _lock = state.settings_io.lock().unwrap();
    reply((|| {
        let dir = config::data_dir(&config.paths.data_dir)?;
        let vram_bytes = settings::detect_gpu().map_or(0, |g| g.vram_bytes);
        let resolution = config.launch.resolution.clone();
        let (values, changes) =
            settings::optimize_heavy_rt_settings(&dir, &mut config, vram_bytes, &resolution)?;
        config.save(&state.base)?;
        Ok(OptimizeHeavyRtReply {
            values,
            config,
            changes,
        })
    })())
}

#[tauri::command(async)]
fn audit_settings_warnings(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    resolution: String,
    optiscaler_xefg: Option<bool>,
    optiscaler_mult: Option<u32>,
    ram_bytes: Option<u64>,
) -> Reply<Vec<settings::SettingWarning>> {
    let _lock = state.settings_io.lock().unwrap();
    reply((|| {
        let dir = config::data_dir(&data_dir)?;
        let existing = settings::load(&dir)?;
        let gpu = settings::detect_gpu();
        let display = hardware::primary_display();
        let loaded_cfg = Config::load(&state.base).ok();
        let (optiscaler_ready, optiscaler_blocked_file) = loaded_cfg
            .as_ref()
            .and_then(|cfg| {
                let status = optiscaler_status_for(&state, cfg).ok()?;
                Some((status.ready, status.blocked_by_file))
            })
            .unwrap_or((true, None));
        let (rt_far_objects, engine) = loaded_cfg
            .as_ref()
            .map(|cfg| (cfg.launch.rt_far_objects, cfg.launch.engine.clone()))
            .unwrap_or((false, String::new()));
        Ok(settings::audit_title_settings_warnings_with_context(
            &existing,
            gpu.as_ref(),
            &resolution,
            display,
            settings::AuditContext {
                optiscaler_xefg: optiscaler_xefg.unwrap_or(false),
                optiscaler_mult: optiscaler_mult.unwrap_or(2),
                optiscaler_ready,
                optiscaler_blocked_file,
                ram_bytes: ram_bytes.unwrap_or(0),
                rt_far_objects,
                engine,
            },
        ))
    })())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HardwareProfileReply {
    values: Values,
    config: Config,
    console: &'static str,
}

#[tauri::command(async)]
fn apply_hardware_profile(
    state: State<'_, Launcher>,
    mut config: Config,
    profile_id: String,
) -> Reply<HardwareProfileReply> {
    let _lock = state.settings_io.lock().unwrap();
    reply((|| {
        let dir = config::data_dir(&config.paths.data_dir)?;
        let (values, console) = settings::apply_hardware_profile(&dir, &mut config, &profile_id)?;
        config.save(&state.base)?;
        Ok(HardwareProfileReply { values, config, console })
    })())
}

#[tauri::command(async)]
fn apply_ps5_pro_preset(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::apply_ps5_pro_preset(&dir)))
}

#[tauri::command(async)]
fn apply_console_preset(state: State<'_, Launcher>, data_dir: PathBuf, console: String) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::apply_console_preset(&dir, &console)))
}

#[tauri::command(async)]
fn restore_settings_backup(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::restore_settings_backup(&dir)))
}

#[tauri::command(async)]
fn load_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::load(&target, true))
}

#[tauri::command(async)]
fn save_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
    bindings: bindings::Bindings,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::save(&target, bindings))
}

#[tauri::command(async)]
fn reset_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::save(&target, bindings::Bindings::default()))
}

#[tauri::command]
fn start_process(
    app: AppHandle,
    state: State<'_, Launcher>,
    config: Config,
    kind: process::Kind,
    changes: Values,
    benchmark: Option<bool>,
) -> Reply<()> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| "Another launcher operation is in progress".to_owned())?;
    let _settings = state.settings_io.lock().unwrap();
    reply(state.runner.start(app, &state.base, config, kind, changes, benchmark.unwrap_or(false)))
}

#[tauri::command]
fn stop_process(state: State<'_, Launcher>) -> Reply<()> {
    reply(state.runner.stop())
}

#[tauri::command]
fn nr_lock_status() -> bool {
    process::nr_session_locked()
}

#[tauri::command]
fn clear_nr_session_lock() -> Reply<bool> {
    reply(process::clear_nr_session_lock())
}

#[tauri::command]
async fn runtime_status(larp_exe: PathBuf) -> Reply<Vec<runtimes::Status>> {
    async_runtime::spawn_blocking(move || {
        let root = process::runtime_dir(&larp_exe).ok();
        runtimes::list(root.as_deref())
    })
    .await
    .map_err(|error| error.to_string())
}

fn runtime_operation(
    state: &Launcher,
    exe: &Path,
    action: impl FnOnce(&Path) -> Result<()>,
) -> Result<Vec<runtimes::Status>> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| anyhow::anyhow!("Another launcher operation is in progress"))?;
    ensure!(
        !state.runner.busy(),
        "Stop the current LARP operation before installing runtimes"
    );
    ensure!(!native::running(), native::RUNNING);
    let root = process::runtime_dir(exe)?;
    action(&root)?;
    if let Ok(config) = Config::load(&state.base) {
        if config.launch.optiscaler_xefg {
            if let Some(warning) = process::sync_optiscaler_xefg(&root, &config) {
                eprintln!("OptiScaler XeFG: {warning}");
            }
        } else {
            process::renew_xemfg_pair(&root, &config);
        }
    }
    Ok(runtimes::list(Some(&root)))
}

#[tauri::command]
async fn install_runtimes(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    id: Option<String>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        let optiscaler_xefg_active = Config::load(&state.base)
            .is_ok_and(|config| config.launch.optiscaler_xefg);
        reply(runtime_operation(&state, &larp_exe, |root| {
            runtimes::install(&app, root, id.as_deref(), optiscaler_xefg_active)
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn import_runtime(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    id: String,
    files: Vec<PathBuf>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(runtime_operation(&state, &larp_exe, |root| {
            runtimes::import(&app, root, &id, &files)
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn check_update() -> Reply<updater::UpdateInfo> {
    async_runtime::spawn_blocking(|| reply(updater::check()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn install_update(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
) -> Reply<updater::UpdateInfo> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply((|| {
            let _operation = state
                .operations
                .try_lock()
                .map_err(|_| anyhow::anyhow!("Another launcher operation is in progress"))?;
            ensure!(
                !state.runner.busy(),
                "Stop R&S Studio before installing an update"
            );
            ensure!(!native::running(), native::RUNNING);
            if let Some(folder) = native::folder(&larp_exe) {
                native::stop_later(&folder)?;
            }
            updater::install_and_restart(&app, &state.base, &larp_exe)
        })())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Community links the launcher may open. Only these fixed URLs are accepted.
const COMMUNITY_LINKS: &[(&str, &str)] = &[
    ("discord-invite", "https://discord.gg/nmjyD93DR"),
    ("donate-paypal", "https://paypal.me/rinnin"),
    ("donate-momo", "https://me.momo.vn/znTAIdu1TNIvCBI9Tz"),
    ("upstream-github", "https://github.com/skuza-oss/vodka"),
    ("bmc", "https://paypal.me/rinnin"),
    ("kofi", "https://paypal.me/rinnin"),
    ("fluxer", "https://discord.gg/nmjyD93DR"),
    ("larpcity-releases", "https://github.com/larpcity/larp/releases"),
    ("rs-legacy-releases", "https://github.com/Rinlong/rs-studio/releases"),
    ("nvidia-driver", "https://www.nvidia.com/en-us/geforce/drivers/"),
    ("discord-dev", "https://discord.com/developers/applications"),
];

/// The folder `rinphetamin.exe` runs from (its runtimes, the MFG ini), or the
/// launcher's own folder when rinphetamin.exe is not chosen yet.
fn runtime_root(state: &Launcher, config: &Config) -> PathBuf {
    process::runtime_dir(&config.paths.larp_exe).unwrap_or_else(|_| state.base.clone())
}

#[tauri::command]
async fn pc_checks(state: State<'_, Launcher>, config: Config, console: String, texture: String) -> Reply<Vec<pcsetup::Check>> {
    let root = runtime_root(&state, &config);
    async_runtime::spawn_blocking(move || pcsetup::run_checks(&config, &root, &console, &texture))
        .await
        .map_err(|error| error.to_string())
}

/// The row of PC Setup about the game folder alone: it takes no time, unlike the others.
#[tauri::command]
async fn check_game_folder(game_dir: PathBuf) -> Reply<pcsetup::Check> {
    async_runtime::spawn_blocking(move || pcsetup::check_game_files(&game_dir))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn pc_fix(state: State<'_, Launcher>, config: Config, id: String) -> Reply<String> {
    let root = runtime_root(&state, &config);
    let result = async_runtime::spawn_blocking(move || pcsetup::apply(&id, &config, &root))
        .await
        .map_err(|error| error.to_string())?;
    reply(result)
}

#[tauri::command]
async fn native_state(config: Config) -> Reply<native::State> {
    async_runtime::spawn_blocking(move || reply(native::state(&config)))
        .await
        .map_err(|error| error.to_string())?
}

/// Whether a game runs: this launcher's, or one it did not start. The page rests while one does.
#[tauri::command(async)]
fn game_running(state: State<'_, Launcher>) -> bool {
    match state.runner.kind() {
        Some(process::Kind::Play) => true,
        // (That `rinphetamin.exe` is at work for the launcher.)
        Some(_) => native::running(),
        None => game_state::sample(None, None).is_some(),
    }
}

#[tauri::command(async)]
fn mfg_status(config: Config) -> process::MfgStatus {
    process::mfg_status(&config)
}

/// Deletes what the native version made from the game's files. Returns the bytes freed.
#[tauri::command]
async fn clean_native(state: State<'_, Launcher>, config: Config) -> Reply<u64> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply((|| {
            let _operation = state
                .operations
                .try_lock()
                .map_err(|_| anyhow::anyhow!("Another launcher operation is in progress"))?;
            ensure!(!state.runner.busy(), "Stop R&S Studio before deleting its files");
            native::clean(&config)
        })())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Shader Toolkit: 1-click Fix Shaders, Rebuild Shaders, or Overwrite Shaders from ZIP/folder/file.
#[tauri::command]
async fn shader_tool(
    state: State<'_, Launcher>,
    config: Config,
    action: String,
    source: Option<PathBuf>,
) -> Reply<shaders::ShaderToolReport> {
    let state = state.inner().clone();
    let root = runtime_root(&state, &config);
    async_runtime::spawn_blocking(move || {
        reply((|| {
            let _operation = state
                .operations
                .try_lock()
                .map_err(|_| anyhow::anyhow!("Another launcher operation is in progress"))?;
            ensure!(!state.runner.busy(), "Stop R&S Studio before changing shader files");
            match action.as_str() {
                "fix" => shaders::fix_shaders(&config, &root),
                "rebuild" => shaders::rebuild_shaders(&config, &root),
                "overwrite" => {
                    let src = source.context("Choose a shader folder, .zip, or shader file first")?;
                    shaders::overwrite_shaders(&config, &root, &src)
                }
                other => anyhow::bail!("Unknown shader tool action: {other}"),
            }
        })())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn find_saves(data_dir: PathBuf, extra: Option<PathBuf>) -> Vec<pcsetup::SaveSource> {
    pcsetup::find_saves(&data_dir, extra.as_deref())
}

#[derive(Clone, Copy)]
enum SaveAccess {
    Inspect,
    Replace,
}

// Take the same lock as start_process *before* checking the runner. Keep it
// through promotion and rollback. Readers must not see a half-finished swap.
fn with_saves<T>(state: &Launcher, access: SaveAccess, action: impl FnOnce() -> Result<T>) -> Result<T> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| anyhow::anyhow!("Another launcher operation is in progress"))?;
    if matches!(access, SaveAccess::Replace) {
        ensure!(!state.runner.busy(), "Stop R&S Studio before replacing saves");
        // (Also one that an earlier launcher started.)
        ensure!(!native::running(), native::RUNNING);
    }
    action()
}

#[test]
fn save_replacement_excludes_launch_and_scan_until_rollback_finishes() {
    let state = Launcher {
        base: PathBuf::new(),
        operations: Arc::default(),
        settings_io: Arc::default(),
        runner: process::Runner::default(),
        discord: discord_rpc::DiscordRpcService::inert(),
    };
    let result: Result<()> = with_saves(&state, SaveAccess::Replace, || {
        assert!(state.operations.try_lock().is_err());
        for access in [SaveAccess::Inspect, SaveAccess::Replace] {
            assert!(with_saves(&state, access, || Ok(())).is_err());
        }
        anyhow::bail!("simulated rollback")
    });
    assert!(result.is_err());
    with_saves(&state, SaveAccess::Inspect, || Ok(())).unwrap();
}

async fn save_operation<T: Send + 'static>(
    state: State<'_, Launcher>,
    access: SaveAccess,
    action: impl FnOnce(&Launcher) -> Result<T> + Send + 'static,
) -> Reply<T> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || reply(with_saves(&state, access, || action(&state))))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn discover_external_saves(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    larp_exe: Option<PathBuf>,
    extra: Option<PathBuf>,
) -> Reply<saves::Scan> {
    save_operation(state, SaveAccess::Inspect, move |state| {
        let root = larp_exe.as_deref().and_then(Path::parent).unwrap_or(&state.base);
        saves::scan_save_sources(&data_dir, root, extra.as_slice())
    })
    .await
}

#[tauri::command]
async fn import_external_save(state: State<'_, Launcher>, source: PathBuf, data_dir: PathBuf) -> Reply<String> {
    save_operation(state, SaveAccess::Replace, move |_| {
        saves::import_saves_universal(&source, &data_dir)
    })
    .await
}

#[tauri::command]
async fn list_save_backups(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<Vec<saves::Backup>> {
    save_operation(state, SaveAccess::Inspect, move |_| saves::list_save_backups(&data_dir)).await
}

#[tauri::command]
async fn restore_save_backup(state: State<'_, Launcher>, data_dir: PathBuf, name: String) -> Reply<String> {
    save_operation(state, SaveAccess::Replace, move |_| saves::restore_save_backup(&data_dir, &name)).await
}

#[tauri::command]
async fn open_saves_folder(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<()> {
    save_operation(state, SaveAccess::Inspect, move |_| saves::open_saves_folder(&data_dir)).await
}

#[tauri::command]
async fn import_saves(state: State<'_, Launcher>, source: PathBuf, data_dir: PathBuf) -> Reply<String> {
    save_operation(state, SaveAccess::Replace, move |state| {
        let _settings = state.settings_io.lock().unwrap();
        pcsetup::import_saves(&source, &data_dir)
    })
    .await
}

#[tauri::command]
fn set_launcher_language(state: State<'_, Launcher>, language: String) -> Reply<()> {
    reply((|| {
        ensure!(config::language_supported(&language), "Unsupported language: {language}");
        let mut cfg = Config::load(&state.base)?;
        cfg.language = language;
        cfg.save(&state.base)?;
        Ok(())
    })())
}

#[tauri::command]
fn inspect_vodka_profile(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    custom_dir: Option<PathBuf>,
) -> migrate::VodkaProfilePreview {
    migrate::inspect_vodka_profile(&state.base, &data_dir, custom_dir.as_deref())
}

#[tauri::command]
fn inspect_lmb_profile(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    custom_dir: Option<PathBuf>,
) -> migrate::VodkaProfilePreview {
    migrate::inspect_lmb_profile(&state.base, &data_dir, custom_dir.as_deref())
}

#[tauri::command]
async fn import_from_lmb(
    state: State<'_, Launcher>,
    config: Config,
    source_dir: PathBuf,
    options: migrate::VodkaImportOptions,
) -> Reply<migrate::VodkaImportReport> {
    let access = if options.saves { SaveAccess::Replace } else { SaveAccess::Inspect };
    save_operation(state, access, move |state| {
        let _settings = state.settings_io.lock().unwrap();
        migrate::import_from_lmb(&state.base, config, &source_dir, &options)
    })
    .await
}

#[tauri::command]
async fn import_from_vodka(
    state: State<'_, Launcher>,
    config: Config,
    source_dir: PathBuf,
    options: migrate::VodkaImportOptions,
) -> Reply<migrate::VodkaImportReport> {
    let access = if options.saves { SaveAccess::Replace } else { SaveAccess::Inspect };
    save_operation(state, access, move |state| {
        let _settings = state.settings_io.lock().unwrap();
        migrate::import_from_vodka(&state.base, config, &source_dir, &options)
    })
    .await
}

#[tauri::command]
fn open_link(name: String) -> Reply<()> {
    reply((|| {
        let url = COMMUNITY_LINKS
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, url)| *url)
            .context("Unknown link")?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(url)
            .spawn()
            .context("Opening the link in your browser")?;
        Ok(())
    })())
}

#[tauri::command]
fn native_progress_action(state: State<'_, Launcher>, action: String) -> Reply<()> {
    reply(state.runner.native_progress_action(&action))
}

#[tauri::command]
fn open_logs(state: State<'_, Launcher>) -> Reply<()> {
    reply((|| {
        let logs = state.base.join("logs");
        fs::create_dir_all(&logs).context("Creating the logs folder")?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(logs)
            .spawn()
            .context("Opening the logs folder")?;
        Ok(())
    })())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SupportBundle {
    text: String,
    saved_to: String,
}

#[tauri::command]
fn support_bundle(state: State<'_, Launcher>) -> Reply<SupportBundle> {
    reply((|| {
        let hardware = hardware::detect();
        let env = state.runner.last_launch_env();
        let (text, saved_to) =
            support::collect(&state.base, &hardware, &env, env!("RSSTUDIO_BUILD_ID"))?;
        Ok(SupportBundle { text, saved_to })
    })())
}

#[tauri::command]
async fn preview_dev_logs(
    state: State<'_, Launcher>,
    failed: bool,
    exit_message: String,
) -> Reply<telemetry::LogReportPreview> {
    let base = state.base.clone();
    let env = state.runner.last_launch_env();
    let result = async_runtime::spawn_blocking(move || {
        let config = Config::load(&base).unwrap_or_else(|_| Config::initial(&base));
        let hardware = hardware::detect();
        telemetry::preview_report(
            &base,
            &config,
            &hardware,
            &env,
            env!("RSSTUDIO_BUILD_ID"),
            failed,
            &exit_message,
        )
    })
    .await
    .map_err(|e| format!("Log preview worker failed: {e}"))?;
    reply(result)
}

#[tauri::command]
async fn send_dev_logs(
    state: State<'_, Launcher>,
    failed: bool,
    exit_message: String,
    experience: Option<String>,
    user_note: String,
) -> Reply<telemetry::SendReportResult> {
    let base = state.base.clone();
    let env = state.runner.last_launch_env();
    let exp = experience.unwrap_or_default();
    let result = async_runtime::spawn_blocking(move || {
        let config = Config::load(&base).unwrap_or_else(|_| Config::initial(&base));
        let hardware = hardware::detect();
        telemetry::send_report(
            &base,
            &config,
            &hardware,
            &env,
            env!("RSSTUDIO_BUILD_ID"),
            failed,
            &exit_message,
            &exp,
            &user_note,
        )
    })
    .await
    .map_err(|e| format!("Log upload worker failed: {e}"))?;
    reply(result)
}

/// The build's identity (`build.rs`), kept in the executable as
/// `RSSTUDIO-BUILD-ID:<id>;`.
#[used]
static BUILD_ID: &str = concat!("RSSTUDIO-BUILD-ID:", env!("RSSTUDIO_BUILD_ID"), ";");

// Adapted from VODKA v0.8.1 (da4549a), GPL-3.0-or-later.
fn portable_directory(dir: &Path) -> bool {
    // Native Windows file lookup accepts mixed-case marker names.
    [
        "rinphetamin-portable.txt",
        "rs-studio-portable.txt",
        "rsstudio-portable.txt",
        "vodka-portable.txt",
        "launcher-config.json",
    ]
    .iter()
    .any(|name| dir.join(name).is_file())
}

#[test]
fn portable_markers_and_existing_config_each_enable_portable_mode() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for name in ["rsstudio-portable.txt", "vodka-portable.txt", "launcher-config.json"] {
        let path = dir.join(name);
        fs::write(&path, b"").unwrap();
        assert!(portable_directory(dir), "{name}");
        fs::remove_file(path).unwrap();
        assert!(!portable_directory(dir));
    }
}

#[test]
fn portable_mode_requires_a_marker_file_or_config() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(!portable_directory(tmp.path()));
    fs::create_dir(tmp.path().join("rsstudio-portable.txt")).unwrap();
    fs::write(tmp.path().join("launcher-config.json.bak"), b"").unwrap();
    assert!(!portable_directory(tmp.path()));
}

#[cfg(windows)]
#[test]
fn portable_marker_accepts_mixed_case_on_windows() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("RSStudio-Portable.TXT"), b"").unwrap();
    assert!(portable_directory(tmp.path()));
}

#[test]
fn portable_defaults_use_the_launcher_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("vodka-portable.txt"), b"").unwrap();
    let base = Some(dir).filter(|dir| portable_directory(dir)).unwrap();
    let paths = Config::initial(base).paths;
    let overridden = |key| std::env::var_os(key).is_some_and(|value| !value.is_empty());
    // Like VODKA #709, explicit overrides and packaged game data take precedence.
    let packaged = paths.game_dir.join("data");
    if !overridden("LARP_DATA_DIR") && !(packaged.is_absolute() && packaged.is_dir()) {
        assert_eq!(paths.data_dir, dir.join("data"));
    }
    if !overridden("LARP_CACHE_DIR") {
        assert_eq!(paths.cache_dir, dir.join("cache"));
    }
}

fn main() {
    #[cfg(windows)]
    platform::dll_search::restrict();
    std::hint::black_box(BUILD_ID);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            updater::recover_installation()?;
            updater::cleanup_old_launcher();
            let user_data = Path::new("F:/UserData");
            let portable = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_owned))
                .filter(|dir| portable_directory(dir));
            let base = if let Some(dir) = portable {
                dir
            } else if user_data.is_dir() {
                user_data.join("rinphetamin-launcher")
            } else {
                app.path().app_config_dir()?
            };
            let webview_data = base.join("webview");
            fs::create_dir_all(&webview_data)?;
            let initial_discord = Config::load(&base)
                .map(|c| c.discord)
                .unwrap_or_default();
            let discord = discord_rpc::DiscordRpcService::start(
                app.handle().clone(),
                base.clone(),
                initial_discord,
            );
            marketplace::installer::set_manifest(base.join("marketplace-installed.json"));
            app.manage(Launcher {
                base,
                operations: Arc::default(),
                settings_io: Arc::default(),
                runner: process::Runner::default(),
                discord,
            });
            let window = &app.config().app.windows[0];
            let win = tauri::WebviewWindowBuilder::from_config(app, window)?
                .data_directory(webview_data)
                .center()
                .build()?;
            let _ = win.center();
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::CloseRequested { .. }) {
                let state = window.state::<Launcher>();
                state.discord.shutdown();
                let _ = state.runner.stop();
            }
        })
        .register_asynchronous_uri_scheme_protocol(marketplace::PICTURES, |context, request, answer| {
            marketplace::answer_picture(context.app_handle(), &request, answer);
        })
        .invoke_handler(tauri::generate_handler![
            audio::audio_outputs,
            bootstrap,
            load_game_artwork,
            hardware_info,
            estimate_vram,
            check_path,
            read_debug_vars,
            reset_all_settings,
            save_config,
            load_settings,
            save_settings,
            color_studio::load_color_studio,
            color_studio::save_color_studio,
            color_studio::list_color_presets,
            color_studio::save_color_preset,
            color_studio::delete_color_preset,
            color_studio::export_color_preset,
            color_studio::import_color_preset,
            audio::audio_outputs,
            export_settings,
            ps5_pro_preset_values,
            import_settings,
            has_settings_backup,
            audit_settings_warnings,
            optiscaler_status,
            optiscaler_backup_and_install,
            optiscaler_restore_backup,
            check_developer_mode,
            open_developer_settings,
            optimize_heavy_rt_settings,
            apply_ps5_pro_preset,
            apply_hardware_profile,
            apply_console_preset,
            restore_settings_backup,
            load_bindings,
            save_bindings,
            reset_bindings,
            start_process,
            stop_process,
            nr_lock_status,
            clear_nr_session_lock,
            native_progress_action,
            runtime_status,
            install_runtimes,
            import_runtime,
            check_update,
            install_update,
            open_logs,
            support_bundle,
            preview_dev_logs,
            send_dev_logs,
            open_link,
            discord_rpc_status,
            open_discord_regions,
            pc_checks,
            check_game_folder,
            pc_fix,
            native_state,
            clean_native,
            shader_tool,
            game_running,
            mfg_status,
            find_saves,
            import_saves,
            discover_external_saves,
            import_external_save,
            list_save_backups,
            restore_save_backup,
            open_saves_folder,
            set_launcher_language,
            inspect_vodka_profile,
            import_from_vodka,
            inspect_lmb_profile,
            import_from_lmb,
            mods::list_mods,
            mods::set_mod_enabled,
            mods::add_mod,
            mods::preview_mod_package,
            mods::install_mod_package,
            mods::undo_mod_install,
            mods::disable_proxy_files,
            mods::restore_proxy_files,
            mods::diagnose_game_folder_conflict,
            mods::auto_fix_game_folder_conflict,
            mods::remove_mod,
            mods::move_mod,
            mods::set_mods_off,
            mods::open_mods_folder,
            mods::open_install_folder,
            mods::open_windows_security,
            mods::repair_mod_core,
            mods::install_mods,
            mods::set_mod_profile,
            mods::manage_library,
            mods::read_mod_settings,
            mods::preview_mods,
            marketplace::marketplace_browse,
            marketplace::marketplace_mod_detail,
            marketplace::marketplace_install,
            marketplace::marketplace_cancel_download,
            marketplace::marketplace_uninstall,
            marketplace::marketplace_toggle_mod,
            marketplace::marketplace_list_installed,
            marketplace::marketplace_check_updates,
            marketplace::marketplace_list_sources,
            marketplace::marketplace_probe_source,
            marketplace::marketplace_add_source,
            marketplace::marketplace_add_default_sources,
            marketplace::marketplace_edit_source,
            marketplace::marketplace_enable_source,
            marketplace::marketplace_remove_source,
            marketplace::marketplace_sync_source,
            marketplace::marketplace_open_page,
            marketplace::marketplace_open_folder,
            trophies::list_trophies,
            viethoa::viethoa_status,
            viethoa::install_viethoa,
            viethoa::sync_viethoa_if_outdated,
            viethoa::toggle_viethoa,
            viethoa::remove_viethoa,
            menyoo::menyoo_status,
            menyoo::install_menyoo,
            menyoo::toggle_menyoo,
            menyoo::remove_menyoo,
            benchmark::benchmark_available,
            benchmark::open_benchmark_results,
            benchmark::latest_benchmark_result,
        ])
        .run(tauri::generate_context!())
        .expect("LARP Launcher failed to start");
}
