//! The Mods panel's commands, upgraded for R&S Studio by rinphetamin:
//! - Full `.dll` / `.asi` management via `larp-modman`
//! - Vodka-compatible `.zip` mod installer (`.dll`, `.asi`, `.lua`/`.luau`, `.dgtex`, configs)
//! - Automatic Universal Classic+Native PE `SizeOfImage` patcher (`0x0B06D000` -> `<= 0x0B073000`)
//! - VISE core status & `native\{profiles,plugins,scripts}` junction self-heal.

use std::{
    fs, io::{self, Read},
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use zip::ZipArchive;

use crate::{Reply, config::Config, process, reply};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModList {
    dir: PathBuf,
    all_off: bool,
    env_off: bool,
    game_folder: Option<PathBuf>,
    mods: Vec<ModRow>,
    vise_ready: bool,
    vice_hook_ready: bool,
    scripts_count: usize,
    textures_count: usize,
    vise_plugins: Vec<String>,
    conflicting_mods: Vec<String>,
}

const CONFLICTING_GRAPHICS_MODS: &[&str] = &[
    "dxgi.dll",
    "d3d12.dll",
    "nvngx_dlss.dll",
    "nvngx_dlssg.dll",
    "sl.interposer.dll",
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModRow {
    name: String,
    path: PathBuf,
    kind: &'static str,
    size: u64,
    enabled: bool,
    position: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPackageReport {
    installed_files: Vec<String>,
    patched_asi: Vec<String>,
    list: ModList,
}

fn mods_dir(config: &Config) -> Result<PathBuf> {
    Ok(process::runtime_dir(&config.paths.larp_exe)?.join("mods"))
}

fn count_ext_files(dir: &Path, exts: &[&str]) -> usize {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.path().is_file()
                && e.path()
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| exts.iter().any(|want| x.eq_ignore_ascii_case(want)))
        })
        .count()
}

fn list_vise_plugins(root: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(root.join("plugins"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.path().is_file()
                && e.path()
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| x.eq_ignore_ascii_case("asi"))
        })
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .collect();
    out.sort();
    out
}

pub fn only_builtin_localization_mods(root: &Path) -> bool {
    if larp_modman::env_off() || !list_vise_plugins(root).is_empty() {
        return false;
    }
    let dir = root.join("mods");
    if larp_modman::is_all_off(&dir) {
        return false;
    }
    let Ok(entries) = larp_modman::list(&dir) else {
        return false;
    };
    let mut enabled = entries.into_iter().filter(|entry| entry.enabled);
    let Some(first) = enabled.next() else {
        return false;
    };
    if !first.name.eq_ignore_ascii_case(crate::viethoa::DLL_NAME) {
        return false;
    }
    enabled.all(|entry| entry.name.eq_ignore_ascii_case(crate::viethoa::DLL_NAME))
}

fn snapshot(dir: PathBuf) -> Result<ModList> {
    let root = dir.parent().unwrap_or(&dir);
    let all_off = larp_modman::is_all_off(&dir);
    let env_off = larp_modman::env_off();
    let mods: Vec<ModRow> = larp_modman::list(&dir)
        .with_context(|| format!("Reading {}", dir.display()))?
        .into_iter()
        .map(|entry| ModRow {
            kind: entry.kind.as_str(),
            name: entry.name,
            path: entry.path,
            size: entry.size,
            enabled: entry.enabled,
            position: entry.position,
        })
        .collect();
    let conflicting_mods = if all_off || env_off {
        Vec::new()
    } else {
        mods.iter()
            .filter(|m| {
                m.enabled
                    && CONFLICTING_GRAPHICS_MODS
                        .iter()
                        .any(|bad| m.name.eq_ignore_ascii_case(bad))
            })
            .map(|m| m.name.clone())
            .collect()
    };
    let vise_plugins = list_vise_plugins(root);
    let vise_ready = root.join("vise_core.dll").is_file()
        && root.join("xinput1_4.dll").is_file()
        && root.join("profiles").join("1.0.2.1.json").is_file();
    let vice_hook_ready = dir.join("ViceHook.dll").is_file()
        || dir.join("disabled").join("ViceHook.dll").is_file();
    Ok(ModList {
        all_off,
        env_off,
        game_folder: larp_modman::game_folder_of(&dir),
        mods,
        vise_ready,
        vice_hook_ready,
        scripts_count: count_ext_files(&root.join("scripts"), &["lua", "luau"]),
        textures_count: count_ext_files(&dir.join("textures"), &["dgtex"]),
        vise_plugins,
        conflicting_mods,
        dir,
    })
}

/// Ensures `native\{profiles,plugins,scripts}` point to root Vodka/VISE folders when present.
#[cfg(windows)]
pub fn ensure_vodka_compat_junctions(root: &Path) {
    let native = root.join("native");
    if !native.is_dir() {
        return;
    }
    for sub in ["profiles", "plugins", "scripts"] {
        let src = root.join(sub);
        let dst = native.join(sub);
        if src.is_dir() && !dst.exists() {
            let _ = process::command("cmd.exe")
                .args(["/C", "mklink", "/J"])
                .arg(&dst)
                .arg(&src)
                .status();
        }
    }
}

#[cfg(not(windows))]
pub fn ensure_vodka_compat_junctions(_root: &Path) {}

/// Patches strict `1.0.2.1` `.asi` plugins that compare `SizeOfImage == 0x0B06D000`
/// so they also accept Native PC Renderer's `0x0B073000` image size (`JNE` -> `JB`).
/// Returns `true` when bytes were patched and original backed up to `mods\removed\`.
pub fn maybe_patch_asi_size_check(path: &Path, backup_dir: &Path) -> Result<bool> {
    let mut bytes = fs::read(path).with_context(|| format!("Reading {}", path.display()))?;
    if !bytes.starts_with(b"MZ") {
        return Ok(false);
    }
    let ts_pat = [0xD4u8, 0x83, 0xF7, 0x6A]; // 0x6AF783D4
    let sz_pat = [0x00u8, 0xD0, 0x06, 0x0B]; // 0x0B06D000
    let has_ts = bytes.windows(4).any(|w| w == ts_pat);
    if !has_ts {
        return Ok(false);
    }
    let mut patched_offsets = Vec::new();
    for i in 0..bytes.len().saturating_sub(6) {
        if bytes[i..i + 4] == sz_pat {
            if bytes[i + 4] == 0x75 {
                // JNE rel8 -> JB rel8
                patched_offsets.push((i + 4, 0x72u8));
            } else if bytes[i + 4] == 0x0F && bytes[i + 5] == 0x85 {
                // JNE rel32 -> JB rel32
                patched_offsets.push((i + 5, 0x82u8));
            }
        }
    }
    if patched_offsets.is_empty() {
        return Ok(false);
    }
    fs::create_dir_all(backup_dir)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let backup = backup_dir.join(format!("{name}.bak_orig"));
    if !backup.exists() {
        fs::write(&backup, &bytes)?;
    }
    for (off, byte) in patched_offsets {
        bytes[off] = byte;
    }
    fs::write(path, &bytes)?;
    Ok(true)
}

fn sanitize_zip_rel(name: &str) -> Option<PathBuf> {
    let norm = name.replace('\\', "/");
    if norm.ends_with('/') || norm.is_empty() {
        return None;
    }
    let mut clean = PathBuf::new();
    for comp in Path::new(&norm).components() {
        match comp {
            Component::Normal(p) => clean.push(p),
            _ => return None,
        }
    }
    (!clean.as_os_str().is_empty()).then_some(clean)
}

fn install_single_file(root: &Path, mods: &Path, source: &Path, overwrite: bool) -> Result<(String, bool)> {
    let name = source
        .file_name()
        .and_then(|s| s.to_str())
        .context("Invalid mod file name")?;
    let ext = source
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    let (target, is_asi) = match ext.as_str() {
        "dll" => (
            larp_modman::add(mods, source, overwrite).map_err(|e| anyhow::anyhow!("{e}"))?,
            false,
        ),
        "asi" => {
            if name.to_ascii_lowercase().starts_with("vise-") {
                let plugins = root.join("plugins");
                fs::create_dir_all(&plugins)?;
                let dst = plugins.join(name);
                ensure!(overwrite || !dst.exists(), "{name} is already installed in plugins\\");
                fs::copy(source, &dst)?;
                (dst, true)
            } else {
                (
                    larp_modman::add(mods, source, overwrite).map_err(|e| anyhow::anyhow!("{e}"))?,
                    true,
                )
            }
        }
        "lua" | "luau" => {
            let scripts = root.join("scripts");
            fs::create_dir_all(&scripts)?;
            let dst = scripts.join(name);
            ensure!(overwrite || !dst.exists(), "{name} is already installed in scripts\\");
            fs::copy(source, &dst)?;
            (dst, false)
        }
        "dgtex" => {
            let tex = mods.join("textures");
            fs::create_dir_all(&tex)?;
            let dst = tex.join(name);
            ensure!(overwrite || !dst.exists(), "{name} is already installed in mods\\textures\\");
            fs::copy(source, &dst)?;
            (dst, false)
        }
        _ => bail!("Unsupported mod file type: .{ext} (supported: .dll, .asi, .zip, .lua, .luau, .dgtex)"),
    };
    let patched = if is_asi {
        maybe_patch_asi_size_check(&target, &mods.join(larp_modman::REMOVED_DIR))?
    } else {
        false
    };
    Ok((name.to_owned(), patched))
}

fn install_zip_archive(root: &Path, mods: &Path, source: &Path, overwrite: bool) -> Result<(Vec<String>, Vec<String>)> {
    let file = fs::File::open(source).with_context(|| format!("Opening {}", source.display()))?;
    let mut archive = ZipArchive::new(file).context("Reading mod .zip archive")?;
    let mut installed = Vec::new();
    let mut patched = Vec::new();
    let tmp_dir = tempfile::tempdir_in(mods).or_else(|_| tempfile::tempdir())?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = sanitize_zip_rel(entry.name()) else {
            continue;
        };
        let file_name = rel
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_owned();
        let ext = rel
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        let first_dir = rel
            .components()
            .next()
            .and_then(|c| c.as_os_str().to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();

        // Skip junk metadata files
        if matches!(file_name.to_ascii_lowercase().as_str(), "thumbs.db" | "desktop.ini") {
            continue;
        }

        let mut buf = Vec::new();
        entry.by_ref().take(128 * 1024 * 1024).read_to_end(&mut buf)?;

        if matches!(ext.as_str(), "dll" | "asi") {
            let staged = tmp_dir.path().join(&file_name);
            fs::write(&staged, &buf)?;
            let (nm, did_patch) = install_single_file(root, mods, &staged, overwrite)?;
            installed.push(nm.clone());
            if did_patch {
                patched.push(nm);
            }
        } else if matches!(ext.as_str(), "lua" | "luau") {
            let scripts = root.join("scripts");
            fs::create_dir_all(&scripts)?;
            let dst = scripts.join(&file_name);
            if overwrite || !dst.exists() {
                fs::write(&dst, &buf)?;
                installed.push(format!("scripts\\{file_name}"));
            }
        } else if ext == "dgtex" {
            let tex = mods.join("textures");
            fs::create_dir_all(&tex)?;
            let dst = tex.join(&file_name);
            if overwrite || !dst.exists() {
                fs::write(&dst, &buf)?;
                installed.push(format!("mods\\textures\\{file_name}"));
            }
        } else if first_dir == "plugins" || first_dir == "scripts" || first_dir == "mods" {
            let dst = root.join(&rel);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            if overwrite || !dst.exists() {
                fs::write(&dst, &buf)?;
                installed.push(rel.display().to_string());
            }
        } else if matches!(ext.as_str(), "ini" | "toml" | "json" | "dtx" | "gfx") {
            let dst = mods.join(&rel);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            if overwrite || !dst.exists() {
                fs::write(&dst, &buf)?;
                installed.push(rel.display().to_string());
            }
        }
    }
    ensure!(
        !installed.is_empty(),
        "No compatible mod files (.dll, .asi, .lua, .luau, .dgtex, .dtx, .gfx) found inside {}",
        source.display()
    );
    Ok((installed, patched))
}

fn change(config: &Config, operation: impl FnOnce(&Path) -> io::Result<()>) -> Result<ModList> {
    let dir = mods_dir(config)?;
    operation(&dir)?;
    snapshot(dir)
}

fn folder_to_open(config: &Config) -> Result<PathBuf> {
    let dir = mods_dir(config)?;
    if !dir.is_dir() {
        ensure!(
            larp_modman::game_folder_of(&dir).is_none(),
            "rinphetamin.exe is inside the game folder, where R&S Studio never writes"
        );
        fs::create_dir_all(&dir).context("Creating the mods folder")?;
    }
    Ok(dir)
}

#[tauri::command]
pub fn list_mods(config: Config) -> Reply<ModList> {
    reply(mods_dir(&config).and_then(|dir| {
        if let Some(root) = dir.parent() {
            ensure_vodka_compat_junctions(root);
        }
        snapshot(dir)
    }))
}

#[tauri::command]
pub fn set_mod_enabled(config: Config, name: String, enabled: bool) -> Reply<ModList> {
    reply(change(&config, |dir| {
        larp_modman::set_enabled(dir, &name, enabled)
    }))
}

#[tauri::command]
pub fn add_mod(config: Config, source: PathBuf, overwrite: bool) -> Reply<ModList> {
    reply(change(&config, |dir| {
        larp_modman::add(dir, &source, overwrite).map(drop)
    }))
}

#[tauri::command]
pub fn install_mod_package(config: Config, source: PathBuf, overwrite: bool) -> Reply<InstallPackageReport> {
    reply((|| {
        let dir = mods_dir(&config)?;
        ensure!(
            larp_modman::game_folder_of(&dir).is_none(),
            "rinphetamin.exe is inside the game folder, where R&S Studio never writes"
        );
        let root = dir.parent().context("Missing runtime root")?.to_owned();
        fs::create_dir_all(&dir)?;
        let ext = source
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        let (installed_files, patched_asi) = if ext == "zip" {
            install_zip_archive(&root, &dir, &source, overwrite)?
        } else {
            let (name, did_patch) = install_single_file(&root, &dir, &source, overwrite)?;
            (vec![name.clone()], if did_patch { vec![name] } else { Vec::new() })
        };
        ensure_vodka_compat_junctions(&root);
        Ok(InstallPackageReport {
            installed_files,
            patched_asi,
            list: snapshot(dir)?,
        })
    })())
}

#[tauri::command]
pub fn remove_mod(config: Config, name: String) -> Reply<ModList> {
    reply(change(&config, |dir| larp_modman::remove(dir, &name)))
}

#[tauri::command]
pub fn move_mod(config: Config, name: String, position: usize) -> Reply<ModList> {
    reply(change(&config, |dir| {
        larp_modman::set_position(dir, &name, position)
    }))
}

#[tauri::command]
pub fn set_mods_off(config: Config, off: bool) -> Reply<ModList> {
    reply(change(&config, |dir| larp_modman::set_all_off(dir, off)))
}

#[tauri::command]
pub fn open_mods_folder(config: Config) -> Reply<()> {
    reply((|| {
        let dir = folder_to_open(&config)?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(dir)
            .spawn()
            .context("Opening the mods folder")?;
        Ok(())
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn setup(root: &Path) -> (Config, PathBuf) {
        let mut config = Config::default();
        config.paths.larp_exe = root.join("rinphetamin.exe");
        fs::write(&config.paths.larp_exe, b"exe").unwrap();
        let source = root.join("One.dll");
        fs::write(&source, b"mod").unwrap();
        (config, source)
    }

    fn names(list: &ModList) -> Vec<(&str, Option<usize>)> {
        list.mods
            .iter()
            .map(|row| (row.name.as_str(), row.position))
            .collect()
    }

    #[test]
    fn the_commands_work_on_the_folder_beside_rinphetamin_exe() {
        let root = tempfile::tempdir().unwrap();
        let (config, source) = setup(root.path());
        let dir = root.path().join("mods");

        let empty = list_mods(config.clone()).unwrap();
        assert_eq!(empty.dir, dir);
        assert!(empty.mods.is_empty());

        add_mod(config.clone(), source.clone(), false).unwrap();
        assert!(add_mod(config.clone(), source.clone(), false).is_err());
        add_mod(config.clone(), source, true).unwrap();
        let second = root.path().join("two.asi");
        fs::write(&second, b"mod").unwrap();
        add_mod(config.clone(), second, false).unwrap();

        let moved = move_mod(config.clone(), "two.asi".into(), 1).unwrap();
        assert_eq!(names(&moved), [("two.asi", Some(1)), ("One.dll", Some(2))]);

        let off = set_mod_enabled(config.clone(), "two.asi".into(), false).unwrap();
        assert_eq!(names(&off), [("One.dll", Some(1)), ("two.asi", None)]);

        assert!(set_mods_off(config.clone(), true).unwrap().all_off);
        assert!(!set_mods_off(config.clone(), false).unwrap().all_off);

        let left = remove_mod(config.clone(), "One.dll".into()).unwrap();
        assert_eq!(names(&left), [("two.asi", None)]);
        assert!(dir.join("removed").join("One.dll").is_file());
    }

    #[test]
    fn asi_size_of_image_patcher_upgrades_jne_to_jb_and_backs_up() {
        let tmp = tempfile::tempdir().unwrap();
        let asi = tmp.path().join("StrictMod.asi");
        let bak_dir = tmp.path().join("removed");
        let mut pe = b"MZ".to_vec();
        pe.extend_from_slice(&[0xD4, 0x83, 0xF7, 0x6A]); // 0x6AF783D4
        pe.extend_from_slice(&[0x3D, 0x00, 0xD0, 0x06, 0x0B, 0x75, 0x10]); // cmp eax, 0x0B06D000; jne
        pe.extend_from_slice(&[0x3D, 0x00, 0xD0, 0x06, 0x0B, 0x0F, 0x85, 0x20, 0x00, 0x00, 0x00]); // jnz rel32
        fs::write(&asi, &pe).unwrap();
        assert!(maybe_patch_asi_size_check(&asi, &bak_dir).unwrap());
        let after = fs::read(&asi).unwrap();
        assert_eq!(after[11], 0x72); // jb rel8
        assert_eq!(after[18], 0x0F);
        assert_eq!(after[19], 0x82); // jb rel32
        assert!(bak_dir.join("StrictMod.asi.bak_orig").is_file());
        // Idempotent second run
        assert!(!maybe_patch_asi_size_check(&asi, &bak_dir).unwrap());
    }

    #[test]
    fn zip_mod_installer_routes_asi_lua_and_dgtex() {
        let root = tempfile::tempdir().unwrap();
        let (config, _) = setup(root.path());
        let zip_path = root.path().join("SampleMod.zip");
        {
            let f = fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("sub/MyPlugin.asi", opts).unwrap();
            zw.write_all(b"MZfakeasi").unwrap();
            zw.start_file("scripts/hello.luau", opts).unwrap();
            zw.write_all(b"print('hi')").unwrap();
            zw.start_file("car.dgtex", opts).unwrap();
            zw.write_all(b"DGTEX").unwrap();
            zw.finish().unwrap();
        }
        let report = install_mod_package(config, zip_path, true).unwrap();
        assert!(root.path().join("mods").join("MyPlugin.asi").is_file());
        assert!(root.path().join("scripts").join("hello.luau").is_file());
        assert!(root.path().join("mods").join("textures").join("car.dgtex").is_file());
        assert_eq!(report.installed_files.len(), 3);
    }

    #[test]
    fn nothing_is_written_when_rinphetamin_exe_is_in_the_game_folder() {
        let root = tempfile::tempdir().unwrap();
        let (config, source) = setup(root.path());
        fs::write(root.path().join(larp_modman::GAME_EXE), b"game").unwrap();
        assert!(list_mods(config.clone()).unwrap().game_folder.is_some());
        assert!(add_mod(config.clone(), source, false).is_err());
        assert!(folder_to_open(&config).is_err());
    }

    #[test]
    fn detects_conflicting_graphics_proxy_mods_only_when_enabled() {
        let root = tempfile::tempdir().unwrap();
        let (config, _) = setup(root.path());
        let mods = root.path().join("mods");
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join("DXGI.dll"), b"proxy").unwrap();
        fs::write(mods.join(crate::viethoa::DLL_NAME), b"vh").unwrap();
        let disabled = mods.join("disabled");
        fs::create_dir_all(&disabled).unwrap();
        fs::write(disabled.join("d3d12.dll"), b"off").unwrap();

        let listed = list_mods(config.clone()).unwrap();
        assert_eq!(listed.conflicting_mods, vec!["DXGI.dll".to_owned()]);

        set_mods_off(config, true).unwrap();
        let listed_off = list_mods(setup_cfg(root.path())).unwrap();
        assert!(listed_off.conflicting_mods.is_empty());
    }

    fn setup_cfg(root: &Path) -> Config {
        let mut config = Config::default();
        config.paths.larp_exe = root.join("rinphetamin.exe");
        config
    }

    #[test]
    fn only_builtin_localization_mods_keeps_job_hooks_only_for_viethoa_alone() {
        let root = tempfile::tempdir().unwrap();
        let mods = root.path().join("mods");
        fs::create_dir_all(&mods).unwrap();
        assert!(!only_builtin_localization_mods(root.path()));

        fs::write(mods.join(crate::viethoa::DLL_NAME), b"vh").unwrap();
        assert!(only_builtin_localization_mods(root.path()));

        // Disabled third-party mod does not disqualify VietHoa-only fast path.
        let disabled = mods.join("disabled");
        fs::create_dir_all(&disabled).unwrap();
        fs::write(disabled.join("homestead.dll"), b"off").unwrap();
        assert!(only_builtin_localization_mods(root.path()));

        // Enabling a third-party DLL turns the fast path off.
        fs::write(mods.join("homestead.dll"), b"on").unwrap();
        assert!(!only_builtin_localization_mods(root.path()));
        fs::remove_file(mods.join("homestead.dll")).unwrap();
        assert!(only_builtin_localization_mods(root.path()));

        // A VISE ASI plugin in plugins/ also turns the fast path off.
        let plugins = root.path().join("plugins");
        fs::create_dir_all(&plugins).unwrap();
        fs::write(plugins.join("Extra.asi"), b"asi").unwrap();
        assert!(!only_builtin_localization_mods(root.path()));
    }
}
