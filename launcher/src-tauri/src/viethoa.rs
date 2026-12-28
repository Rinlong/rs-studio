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
pub const VERSION_LABEL: &str = "v2.1";
pub const KNOWN_STRING_COUNT: u64 = 579_495;
const VIETHOA_BUNDLE_URL: &str =
    "https://github.com/Rinlong/rs-studio/releases/download/v0.9.0-viethoa/RSStudio-VietHoa-v2.1.zip";
const VIETHOA_BUNDLE_SHA256: &str =
    "01a54fccf121d6bb4099101a24fdc7f2523d6b63a8d0f82fecf8ade78e7dab78";
const MAX_VIETHOA_ZIP_BYTES: u64 = 128 * 1024 * 1024;
const MAX_VIETHOA_ENTRY_BYTES: u64 = 96 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VietHoaStatus {
    pub package_available: bool,
    pub installed: bool,
    pub enabled: bool,
    pub dll_name: &'static str,
    pub pack_dir: String,
    pub dtx_count: usize,
    pub has_font: bool,
    pub string_count: u64,
    pub version_label: &'static str,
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
    candidates.into_iter().find(|dir| {
        dir.join(DLL_NAME).is_file() && dir.join(PACK_DIR_NAME).join("text").is_dir()
    })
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
    let stage = dst_pkg.with_extension("staging");
    if stage.exists() {
        let _ = fs::remove_dir_all(&stage);
    }
    fs::create_dir_all(&stage).with_context(|| format!("Creating {}", stage.display()))?;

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

    if let Err(err) = result {
        let _ = fs::remove_dir_all(&stage);
        return Err(err);
    }

    if let Some(parent) = dst_pkg.parent() {
        fs::create_dir_all(parent)?;
    }
    if dst_pkg.exists() {
        fs::remove_dir_all(dst_pkg)
            .with_context(|| format!("Replacing {}", dst_pkg.display()))?;
    }
    fs::rename(&stage, dst_pkg)
        .with_context(|| format!("Moving {} -> {}", stage.display(), dst_pkg.display()))?;
    Ok(())
}

fn download_and_extract_bundle(root: &Path) -> Result<PathBuf> {
    let client = Client::builder()
        .user_agent("RS-Studio-Launcher/0.9.0")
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

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).with_context(|| format!("Creating {}", dst.display()))?;
    for entry in fs::read_dir(src).with_context(|| format!("Reading {}", src.display()))? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let meta = fs::symlink_metadata(&from)?;
        if meta.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else if meta.is_file() {
            fs::copy(&from, &to)
                .with_context(|| format!("Copying {} -> {}", from.display(), to.display()))?;
        }
    }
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

pub fn status_for(root: &Path) -> VietHoaStatus {
    let mods = root.join("mods");
    let pkg = find_package_dir(root);
    let enabled_dll = mods.join(DLL_NAME).is_file();
    let disabled_dll = mods.join("disabled").join(DLL_NAME).is_file();
    let installed_pack = mods.join(PACK_DIR_NAME);
    let (dtx_count, has_font) = if installed_pack.is_dir() {
        count_pack_assets(&installed_pack)
    } else if let Some(ref p) = pkg {
        count_pack_assets(&p.join(PACK_DIR_NAME))
    } else {
        (0, false)
    };
    let installed = (enabled_dll || disabled_dll) && dtx_count > 0;
    VietHoaStatus {
        package_available: pkg.is_some(),
        installed,
        enabled: installed && enabled_dll && !larp_modman::is_all_off(&mods),
        dll_name: DLL_NAME,
        pack_dir: installed_pack.display().to_string(),
        dtx_count,
        has_font,
        string_count: KNOWN_STRING_COUNT,
        version_label: VERSION_LABEL,
    }
}

pub fn install_into(root: &Path) -> Result<VietHoaStatus> {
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
                "Could not install VietHoa automatically: {e}. You can also download the All-in-One Vietnamese release (v0.9.0-viethoa)."
            )
        })?,
    };
    fs::create_dir_all(&mods)?;

    // Copy overhauled RSStudio-VietHoa assets (.dtx + .gfx)
    let dst_pack = mods.join(PACK_DIR_NAME);
    if dst_pack.exists() {
        let _ = fs::remove_dir_all(&dst_pack);
    }
    copy_dir_recursive(&pkg.join(PACK_DIR_NAME), &dst_pack)?;

    // Install loader DLL into mods\ (replacing any previous copy) and ensure position #1
    let src_dll = pkg.join(DLL_NAME);
    larp_modman::add(&mods, &src_dll, true)
        .map_err(|e| anyhow::anyhow!("Installing {DLL_NAME}: {e}"))?;
    let _ = larp_modman::set_position(&mods, DLL_NAME, 1);

    // Clear all-off marker so VietHoa takes effect immediately on next launch
    if larp_modman::is_all_off(&mods) {
        let _ = larp_modman::set_all_off(&mods, false);
    }
    Ok(status_for(root))
}

pub fn toggle_in(root: &Path, enabled: bool) -> Result<VietHoaStatus> {
    let mods = root.join("mods");
    larp_modman::set_enabled(&mods, DLL_NAME, enabled)
        .map_err(|e| anyhow::anyhow!("Toggling {DLL_NAME}: {e}"))?;
    Ok(status_for(root))
}

pub fn remove_from(root: &Path) -> Result<VietHoaStatus> {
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

#[tauri::command]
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
    fn install_toggle_and_remove_viethoa_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let pkg = root.join("packages").join("viethoa");
        fs::create_dir_all(pkg.join(PACK_DIR_NAME).join("text")).unwrap();
        fs::create_dir_all(pkg.join(PACK_DIR_NAME).join("movies")).unwrap();
        fs::write(pkg.join(DLL_NAME), b"dll").unwrap();
        fs::write(pkg.join(PACK_DIR_NAME).join("text").join("data.dtx"), b"DTXT0002").unwrap();
        fs::write(pkg.join(PACK_DIR_NAME).join("movies").join("font.gfx"), b"GFX").unwrap();

        let s0 = status_for(root);
        assert!(s0.package_available && !s0.installed && !s0.enabled);

        let s1 = install_into(root).unwrap();
        assert!(s1.installed && s1.enabled && s1.dtx_count == 1 && s1.has_font);

        let s2 = toggle_in(root, false).unwrap();
        assert!(s2.installed && !s2.enabled);

        let s3 = toggle_in(root, true).unwrap();
        assert!(s3.installed && s3.enabled);

        let s4 = remove_from(root).unwrap();
        assert!(s4.package_available && !s4.installed && !s4.enabled);
        assert!(pkg.join(DLL_NAME).is_file());
    }
}
