//! 1-Click Menyoo DX12 (`MenyooDX12.dll` + `menyooStuff`) backend
//! for R&S Studio by rinphetamin.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::blocking::Client;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use zip::ZipArchive;

use crate::{Reply, config::Config, process, reply};

pub const DLL_NAME: &str = "MenyooDX12.dll";
pub const LEGACY_DLL_NAME: &str = "dxgi.dll";
pub const STUFF_DIR_NAME: &str = "menyooStuff";
pub const VERSION_LABEL: &str = "v4.3.2";
pub const HOTKEY_LABEL: &str = "Insert";
pub const DEFAULT_OPEN_KEY_VK: &str = "45";
pub const DEFAULT_WAYPOINT_KEY_VK: &str = "36";
pub const DEFAULT_FREECAM_KEY_VK: &str = "35";

const MENYOO_DLL_SHA256: &str =
    "2ff25715333b8afbc6e354ad5449591dcdd3b87b3a9ce73e3f210eb9c6265c23";
const MENYOO_BUNDLE_URL: &str =
    "https://github.com/Rinlong/rs-studio/releases/download/v1.1.0-menyoo/RSStudio-Menyoo-v4.3.2.zip";
const MENYOO_BUNDLE_SHA256: &str =
    "ee4587a97a6168da7487cc969af08069c63ae52b845e3473d4df07404b9b069a";
const MAX_MENYOO_ZIP_BYTES: u64 = 160 * 1024 * 1024;
const MAX_MENYOO_ENTRY_BYTES: u64 = 64 * 1024 * 1024;

/// User-owned subfolders and files inside `menyooStuff/` preserved across repair/migration.
const USER_SUBDIRS: &[&str] = &["Outfits", "Vehicles", "Maps", "Spooner", "Loadouts", "Screenshots", "plugins", "scripts"];
const USER_FILES: &[&str] = &["Favourites.ini", "MenuFavourites.tsv", "menyooConfig.ini"];

static INSTALL: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenyooStatus {
    pub package_available: bool,
    pub installed: bool,
    pub dll_enabled: bool,
    pub repair: bool,
    pub legacy_dxgi: bool,
    pub foreign_dxgi: bool,
    pub foreign_dxgi_path: Option<String>,
    pub reason: String,
    pub enabled: bool,
    pub dll_name: &'static str,
    pub stuff_dir: String,
    pub card_count: usize,
    pub has_vi_lang: bool,
    pub version_label: &'static str,
    pub hotkey_label: &'static str,
}

fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn find_package_dir(root: &Path) -> Option<PathBuf> {
    let mut candidates = vec![root.join("packages").join("menyoo")];
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("packages").join("menyoo"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("packages").join("menyoo"));
    }
    candidates
        .into_iter()
        .flat_map(|dir| [dir.clone(), dir.join("packages/menyoo")])
        .find(|dir| validate_set(dir, &dir.join(STUFF_DIR_NAME)).is_ok())
}

fn safe_relative_package_path(entry_name: &str) -> Option<PathBuf> {
    let normalized = entry_name.replace('\\', "/");
    let stripped = normalized
        .strip_prefix("packages/menyoo/")
        .unwrap_or(&normalized);
    let rel = Path::new(stripped);
    let mut clean = PathBuf::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        None
    } else {
        Some(clean)
    }
}

fn count_cards(stuff_dir: &Path) -> usize {
    let mut total = 0usize;
    for sub in ["Cards/vehicles", "Cards/weapons"] {
        if let Ok(rd) = fs::read_dir(stuff_dir.join(sub)) {
            total += rd
                .flatten()
                .filter(|e| {
                    e.path()
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
                })
                .count();
        }
    }
    total
}

fn validate_set(loader: &Path, stuff: &Path) -> Result<()> {
    let dll_path = loader.join(DLL_NAME);
    ensure!(dll_path.is_file(), "Missing Menyoo DLL ({DLL_NAME})");
    let dll = digest(&dll_path).context("Reading Menyoo DLL")?;
    ensure!(
        dll == MENYOO_DLL_SHA256,
        "Unrecognized Menyoo DLL (SHA-256 mismatch)"
    );
    ensure!(stuff.is_dir(), "Missing {STUFF_DIR_NAME} folder");
    ensure!(
        stuff.join("names.json").is_file() && stuff.join("rvas.json").is_file(),
        "Incomplete {STUFF_DIR_NAME} data (missing names.json or rvas.json)"
    );
    Ok(())
}

/// True ONLY when `mods\dxgi.dll` matches a verified Menyoo DX12 SHA-256.
/// Never treats an unknown `dxgi.dll` as Menyoo merely because `menyooStuff/` exists.
fn is_legacy_menyoo_dxgi(mods: &Path) -> bool {
    let legacy = mods.join(LEGACY_DLL_NAME);
    legacy.is_file() && digest(&legacy).is_ok_and(|h| h == MENYOO_DLL_SHA256)
}

fn foreign_dxgi_path(mods: &Path) -> Option<PathBuf> {
    let path = mods.join(LEGACY_DLL_NAME);
    if path.is_file() && !digest(&path).is_ok_and(|h| h == MENYOO_DLL_SHA256) {
        Some(path)
    } else {
        None
    }
}

fn extract_verified_bundle(zip_path: &Path, dst_pkg: &Path) -> Result<()> {
    let file = File::open(zip_path).with_context(|| format!("Opening {}", zip_path.display()))?;
    let mut archive = ZipArchive::new(file).context("Reading RSStudio-Menyoo archive")?;
    let parent = dst_pkg.parent().context("Missing package directory")?;
    fs::create_dir_all(parent)?;
    let temp = tempfile::Builder::new().prefix(".my-download-").tempdir_in(parent)?;
    let stage = temp.path();

    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        ensure!(
            entry.size() <= MAX_MENYOO_ENTRY_BYTES,
            "Archive entry {} exceeds size limit",
            entry.name()
        );
        let Some(rel) = safe_relative_package_path(entry.name()) else {
            continue;
        };
        let target = stage.join(&rel);
        if let Some(p) = target.parent() {
            fs::create_dir_all(p)?;
        }
        let mut out = File::create(&target).with_context(|| format!("Writing {}", target.display()))?;
        let mut limited = entry.take(MAX_MENYOO_ENTRY_BYTES + 1);
        let written = io::copy(&mut limited, &mut out)?;
        ensure!(
            written <= MAX_MENYOO_ENTRY_BYTES,
            "Archive entry {} exceeded limit while extracting",
            rel.display()
        );
    }

    validate_set(stage, &stage.join(STUFF_DIR_NAME))?;
    let previous = parent.join("menyoo.previous");
    if previous.exists() {
        fs::remove_dir_all(&previous).context("Clearing stale packages/menyoo.previous")?;
    }
    let existed = dst_pkg.exists();
    if existed {
        fs::rename(dst_pkg, &previous)?;
    }
    if let Err(error) = fs::rename(stage, dst_pkg) {
        if existed {
            fs::rename(&previous, dst_pkg).context("Restore packages/menyoo.previous")?;
        }
        return Err(error.into());
    }
    if existed {
        let _ = fs::remove_dir_all(&previous);
    }
    Ok(())
}

fn download_and_extract_bundle(root: &Path) -> Result<PathBuf> {
    let client = Client::builder()
        .user_agent("RSStudioLauncher/1.1")
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(300))
        .build()
        .context("Creating HTTP client for Menyoo download")?;

    let mut resp = client
        .get(MENYOO_BUNDLE_URL)
        .send()
        .context("Downloading RSStudio-Menyoo bundle from GitHub")?;
    if !resp.status().is_success() {
        bail!(
            "Failed downloading Menyoo bundle (HTTP {})",
            resp.status().as_u16()
        );
    }

    let mut tmp = NamedTempFile::new().context("Creating temporary file for Menyoo bundle")?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = resp.read(&mut buf).context("Reading Menyoo download stream")?;
        if n == 0 {
            break;
        }
        total = total.saturating_add(n as u64);
        ensure!(
            total <= MAX_MENYOO_ZIP_BYTES,
            "Menyoo download exceeded 160 MiB safety limit"
        );
        hasher.update(&buf[..n]);
        tmp.write_all(&buf[..n])
            .context("Writing Menyoo temporary archive")?;
    }
    tmp.flush()?;

    let actual_hex = format!("{:x}", hasher.finalize());
    ensure!(
        actual_hex == MENYOO_BUNDLE_SHA256,
        "Menyoo bundle SHA-256 mismatch (got {actual_hex}, expected {MENYOO_BUNDLE_SHA256})"
    );

    let dst_pkg = root.join("packages").join("menyoo");
    extract_verified_bundle(tmp.path(), &dst_pkg)?;
    Ok(dst_pkg)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &to)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

fn is_reserved_studio_fkey(raw: &str) -> bool {
    let clean = raw.split([';', '#']).next().unwrap_or("").trim();
    if clean.is_empty() {
        return false;
    }
    let upper = clean.to_ascii_uppercase();
    if matches!(upper.as_str(), "F3" | "F5" | "F6" | "F7" | "F8" | "F9" | "F10" | "F11" | "F12") {
        return true;
    }
    let vk = if let Some(hex) = upper.strip_prefix("VK_0X").or_else(|| upper.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        upper.parse::<u32>().ok()
    };
    matches!(vk, Some(114 | 116..=123))
}

fn upsert_ini_section_key(
    text: &str,
    section: &str,
    key: &str,
    default_val: &str,
    change_label: &str,
    remap_if_reserved: bool,
) -> (String, Option<String>) {
    let mut lines: Vec<String> = if text.is_empty() {
        Vec::new()
    } else {
        text.lines().map(str::to_owned).collect()
    };
    let section_header = format!("[{section}]");
    let mut in_section = false;
    let mut section_line_idx = None;
    let mut change = None;
    for (idx, line) in lines.iter_mut().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = trimmed.eq_ignore_ascii_case(&section_header);
            if in_section {
                section_line_idx = Some(idx);
            }
            continue;
        }
        if in_section
            && let Some((k, v)) = trimmed.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            let val = v.trim();
            if remap_if_reserved && is_reserved_studio_fkey(val) {
                change = Some(format!("{key}: {val} -> {change_label} ({default_val})"));
                *line = format!("{key} = {default_val}");
            }
            let out = lines.join("\r\n") + "\r\n";
            return (out, change);
        }
    }
    if let Some(idx) = section_line_idx {
        lines.insert(idx + 1, format!("{key} = {default_val}"));
    } else {
        if !lines.is_empty() && !lines.last().unwrap().is_empty() {
            lines.push(String::new());
        }
        lines.push(section_header);
        lines.push(format!("{key} = {default_val}"));
    }
    change = Some(format!("{key}: default -> {change_label} ({default_val})"));
    (lines.join("\r\n") + "\r\n", change)
}

/// Ensures Menyoo's `open_key`, `waypoint_key`, and `detached_cam_hotkey` do not collide with
/// R&S Studio's reserved F-row hotkeys (`F3`, `F5`–`F12`), preserving non-colliding user choices.
pub fn sanitize_hotkeys_file(config_path: &Path) -> Result<Vec<String>> {
    let original = fs::read_to_string(config_path).unwrap_or_default();
    let mut text = original.clone();
    let mut changes = Vec::new();
    for (section, key, vk, label) in [
        ("settings", "open_key", DEFAULT_OPEN_KEY_VK, "Insert"),
        ("settings", "waypoint_key", DEFAULT_WAYPOINT_KEY_VK, "Home"),
        ("freecam", "detached_cam_hotkey", DEFAULT_FREECAM_KEY_VK, "End"),
    ] {
        let (next, change) = upsert_ini_section_key(&text, section, key, vk, label, true);
        text = next;
        if let Some(msg) = change {
            changes.push(msg);
        }
    }
    if !changes.is_empty() {
        if let Some(parent) = config_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(config_path, text)?;
    }
    Ok(changes)
}

/// Runs [`sanitize_hotkeys_file`] when Menyoo (`mods\MenyooDX12.dll`) is enabled in `root`.
pub fn sanitize_installed_hotkeys(root: &Path) -> Result<Vec<String>> {
    if !root.join("mods").join(DLL_NAME).is_file() {
        return Ok(Vec::new());
    }
    let stuff = root.join("mods").join(STUFF_DIR_NAME);
    fs::create_dir_all(&stuff)?;
    sanitize_hotkeys_file(&stuff.join("menyooConfig.ini"))
}

fn ensure_ui_language(config_path: &Path, lang: &str) -> Result<()> {
    let mut text = fs::read_to_string(config_path).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut in_ui = false;
    let mut saw_ui = false;
    let mut updated = false;
    for line in &mut lines {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_ui && !updated {
                // Will insert after loop if needed.
            }
            in_ui = trimmed.eq_ignore_ascii_case("[ui]");
            saw_ui |= in_ui;
            continue;
        }
        if in_ui
            && let Some((k, _)) = trimmed.split_once('=')
            && k.trim().eq_ignore_ascii_case("language")
        {
            *line = format!("language = {lang}");
            updated = true;
            break;
        }
    }
    if !updated {
        if saw_ui {
            let mut out = Vec::with_capacity(lines.len() + 1);
            let mut inserted = false;
            for line in lines {
                let is_ui = line.trim().eq_ignore_ascii_case("[ui]");
                out.push(line);
                if is_ui && !inserted {
                    out.push(format!("language = {lang}"));
                    inserted = true;
                }
            }
            lines = out;
        } else {
            if !lines.is_empty() && !lines.last().unwrap().is_empty() {
                lines.push(String::new());
            }
            lines.push("[ui]".into());
            lines.push(format!("language = {lang}"));
        }
    }
    text = lines.join("\r\n") + "\r\n";
    fs::write(config_path, text)?;
    Ok(())
}

fn runtime_root(config: &Config) -> Result<PathBuf> {
    if let Ok(root) = process::runtime_dir(&config.paths.larp_exe) {
        return Ok(root);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        return Ok(dir.to_owned());
    }
    anyhow::bail!("Select rinphetamin.exe first")
}

pub fn status_for(root: &Path) -> MenyooStatus {
    let mods = root.join("mods");
    let disabled = mods.join(larp_modman::DISABLED_DIR);
    let dll_enabled = mods.join(DLL_NAME).is_file();
    let off = disabled.join(DLL_NAME).is_file();
    let legacy_dxgi = is_legacy_menyoo_dxgi(&mods);
    let foreign_dxgi_file = foreign_dxgi_path(&mods);
    let foreign_dxgi = foreign_dxgi_file.is_some();
    let stuff = mods.join(STUFF_DIR_NAME);
    let card_count = count_cards(&stuff);
    let has_vi_lang = stuff.join("languages").join("vi-VN.json").is_file();
    let present = dll_enabled || off || stuff.is_dir() || legacy_dxgi;

    let verdict = if dll_enabled && off {
        Err(anyhow!("Duplicate enabled and disabled {DLL_NAME}"))
    } else if legacy_dxgi && !dll_enabled && !off {
        Err(anyhow!("Legacy mods\\dxgi.dll detected — click Repair to migrate to conflict-free {DLL_NAME}"))
    } else if present {
        validate_set(if dll_enabled { &mods } else { &disabled }, &stuff)
    } else {
        Err(anyhow!("Not installed"))
    };
    let installed = verdict.is_ok();
    let dirs = [mods.clone(), root.join("native/mods")];
    let reason = if let Err(err) = verdict {
        err.to_string()
    } else if !dll_enabled {
        "DLL disabled".into()
    } else if legacy_dxgi {
        "Legacy Menyoo mods\\dxgi.dll also present — click Repair to clean up".into()
    } else if let Some(ref fp) = foreign_dxgi_file {
        format!("Unrecognized {} detected — kept untouched (may conflict with Streamline/DLSS-G)", fp.display())
    } else if dirs.iter().any(|p| larp_modman::is_all_off(p)) || larp_modman::env_off() {
        "All mods disabled".into()
    } else {
        String::new()
    };
    let enabled = installed && dll_enabled && !legacy_dxgi && (reason.is_empty() || foreign_dxgi);
    MenyooStatus {
        package_available: !installed && find_package_dir(root).is_some(),
        installed,
        enabled,
        dll_enabled,
        repair: present && (!installed || legacy_dxgi),
        legacy_dxgi,
        foreign_dxgi,
        foreign_dxgi_path: foreign_dxgi_file.map(|p| p.display().to_string()),
        reason,
        dll_name: DLL_NAME,
        stuff_dir: stuff.display().to_string(),
        card_count,
        has_vi_lang,
        version_label: VERSION_LABEL,
        hotkey_label: HOTKEY_LABEL,
    }
}

fn preserve_user_data(existing_stuff: &Path, staged_stuff: &Path) -> Result<()> {
    if !existing_stuff.is_dir() {
        return Ok(());
    }
    for sub in USER_SUBDIRS {
        let src = existing_stuff.join(sub);
        if src.is_dir() {
            copy_dir_recursive(&src, &staged_stuff.join(sub))?;
        }
    }
    for file in USER_FILES {
        let src = existing_stuff.join(file);
        if src.is_file() {
            fs::copy(&src, staged_stuff.join(file))?;
        }
    }
    Ok(())
}

fn replace_set(mods: &Path, staged: &Path, migrate_legacy: bool, finish: impl FnOnce() -> Result<()>) -> Result<()> {
    let store = mods.join(larp_modman::REMOVED_DIR);
    fs::create_dir_all(&store)?;
    let backup = tempfile::Builder::new().prefix("menyoo-").tempdir_in(&store)?;
    let mut saved = Vec::new();
    let mut created = Vec::new();
    let result = (|| -> Result<()> {
        let order = mods.join(larp_modman::ORDER_FILE);
        if order.exists() {
            let dst = backup.path().join(larp_modman::ORDER_FILE);
            fs::copy(&order, &dst)?;
            saved.push((order.clone(), dst));
        }
        let mut to_save = vec![
            PathBuf::from(DLL_NAME),
            PathBuf::from(larp_modman::DISABLED_DIR).join(DLL_NAME),
            PathBuf::from(STUFF_DIR_NAME),
        ];
        if migrate_legacy {
            to_save.push(PathBuf::from(LEGACY_DLL_NAME));
        }
        for name in to_save {
            let path = mods.join(&name);
            if path.try_exists()? {
                let dst = backup.path().join(&name);
                if let Some(p) = dst.parent() {
                    fs::create_dir_all(p)?;
                }
                fs::rename(&path, &dst)?;
                saved.push((path, dst));
            }
        }
        for name in [STUFF_DIR_NAME, DLL_NAME] {
            let dst = mods.join(name);
            fs::rename(staged.join(name), &dst)?;
            created.push(dst);
        }
        created.push(order);
        finish()
    })();
    if let Err(cause) = result {
        let mut failed = false;
        for path in created.into_iter().rev() {
            if path.exists() && fs::rename(&path, staged.join(path.file_name().unwrap())).is_err() {
                failed = true;
            }
        }
        for (path, src) in saved.into_iter().rev() {
            if fs::rename(src, path).is_err() {
                failed = true;
            }
        }
        if failed {
            bail!(
                "Menyoo install interrupted: {cause}. Backup retained at {}",
                backup.keep().display()
            );
        }
        return Err(cause);
    }
    if !saved.is_empty() {
        let _ = backup.keep();
    }
    Ok(())
}

pub fn install_into(root: &Path, language: Option<&str>) -> Result<MenyooStatus> {
    let _lock = INSTALL.lock().map_err(|_| anyhow!("Menyoo installer busy"))?;
    let mods = root.join("mods");
    if let Some(game_dir) = larp_modman::game_folder_of(&mods) {
        bail!(
            "Cannot install Menyoo inside the game folder ({}). Move the entire rs-studio-win64 folder out to a separate directory (e.g. C:\\RS-Studio or D:\\RS-Studio) — do NOT move game_scarlett_master.exe alone.",
            game_dir.display()
        );
    }

    let pkg = match find_package_dir(root) {
        Some(existing) => existing,
        None => {
            // If a verified legacy mods\dxgi.dll exists with menyooStuff, we can still download the clean pack
            // so missing files are never left behind.
            download_and_extract_bundle(root).map_err(|e| {
                anyhow!("Could not install Menyoo automatically: {e}.")
            })?
        }
    };

    fs::create_dir_all(&mods)?;
    let temp = tempfile::tempdir_in(&mods)?;
    let stage = temp.path();
    fs::copy(pkg.join(DLL_NAME), stage.join(DLL_NAME))?;
    copy_dir_recursive(&pkg.join(STUFF_DIR_NAME), &stage.join(STUFF_DIR_NAME))?;

    let existing_stuff = mods.join(STUFF_DIR_NAME);
    let had_user_cfg = existing_stuff.join("menyooConfig.ini").is_file();
    preserve_user_data(&existing_stuff, &stage.join(STUFF_DIR_NAME))?;

    if !had_user_cfg
        && language.is_some_and(|l| l.trim().to_ascii_lowercase().starts_with("vi"))
        && stage.join(STUFF_DIR_NAME).join("languages").join("vi-VN.json").is_file()
    {
        ensure_ui_language(&stage.join(STUFF_DIR_NAME).join("menyooConfig.ini"), "vi-VN")?;
    }
    sanitize_hotkeys_file(&stage.join(STUFF_DIR_NAME).join("menyooConfig.ini"))?;

    validate_set(stage, &stage.join(STUFF_DIR_NAME))?;
    let migrate_legacy = is_legacy_menyoo_dxgi(&mods);
    replace_set(&mods, stage, migrate_legacy, || {
        // Ensure Menyoo loads cleanly without overriding load-order entries belonging to VietHoa/others.
        let mut order = larp_modman::read_order(&mods);
        if !order.iter().any(|n| n.eq_ignore_ascii_case(DLL_NAME)) {
            order.push(DLL_NAME.to_owned());
            larp_modman::write_order(&mods, &order).map_err(|e| anyhow!("{e}"))?;
        }
        Ok(())
    })?;

    Ok(status_for(root))
}

pub fn toggle_in(root: &Path, enabled: bool) -> Result<MenyooStatus> {
    let _lock = INSTALL.lock().map_err(|_| anyhow!("Menyoo installer busy"))?;
    let mods = root.join("mods");
    let before = status_for(root);
    ensure!(before.installed, "Install Menyoo first");
    if before.dll_enabled != enabled {
        larp_modman::set_enabled(&mods, DLL_NAME, enabled)
            .with_context(|| if enabled { "Enabling Menyoo" } else { "Disabling Menyoo" })?;
    }
    Ok(status_for(root))
}

pub fn remove_from(root: &Path) -> Result<MenyooStatus> {
    let _lock = INSTALL.lock().map_err(|_| anyhow!("Menyoo installer busy"))?;
    let mods = root.join("mods");
    let store = mods.join(larp_modman::REMOVED_DIR);
    let mut removed_any = false;
    for rel in [
        PathBuf::from(DLL_NAME),
        PathBuf::from(larp_modman::DISABLED_DIR).join(DLL_NAME),
        PathBuf::from(STUFF_DIR_NAME),
    ] {
        let path = mods.join(&rel);
        if path.try_exists()? {
            fs::create_dir_all(&store)?;
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let backup_name = format!(
                "{}-{stamp}.removed",
                rel.file_name().unwrap_or_default().to_string_lossy()
            );
            fs::rename(&path, store.join(backup_name))?;
            removed_any = true;
        }
    }
    if removed_any {
        let mut order = larp_modman::read_order(&mods);
        let before = order.len();
        order.retain(|n| !n.eq_ignore_ascii_case(DLL_NAME));
        if order.len() != before {
            let _ = larp_modman::write_order(&mods, &order);
        }
    }
    Ok(status_for(root))
}

#[tauri::command]
pub fn menyoo_status(config: Config) -> Reply<MenyooStatus> {
    reply(runtime_root(&config).map(|root| status_for(&root)))
}

#[tauri::command]
pub fn install_menyoo(config: Config, language: Option<String>) -> Reply<MenyooStatus> {
    reply(runtime_root(&config).and_then(|root| install_into(&root, language.as_deref())))
}

#[tauri::command]
pub fn toggle_menyoo(config: Config, enabled: bool) -> Reply<MenyooStatus> {
    reply(runtime_root(&config).and_then(|root| toggle_in(&root, enabled)))
}

#[tauri::command]
pub fn remove_menyoo(config: Config) -> Reply<MenyooStatus> {
    reply(runtime_root(&config).and_then(|root| remove_from(&root)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_relative_package_path_blocks_traversal() {
        assert_eq!(
            safe_relative_package_path("packages/menyoo/MenyooDX12.dll"),
            Some(PathBuf::from("MenyooDX12.dll"))
        );
        assert_eq!(
            safe_relative_package_path("packages\\menyoo\\menyooStuff\\names.json"),
            Some(PathBuf::from("menyooStuff/names.json"))
        );
        assert_eq!(safe_relative_package_path("../evil.dll"), None);
        assert_eq!(safe_relative_package_path("packages/menyoo/../../evil.dll"), None);
        assert_eq!(safe_relative_package_path("C:\\Windows\\System32\\dxgi.dll"), None);
    }

    #[test]
    fn ensure_ui_language_inserts_and_updates_vi_vn() {
        let dir = tempfile::tempdir().unwrap();
        let ini = dir.path().join("menyooConfig.ini");
        fs::write(&ini, "[settings]\r\nopen_key = 119\r\n").unwrap();
        ensure_ui_language(&ini, "vi-VN").unwrap();
        let txt = fs::read_to_string(&ini).unwrap();
        assert!(txt.contains("[ui]\r\nlanguage = vi-VN\r\n"), "{txt}");

        ensure_ui_language(&ini, "en-US").unwrap();
        let txt2 = fs::read_to_string(&ini).unwrap();
        assert!(txt2.contains("language = en-US"), "{txt2}");
        assert!(!txt2.contains("language = vi-VN"), "{txt2}");
    }

    #[test]
    fn status_detects_missing_and_legacy_dxgi() {
        let dir = tempfile::tempdir().unwrap();
        let st = status_for(dir.path());
        assert!(!st.installed && !st.enabled && !st.legacy_dxgi && !st.foreign_dxgi);

        // Unknown-hash dxgi.dll beside menyooStuff/ MUST NOT be classified as legacy Menyoo.
        let mods = dir.path().join("mods");
        fs::create_dir_all(mods.join(STUFF_DIR_NAME)).unwrap();
        fs::write(mods.join(LEGACY_DLL_NAME), b"foreign-reshade-dxgi").unwrap();
        let st2 = status_for(dir.path());
        assert!(!st2.installed && !st2.legacy_dxgi && st2.foreign_dxgi);
        assert!(st2.foreign_dxgi_path.as_deref().is_some_and(|p| p.contains("dxgi.dll")));
    }

    #[test]
    fn foreign_dxgi_standalone_is_untouched_and_flagged() {
        let dir = tempfile::tempdir().unwrap();
        let mods = dir.path().join("mods");
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join(LEGACY_DLL_NAME), b"other-mod-dxgi").unwrap();
        let st = status_for(dir.path());
        assert!(!st.legacy_dxgi && st.foreign_dxgi && !st.repair);
        assert!(mods.join(LEGACY_DLL_NAME).is_file());
    }

    #[test]
    fn replace_set_preserves_foreign_dxgi_and_rolls_back_on_error() {
        let dir = tempfile::tempdir().unwrap();
        let mods = dir.path().join("mods");
        let staged = dir.path().join("staged");
        fs::create_dir_all(mods.join(STUFF_DIR_NAME)).unwrap();
        fs::create_dir_all(staged.join(STUFF_DIR_NAME)).unwrap();
        fs::write(mods.join(LEGACY_DLL_NAME), b"other-mod-dxgi").unwrap();
        fs::write(mods.join(larp_modman::ORDER_FILE), "VietHoa.dll\n").unwrap();
        fs::write(mods.join(STUFF_DIR_NAME).join("keep.txt"), b"old").unwrap();
        fs::write(staged.join(DLL_NAME), b"new-dll").unwrap();
        fs::write(staged.join(STUFF_DIR_NAME).join("keep.txt"), b"new").unwrap();

        let err = replace_set(&mods, &staged, is_legacy_menyoo_dxgi(&mods), || bail!("simulated failure"));
        assert!(err.is_err());
        assert_eq!(fs::read(mods.join(LEGACY_DLL_NAME)).unwrap(), b"other-mod-dxgi");
        assert_eq!(fs::read_to_string(mods.join(larp_modman::ORDER_FILE)).unwrap(), "VietHoa.dll\n");
        assert_eq!(fs::read(mods.join(STUFF_DIR_NAME).join("keep.txt")).unwrap(), b"old");
        assert!(!mods.join(DLL_NAME).exists());
    }

    #[test]
    fn legacy_dxgi_hash_check_rejects_non_matching_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let mods = dir.path().join("mods");
        fs::create_dir_all(mods.join(STUFF_DIR_NAME)).unwrap();
        fs::write(mods.join(LEGACY_DLL_NAME), b"not-menyoo").unwrap();
        assert!(!is_legacy_menyoo_dxgi(&mods));
        assert!(foreign_dxgi_path(&mods).is_some());
    }

    #[test]
    fn preserve_user_data_keeps_outfits_and_config() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("existing");
        let staged = dir.path().join("staged");
        fs::create_dir_all(existing.join("Outfits")).unwrap();
        fs::create_dir_all(&staged).unwrap();
        fs::write(existing.join("Outfits/hero.xml"), b"<outfit/>").unwrap();
        fs::write(existing.join("menyooConfig.ini"), b"[settings]\nopen_key = 120\n").unwrap();
        fs::write(staged.join("menyooConfig.ini"), b"[settings]\nopen_key = 119\n").unwrap();

        preserve_user_data(&existing, &staged).unwrap();
        assert_eq!(fs::read_to_string(staged.join("Outfits/hero.xml")).unwrap(), "<outfit/>");
        assert!(fs::read_to_string(staged.join("menyooConfig.ini")).unwrap().contains("open_key = 120"));
    }

    #[test]
    fn sanitize_hotkeys_remaps_reserved_fkeys_and_preserves_custom() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = dir.path().join("menyooConfig.ini");

        // Missing file gets seeded with conflict-free Insert / Home / End.
        let seeded = sanitize_hotkeys_file(&cfg).unwrap();
        assert_eq!(seeded.len(), 3);
        let text = fs::read_to_string(&cfg).unwrap();
        assert!(text.contains("open_key = 45"), "{text}");
        assert!(text.contains("waypoint_key = 36"), "{text}");
        assert!(text.contains("detached_cam_hotkey = 35"), "{text}");
        assert!(sanitize_hotkeys_file(&cfg).unwrap().is_empty());

        // Colliding keys (F8/F7/F6/F3/F9) remap cleanly; second pass is a no-op.
        fs::write(
            &cfg,
            "[settings]\r\nopen_key = 119\r\nwaypoint_key = 117\r\n\r\n[freecam]\r\ndetached_cam_hotkey = F3\r\n",
        )
        .unwrap();
        assert_eq!(sanitize_hotkeys_file(&cfg).unwrap().len(), 3);
        let fixed = fs::read_to_string(&cfg).unwrap();
        assert!(fixed.contains("open_key = 45"), "{fixed}");
        assert!(fixed.contains("waypoint_key = 36"), "{fixed}");
        assert!(fixed.contains("detached_cam_hotkey = 35"), "{fixed}");
        assert!(sanitize_hotkeys_file(&cfg).unwrap().is_empty());

        // Upstream F7/F6/F9 defaults also remap.
        fs::write(
            &cfg,
            "[settings]\r\nopen_key = 118\r\nwaypoint_key = F6\r\n\r\n[freecam]\r\ndetached_cam_hotkey = F9\r\n",
        )
        .unwrap();
        assert_eq!(sanitize_hotkeys_file(&cfg).unwrap().len(), 3);
        let fixed2 = fs::read_to_string(&cfg).unwrap();
        assert!(fixed2.contains("open_key = 45") && fixed2.contains("waypoint_key = 36") && fixed2.contains("detached_cam_hotkey = 35"), "{fixed2}");

        // Non-colliding user choices remain untouched.
        fs::write(
            &cfg,
            "[settings]\r\nopen_key = 106\r\nwaypoint_key = None\r\n\r\n[freecam]\r\ndetached_cam_hotkey = PGUP\r\n",
        )
        .unwrap();
        assert!(sanitize_hotkeys_file(&cfg).unwrap().is_empty());
        let kept = fs::read_to_string(&cfg).unwrap();
        assert!(kept.contains("open_key = 106") && kept.contains("waypoint_key = None") && kept.contains("detached_cam_hotkey = PGUP"), "{kept}");
    }
}
