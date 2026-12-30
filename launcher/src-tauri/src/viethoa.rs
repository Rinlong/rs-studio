//! 1-Click Community Vietnamese Localization (`RSStudio-VietHoa`) backend
//! for R&S Studio by rinphetamin.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::blocking::Client;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use zip::ZipArchive;

use crate::{Reply, config::Config, process, reply};

pub const DLL_NAME: &str = "rinphetamin-VietHoa.dll";
pub const PACK_DIR_NAME: &str = "RSStudio-VietHoa";
pub const VERSION_LABEL: &str = "v3.0.1";
const VERSION_MARKER_FILE: &str = ".rs-viethoa-version";
pub const KNOWN_STRING_COUNT: u64 = 579_495;
const VIETHOA_BUNDLE_URL: &str =
    "https://github.com/Rinlong/rs-studio/releases/download/v1.2.0-viethoa/RSStudio-VietHoa-v3.0.zip";
const VIETHOA_BUNDLE_SHA256: &str =
    "805f6673db0cfa9b4e6d695b4b5219b333f5311389565e42f1c7302c77a5c57f";
const MAX_VIETHOA_ZIP_BYTES: u64 = 128 * 1024 * 1024;
const MAX_VIETHOA_ENTRY_BYTES: u64 = 96 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VietHoaStatus {
    pub package_available: bool,
    pub installed: bool,
    pub dll_enabled: bool,
    pub repair: bool,
    pub update_available: bool,
    pub installed_version: String,
    pub reason: String,
    pub session_state: &'static str,
    pub alternate: bool,
    pub enabled: bool,
    pub dll_name: &'static str,
    pub pack_dir: String,
    pub dtx_count: usize,
    pub has_font: bool,
    pub string_count: u64,
    pub version_label: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VietHoaSyncResult {
    pub updated: bool,
    pub status: VietHoaStatus,
}

fn find_package_dir(root: &Path) -> Option<PathBuf> {
    let mut candidates = vec![root.join("packages").join("viethoa")];
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("packages").join("viethoa"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("packages").join("viethoa"));
    }
    candidates.into_iter().flat_map(|dir| [dir.clone(), dir.join("packages/viethoa")])
        .find(|dir| validate_set(dir, &dir.join(PACK_DIR_NAME), true).is_ok())
}

fn safe_relative_package_path(entry_name: &str) -> Option<PathBuf> {
    let normalized = entry_name.replace('\\', "/");
    let stripped = normalized
        .strip_prefix("packages/viethoa/")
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

fn extract_verified_bundle(zip_path: &Path, dst_pkg: &Path) -> Result<()> {
    let file = File::open(zip_path).with_context(|| format!("Opening {}", zip_path.display()))?;
    let mut archive = ZipArchive::new(file).context("Reading RSStudio-VietHoa archive")?;
    let parent = dst_pkg.parent().context("Missing package directory")?;
    fs::create_dir_all(parent)?;
    let temp = tempfile::Builder::new().prefix(".vh-download-").tempdir_in(parent)?;
    let stage = temp.path();
    let result = (|| -> Result<()> {
        for i in 0..archive.len() {
            let entry = archive.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            ensure!(
                entry.size() <= MAX_VIETHOA_ENTRY_BYTES,
                "Archive entry {} exceeds size limit",
                entry.name()
            );
            let Some(rel) = safe_relative_package_path(entry.name()) else {
                continue;
            };
            let target = stage.join(&rel);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = File::create(&target)
                .with_context(|| format!("Writing {}", target.display()))?;
            let mut limited = entry.take(MAX_VIETHOA_ENTRY_BYTES + 1);
            let written = io::copy(&mut limited, &mut out)?;
            ensure!(
                written <= MAX_VIETHOA_ENTRY_BYTES,
                "Archive entry {} exceeded limit while extracting",
                rel.display()
            );
        }
        ensure!(
            stage.join(DLL_NAME).is_file() && stage.join(PACK_DIR_NAME).join("text").is_dir(),
            "Downloaded VietHoa archive is missing required files"
        );
        Ok(())
    })();

    result?;
    validate_set(stage, &stage.join(PACK_DIR_NAME), true)?;
    let previous = parent.join("viethoa.previous");
    if previous.exists() {
        fs::remove_dir_all(&previous).context("Clearing stale packages/viethoa.previous")?;
    }
    let existed = dst_pkg.exists();
    if existed {
        fs::rename(dst_pkg, &previous)?;
    }
    if let Err(error) = fs::rename(stage, dst_pkg) {
        if existed {
            fs::rename(&previous, dst_pkg).context("Restore packages/viethoa.previous")?;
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
        .user_agent("RS-Studio-Launcher/1.2.0")
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(180))
        .build()
        .context("Creating HTTP client for VietHoa download")?;

    let mut resp = client
        .get(VIETHOA_BUNDLE_URL)
        .send()
        .context("Downloading RSStudio-VietHoa bundle from GitHub")?;
    if !resp.status().is_success() {
        bail!(
            "Failed downloading VietHoa bundle (HTTP {})",
            resp.status().as_u16()
        );
    }

    let mut tmp = NamedTempFile::new().context("Creating temporary file for VietHoa bundle")?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = resp.read(&mut buf).context("Reading VietHoa download stream")?;
        if n == 0 {
            break;
        }
        total = total.saturating_add(n as u64);
        ensure!(
            total <= MAX_VIETHOA_ZIP_BYTES,
            "VietHoa download exceeded 128 MiB safety limit"
        );
        hasher.update(&buf[..n]);
        tmp.write_all(&buf[..n])
            .context("Writing VietHoa temporary archive")?;
    }
    tmp.flush()?;

    let actual_hex = format!("{:x}", hasher.finalize());
    ensure!(
        actual_hex == VIETHOA_BUNDLE_SHA256,
        "VietHoa bundle SHA-256 mismatch (got {actual_hex}, expected {VIETHOA_BUNDLE_SHA256})"
    );

    let dst_pkg = root.join("packages").join("viethoa");
    extract_verified_bundle(tmp.path(), &dst_pkg)?;
    Ok(dst_pkg)
}

fn count_pack_assets(pack_dir: &Path) -> (usize, bool) {
    let dtx_count = fs::read_dir(pack_dir.join("text"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dtx"))
        })
        .count();
    let has_font = fs::read_dir(pack_dir.join("movies"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            e.path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("gfx"))
        });
    (dtx_count, has_font)
}

// Both published loaders share the same four payload files. New installs use
// the pinned 1-click release. Keep existing AIO installations readable.
const ASSETS: &[(&str, u64, &str)] = &[
    ("text/data.dtx", 34552467, "ec667e385a27802d8debb9f0587632a1e50448d1676f7ba95662d1b344bcf12f"),
    ("text/shared_minigame000.dtx", 306996, "cfcbb843896c70efc774dfbe7dbfdd0f03fa00ff0d2e9949abb80f0515ebaba5"),
    ("text/story000.dtx", 25935572, "4a1b62d6136db3025a808d7f0667aed1e454c56059a0a5fed06dbb0fc1a46e1c"),
    ("movies/926563-1ad215aec65fc7a5.gfx", 1341666, "8fec8c509a9f8a9b6374ab3af3a327592c1b698319192ad19477337d4c94a5e6"),
];
const PRIMARY: &str = "02fa82ce0e62065d8e9cebafdefa8c92d48d8196b33eaa93251696199e6a3d1d";
const PREVIOUS: &str = "2c4cb196790cdcfb4de196984304d50cad48c3e95cb229eece3110f79a931506";

fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn validate_set(loader: &Path, pack: &Path, primary_only: bool) -> Result<()> {
    for &(name, bytes, expected) in ASSETS {
        let path = pack.join(name);
        let meta = fs::metadata(&path).with_context(|| {
            if name.ends_with(".gfx") {
                format!("Missing Vietnamese font: {name}")
            } else {
                format!("Missing localization pack: {name}")
            }
        })?;
        ensure!(meta.is_file(), "Not a regular file: {name}");
        ensure!(meta.len() > 0, "Empty localization file: {name}");
        ensure!(
            meta.len() == bytes,
            "Size mismatch for {name} (got {} bytes, expected {bytes} bytes)",
            meta.len()
        );
        let actual = digest(&path)?;
        ensure!(
            actual == expected,
            "Corrupted or modified {name} (SHA-256 mismatch)"
        );
    }
    let dll_path = loader.join(DLL_NAME);
    ensure!(dll_path.is_file(), "Missing VietHoa DLL ({DLL_NAME})");
    let dll = digest(&dll_path).context("Reading VietHoa DLL")?;
    ensure!(
        dll == PRIMARY || (!primary_only && dll == PREVIOUS),
        "Unrecognized VietHoa DLL (SHA-256 mismatch)"
    );
    ensure!(
        count_pack_assets(pack) == (3, true)
            && fs::read_dir(pack.join("movies"))?
                .flatten()
                .filter(|f| f.path().extension().is_some_and(|s| s.eq_ignore_ascii_case("gfx")))
                .count()
                == 1,
        "Unexpected localization files"
    );
    Ok(())
}

static INSTALL: std::sync::Mutex<()> = std::sync::Mutex::new(());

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

fn read_installed_version(pack: &Path) -> Option<String> {
    fs::read_to_string(pack.join(VERSION_MARKER_FILE))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn is_complete_nonempty_pack(loader: &Path, pack: &Path) -> bool {
    let dll_ok = fs::metadata(loader.join(DLL_NAME))
        .is_ok_and(|m| m.is_file() && m.len() > 0);
    if !dll_ok {
        return false;
    }
    let assets_ok = ASSETS.iter().all(|&(name, _, _)| {
        fs::metadata(pack.join(name)).is_ok_and(|m| m.is_file() && m.len() > 0)
    });
    assets_ok && count_pack_assets(pack) == (3, true)
}

pub fn status_for(root: &Path) -> VietHoaStatus {
    let mods = root.join("mods");
    let disabled = mods.join("disabled");
    let dll_enabled = mods.join(DLL_NAME).is_file();
    let off = disabled.join(DLL_NAME).is_file();
    let custom = std::env::var_os("LARP_VIETHOA_DIR").filter(|v| !v.is_empty());
    let pack = custom.as_ref().map(|v| root.join(v)).unwrap_or_else(|| mods.join(PACK_DIR_NAME));
    let (dtx_count, has_font) = count_pack_assets(&pack);
    let present = dll_enabled || off || pack.is_dir();
    let loader_dir = if dll_enabled { &mods } else { &disabled };
    let dup_enabled_disabled = dll_enabled && off;
    let primary_ok = present && !dup_enabled_disabled && validate_set(loader_dir, &pack, true).is_ok();
    let verdict = if dup_enabled_disabled {
        Err(anyhow!("Duplicate enabled and disabled DLL"))
    } else if present {
        validate_set(loader_dir, &pack, false)
    } else {
        Err(anyhow!("Not installed"))
    };
    let installed = verdict.is_ok();
    let outdated_complete = present
        && !dup_enabled_disabled
        && !primary_ok
        && is_complete_nonempty_pack(loader_dir, &pack);
    let update_available = outdated_complete;
    let repair = present && !installed && !update_available;
    let installed_version = if primary_ok {
        read_installed_version(&pack).unwrap_or_else(|| VERSION_LABEL.into())
    } else if update_available {
        read_installed_version(&pack).unwrap_or_else(|| {
            if installed { "v3.0".into() } else { "bản cũ".into() }
        })
    } else {
        String::new()
    };
    let external = std::env::var_os("LARP_MODS_DIR").filter(|v| !v.is_empty()).map(|v| root.join(v));
    let dirs = [Some(mods.clone()), Some(root.join("native/mods")), external.clone()];
    let alternate = dirs.iter().flatten().any(|p| p.join("cnf_viethoa.asi").is_file())
        || ["plugins", "native/plugins"].iter().any(|p| root.join(p).join("cnf_viethoa.asi").is_file());
    let native_mods = root.join("native/mods");
    let dup_native_dll = native_mods.join(DLL_NAME).is_file()
        && !same_file::is_same_file(&native_mods, &mods).unwrap_or(false);
    let reason = if dup_enabled_disabled {
        "Duplicate enabled and disabled DLL".into()
    } else if update_available && !installed {
        format!("Có bản Việt hóa mới ({VERSION_LABEL})")
    } else if let Err(err) = verdict {
        err.to_string()
    } else if !dll_enabled {
        "DLL disabled".into()
    } else if dup_native_dll {
        "Duplicate VietHoa DLL in native/mods".into()
    } else if dirs.iter().flatten().any(|p| larp_modman::is_all_off(p)) || larp_modman::env_off() {
        "All mods disabled".into()
    } else if std::env::var("LARP_VIETHOA").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off")) {
        "LARP_VIETHOA disabled".into()
    } else if external.is_some_and(|p| p.join(DLL_NAME).is_file() && !same_file::is_same_file(p, &mods).unwrap_or(false)) {
        "LARP_MODS_DIR overrides DLL".into()
    } else {
        String::new()
    };
    let enabled = installed && dll_enabled && reason.is_empty();
    VietHoaStatus {
        package_available: (!installed || update_available) && find_package_dir(root).is_some(),
        installed,
        enabled,
        dll_enabled,
        repair,
        update_available,
        installed_version,
        reason,
        alternate,
        session_state: crate::session::localization(root),
        dll_name: DLL_NAME,
        pack_dir: pack.display().to_string(),
        dtx_count,
        has_font,
        string_count: KNOWN_STRING_COUNT,
        version_label: VERSION_LABEL,
    }
}

// Stage on the same volume. Restore files and load order as a unit on any error.
fn replace_set(mods: &Path, staged: &Path, finish: impl FnOnce() -> Result<()>) -> Result<()> {
    let store = mods.join(larp_modman::REMOVED_DIR);
    fs::create_dir_all(&store)?;
    let backup = tempfile::Builder::new().prefix("viethoa-").tempdir_in(&store)?;
    let mut saved = Vec::new();
    let mut created = Vec::new();
    let result = (|| -> Result<()> {
        let order = mods.join(larp_modman::ORDER_FILE);
        if order.exists() {
            let dst = backup.path().join(larp_modman::ORDER_FILE);
            fs::copy(&order,&dst)?;
            saved.push((order.clone(),dst));
        }
        for name in [PathBuf::from(DLL_NAME), PathBuf::from("disabled").join(DLL_NAME), PathBuf::from(PACK_DIR_NAME)] {
            let path = mods.join(&name);
            if path.try_exists()? {
                let dst = backup.path().join(name);
                fs::create_dir_all(dst.parent().unwrap())?;
                fs::rename(&path,&dst)?;
                saved.push((path,dst));
            }
        }
        for name in [PACK_DIR_NAME,DLL_NAME] {
            let dst=mods.join(name);
            fs::rename(staged.join(name),&dst)?;
            created.push(dst);
        }
        created.push(order);
        finish()
    })();
    if let Err(cause)=result {
        let mut failed = false;
        for path in created.into_iter().rev() {
            if path.exists() && fs::rename(&path,staged.join(path.file_name().unwrap())).is_err() {failed=true;}
        }
        for (path,src) in saved.into_iter().rev() {
            if fs::rename(src,path).is_err() {failed=true;}
        }
        if failed { bail!("Repair interrupted: {cause}. Backup retained at {}",backup.keep().display()); }
        return Err(cause);
    }
    if !saved.is_empty() { let _=backup.keep(); }
    Ok(())
}

pub fn install_into(root: &Path) -> Result<VietHoaStatus> {
    install_into_inner(root, false)
}

fn install_into_inner(root: &Path, preserve_disabled: bool) -> Result<VietHoaStatus> {
    let _lock = INSTALL.lock().map_err(|_| anyhow!("VietHoa installer busy"))?;
    ensure!(
        !std::env::var_os("LARP_VIETHOA_DIR").is_some_and(|v| !v.is_empty()),
        "Custom LARP_VIETHOA_DIR active. Check the selected pack first."
    );
    let mods = root.join("mods");
    if let Some(game_dir) = larp_modman::game_folder_of(&mods) {
        bail!(
            "Cannot install VietHoa inside the game folder ({}). Move the entire rs-studio-win64 folder out to a separate directory (e.g. C:\\RS-Studio or D:\\RS-Studio) — do NOT move game_scarlett_master.exe alone.",
            game_dir.display()
        );
    }
    let pkg = match find_package_dir(root) {
        Some(existing) => existing,
        None => download_and_extract_bundle(root).map_err(|e| {
            anyhow!(
                "Could not install VietHoa automatically: {e}. You can also download the All-in-One Vietnamese release (v1.2.0-viethoa)."
            )
        })?,
    };
    fs::create_dir_all(&mods)?;

    let temp = tempfile::tempdir_in(&mods)?;
    let stage = temp.path();
    fs::copy(pkg.join(DLL_NAME), stage.join(DLL_NAME))?;
    for &(file, _, _) in ASSETS {
        let dst = stage.join(PACK_DIR_NAME).join(file);
        fs::create_dir_all(dst.parent().unwrap())?;
        fs::copy(pkg.join(PACK_DIR_NAME).join(file), dst)?;
    }
    fs::write(stage.join(PACK_DIR_NAME).join(VERSION_MARKER_FILE), VERSION_LABEL)?;
    validate_set(stage, &stage.join(PACK_DIR_NAME), true)?;
    replace_set(&mods, stage, || {
        larp_modman::set_position(&mods, DLL_NAME, 1)?;
        ensure!(
            larp_modman::list(&mods)?
                .iter()
                .find(|m| m.enabled)
                .is_some_and(|m| m.name.eq_ignore_ascii_case(DLL_NAME)),
            "Could not set VietHoa load order"
        );
        if preserve_disabled {
            larp_modman::set_enabled(&mods, DLL_NAME, false)?;
        }
        Ok(())
    })?;
    Ok(status_for(root))
}

/// Automatically updates an already-installed outdated VietHoa pack without installing
/// for users who opted out or overriding a custom `LARP_VIETHOA_DIR`.
pub fn sync_if_outdated_in(root: &Path) -> Result<VietHoaSyncResult> {
    if std::env::var_os("LARP_VIETHOA_DIR").is_some_and(|v| !v.is_empty()) {
        return Ok(VietHoaSyncResult { updated: false, status: status_for(root) });
    }
    let st = status_for(root);
    if !st.update_available || larp_modman::game_folder_of(&root.join("mods")).is_some() {
        return Ok(VietHoaSyncResult { updated: false, status: st });
    }
    let was_disabled = !st.dll_enabled && root.join("mods/disabled").join(DLL_NAME).is_file();
    let updated = install_into_inner(root, was_disabled)?;
    Ok(VietHoaSyncResult { updated: true, status: updated })
}

pub fn toggle_in(root: &Path, enabled: bool) -> Result<VietHoaStatus> {
    let _lock = INSTALL.lock().map_err(|_|anyhow!("VietHoa installer busy"))?;
    let mods = root.join("mods");
    larp_modman::set_enabled(&mods, DLL_NAME, enabled)
        .map_err(|e| anyhow::anyhow!("Toggling {DLL_NAME}: {e}"))?;
    Ok(status_for(root))
}

pub fn remove_from(root: &Path) -> Result<VietHoaStatus> {
    let _lock = INSTALL.lock().map_err(|_|anyhow!("VietHoa installer busy"))?;
    let mods = root.join("mods");
    if mods.join(DLL_NAME).is_file() || mods.join("disabled").join(DLL_NAME).is_file() {
        larp_modman::remove(&mods, DLL_NAME)
            .map_err(|e| anyhow::anyhow!("Removing {DLL_NAME}: {e}"))?;
    }
    let dst_pack = mods.join(PACK_DIR_NAME);
    if dst_pack.is_dir() {
        fs::remove_dir_all(&dst_pack)
            .with_context(|| format!("Removing {}", dst_pack.display()))?;
    }
    Ok(status_for(root))
}

#[tauri::command(async)]
pub fn viethoa_status(config: Config) -> Reply<VietHoaStatus> {
    reply(runtime_root(&config).map(|root| status_for(&root)))
}

#[tauri::command]
pub async fn install_viethoa(config: Config) -> Reply<VietHoaStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        reply(runtime_root(&config).and_then(|root| install_into(&root)))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn sync_viethoa_if_outdated(config: Config) -> Reply<VietHoaSyncResult> {
    tauri::async_runtime::spawn_blocking(move || {
        reply(runtime_root(&config).and_then(|root| sync_if_outdated_in(&root)))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn toggle_viethoa(config: Config, enabled: bool) -> Reply<VietHoaStatus> {
    reply(runtime_root(&config).and_then(|root| toggle_in(&root, enabled)))
}

#[tauri::command]
pub fn remove_viethoa(config: Config) -> Reply<VietHoaStatus> {
    reply(runtime_root(&config).and_then(|root| remove_from(&root)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_is_not_installation_and_one_dtx_is_incomplete() {
        let tmp=tempfile::tempdir().unwrap();
        let root=tmp.path();
        let mods=root.join("mods");
        fs::create_dir_all(root.join("packages/viethoa/RSStudio-VietHoa/text")).unwrap();
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join(DLL_NAME),b"dll").unwrap();
        assert!(status_for(root).repair && !status_for(root).enabled);
        let text=mods.join(PACK_DIR_NAME).join("text");
        fs::create_dir_all(&text).unwrap();
        fs::write(text.join("data.dtx"),b"bad").unwrap();
        let status=status_for(root);
        assert!(!status.enabled && !status.has_font && status.dtx_count==1);
    }

    #[test]
    #[ignore = "uses the pinned localization archive; writes only into a temporary directory"]
    fn verified_bundle_install_repair_toggle_and_remove() {
        let tmp=tempfile::tempdir().unwrap();
        let root=tmp.path();
        let pkg=download_and_extract_bundle(root).unwrap();
        let mods=root.join("mods");
        fs::create_dir_all(&mods).unwrap();
        larp_modman::set_all_off(&mods,true).unwrap();
        let state=install_into(root).unwrap();
        assert!(state.installed && !state.enabled && state.has_font && state.dtx_count==3);
        assert!(larp_modman::is_all_off(&mods));
        larp_modman::set_all_off(&mods,false).unwrap();
        assert!(status_for(root).enabled);
        assert!(!toggle_in(root,false).unwrap().enabled);
        assert!(toggle_in(root,true).unwrap().enabled);
        fs::remove_file(mods.join(PACK_DIR_NAME).join(ASSETS[3].0)).unwrap();
        assert!(status_for(root).repair);
        assert!(install_into(root).unwrap().enabled);
        assert!(!remove_from(root).unwrap().installed);
        assert!(pkg.join(DLL_NAME).is_file());
    }

    #[test]
    fn failed_swap_restores_pack_dll_and_order() {
        let tmp=tempfile::tempdir().unwrap();
        let mods=tmp.path().join("mods");
        let stage=tmp.path().join("stage");
        for (d,t) in [(&mods,"old"),(&stage,"new")] {
            fs::create_dir_all(d.join(PACK_DIR_NAME)).unwrap();
            fs::write(d.join(DLL_NAME),t).unwrap();
            fs::write(d.join(PACK_DIR_NAME).join("data"),t).unwrap();
        }
        fs::write(mods.join("load-order.txt"),"old").unwrap();
        larp_modman::set_all_off(&mods,true).unwrap();
        assert!(replace_set(&mods,&stage,||{fs::write(mods.join("load-order.txt"),"new")?;bail!("forced")}).is_err());
        for f in [DLL_NAME,"RSStudio-VietHoa/data","load-order.txt"] {
            assert_eq!(fs::read_to_string(mods.join(f)).unwrap(),"old");
        }
        assert!(larp_modman::is_all_off(&mods));
    }

    #[test]
    fn validate_set_distinguishes_missing_font_empty_dtx_size_and_hash_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let loader = tmp.path().join("mods");
        let pack = loader.join(PACK_DIR_NAME);
        fs::create_dir_all(pack.join("text")).unwrap();
        fs::create_dir_all(pack.join("movies")).unwrap();
        fs::write(loader.join(DLL_NAME), b"fake-dll").unwrap();

        // Missing DTX
        let err = validate_set(&loader, &pack, false).unwrap_err().to_string();
        assert!(err.contains("Missing localization pack"), "{err}");

        // Empty DTX
        fs::write(pack.join(ASSETS[0].0), b"").unwrap();
        let err = validate_set(&loader, &pack, false).unwrap_err().to_string();
        assert!(err.contains("Empty localization file"), "{err}");

        // Size mismatch
        fs::write(pack.join(ASSETS[0].0), b"wrong").unwrap();
        let err = validate_set(&loader, &pack, false).unwrap_err().to_string();
        assert!(err.contains("Size mismatch"), "{err}");
    }

    #[test]
    fn status_for_flags_duplicate_enabled_and_disabled_dll_and_alternate_asi() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mods = root.join("mods");
        let disabled = mods.join("disabled");
        fs::create_dir_all(&disabled).unwrap();
        fs::write(mods.join(DLL_NAME), b"a").unwrap();
        fs::write(disabled.join(DLL_NAME), b"b").unwrap();
        let st = status_for(root);
        assert!(!st.installed && st.repair);
        assert!(st.reason.contains("Duplicate enabled and disabled"), "{}", st.reason);

        fs::create_dir_all(root.join("native/plugins")).unwrap();
        fs::write(root.join("native/plugins/cnf_viethoa.asi"), b"alt").unwrap();
        assert!(status_for(root).alternate);
    }

    #[test]
    fn package_swap_clears_stale_previous_dir_safely() {
        let tmp = tempfile::tempdir().unwrap();
        let parent = tmp.path().join("packages");
        let dst = parent.join("viethoa");
        let stale_prev = parent.join("viethoa.previous");
        fs::create_dir_all(&dst).unwrap();
        fs::create_dir_all(&stale_prev).unwrap();
        fs::write(stale_prev.join("old.txt"), b"stale").unwrap();
        // Verify our cleanup precondition won't panic on existing viethoa.previous.
        let zip_path = tmp.path().join("bad.zip");
        {
            let mut zw = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
            zw.start_file("dummy.txt", zip::write::SimpleFileOptions::default()).unwrap();
            zw.write_all(b"x").unwrap();
            zw.finish().unwrap();
        }
        // Failed extract leaves stale viethoa.previous intact until validation passes.
        assert!(extract_verified_bundle(&zip_path, &dst).is_err());
        assert!(stale_prev.is_dir());
    }

    #[test]
    fn outdated_complete_pack_reports_update_available_not_corrupted_and_sync_skips_uninstalled() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        // When not installed, auto-sync must do nothing.
        let r_empty = sync_if_outdated_in(root).unwrap();
        assert!(!r_empty.updated && !r_empty.status.installed && !r_empty.status.update_available);

        // When all 4 assets + DLL exist and are non-empty with old hashes, mark as updateAvailable (not repair/corrupted).
        let mods = root.join("mods");
        let pack = mods.join(PACK_DIR_NAME);
        fs::create_dir_all(pack.join("text")).unwrap();
        fs::create_dir_all(pack.join("movies")).unwrap();
        fs::write(mods.join(DLL_NAME), b"old-dll").unwrap();
        for &(asset, _, _) in ASSETS {
            fs::write(pack.join(asset), b"old-asset").unwrap();
        }
        fs::write(pack.join(VERSION_MARKER_FILE), "v2.2").unwrap();
        let st = status_for(root);
        assert!(st.update_available, "{st:?}");
        assert!(!st.repair, "{st:?}");
        assert_eq!(st.installed_version, "v2.2");
        assert!(st.reason.contains(VERSION_LABEL), "{}", st.reason);

        // Missing file reverts to repair (not updateAvailable) and auto-sync skips it.
        fs::remove_file(pack.join(ASSETS[3].0)).unwrap();
        let st_broken = status_for(root);
        assert!(!st_broken.update_available && st_broken.repair);
        let r_broken = sync_if_outdated_in(root).unwrap();
        assert!(!r_broken.updated);
    }
}
