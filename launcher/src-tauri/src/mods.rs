//! The Mods panel's commands, upgraded for R&S Studio by rinphetamin:
//! - Full `.dll` / `.asi` management via `larp-modman`
//! - Vodka-compatible `.zip` mod installer (`.dll`, `.asi`, `.lua`/`.luau`, `.dgtex`, configs)
//! - Automatic Universal Classic+Native PE `SizeOfImage` patcher (`0x0B06D000` -> `<= 0x0B073000`)
//! - VISE core status & `native\{profiles,plugins,scripts}` junction self-heal.

mod compat;
pub(crate) mod ini;
pub(crate) mod library;
pub(crate) mod install;
pub(crate) mod pe;

use std::{
    collections::HashSet,
    fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
    sync::{Mutex, MutexGuard, TryLockError},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use zip::ZipArchive;

use crate::{Reply, config::Config, process, reply};

/// Held during a change: an install runs beside the other commands.
static CHANGES: Mutex<()> = Mutex::new(());

/// Waits until no change runs, and keeps others from starting.
pub(crate) fn hold_changes() -> MutexGuard<'static, ()> {
    CHANGES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallReport {
    list: ModList,
    installed: Vec<String>,
    conflicts: Vec<String>,
    notes: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModList {
    compatibility: compat::Report,
    library: library::Overview,
    dir: PathBuf,
    install_root: PathBuf,
    all_off: bool,
    env_off: bool,
    game_folder: Option<PathBuf>,
    mods: Vec<ModRow>,
    vise_ready: bool,
    vice_hook_ready: bool,
    vice_hook_disabled: bool,
    vise_missing: Vec<String>,
    vice_hook_missing: Vec<String>,
    mod_core_missing: Vec<String>,
    can_self_repair_mod_core: bool,
    scripts_count: usize,
    textures_count: usize,
    vise_plugins: Vec<String>,
    conflicting_mods: Vec<String>,
    proxy_locations: Vec<String>,
    host_locations: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModCoreRepairReport {
    restored: Vec<String>,
    still_missing: Vec<String>,
    downloaded: bool,
    list: ModList,
}

/// Canonical VISE core files required at the R&S Studio install root for `.asi`/`.luau`/VFS mods.
pub const VISE_CORE_FILES: &[&str] = &[
    "vise_core.dll",
    "xinput1_4.dll",
    "vise.ini",
    "profiles/1.0.2.1.json",
    "profiles/natives.1.0.2.1.json",
    "plugins/vise-luau.asi",
    "plugins/vise-textures.asi",
    "plugins/vise-vfs.asi",
];

/// VISE files mirrored into `native\` when the Native PC folder exists.
pub const VISE_NATIVE_MIRROR_FILES: &[&str] = &[
    "vise_core.dll",
    "xinput1_4.dll",
    "vise.ini",
    "vise-bundle.json",
];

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
    skipped: Vec<String>,
    patched_asi: Vec<String>,
    undo_id: Option<String>,
    list: ModList,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModPreviewItem {
    source: String,
    destination: String,
    exists: bool,
    action: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModPackagePreview {
    source_name: String,
    target_mode: &'static str,
    items: Vec<ModPreviewItem>,
    skipped: Vec<String>,
    dependencies: Vec<String>,
    conflicts: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyActionReport {
    undo_id: String,
    moved: Vec<String>,
    list: ModList,
}

#[derive(Debug, Serialize, Deserialize)]
struct InstallBackupEntry {
    target_rel: String,
    backup_name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct InstallUndoManifest {
    entries: Vec<InstallBackupEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ProxyBackupEntry {
    original_rel: String,
    stored_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ProxyUndoManifest {
    entries: Vec<ProxyBackupEntry>,
}

fn new_receipt_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{prefix}-{nanos:x}")
}

fn validate_receipt_id(id: &str) -> Result<&str> {
    let trimmed = id.trim();
    ensure!(
        !trimmed.is_empty()
            && trimmed.len() <= 80
            && trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
        "Invalid undo receipt ID"
    );
    Ok(trimmed)
}

pub(crate) fn native_mode(config: &Config) -> bool {
    if config.launch.core_lock {
        !crate::settings::detected_gpu_is_gtx()
    } else {
        crate::native::chosen(config)
    }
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
    list_plugins_in(&root.join("plugins"))
}

fn list_plugins_in(folder:&Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(folder)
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
    if root.join(crate::native::FOLDER).is_dir() {
        let Ok(native_plugins) = host_folder(root, "plugins", true) else {
            return false;
        };
        if !list_plugins_in(&native_plugins).is_empty() {
            return false;
        }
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

fn display_rel(rel: &str) -> String {
    rel.replace('/', "\\")
}

fn missing_vise_files(root: &Path) -> Vec<String> {
    let mut missing = Vec::new();
    for rel in VISE_CORE_FILES {
        if !root.join(rel).is_file() {
            missing.push(display_rel(rel));
        }
    }
    let native = root.join(crate::native::FOLDER);
    if native.is_dir() {
        for rel in ["vise_core.dll", "xinput1_4.dll"] {
            if !native.join(rel).is_file() {
                let display = format!("{}\\{rel}", crate::native::FOLDER);
                if !missing.iter().any(|m| m.eq_ignore_ascii_case(&display)) {
                    missing.push(display);
                }
            }
        }
    }
    missing
}

fn has_local_mirror_source(root: &Path, dir: &Path, missing_rel: &str) -> Option<PathBuf> {
    let norm = missing_rel.replace('\\', "/");
    if norm.eq_ignore_ascii_case("mods/ViceHook.dll") {
        let removed = dir.join(larp_modman::REMOVED_DIR).join("ViceHook.dll");
        return removed.is_file().then_some(removed);
    }
    let native = root.join(crate::native::FOLDER);
    if let Some(inner) = norm.strip_prefix("native/") {
        let from_root = root.join(inner);
        return from_root.is_file().then_some(from_root);
    }
    let from_native = native.join(&norm);
    from_native.is_file().then_some(from_native)
}

#[allow(dead_code)]
fn snapshot(dir: PathBuf) -> Result<ModList> {
    snapshot_for(dir, false)
}

fn snapshot_for(dir: PathBuf, native:bool) -> Result<ModList> {
    let root = dir.parent().unwrap_or(&dir).to_path_buf();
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
    let mut proxy_locations=Vec::new();
    for folder in ["","native","mods","native/mods"] {
        let dir_path = if folder.is_empty() { root.clone() } else { root.join(folder) };
        for name in CONFLICTING_GRAPHICS_MODS {
            let path=Path::new(folder).join(name);
            if root.join(&path).is_file() && !crate::optiscaler_xefg::is_managed_proxy(&dir_path, name) {
                proxy_locations.push(path.display().to_string());
            }
        }
    }
    let host_locations=["plugins","scripts","profiles"].iter()
        .map(|name|host_folder(&root,name,native).map(|p|display_target(&root,&p))).collect::<Result<Vec<_>>>()?;
    let vise_plugins = list_vise_plugins(&root);
    let vise_plugins = if native && root.join("native").is_dir() {
        list_plugins_in(&host_folder(&root,"plugins",true)?)
    } else {vise_plugins};
    let vise_missing = missing_vise_files(&root);
    let vise_ready = vise_missing.is_empty();
    let vice_hook_enabled = dir.join("ViceHook.dll").is_file();
    let vice_hook_disabled =
        !vice_hook_enabled && dir.join("disabled").join("ViceHook.dll").is_file();
    let vice_hook_ready = vice_hook_enabled;
    let vice_hook_missing = if !vice_hook_enabled && !vice_hook_disabled {
        vec!["mods\\ViceHook.dll".to_owned()]
    } else {
        Vec::new()
    };
    let mut mod_core_missing = Vec::new();
    let mut seen = HashSet::new();
    for item in vise_missing.iter().chain(vice_hook_missing.iter()) {
        if seen.insert(item.to_ascii_lowercase()) {
            mod_core_missing.push(item.clone());
        }
    }
    let can_self_repair_mod_core = mod_core_missing
        .iter()
        .any(|m| has_local_mirror_source(&root, &dir, m).is_some());
    let compatibility = compat::scan(&dir);
    let mut library = library::overview(&dir);
    if let Some(root) = dir.parent() {
        library.attribute(root, &compatibility.warnings);
    }
    Ok(ModList {
        compatibility,
        library,
        all_off,
        env_off,
        game_folder: larp_modman::game_folder_of(&dir),
        mods,
        vise_ready,
        vice_hook_ready,
        vice_hook_disabled,
        vise_missing,
        vice_hook_missing,
        mod_core_missing,
        can_self_repair_mod_core,
        scripts_count: count_ext_files(&host_folder(&root,"scripts",native)?, &["lua", "luau"]),
        textures_count: count_ext_files(&dir.join("textures"), &["dgtex"]),
        vise_plugins,
        conflicting_mods,
        proxy_locations,
        host_locations,
        install_root: root,
        dir,
    })
}

/// Ensures `native\{profiles,plugins,scripts}` point to root Vodka/VISE folders when present,
/// and mirrors root VISE DLLs/config (plus seeding root `mods.ini` only if absent) into `native\`.
#[cfg(windows)]
pub fn ensure_vodka_compat_junctions(root: &Path) {
    let native = root.join(crate::native::FOLDER);
    if !native.is_dir() {
        return;
    }
    for sub in ["profiles", "plugins", "scripts"] {
        let src = root.join(sub);
        let dst = native.join(sub);
        if src.is_dir() && fs::symlink_metadata(&dst).is_err() {
            let _ = process::command("cmd.exe")
                .args(["/C", "mklink", "/J"])
                .arg(&dst)
                .arg(&src)
                .status();
        }
    }
    for file in VISE_NATIVE_MIRROR_FILES {
        let src = root.join(file);
        let dst = native.join(file);
        if src.is_file() && fs::symlink_metadata(&dst).is_err() {
            let _ = fs::copy(&src, &dst);
        }
    }
    seed_root_ini_to_native(root, "mods.ini");
}

#[cfg(not(windows))]
pub fn ensure_vodka_compat_junctions(root: &Path) {
    let native = root.join(crate::native::FOLDER);
    if !native.is_dir() {
        return;
    }
    seed_root_ini_to_native(root, "mods.ini");
}

/// Copies a root ini into `native/` only when `native/` exists and does not already have one,
/// preventing `list_mods` / installs from clobbering a customized `native/mods.ini`.
fn seed_root_ini_to_native(root: &Path, file_name: &str) {
    let native = root.join(crate::native::FOLDER);
    if !native.is_dir() {
        return;
    }
    let src = root.join(file_name);
    let dst = native.join(file_name);
    if src.is_file() && fs::symlink_metadata(&dst).is_err() {
        let _ = fs::copy(&src, &dst);
    }
}

/// Appends key-value lines from `incoming` whose keys are not already present in `existing`,
/// preserving existing comments, formatting, and user values verbatim.
pub(crate) fn merge_ini_preserving_existing(existing: &str, incoming: &str) -> String {
    let key_of = |line: &str| -> Option<String> {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') || trimmed.starts_with('[') {
            return None;
        }
        let (k, _) = trimmed.split_once('=')?;
        let k = k.trim();
        (!k.is_empty()).then(|| k.to_ascii_lowercase())
    };
    let mut seen: std::collections::HashSet<String> = existing.lines().filter_map(key_of).collect();
    let mut to_add = Vec::new();
    for line in incoming.lines() {
        if let Some(k) = key_of(line) {
            if seen.insert(k) {
                to_add.push(line.trim_end());
            }
        }
    }
    if to_add.is_empty() {
        return existing.to_owned();
    }
    let nl = if existing.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = existing.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(nl);
    }
    out.push_str(&to_add.join(nl));
    out.push_str(nl);
    out
}

/// Recognizes root-level runtime config files that mods expect beside the executable
/// (either at archive root `mods.ini` or inside a single wrapper dir like `VISF-1.2.6/mods.ini`).
fn is_root_runtime_ini(rel: &Path, lower_name: &str) -> bool {
    if !matches!(
        lower_name,
        "mods.ini" | "intimacy-keys.ini" | "intimacy-positions.ini" | "vise.ini"
    ) {
        return false;
    }
    let depth = rel.components().count();
    depth == 1 || depth == 2
}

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

fn display_target(root:&Path,path:&Path)->String {
    path.strip_prefix(root).unwrap_or(path).display().to_string()
}

/// VISE resolves its relative folders from the running executable's directory.
/// Keep explicit Native layouts and never merge independent trees implicitly.
pub(crate) fn host_folder(root:&Path,sub:&str,native:bool)->Result<PathBuf> {
    let base=if native && root.join("native").is_dir(){root.join("native")}else{root.to_owned()};
    let key=format!("{sub}_dir");
    let cfg=fs::read_to_string(base.join("vise.ini")).unwrap_or_default();
    let custom=cfg.lines().filter_map(|line|line.split_once('='))
        .filter(|(name,_)|name.trim().eq_ignore_ascii_case(&key))
        .map(|(_,v)|v.split(';').next().unwrap_or("").trim().trim_matches(['\'','"']))
        .filter(|v|!v.is_empty()).next_back();
    let rel=Path::new(custom.unwrap_or(sub));
    ensure!(rel.components().all(|c|matches!(c,Component::Normal(_)|Component::CurDir)) && rel.file_name().is_some(),
        "Check {key} in vise.ini. Automatic installs require a relative folder inside the runtime.");
    let dst=base.join(rel);
    if fs::symlink_metadata(&dst).is_ok() && !dst.is_dir() {bail!("Broken link or non-directory at {}",dst.display());}
    Ok(dst)
}

fn ensure_local_target(root:&Path, dst:&Path)->Result<()> {
    let base=root.canonicalize()?;
    let parent=dst.ancestors().find(|d|fs::symlink_metadata(d).is_ok()).context("Missing install parent")?;
    ensure!(parent.canonicalize()?.starts_with(&base),"Target outside the selected runtime. Check folder links.");
    ensure_not_in_game_folder(parent)?;
    Ok(())
}

struct UndoRecorder {
    id: String,
    dir: PathBuf,
    entries: Vec<InstallBackupEntry>,
    seen: HashSet<String>,
}

impl UndoRecorder {
    fn new(mods: &Path) -> Self {
        let id = new_receipt_id("install");
        let dir = mods.join(larp_modman::REMOVED_DIR).join(&id);
        Self {
            id,
            dir,
            entries: Vec::new(),
            seen: HashSet::new(),
        }
    }

    fn record_before_write(&mut self, root: &Path, dst: &Path) -> Result<()> {
        let rel = display_target(root, dst).replace('\\', "/");
        if !self.seen.insert(rel.to_ascii_lowercase()) {
            return Ok(());
        }
        let backup_name = if dst.is_file() {
            fs::create_dir_all(&self.dir)?;
            let safe_name = format!(
                "{}_{}",
                self.entries.len(),
                dst.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("file.bin")
            );
            fs::copy(dst, self.dir.join(&safe_name))?;
            Some(safe_name)
        } else {
            None
        };
        self.entries.push(InstallBackupEntry {
            target_rel: rel,
            backup_name,
        });
        Ok(())
    }

    fn finalize(self) -> Result<Option<String>> {
        if self.entries.is_empty() {
            return Ok(None);
        }
        fs::create_dir_all(&self.dir)?;
        let manifest = InstallUndoManifest {
            entries: self.entries,
        };
        let json = serde_json::to_vec_pretty(&manifest).context("Encoding undo manifest")?;
        fs::write(self.dir.join("manifest.json"), json)?;
        Ok(Some(self.id))
    }
}

fn write_host_file(root: &Path, dst: &Path, bytes: &[u8], overwrite: bool) -> Result<bool> {
    write_host_file_tracked(root, dst, bytes, overwrite, None)
}

fn write_host_file_tracked(
    root: &Path,
    dst: &Path,
    bytes: &[u8],
    overwrite: bool,
    undo: Option<&mut UndoRecorder>,
) -> Result<bool> {
    ensure_local_target(root, dst)?;
    let parent = dst.parent().context("Missing plugin parent")?;
    fs::create_dir_all(parent)?;
    let existed = dst.try_exists()?;
    if existed && !overwrite {
        return Ok(false);
    }
    if let Some(rec) = undo {
        rec.record_before_write(root, dst)?;
    } else if existed {
        let dir = root.join("mods/removed");
        ensure_local_target(root, &dir)?;
        fs::create_dir_all(&dir)?;
        let backup = tempfile::Builder::new().prefix("plugin-").tempdir_in(&dir)?;
        fs::copy(dst, backup.path().join(dst.file_name().unwrap()))?;
        let _ = backup.keep();
    }
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    io::Write::write_all(&mut tmp, bytes)?;
    if overwrite {
        tmp.persist(dst)?;
    } else {
        tmp.persist_noclobber(dst)?;
    }
    Ok(true)
}

fn install_single_file_tracked(
    root: &Path,
    native: bool,
    mods: &Path,
    source: &Path,
    overwrite: bool,
    mut undo: Option<&mut UndoRecorder>,
) -> Result<(String, bool)> {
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
        "dll" => {
            let dst = mods.join(name);
            if (overwrite || !dst.exists())
                && let Some(rec) = undo.as_deref_mut()
            {
                rec.record_before_write(root, &dst)?;
            }
            (
                larp_modman::add(mods, source, overwrite).map_err(|e| anyhow::anyhow!("{e}"))?,
                false,
            )
        }
        "asi" => {
            if name.to_ascii_lowercase().starts_with("vise-") {
                let plugins = host_folder(root, "plugins", native)?;
                let dst = plugins.join(name);
                ensure!(overwrite || !dst.exists(), "{name} is already installed in plugins\\");
                ensure!(
                    write_host_file_tracked(root, &dst, &fs::read(source)?, overwrite, undo.as_deref_mut())?,
                    "Plugin already exists"
                );
                (dst, true)
            } else {
                let dst = mods.join(name);
                if (overwrite || !dst.exists())
                    && let Some(rec) = undo.as_deref_mut()
                {
                    rec.record_before_write(root, &dst)?;
                }
                (
                    larp_modman::add(mods, source, overwrite).map_err(|e| anyhow::anyhow!("{e}"))?,
                    true,
                )
            }
        }
        "lua" | "luau" => {
            let scripts = host_folder(root, "scripts", native)?;
            let dst = scripts.join(name);
            ensure!(overwrite || !dst.exists(), "{name} is already installed in scripts\\");
            ensure!(
                write_host_file_tracked(root, &dst, &fs::read(source)?, overwrite, undo.as_deref_mut())?,
                "File already exists"
            );
            (dst, false)
        }
        "dgtex" => {
            let tex = mods.join("textures");
            fs::create_dir_all(&tex)?;
            let dst = tex.join(name);
            ensure!(overwrite || !dst.exists(), "{name} is already installed in mods\\textures\\");
            ensure!(
                write_host_file_tracked(root, &dst, &fs::read(source)?, overwrite, undo.as_deref_mut())?,
                "File already exists"
            );
            (dst, false)
        }
        _ => bail!("Unsupported mod file type: .{ext} (supported: .dll, .asi, .zip, .lua, .luau, .dgtex)"),
    };
    let patched = if is_asi {
        maybe_patch_asi_size_check(&target, &mods.join(larp_modman::REMOVED_DIR))?
    } else {
        false
    };
    Ok((display_target(root, &target), patched))
}

/// Finds a canonical mod subfolder (`plugins`, `scripts`, `mods`, `profiles`) anywhere inside a
/// mod archive path (handling wrapper folders like `MyMod-1.0/bin/plugins/...` or `payload/editor/plugins/...`)
/// while ignoring non-runtime developer folders (`tools`, `previews`, `sdk`, `source`, `docs`, `licenses`).
fn mod_archive_anchor(rel: &Path) -> Option<(&'static str, PathBuf)> {
    let parts: Vec<String> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(p) => p.to_str().map(str::to_owned),
            _ => None,
        })
        .collect();
    if parts.len() < 2 {
        return None;
    }
    for (idx, part) in parts.iter().enumerate() {
        let low = part.to_ascii_lowercase();
        if matches!(
            low.as_str(),
            "tools" | "previews" | "sdk" | "source" | "docs" | "licenses" | "optional" | "examples"
        ) {
            return None;
        }
        let anchor = match low.as_str() {
            "plugins" => "plugins",
            "scripts" => "scripts",
            "mods" => "mods",
            "profiles" => "profiles",
            _ => continue,
        };
        if idx + 1 < parts.len() {
            let mut tail = PathBuf::new();
            for p in &parts[idx + 1..] {
                tail.push(p);
            }
            return Some((anchor, tail));
        }
    }
    None
}

fn explicit_native(rel:&Path)->bool {
    let parts=rel.iter().map(|p|p.to_string_lossy().to_ascii_lowercase()).collect::<Vec<_>>();
    parts.windows(2).any(|pair| pair[0]=="native" && matches!(pair[1].as_str(),"plugins"|"scripts"|"profiles"))
}

enum PlannedDest {
    Skip(String),
    Write { dst: PathBuf, is_asi: bool, use_modman: bool },
    MergeIni { file_name: String },
    SeedViseIni,
    RuntimeIni { file_name: String },
}

fn classify_zip_entry(
    root: &Path,
    native: bool,
    mods: &Path,
    rel: &Path,
    deps: &mut HashSet<&'static str>,
) -> Result<PlannedDest> {
    let file_name = rel
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_owned();
    let lower_name = file_name.to_ascii_lowercase();
    let ext = rel
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    if matches!(lower_name.as_str(), "thumbs.db" | "desktop.ini")
        || matches!(ext.as_str(), "exe" | "bat" | "cmd" | "ps1" | "sh" | "msi" | "config")
    {
        return Ok(PlannedDest::Skip(format!("{file_name} (unsupported or installer)")));
    }
    let in_non_runtime_tree = rel.components().any(|c| {
        c.as_os_str().to_str().is_some_and(|s| {
            matches!(
                s.to_ascii_lowercase().as_str(),
                "tools" | "previews" | "sdk" | "source" | "optional" | "examples"
            )
        })
    });
    if in_non_runtime_tree {
        return Ok(PlannedDest::Skip(format!("{file_name} (optional/tools)")));
    }

    if let Some((anchor, tail)) = mod_archive_anchor(rel) {
        match anchor {
            "plugins" | "scripts" | "profiles" => {
                let to_native = native || explicit_native(rel);
                ensure!(
                    !explicit_native(rel) || root.join(crate::native::FOLDER).is_dir(),
                    "Native runtime not installed"
                );
                if anchor == "plugins" {
                    deps.insert("VISE Core (vise_core.dll + xinput1_4.dll)");
                } else if anchor == "scripts" {
                    deps.insert("VISE Lua plugin (plugins/vise-luau.asi)");
                }
                let dst = host_folder(root, anchor, to_native)?.join(&tail);
                return Ok(PlannedDest::Write {
                    dst,
                    is_asi: anchor == "plugins" && ext == "asi",
                    use_modman: false,
                });
            }
            "mods" => {
                if tail.components().count() == 1 && matches!(ext.as_str(), "dll" | "asi") {
                    if ext == "asi" {
                        deps.insert("ViceHook (mods/ViceHook.dll)");
                    }
                    return Ok(PlannedDest::Write {
                        dst: mods.join(&file_name),
                        is_asi: ext == "asi",
                        use_modman: true,
                    });
                }
                return Ok(PlannedDest::Write {
                    dst: mods.join(&tail),
                    is_asi: false,
                    use_modman: false,
                });
            }
            _ => {}
        }
    }

    if matches!(ext.as_str(), "dll" | "asi") {
        if ext == "asi" && lower_name.starts_with("vise-") {
            deps.insert("VISE Core (vise_core.dll + xinput1_4.dll)");
            return Ok(PlannedDest::Write {
                dst: host_folder(root, "plugins", native)?.join(&file_name),
                is_asi: true,
                use_modman: false,
            });
        }
        if ext == "asi" {
            deps.insert("ViceHook (mods/ViceHook.dll)");
        }
        Ok(PlannedDest::Write {
            dst: mods.join(&file_name),
            is_asi: ext == "asi",
            use_modman: true,
        })
    } else if matches!(ext.as_str(), "lua" | "luau") {
        deps.insert("VISE Lua plugin (plugins/vise-luau.asi)");
        Ok(PlannedDest::Write {
            dst: host_folder(root, "scripts", native)?.join(&file_name),
            is_asi: false,
            use_modman: false,
        })
    } else if ext == "dgtex" {
        deps.insert("VISE Textures plugin (plugins/vise-textures.asi)");
        Ok(PlannedDest::Write {
            dst: mods.join("textures").join(&file_name),
            is_asi: false,
            use_modman: false,
        })
    } else if is_root_runtime_ini(rel, &lower_name) {
        if lower_name == "mods.ini" {
            Ok(PlannedDest::MergeIni { file_name })
        } else if lower_name == "vise.ini" {
            Ok(PlannedDest::SeedViseIni)
        } else {
            Ok(PlannedDest::RuntimeIni { file_name })
        }
    } else if matches!(ext.as_str(), "ini" | "toml" | "json" | "dtx" | "gfx" | "tsv") {
        Ok(PlannedDest::Write {
            dst: mods.join(rel),
            is_asi: false,
            use_modman: false,
        })
    } else {
        Ok(PlannedDest::Skip(format!("{file_name} (unsupported file type)")))
    }
}

fn merge_ini_file_tracked(
    root: &Path,
    dst: &Path,
    incoming_bytes: &[u8],
    undo: &mut UndoRecorder,
) -> Result<()> {
    let incoming = String::from_utf8_lossy(incoming_bytes);
    let merged = if dst.is_file() {
        let existing = fs::read_to_string(dst).unwrap_or_default();
        merge_ini_preserving_existing(&existing, &incoming)
    } else {
        incoming.into_owned()
    };
    write_host_file_tracked(root, dst, merged.as_bytes(), true, Some(undo))?;
    Ok(())
}

fn install_zip_archive(
    root: &Path,
    native: bool,
    skipped: &mut Vec<String>,
    mods: &Path,
    source: &Path,
    overwrite: bool,
    undo: &mut UndoRecorder,
) -> Result<(Vec<String>, Vec<String>)> {
    let file = fs::File::open(source).with_context(|| format!("Opening {}", source.display()))?;
    let mut archive = ZipArchive::new(file).context("Reading mod .zip archive")?;
    let mut installed = Vec::new();
    let mut patched = Vec::new();
    let mut deps = HashSet::new();
    let tmp_dir = tempfile::tempdir_in(mods).or_else(|_| tempfile::tempdir())?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = sanitize_zip_rel(entry.name()) else {
            skipped.push("Invalid archive path".into());
            continue;
        };
        let file_name = rel
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_owned();

        let plan = classify_zip_entry(root, native, mods, &rel, &mut deps)?;
        if let PlannedDest::Skip(reason) = plan {
            skipped.push(reason);
            continue;
        }

        let mut buf = Vec::new();
        entry.by_ref().take(128 * 1024 * 1024 + 1).read_to_end(&mut buf)?;
        ensure!(buf.len() <= 128 * 1024 * 1024, "Oversized mod file: {file_name}");

        match plan {
            PlannedDest::Skip(_) => unreachable!(),
            PlannedDest::Write { dst, is_asi, use_modman } => {
                if use_modman {
                    let staged = tmp_dir.path().join(&file_name);
                    fs::write(&staged, &buf)?;
                    let (nm, did_patch) = install_single_file_tracked(
                        root,
                        native,
                        mods,
                        &staged,
                        overwrite,
                        Some(undo),
                    )?;
                    installed.push(nm.clone());
                    if did_patch {
                        patched.push(nm);
                    }
                } else if write_host_file_tracked(root, &dst, &buf, overwrite, Some(undo))? {
                    let shown = display_target(root, &dst);
                    installed.push(shown.clone());
                    if is_asi
                        && maybe_patch_asi_size_check(&dst, &mods.join(larp_modman::REMOVED_DIR))?
                    {
                        patched.push(shown);
                    }
                } else {
                    skipped.push(format!("{file_name} (existing file kept)"));
                }
            }
            PlannedDest::MergeIni { file_name } => {
                let root_dst = root.join(&file_name);
                let incoming = String::from_utf8_lossy(&buf);
                let merged_root = if root_dst.is_file() {
                    let existing = fs::read_to_string(&root_dst).unwrap_or_default();
                    merge_ini_preserving_existing(&existing, &incoming)
                } else {
                    incoming.into_owned()
                };
                write_host_file_tracked(root, &root_dst, merged_root.as_bytes(), true, Some(undo))?;
                let native_dir = root.join(crate::native::FOLDER);
                if native_dir.is_dir() {
                    let native_dst = native_dir.join(&file_name);
                    if native_dst.is_file() {
                        // Preserve customized native/mods.ini values while adding missing keys.
                        merge_ini_file_tracked(root, &native_dst, &buf, undo)?;
                    } else {
                        // Seed absent native/mods.ini from the merged root copy.
                        write_host_file_tracked(
                            root,
                            &native_dst,
                            merged_root.as_bytes(),
                            true,
                            Some(undo),
                        )?;
                    }
                }
                installed.push(file_name);
            }
            PlannedDest::SeedViseIni => {
                let root_dst = root.join("vise.ini");
                let mut wrote = false;
                if !root_dst.exists() {
                    write_host_file_tracked(root, &root_dst, &buf, false, Some(undo))?;
                    wrote = true;
                }
                let native_dir = root.join(crate::native::FOLDER);
                if native_dir.is_dir() {
                    let native_dst = native_dir.join("vise.ini");
                    if !native_dst.exists() {
                        write_host_file_tracked(root, &native_dst, &buf, false, Some(undo))?;
                        wrote = true;
                    }
                }
                if wrote {
                    installed.push("vise.ini".into());
                } else {
                    skipped.push("vise.ini (existing config kept)".into());
                }
            }
            PlannedDest::RuntimeIni { file_name } => {
                let root_dst = root.join(&file_name);
                let mut wrote = write_host_file_tracked(root, &root_dst, &buf, overwrite, Some(undo))?;
                let native_dir = root.join(crate::native::FOLDER);
                if native_dir.is_dir() {
                    let native_dst = native_dir.join(&file_name);
                    if write_host_file_tracked(root, &native_dst, &buf, overwrite, Some(undo))? {
                        wrote = true;
                    }
                }
                if wrote {
                    installed.push(file_name);
                } else {
                    skipped.push(format!("{file_name} (existing config kept)"));
                }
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
    snapshot_for(dir,native_mode(config))
}

fn ensure_not_in_game_folder(dir: &Path) -> Result<()> {
    if let Some(game_dir) = larp_modman::game_folder_of(dir) {
        bail!(
            "rinphetamin.exe is inside the game folder ({}), where R&S Studio never writes. Move the entire rs-studio-win64 folder out to a separate directory (e.g. C:\\RS-Studio or D:\\RS-Studio) — do NOT move game_scarlett_master.exe alone.",
            game_dir.display()
        );
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GameFolderConflictKind {
    StrayExeInAncestor,
    LauncherInsideGameFolder,
    LauncherMixedInGameRoot,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameFolderConflictInfo {
    pub kind: GameFolderConflictKind,
    pub conflict_dir: PathBuf,
    pub runtime_dir: PathBuf,
    pub suggested_target: PathBuf,
    pub summary: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoFixConflictReport {
    pub kind: GameFolderConflictKind,
    pub relaunch_required: bool,
    pub new_dir: Option<PathBuf>,
    pub isolated_file: Option<PathBuf>,
    pub files_copied: u64,
    pub summary: String,
}

fn canon_or_owned(path: &Path) -> PathBuf {
    let raw = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let s = raw.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        raw
    }
}

fn pick_clean_rs_studio_dir(conflict_dir: &Path) -> PathBuf {
    let base_parent = conflict_dir
        .ancestors()
        .find(|a| a.parent().is_none())
        .map(Path::to_owned)
        .unwrap_or_else(|| conflict_dir.parent().unwrap_or(conflict_dir).to_owned());
    for i in 1..=99u32 {
        let name = if i == 1 {
            "RS-Studio".to_owned()
        } else {
            format!("RS-Studio-{i}")
        };
        let candidate = base_parent.join(name);
        if !candidate.exists()
            && !candidate.starts_with(conflict_dir)
            && larp_modman::game_folder_of(&candidate).is_none()
        {
            return candidate;
        }
    }
    base_parent.join(format!("RS-Studio-{}", new_receipt_id("fix")))
}

fn copy_dir_recursive_plain(src: &Path, dst: &Path) -> Result<u64> {
    fs::create_dir_all(dst)?;
    let mut copied = 0u64;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        let meta = fs::symlink_metadata(entry.path())?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            copied += copy_dir_recursive_plain(&entry.path(), &target)?;
        } else if meta.is_file() {
            fs::copy(entry.path(), &target)?;
            copied += 1;
        }
    }
    Ok(copied)
}

fn is_rs_studio_root_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("rinphetamin")
        || lower.starts_with("vise")
        || lower.starts_with("license")
        || (lower.starts_with("mfg") && lower.ends_with(".dll"))
        || matches!(
            lower.as_str(),
            "xinput1_4.dll"
                | "sdl3.dll"
                | "dstorage.dll"
                | "dstoragecore.dll"
                | "mods.ini"
                | "bindings.ini"
                | "launcher-config.json"
                | "attribution.md"
                | "sha256sums.txt"
        )
}

fn is_rs_studio_root_dir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "native"
            | "mods"
            | "plugins"
            | "scripts"
            | "profiles"
            | "streamline"
            | "mfg"
            | "shader-replace"
            | "packages"
            | "logs"
            | "cache"
            | "licenses"
    )
}

fn rewrite_relocated_config(
    cfg_dir: &Path,
    src_runtime: &Path,
    dst_runtime: &Path,
    game_dir: &Path,
    fallback: &Config,
) -> Result<()> {
    let mut cfg = Config::load(cfg_dir).unwrap_or_else(|_| fallback.clone());
    let src_c = canon_or_owned(src_runtime);
    cfg.paths.larp_exe = dst_runtime.join("rinphetamin.exe");
    if !matches!(crate::pcsetup::game_folder(&cfg.paths.game_dir), crate::pcsetup::GameFolder::Whole) {
        cfg.paths.game_dir = game_dir.to_owned();
    }
    let relocate = |p: &PathBuf, fallback_rel: &str| -> PathBuf {
        let p_c = canon_or_owned(p);
        if p_c.starts_with(&src_c) {
            if let Ok(rel) = p_c.strip_prefix(&src_c) {
                return dst_runtime.join(rel);
            }
            return dst_runtime.join(fallback_rel);
        }
        p.clone()
    };
    if !cfg.paths.data_dir.as_os_str().is_empty() {
        cfg.paths.data_dir = relocate(&cfg.paths.data_dir, "data");
    }
    if !cfg.paths.cache_dir.as_os_str().is_empty() {
        cfg.paths.cache_dir = relocate(&cfg.paths.cache_dir, "cache");
    }
    if !cfg.paths.bindings.as_os_str().is_empty() {
        cfg.paths.bindings = relocate(&cfg.paths.bindings, "bindings.ini");
    }
    cfg.save(cfg_dir)?;
    Ok(())
}

/// Returns `true` if `dir` has ANY marker of a real or partial game installation
/// (or cannot be read safely). Never isolate `game_scarlett_master.exe` when true.
fn has_sibling_game_markers(dir: &Path) -> bool {
    const MARKERS: &[&str] = &["appdata0.rpf", "shaders.rpf", "data/ttdb", "update", "x64"];
    if MARKERS.iter().any(|m| dir.join(m).exists()) {
        return true;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        // Unreadable directory: err on the safe side and treat as potential game dir.
        return true;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("rpf"))
        {
            return true;
        }
    }
    false
}

pub fn diagnose_game_folder_conflict_for(
    runtime_root: &Path,
    configured_game_dir: &Path,
) -> Option<GameFolderConflictInfo> {
    let conflict_dir = larp_modman::game_folder_of(runtime_root)?;
    let runtime_c = canon_or_owned(runtime_root);
    let conflict_c = canon_or_owned(&conflict_dir);
    let game_c = if configured_game_dir.as_os_str().is_empty() {
        None
    } else {
        Some(canon_or_owned(configured_game_dir))
    };
    let status = crate::pcsetup::game_folder(&conflict_dir);
    if matches!(status, crate::pcsetup::GameFolder::Lacks(_))
        && !has_sibling_game_markers(&conflict_dir)
        && game_c.as_ref().is_none_or(|g| g != &conflict_c)
    {
        let isolated = conflict_dir
            .join("_isolated_stray_exe")
            .join(larp_modman::GAME_EXE);
        return Some(GameFolderConflictInfo {
            kind: GameFolderConflictKind::StrayExeInAncestor,
            summary: format!(
                "Phát hiện file {} rơi lẻ ở {} (không có tệp game đi kèm). Bấm tự động sửa để cách ly an toàn vào {} (có thể hoàn tác).",
                larp_modman::GAME_EXE,
                conflict_dir.display(),
                isolated.display()
            ),
            conflict_dir,
            runtime_dir: runtime_root.to_owned(),
            suggested_target: isolated,
        });
    }
    let suggested_target = pick_clean_rs_studio_dir(&conflict_dir);
    if runtime_c != conflict_c {
        Some(GameFolderConflictInfo {
            kind: GameFolderConflictKind::LauncherInsideGameFolder,
            summary: format!(
                "Launcher đang nằm bên trong thư mục game ({}). Bấm tự động sửa để tách nguyên R&S Studio sang {} (không đụng file game).",
                conflict_dir.display(),
                suggested_target.display()
            ),
            conflict_dir,
            runtime_dir: runtime_root.to_owned(),
            suggested_target,
        })
    } else {
        Some(GameFolderConflictInfo {
            kind: GameFolderConflictKind::LauncherMixedInGameRoot,
            summary: format!(
                "Launcher đang giải nén trộn chung gốc thư mục game ({}). Bấm tự động sửa để chép riêng R&S Studio sang {} (giữ nguyên bộ game).",
                conflict_dir.display(),
                suggested_target.display()
            ),
            conflict_dir,
            runtime_dir: runtime_root.to_owned(),
            suggested_target,
        })
    }
}

pub fn execute_game_folder_autofix_for(
    rs_base: &Path,
    runtime_root: &Path,
    config: &Config,
    target_override: Option<&Path>,
    do_relaunch: bool,
) -> Result<AutoFixConflictReport> {
    let info = diagnose_game_folder_conflict_for(runtime_root, &config.paths.game_dir)
        .context("No game folder conflict detected")?;
    match info.kind {
        GameFolderConflictKind::StrayExeInAncestor => {
            // Hard safety invariant: NEVER move `game_scarlett_master.exe` out of a real or partial game folder.
            ensure!(
                matches!(
                    crate::pcsetup::game_folder(&info.conflict_dir),
                    crate::pcsetup::GameFolder::Lacks(_)
                ) && !has_sibling_game_markers(&info.conflict_dir),
                "Refusing to isolate {} from a real or partial game folder ({})",
                larp_modman::GAME_EXE,
                info.conflict_dir.display()
            );
            let src = info.conflict_dir.join(larp_modman::GAME_EXE);
            let iso_dir = info.conflict_dir.join("_isolated_stray_exe");
            fs::create_dir_all(&iso_dir)?;
            let mut dst = iso_dir.join(larp_modman::GAME_EXE);
            if dst.exists() {
                dst = iso_dir.join(format!("{}-{}", new_receipt_id("stray"), larp_modman::GAME_EXE));
            }
            if fs::rename(&src, &dst).is_err() {
                let n = fs::copy(&src, &dst)?;
                ensure!(n == fs::metadata(&src)?.len(), "Incomplete copy while isolating stray exe");
                fs::remove_file(&src)?;
            }
            // Write reversible undo manifest beside the isolated file.
            let manifest = iso_dir.join("undo.json");
            let _ = fs::write(
                &manifest,
                serde_json::json!({
                    "original": src.display().to_string(),
                    "isolated": dst.display().to_string(),
                })
                .to_string(),
            );
            Ok(AutoFixConflictReport {
                kind: info.kind,
                relaunch_required: false,
                new_dir: None,
                isolated_file: Some(dst.clone()),
                files_copied: 1,
                summary: format!("Đã cách ly file rác {} vào {} (có undo.json để khôi phục).", larp_modman::GAME_EXE, dst.display()),
            })
        }
        GameFolderConflictKind::LauncherInsideGameFolder
        | GameFolderConflictKind::LauncherMixedInGameRoot => {
            let target_dir = target_override
                .map(Path::to_owned)
                .unwrap_or_else(|| info.suggested_target.clone());
            let conflict_c = canon_or_owned(&info.conflict_dir);
            ensure!(
                larp_modman::game_folder_of(&target_dir).is_none(),
                "Target folder {} is still inside a game folder",
                target_dir.display()
            );
            fs::create_dir_all(&target_dir)?;
            let target_c = canon_or_owned(&target_dir);
            ensure!(
                !target_c.starts_with(&conflict_c),
                "Target folder {} must be outside the game folder {}",
                target_dir.display(),
                info.conflict_dir.display()
            );

            let files_copied = if info.kind == GameFolderConflictKind::LauncherInsideGameFolder {
                copy_dir_recursive_plain(runtime_root, &target_dir)?
            } else {
                let mut copied = 0u64;
                for entry in fs::read_dir(runtime_root)? {
                    let entry = entry?;
                    let name = entry.file_name();
                    let name_str = name.to_string_lossy();
                    let path = entry.path();
                    let meta = fs::symlink_metadata(&path)?;
                    if meta.file_type().is_symlink() {
                        continue;
                    }
                    if meta.is_file() {
                        if is_rs_studio_root_file(&name_str) {
                            fs::copy(&path, target_dir.join(&name))?;
                            copied += 1;
                        }
                    } else if meta.is_dir() {
                        if name_str.eq_ignore_ascii_case("data") {
                            // Never copy game `data\ttdb\...`; copy only R&S Studio's title data folder.
                            let title_data = path.join("7952987A");
                            if title_data.is_dir() {
                                copied += copy_dir_recursive_plain(
                                    &title_data,
                                    &target_dir.join("data").join("7952987A"),
                                )?;
                            }
                        } else if is_rs_studio_root_dir(&name_str) {
                            copied += copy_dir_recursive_plain(&path, &target_dir.join(&name))?;
                        }
                    }
                }
                copied
            };

            rewrite_relocated_config(&target_dir, runtime_root, &target_dir, &info.conflict_dir, config)?;
            let rs_base_c = canon_or_owned(rs_base);
            if rs_base_c != canon_or_owned(runtime_root) && rs_base.is_dir() {
                let _ = rewrite_relocated_config(rs_base, runtime_root, &target_dir, &info.conflict_dir, config);
            }

            let launcher_exe = target_dir.join("rinphetamin-launcher.exe");
            if do_relaunch && launcher_exe.is_file() {
                let _ = process::command(&launcher_exe).current_dir(&target_dir).spawn();
            }

            Ok(AutoFixConflictReport {
                kind: info.kind,
                relaunch_required: true,
                new_dir: Some(target_dir.clone()),
                isolated_file: None,
                files_copied,
                summary: format!(
                    "Đã tách R&S Studio ({files_copied} tệp) sang {} và giữ nguyên bộ game tại {}.",
                    target_dir.display(),
                    info.conflict_dir.display()
                ),
            })
        }
    }
}

#[tauri::command]
pub fn diagnose_game_folder_conflict(config: Config) -> Reply<Option<GameFolderConflictInfo>> {
    reply(process::runtime_dir(&config.paths.larp_exe).map(|root| {
        diagnose_game_folder_conflict_for(&root, &config.paths.game_dir)
    }))
}

#[tauri::command]
pub fn auto_fix_game_folder_conflict(
    app: AppHandle,
    state: tauri::State<'_, crate::Launcher>,
    config: Config,
) -> Reply<AutoFixConflictReport> {
    reply(process::runtime_dir(&config.paths.larp_exe).and_then(|root| {
        let report = execute_game_folder_autofix_for(&state.base, &root, &config, None, true)?;
        if report.relaunch_required {
            app.exit(0);
        }
        Ok(report)
    }))
}

fn folder_to_open(config: &Config) -> Result<PathBuf> {
    let dir = mods_dir(config)?;
    if !dir.is_dir() {
        ensure_not_in_game_folder(&dir)?;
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
        snapshot_for(dir,native_mode(&config))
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
pub fn preview_mod_package(config: Config, source: PathBuf) -> Reply<ModPackagePreview> {
    reply((|| {
        let dir = mods_dir(&config)?;
        let root = dir.parent().context("Missing runtime root")?.to_owned();
        let native = native_mode(&config);
        let source_name = source
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("package")
            .to_owned();
        let ext = source
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();

        let mut items = Vec::new();
        let mut skipped = Vec::new();
        let mut deps = HashSet::new();
        let mut conflicts = Vec::new();

        if ext == "zip" {
            let file = fs::File::open(&source).with_context(|| format!("Opening {}", source.display()))?;
            let mut archive = ZipArchive::new(file).context("Reading mod .zip archive")?;
            for i in 0..archive.len() {
                let entry = archive.by_index(i)?;
                if entry.is_dir() {
                    continue;
                }
                let Some(rel) = sanitize_zip_rel(entry.name()) else {
                    skipped.push("Invalid archive path".into());
                    continue;
                };
                match classify_zip_entry(&root, native, &dir, &rel, &mut deps)? {
                    PlannedDest::Skip(reason) => skipped.push(reason),
                    PlannedDest::Write { dst, .. } => {
                        let exists = dst.exists();
                        let shown = display_target(&root, &dst);
                        if exists {
                            conflicts.push(shown.clone());
                        }
                        items.push(ModPreviewItem {
                            source: rel.display().to_string(),
                            destination: shown,
                            exists,
                            action: if exists { "replace" } else { "install" },
                        });
                    }
                    PlannedDest::MergeIni { file_name } => {
                        let root_dst = root.join(&file_name);
                        let exists = root_dst.is_file();
                        items.push(ModPreviewItem {
                            source: rel.display().to_string(),
                            destination: file_name,
                            exists,
                            action: if exists { "merge" } else { "install" },
                        });
                    }
                    PlannedDest::SeedViseIni => {
                        let exists = root.join("vise.ini").exists();
                        items.push(ModPreviewItem {
                            source: rel.display().to_string(),
                            destination: "vise.ini".into(),
                            exists,
                            action: if exists { "keep-existing" } else { "install" },
                        });
                    }
                    PlannedDest::RuntimeIni { file_name } => {
                        let exists = root.join(&file_name).exists();
                        if exists {
                            conflicts.push(file_name.clone());
                        }
                        items.push(ModPreviewItem {
                            source: rel.display().to_string(),
                            destination: file_name,
                            exists,
                            action: if exists { "replace" } else { "install" },
                        });
                    }
                }
            }
        } else {
            let file_name = source
                .file_name()
                .and_then(|s| s.to_str())
                .context("Invalid mod file name")?
                .to_owned();
            let dst = match ext.as_str() {
                "dll" => dir.join(&file_name),
                "asi" => {
                    if file_name.to_ascii_lowercase().starts_with("vise-") {
                        deps.insert("VISE Core (vise_core.dll + xinput1_4.dll)");
                        host_folder(&root, "plugins", native)?.join(&file_name)
                    } else {
                        deps.insert("ViceHook (mods/ViceHook.dll)");
                        dir.join(&file_name)
                    }
                }
                "lua" | "luau" => {
                    deps.insert("VISE Lua plugin (plugins/vise-luau.asi)");
                    host_folder(&root, "scripts", native)?.join(&file_name)
                }
                "dgtex" => {
                    deps.insert("VISE Textures plugin (plugins/vise-textures.asi)");
                    dir.join("textures").join(&file_name)
                }
                _ => bail!("Unsupported mod file type: .{ext} (supported: .dll, .asi, .zip, .lua, .luau, .dgtex)"),
            };
            let exists = dst.exists();
            let shown = display_target(&root, &dst);
            if exists {
                conflicts.push(shown.clone());
            }
            items.push(ModPreviewItem {
                source: file_name,
                destination: shown,
                exists,
                action: if exists { "replace" } else { "install" },
            });
        }

        let mut dependencies: Vec<String> = deps.into_iter().map(str::to_owned).collect();
        dependencies.sort();
        Ok(ModPackagePreview {
            source_name,
            target_mode: if native { "native" } else { "classic" },
            items,
            skipped,
            dependencies,
            conflicts,
        })
    })())
}

#[tauri::command]
pub fn install_mod_package(config: Config, source: PathBuf, overwrite: bool) -> Reply<InstallPackageReport> {
    reply((|| {
        let dir = mods_dir(&config)?;
        ensure_not_in_game_folder(&dir)?;
        let root = dir.parent().context("Missing runtime root")?.to_owned();
        fs::create_dir_all(&dir)?;
        let ext = source
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        let native = native_mode(&config);
        let mut skipped = Vec::new();
        let mut undo = UndoRecorder::new(&dir);
        let (installed_files, patched_asi) = if ext == "zip" {
            install_zip_archive(&root, native, &mut skipped, &dir, &source, overwrite, &mut undo)?
        } else {
            let (name, did_patch) = install_single_file_tracked(
                &root,
                native,
                &dir,
                &source,
                overwrite,
                Some(&mut undo),
            )?;
            (vec![name.clone()], if did_patch { vec![name] } else { Vec::new() })
        };
        let undo_id = undo.finalize()?;
        ensure_vodka_compat_junctions(&root);
        Ok(InstallPackageReport {
            installed_files,
            skipped,
            patched_asi,
            undo_id,
            list: snapshot_for(dir, native)?,
        })
    })())
}

#[tauri::command]
pub fn undo_mod_install(config: Config, undo_id: String) -> Reply<ModList> {
    reply((|| {
        let id = validate_receipt_id(&undo_id)?;
        let dir = mods_dir(&config)?;
        ensure_not_in_game_folder(&dir)?;
        let root = dir.parent().context("Missing runtime root")?.to_owned();
        let receipt_dir = dir.join(larp_modman::REMOVED_DIR).join(id);
        let manifest_path = receipt_dir.join("manifest.json");
        ensure_local_target(&root, &manifest_path)?;
        let raw = fs::read_to_string(&manifest_path)
            .with_context(|| format!("Reading undo receipt {id}"))?;
        let manifest: InstallUndoManifest =
            serde_json::from_str(&raw).context("Parsing undo manifest")?;

        for entry in manifest.entries.into_iter().rev() {
            let target = root.join(entry.target_rel.replace('\\', "/"));
            ensure_local_target(&root, &target)?;
            if let Some(backup_name) = entry.backup_name {
                let backup_file = receipt_dir.join(&backup_name);
                ensure!(backup_file.is_file(), "Backup file missing: {backup_name}");
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(&backup_file, &target)
                    .with_context(|| format!("Restoring {}", target.display()))?;
            } else if target.is_file() {
                fs::remove_file(&target)
                    .with_context(|| format!("Removing {}", target.display()))?;
            }
        }
        let _ = fs::remove_dir_all(&receipt_dir);
        snapshot_for(dir, native_mode(&config))
    })())
}

const DISABLED_PROXIES_DIR: &str = "disabled-proxies";

#[tauri::command]
pub fn disable_proxy_files(config: Config) -> Reply<ProxyActionReport> {
    reply((|| {
        let dir = mods_dir(&config)?;
        ensure_not_in_game_folder(&dir)?;
        let root = dir.parent().context("Missing runtime root")?.to_owned();
        fs::create_dir_all(&dir)?;

        let undo_id = new_receipt_id("proxy");
        let store = dir.join(DISABLED_PROXIES_DIR).join(&undo_id);
        let mut entries = Vec::new();
        let mut moved = Vec::new();

        for folder in ["", "native", "mods", "native/mods"] {
            let dir_path = if folder.is_empty() { root.clone() } else { root.join(folder) };
            for name in CONFLICTING_GRAPHICS_MODS {
                if name.eq_ignore_ascii_case(crate::viethoa::DLL_NAME)
                    || crate::optiscaler_xefg::is_managed_proxy(&dir_path, name)
                {
                    continue;
                }
                let rel = if folder.is_empty() {
                    PathBuf::from(name)
                } else {
                    Path::new(folder).join(name)
                };
                let src = root.join(&rel);
                if !src.is_file() {
                    continue;
                }
                ensure_local_target(&root, &src)?;
                fs::create_dir_all(&store)?;
                let stored_name = format!("{}_{name}", entries.len());
                let dst = store.join(&stored_name);
                fs::rename(&src, &dst)
                    .or_else(|_| {
                        fs::copy(&src, &dst)?;
                        fs::remove_file(&src)
                    })
                    .with_context(|| format!("Disabling proxy {}", rel.display()))?;
                let rel_str = rel.display().to_string().replace('\\', "/");
                moved.push(rel_str.clone());
                entries.push(ProxyBackupEntry {
                    original_rel: rel_str,
                    stored_name,
                });
            }
        }

        if !entries.is_empty() {
            let manifest = ProxyUndoManifest { entries };
            fs::write(
                store.join("manifest.json"),
                serde_json::to_vec_pretty(&manifest).context("Encoding proxy manifest")?,
            )?;
        }

        Ok(ProxyActionReport {
            undo_id,
            moved,
            list: snapshot_for(dir, native_mode(&config))?,
        })
    })())
}

#[tauri::command]
pub fn restore_proxy_files(config: Config, undo_id: String) -> Reply<ProxyActionReport> {
    reply((|| {
        let id = validate_receipt_id(&undo_id)?;
        let dir = mods_dir(&config)?;
        ensure_not_in_game_folder(&dir)?;
        let root = dir.parent().context("Missing runtime root")?.to_owned();
        let store = dir.join(DISABLED_PROXIES_DIR).join(id);
        let manifest_path = store.join("manifest.json");
        ensure_local_target(&root, &manifest_path)?;
        let raw = fs::read_to_string(&manifest_path)
            .with_context(|| format!("Reading proxy backup {id}"))?;
        let manifest: ProxyUndoManifest =
            serde_json::from_str(&raw).context("Parsing proxy manifest")?;

        let mut moved = Vec::new();
        for entry in manifest.entries {
            let src = store.join(&entry.stored_name);
            let dst = root.join(entry.original_rel.replace('\\', "/"));
            ensure_local_target(&root, &dst)?;
            ensure!(
                !dst.exists(),
                "Cannot restore {}: a different file already exists there",
                entry.original_rel
            );
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(&src, &dst)
                .or_else(|_| {
                    fs::copy(&src, &dst)?;
                    fs::remove_file(&src)
                })
                .with_context(|| format!("Restoring proxy {}", entry.original_rel))?;
            moved.push(entry.original_rel);
        }
        let _ = fs::remove_dir_all(&store);
        Ok(ProxyActionReport {
            undo_id: id.to_owned(),
            moved,
            list: snapshot_for(dir, native_mode(&config))?,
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
pub fn open_mods_folder(config: Config, category: Option<String>) -> Reply<()> {
    reply((|| {
        let dir = if let Some(sub) = category {
            ensure!(matches!(sub.as_str(), "plugins" | "scripts" | "profiles"), "Unknown mod folder");
            let root = process::runtime_dir(&config.paths.larp_exe)?;
            let path = host_folder(&root, &sub, native_mode(&config))?;
            ensure_local_target(&root, &path)?;
            ensure_not_in_game_folder(&path)?;
            fs::create_dir_all(&path)?;
            path
        } else {
            folder_to_open(&config)?
        };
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

#[tauri::command]
pub fn open_install_folder(config: Config) -> Reply<()> {
    reply((|| {
        let root = process::runtime_dir(&config.paths.larp_exe)?;
        ensure!(root.is_dir(), "Install folder does not exist: {}", root.display());
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(root)
            .spawn()
            .context("Opening the install folder")?;
        Ok(())
    })())
}

#[tauri::command]
pub fn open_windows_security() -> Reply<()> {
    reply((|| {
        #[cfg(windows)]
        {
            process::command("cmd.exe")
                .args(["/C", "start", "", "windowsdefender://threatsettings"])
                .spawn()
                .context("Opening Windows Security")?;
            Ok(())
        }
        #[cfg(not(windows))]
        {
            bail!("Windows Security is only available on Windows")
        }
    })())
}

fn try_local_mod_core_repair(root: &Path, dir: &Path, native: bool) -> Result<Vec<String>> {
    let mut restored = Vec::new();
    let before = snapshot_for(dir.to_path_buf(), native)?;
    for missing in &before.mod_core_missing {
        let Some(src) = has_local_mirror_source(root, dir, missing) else {
            continue;
        };
        let norm = missing.replace('\\', "/");
        let dst = root.join(&norm);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&src, &dst)
            .with_context(|| format!("Restoring {} from {}", dst.display(), src.display()))?;
        if dst.is_file() {
            restored.push(missing.clone());
        }
    }
    ensure_vodka_compat_junctions(root);
    Ok(restored)
}

#[tauri::command(async)]
pub fn repair_mod_core(
    app: AppHandle,
    config: Config,
    download_if_missing: bool,
) -> Reply<ModCoreRepairReport> {
    reply((|| {
        let dir = mods_dir(&config)?;
        ensure_not_in_game_folder(&dir)?;
        let root = dir.parent().context("Missing runtime root")?.to_owned();
        let native = native_mode(&config);
        fs::create_dir_all(&dir)?;

        let mut restored = try_local_mod_core_repair(&root, &dir, native)?;
        let mut after = snapshot_for(dir.clone(), native)?;
        let mut downloaded = false;

        if !after.mod_core_missing.is_empty() && download_if_missing {
            let fetched = crate::updater::restore_missing_mod_core(
                &app,
                &root,
                &after.mod_core_missing,
            )?;
            if !fetched.is_empty() {
                downloaded = true;
                restored.extend(fetched);
            }
            ensure_vodka_compat_junctions(&root);
            after = snapshot_for(dir.clone(), native)?;
        }

        let still_missing = after.mod_core_missing.clone();
        Ok(ModCoreRepairReport {
            restored,
            still_missing,
            downloaded,
            list: after,
        })
    })())
}

/// Runs one change on the mods folder, never two at once.
fn exclusive<T>(
    config: &Config,
    operation: impl FnOnce(&Path) -> Result<T>,
) -> Result<(T, PathBuf)> {
    let _held = match CHANGES.try_lock() {
        Ok(held) => held,
        Err(TryLockError::Poisoned(held)) => held.into_inner(),
        Err(TryLockError::WouldBlock) => bail!("Another change to the mods is still running"),
    };
    let dir = mods_dir(config)?;
    let done = operation(&dir)?;
    Ok((done, dir))
}

#[tauri::command(async)]
pub fn install_mods(
    config: Config,
    sources: Vec<PathBuf>,
    overwrite: bool,
) -> Reply<InstallReport> {
    reply((|| {
        let native = native_mode(&config);
        let (outcome, dir) = exclusive(&config, |dir| install::install(dir, &sources, overwrite))?;
        Ok(InstallReport {
            list: snapshot_for(dir, native)?,
            installed: outcome.installed,
            conflicts: outcome.conflicts,
            notes: outcome.notes,
        })
    })())
}

#[tauri::command]
pub fn set_mod_profile(config: Config, id: String, enabled: bool) -> Reply<ModList> {
    reply((|| {
        let native = native_mode(&config);
        let ((), dir) = exclusive(&config, |dir| compat::toggle(dir, &id, enabled))?;
        snapshot_for(dir, native)
    })())
}

#[tauri::command(async)]
pub fn manage_library(
    state: tauri::State<'_, crate::Launcher>,
    config: Config,
    op: String,
    id: String,
    value: String,
    sources: Vec<PathBuf>,
    overwrite: bool,
) -> Reply<InstallReport> {
    reply((|| {
        let _operation = state
            .operations
            .try_lock()
            .map_err(|_| anyhow::anyhow!("Another launcher operation is in progress"))?;
        ensure!(
            !state.runner.busy() && !crate::native::running(),
            "Close the game before changing mods"
        );
        let native = native_mode(&config);
        let (out, dir) = exclusive(&config, |dir| {
            install::check_writable(dir)?;
            let root = dir.parent().context("No installation")?;
            library::recover(root)?;
            if op == "add" {
                library::add(root, &sources, overwrite, None)
            } else {
                Ok(install::Outcome {
                    notes: library::action(root, &op, &id, &value)?,
                    ..Default::default()
                })
            }
        })?;
        Ok(InstallReport {
            list: snapshot_for(dir, native)?,
            installed: out.installed,
            conflicts: out.conflicts,
            notes: out.notes,
        })
    })())
}

#[tauri::command(async)]
pub fn read_mod_settings(config: Config, id: String) -> Reply<Vec<library::IniFile>> {
    reply(
        exclusive(&config, |dir| {
            library::read_settings(dir.parent().context("No installation")?, &id)
        })
        .map(|(files, _)| files),
    )
}

#[tauri::command(async)]
pub fn preview_mods(config: Config, sources: Vec<PathBuf>) -> Reply<library::Preview> {
    reply(
        exclusive(&config, |dir| {
            install::check_writable(dir)?;
            library::preview(dir.parent().context("No installation")?, &sources)
        })
        .map(|(preview, _)| preview),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    pub(crate) fn turn() -> MutexGuard<'static, ()> {
        static TEST_TURN: Mutex<()> = Mutex::new(());
        TEST_TURN
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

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
    fn rc1_independent_native_host_keeps_root_plugins() {
        let tmp=tempfile::tempdir().unwrap();
        let root=tmp.path();
        let (mut cfg,_)=setup(root);
        cfg.launch.engine=crate::config::ENGINE_NATIVE.into();
        cfg.launch.core_lock=false;
        for f in ["plugins","native/plugins","native/scripts","scripts"] {fs::create_dir_all(root.join(f)).unwrap();}
        fs::write(root.join("plugins/Demo.asi"),b"keep").unwrap();
        let zip=root.join("demo.zip");
        let mut z=zip::ZipWriter::new(fs::File::create(&zip).unwrap());
        for f in ["box/native/plugins/Demo.asi","box/scripts/test.luau","install.bat"]{
            z.start_file(f,zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"test").unwrap();
        }
        z.finish().unwrap();
        let report=install_mod_package(cfg,zip,false).unwrap();
        assert_eq!(report.skipped.len(),1);
        assert_eq!(fs::read(root.join("plugins/Demo.asi")).unwrap(),b"keep");
        assert_eq!(fs::read(root.join("native/plugins/Demo.asi")).unwrap(),b"test");
        assert!(root.join("native/scripts/test.luau").is_file());
        assert!(!root.join("scripts/test.luau").exists());
        assert_eq!(report.list.scripts_count,1);
    }

    #[test]
    fn rc1_host_custom_path_and_replacement() {
        let tmp=tempfile::tempdir().unwrap();
        let root=tmp.path();
        fs::create_dir_all(root.join("native")).unwrap();
        fs::write(root.join("native/vise.ini"),"plugins_dir = 'custom/addons'").unwrap();
        let dir=host_folder(root,"plugins",true).unwrap();
        assert_eq!(dir,root.join("native/custom/addons"));
        let dst=dir.join("demo.asi");
        assert!(write_host_file(root,&dst,b"old",false).unwrap());
        assert!(!write_host_file(root,&dst,b"new",false).unwrap());
        assert!(write_host_file(root,&dst,b"new",true).unwrap());
        assert_eq!(fs::read(&dst).unwrap(),b"new");
        assert_eq!(fs::read_dir(root.join("mods/removed")).unwrap().count(),1);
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

    #[test]
    fn reports_exact_missing_mod_core_files_and_distinguishes_disabled_vicehook() {
        let root = tempfile::tempdir().unwrap();
        let (config, _) = setup(root.path());
        for rel in VISE_CORE_FILES {
            let p = root.path().join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, b"ok").unwrap();
        }
        let mods = root.path().join("mods");
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join("ViceHook.dll"), b"vh").unwrap();

        let healthy = list_mods(config.clone()).unwrap();
        assert!(healthy.vise_ready);
        assert!(healthy.vice_hook_ready);
        assert!(!healthy.vice_hook_disabled);
        assert!(healthy.mod_core_missing.is_empty());

        // Simulate Windows Defender removing xinput1_4.dll while native mirror survives.
        fs::create_dir_all(root.path().join("native")).unwrap();
        fs::write(root.path().join("native/xinput1_4.dll"), b"mirror").unwrap();
        fs::write(root.path().join("native/vise_core.dll"), b"mirror").unwrap();
        fs::remove_file(root.path().join("xinput1_4.dll")).unwrap();

        let missing = list_mods(config.clone()).unwrap();
        assert!(!missing.vise_ready);
        assert_eq!(missing.vise_missing, vec!["xinput1_4.dll".to_owned()]);
        assert_eq!(missing.mod_core_missing, vec!["xinput1_4.dll".to_owned()]);
        assert!(missing.can_self_repair_mod_core);

        // Local mirror repair restores xinput1_4.dll cleanly.
        let restored = try_local_mod_core_repair(root.path(), &mods, false).unwrap();
        assert_eq!(restored, vec!["xinput1_4.dll".to_owned()]);
        assert!(root.path().join("xinput1_4.dll").is_file());

        // Disabling ViceHook.dll marks vice_hook_disabled=true, NOT missing.
        set_mod_enabled(config.clone(), "ViceHook.dll".into(), false).unwrap();
        let disabled = list_mods(config.clone()).unwrap();
        assert!(!disabled.vice_hook_ready);
        assert!(disabled.vice_hook_disabled);
        assert!(disabled.vice_hook_missing.is_empty());
        assert!(disabled.mod_core_missing.is_empty());
    }

    #[test]
    fn zip_mod_installer_handles_nested_wrapper_plugins_and_scripts() {
        let root = tempfile::tempdir().unwrap();
        let (config, _) = setup(root.path());
        let zip_path = root.path().join("ExtendedShops-1.3.2.zip");
        {
            let f = fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("ExtendedShops-1.3.2/ExtendedShops-Setup.exe", opts).unwrap();
            zw.write_all(b"MZinstaller").unwrap();
            zw.start_file("ExtendedShops-1.3.2/bin/plugins/ExtendedShops.asi", opts).unwrap();
            zw.write_all(b"MZplugin").unwrap();
            zw.start_file("ExtendedShops-1.3.2/bin/plugins/ExtendedShops/logo.png", opts).unwrap();
            zw.write_all(b"PNG").unwrap();
            zw.start_file("ExtendedShops-1.3.2/bin/scripts/ExtendedShops_pause.luau", opts).unwrap();
            zw.write_all(b"print('shop')").unwrap();
            zw.start_file("ExtendedShops-1.3.2/tools/convert.py", opts).unwrap();
            zw.write_all(b"# skip").unwrap();
            zw.finish().unwrap();
        }
        let report = install_mod_package(config, zip_path, true).unwrap();
        assert!(root.path().join("plugins/ExtendedShops.asi").is_file());
        assert!(root.path().join("plugins/ExtendedShops/logo.png").is_file());
        assert!(root.path().join("scripts/ExtendedShops_pause.luau").is_file());
        assert!(!root.path().join("mods/ExtendedShops-Setup.exe").exists());
        assert!(!root.path().join("tools").exists());
        assert_eq!(report.installed_files.len(), 3);
    }

    #[test]
    fn zip_mod_installer_places_visf_mods_ini_at_root_and_native_mirror() {
        let root = tempfile::tempdir().unwrap();
        let (config, _) = setup(root.path());
        fs::create_dir_all(root.path().join("native")).unwrap();
        fs::write(root.path().join("mods.ini"), "; existing\r\ncustom.flag = 1\r\n").unwrap();

        let zip_path = root.path().join("VISF-VISE-Port-1.2.6.zip");
        {
            let f = fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("mods.ini", opts).unwrap();
            zw.write_all(b"custom.flag = 99\nintimacy.enabled = 1\nintimacy.pester_photos = 1\n")
                .unwrap();
            zw.start_file("mods/visf.dll", opts).unwrap();
            zw.write_all(b"MZvisf").unwrap();
            zw.start_file("mods/intimacy/packs/car_front/pack.json", opts).unwrap();
            zw.write_all(b"{}").unwrap();
            zw.start_file("mods/intimacy/packs/car_front/01.panim", opts).unwrap();
            zw.write_all(b"PANIM").unwrap();
            zw.finish().unwrap();
        }

        let _report = install_mod_package(config, zip_path, true).unwrap();
        let root_ini = fs::read_to_string(root.path().join("mods.ini")).unwrap();
        let native_ini = fs::read_to_string(root.path().join("native/mods.ini")).unwrap();
        assert_eq!(root_ini, native_ini);
        assert!(root_ini.contains("custom.flag = 1"));
        assert!(!root_ini.contains("custom.flag = 99"));
        assert!(root_ini.contains("intimacy.enabled = 1"));
        assert!(root_ini.contains("intimacy.pester_photos = 1"));
        assert!(!root.path().join("mods/mods.ini").exists());
        assert!(root.path().join("mods/visf.dll").is_file());
        assert!(root.path().join("mods/intimacy/packs/car_front/01.panim").is_file());
    }

    #[test]
    fn rc1_list_mods_preserves_custom_native_mods_ini() {
        let root = tempfile::tempdir().unwrap();
        let (config, _) = setup(root.path());
        fs::create_dir_all(root.path().join("native")).unwrap();
        fs::write(root.path().join("mods.ini"), "flag = root\n").unwrap();
        fs::write(root.path().join("native/mods.ini"), "flag = native-custom\n").unwrap();

        let _ = list_mods(config).unwrap();
        assert_eq!(
            fs::read_to_string(root.path().join("native/mods.ini")).unwrap(),
            "flag = native-custom\n"
        );
    }

    #[test]
    fn rc1_zip_plugins_asi_gets_size_of_image_patched_and_can_undo() {
        let root = tempfile::tempdir().unwrap();
        let (mut config, _) = setup(root.path());
        config.launch.engine = crate::config::ENGINE_NATIVE.into();
        config.launch.core_lock = false;
        fs::create_dir_all(root.path().join("native/plugins")).unwrap();
        fs::write(root.path().join("native/plugins/Strict.asi"), b"old-asi").unwrap();

        let mut pe = b"MZ".to_vec();
        pe.extend_from_slice(&[0xD4, 0x83, 0xF7, 0x6A]);
        pe.extend_from_slice(&[0x3D, 0x00, 0xD0, 0x06, 0x0B, 0x75, 0x10, 0x90]);

        let zip_path = root.path().join("PluginPack.zip");
        {
            let mut zw = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("pack/native/plugins/Strict.asi", opts).unwrap();
            zw.write_all(&pe).unwrap();
            zw.start_file("pack/native/scripts/new_mod.luau", opts).unwrap();
            zw.write_all(b"print(1)").unwrap();
            zw.finish().unwrap();
        }

        let preview = preview_mod_package(config.clone(), zip_path.clone()).unwrap();
        assert_eq!(preview.target_mode, "native");
        assert_eq!(preview.conflicts.len(), 1);
        assert!(preview.dependencies.iter().any(|d| d.contains("VISE")));

        let report = install_mod_package(config.clone(), zip_path, true).unwrap();
        assert_eq!(report.patched_asi.len(), 1);
        let patched_bytes = fs::read(root.path().join("native/plugins/Strict.asi")).unwrap();
        assert_eq!(patched_bytes[11], 0x72);
        assert!(root.path().join("native/scripts/new_mod.luau").is_file());

        let undo_id = report.undo_id.expect("undo receipt must exist");
        undo_mod_install(config, undo_id).unwrap();
        assert_eq!(fs::read(root.path().join("native/plugins/Strict.asi")).unwrap(), b"old-asi");
        assert!(!root.path().join("native/scripts/new_mod.luau").exists());
    }

    #[test]
    fn rc1_disable_and_restore_proxies_across_all_four_dirs_preserves_viethoa() {
        let root = tempfile::tempdir().unwrap();
        let (config, _) = setup(root.path());
        for dir in ["", "native", "mods", "native/mods"] {
            let p = if dir.is_empty() { root.path().to_path_buf() } else { root.path().join(dir) };
            fs::create_dir_all(&p).unwrap();
        }
        fs::write(root.path().join("dxgi.dll"), b"root-dxgi").unwrap();
        fs::write(root.path().join("native/d3d12.dll"), b"native-d3d12").unwrap();
        fs::write(root.path().join("mods/sl.interposer.dll"), b"mods-sl").unwrap();
        fs::write(root.path().join("native/mods/nvngx_dlss.dll"), b"nmods-dlss").unwrap();
        fs::write(root.path().join("mods").join(crate::viethoa::DLL_NAME), b"vh").unwrap();

        let off = disable_proxy_files(config.clone()).unwrap();
        assert_eq!(off.moved.len(), 4);
        assert!(off.list.proxy_locations.is_empty());
        assert!(root.path().join("mods").join(crate::viethoa::DLL_NAME).is_file());

        let restored = restore_proxy_files(config, off.undo_id).unwrap();
        assert_eq!(restored.moved.len(), 4);
        assert_eq!(fs::read(root.path().join("dxgi.dll")).unwrap(), b"root-dxgi");
        assert_eq!(fs::read(root.path().join("native/d3d12.dll")).unwrap(), b"native-d3d12");
        assert_eq!(fs::read(root.path().join("mods/sl.interposer.dll")).unwrap(), b"mods-sl");
        assert_eq!(fs::read(root.path().join("native/mods/nvngx_dlss.dll")).unwrap(), b"nmods-dlss");
    }

    #[test]
    fn managed_optiscaler_dxgi_is_excluded_from_proxy_conflicts_and_disable() {
        let root = tempfile::tempdir().unwrap();
        let (config, _) = setup(root.path());
        let native_dir = root.path().join("native");
        let opti_dir = native_dir.join(crate::optiscaler_xefg::OPTI_FOLDER);
        fs::create_dir_all(&opti_dir).unwrap();
        fs::create_dir_all(root.path().join("mods")).unwrap();
        fs::write(native_dir.join("dxgi.dll"), b"managed-optiscaler").unwrap();
        fs::write(
            opti_dir.join(crate::optiscaler_xefg::MARKER_NAME),
            format!("{}\r\ndxgi.dll\r\n", crate::optiscaler_xefg::MARKER_HEADER),
        )
        .unwrap();
        fs::write(root.path().join("mods/dxgi.dll"), b"foreign-proxy").unwrap();

        let listed = snapshot_for(root.path().join("mods"), true).unwrap();
        assert_eq!(listed.proxy_locations, vec!["mods\\dxgi.dll".to_owned()]);

        let off = disable_proxy_files(config).unwrap();
        assert_eq!(off.moved, vec!["mods/dxgi.dll".to_owned()]);
        assert_eq!(fs::read(native_dir.join("dxgi.dll")).unwrap(), b"managed-optiscaler");
        assert!(!root.path().join("mods/dxgi.dll").exists());
    }

    #[test]
    fn rc1_only_builtin_localization_checks_native_plugins() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("mods")).unwrap();
        fs::write(root.path().join("mods").join(crate::viethoa::DLL_NAME), b"vh").unwrap();
        assert!(only_builtin_localization_mods(root.path()));

        fs::create_dir_all(root.path().join("native/plugins")).unwrap();
        fs::write(root.path().join("native/plugins/Extra.asi"), b"asi").unwrap();
        assert!(!only_builtin_localization_mods(root.path()));
    }

    fn make_whole_game_dir(dir: &Path) {
        fs::create_dir_all(dir.join("data/ttdb/graphics")).unwrap();
        fs::write(dir.join(larp_modman::GAME_EXE), b"GAME").unwrap();
        fs::write(dir.join("appdata0.rpf"), b"RPF").unwrap();
        fs::write(dir.join("data/ttdb/graphics/ttdb_graphics.ttpf"), b"TTPF").unwrap();
    }

    #[test]
    fn autofix_case1_isolates_stray_exe_and_refuses_whole_game_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let parent = tmp.path().join("stray-parent");
        let rt = parent.join("rs-studio-win64");
        fs::create_dir_all(&rt).unwrap();
        fs::write(parent.join(larp_modman::GAME_EXE), b"STRAY").unwrap();
        let mut cfg = Config::initial(&rt);
        cfg.paths.larp_exe = rt.join("rinphetamin.exe");
        cfg.paths.game_dir = tmp.path().join("real-game");

        let diag = diagnose_game_folder_conflict_for(&rt, &cfg.paths.game_dir).unwrap();
        assert_eq!(diag.kind, GameFolderConflictKind::StrayExeInAncestor);
        let report = execute_game_folder_autofix_for(&rt, &rt, &cfg, None, false).unwrap();
        assert!(!report.relaunch_required);
        assert!(!parent.join(larp_modman::GAME_EXE).exists());
        let iso = report.isolated_file.unwrap();
        assert!(iso.is_file());
        assert!(iso.parent().unwrap().join("undo.json").is_file());
        assert!(diagnose_game_folder_conflict_for(&rt, &cfg.paths.game_dir).is_none());
    }

    #[test]
    fn autofix_partial_game_dir_never_isolates_exe() {
        let tmp = tempfile::tempdir().unwrap();
        let partial = tmp.path().join("PartialGTA6");
        let rt = partial.join("rs-studio-win64");
        fs::create_dir_all(&rt).unwrap();
        fs::write(partial.join(larp_modman::GAME_EXE), b"GAME").unwrap();
        fs::write(partial.join("appdata0.rpf"), b"RPF").unwrap(); // missing ttdb_graphics.ttpf
        let mut cfg = Config::initial(&rt);
        cfg.paths.larp_exe = rt.join("rinphetamin.exe");
        cfg.paths.game_dir = tmp.path().join("other-game");

        let diag = diagnose_game_folder_conflict_for(&rt, &cfg.paths.game_dir).unwrap();
        assert_eq!(diag.kind, GameFolderConflictKind::LauncherInsideGameFolder);
        assert!(partial.join(larp_modman::GAME_EXE).is_file());
    }

    #[test]
    fn autofix_case2_copies_nested_launcher_outside_whole_game_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("GTA6");
        make_whole_game_dir(&game);
        let rt = game.join("rs-studio-win64");
        let target = tmp.path().join("CleanRS");
        fs::create_dir_all(rt.join("mods")).unwrap();
        fs::write(rt.join("rinphetamin.exe"), b"CORE").unwrap();
        fs::write(rt.join("mods/Custom.dll"), b"MOD").unwrap();
        let mut cfg = Config::initial(&rt);
        cfg.paths.larp_exe = rt.join("rinphetamin.exe");
        cfg.paths.data_dir = rt.join("data");
        cfg.paths.game_dir = game.clone();
        cfg.save(&rt).unwrap();

        let diag = diagnose_game_folder_conflict_for(&rt, &cfg.paths.game_dir).unwrap();
        assert_eq!(diag.kind, GameFolderConflictKind::LauncherInsideGameFolder);
        let report = execute_game_folder_autofix_for(&rt, &rt, &cfg, Some(&target), false).unwrap();
        assert!(report.relaunch_required);
        assert!(target.join("rinphetamin.exe").is_file());
        assert!(target.join("mods/Custom.dll").is_file());
        assert!(game.join(larp_modman::GAME_EXE).is_file());
        let saved = Config::load(&target).unwrap();
        assert_eq!(saved.paths.larp_exe, target.join("rinphetamin.exe"));
        assert_eq!(saved.paths.data_dir, target.join("data"));
        assert_eq!(saved.paths.game_dir, game);
    }

    #[test]
    fn autofix_case3_mixed_root_copies_only_rs_whitelist_and_preserves_game_data() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("GTA6");
        make_whole_game_dir(&game);
        let target = tmp.path().join("CleanRS");
        fs::create_dir_all(game.join("mods")).unwrap();
        fs::create_dir_all(game.join("data/7952987A/saves")).unwrap();
        fs::write(game.join("rinphetamin.exe"), b"CORE").unwrap();
        fs::write(game.join("mods/MyMod.dll"), b"MOD").unwrap();
        fs::write(game.join("data/7952987A/saves/s1.bin"), b"SAVE").unwrap();
        let mut cfg = Config::initial(&game);
        cfg.paths.larp_exe = game.join("rinphetamin.exe");
        cfg.paths.data_dir = game.join("data");
        cfg.paths.game_dir = game.clone();
        cfg.save(&game).unwrap();

        let diag = diagnose_game_folder_conflict_for(&game, &cfg.paths.game_dir).unwrap();
        assert_eq!(diag.kind, GameFolderConflictKind::LauncherMixedInGameRoot);
        let report = execute_game_folder_autofix_for(&game, &game, &cfg, Some(&target), false).unwrap();
        assert!(report.relaunch_required);
        assert!(target.join("rinphetamin.exe").is_file());
        assert!(target.join("mods/MyMod.dll").is_file());
        assert!(target.join("data/7952987A/saves/s1.bin").is_file());
        assert!(!target.join(larp_modman::GAME_EXE).exists());
        assert!(!target.join("appdata0.rpf").exists());
        assert!(!target.join("data/ttdb").exists());
        assert!(game.join(larp_modman::GAME_EXE).is_file());
        assert!(game.join("data/ttdb/graphics/ttdb_graphics.ttpf").is_file());
    }
}
