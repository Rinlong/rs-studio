//! 1-Click Community Vietnamese Localization (`RSStudio-VietHoa`) backend
//! for R&S Studio by rinphetamin.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use crate::{Reply, config::Config, process, reply};

pub const DLL_NAME: &str = "rinphetamin-VietHoa.dll";
pub const PACK_DIR_NAME: &str = "RSStudio-VietHoa";
pub const VERSION_LABEL: &str = "v1.0 · Pronoun & Context Overhaul (rinphetamin)";
pub const KNOWN_STRING_COUNT: u64 = 579_495;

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
    candidates.into_iter().find(|dir| {
        dir.join(DLL_NAME).is_file() && dir.join(PACK_DIR_NAME).join("text").is_dir()
    })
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
    let pkg = find_package_dir(root).context(
        "VietHoa bundle not found in packages\\viethoa (missing rinphetamin-VietHoa.dll or RSStudio-VietHoa\\text)",
    )?;
    let mods = root.join("mods");
    ensure!(
        larp_modman::game_folder_of(&mods).is_none(),
        "Cannot install VietHoa inside the game folder"
    );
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
pub fn install_viethoa(config: Config) -> Reply<VietHoaStatus> {
    reply(runtime_root(&config).and_then(|root| install_into(&root)))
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
