use std::{
    env, fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::{bindings, config::Config, pcsetup::{GameFolder, game_folder}};

const DEFAULT_TITLE: &str = "7952987A";

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VodkaImportOptions {
    pub saves: bool,
    pub settings: bool,
    pub bindings: bool,
    pub launcher_options: bool,
    #[serde(default)]
    pub mods: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VodkaProfilePreview {
    pub found: bool,
    pub auto_detected: bool,
    pub source_dir: PathBuf,
    pub data_dir: PathBuf,
    pub same_as_current: bool,
    pub save_slots: usize,
    pub save_files: usize,
    pub save_bytes: u64,
    pub has_settings_ini: bool,
    pub has_bindings_ini: bool,
    pub bindings_path: Option<PathBuf>,
    pub has_launcher_config: bool,
    pub detected_game_dir: Option<String>,
    pub detected_cache_dir: Option<String>,
    pub detected_options_summary: String,
    pub mods_count: usize,
    pub runtime_dir: Option<PathBuf>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VodkaImportReport {
    pub files_copied: u64,
    pub backup_path: PathBuf,
    pub imported_sections: Vec<String>,
    pub config: Config,
}

/// Default `%APPDATA%\app.skuza.vodka` / VODKA Continued profile folder candidates.
pub fn default_vodka_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(appdata) = env::var_os("APPDATA").map(PathBuf::from) {
        candidates.push(appdata.join("app.skuza.vodka"));
        candidates.push(appdata.join("app.vodka.continued"));
        candidates.push(appdata.join("vodka-continued"));
    }
    candidates.push(PathBuf::from("F:/UserData/vodka-launcher"));
    if let Some(found) = candidates.iter().find(|p| p.is_dir()) {
        return Some(found.clone());
    }
    candidates.into_iter().next()
}

/// Leniently extracted path hints from an external port's `launcher-config.json`.
/// Succeeds even when unrelated fields differ from R&S Studio's `Config` schema.
#[derive(Clone, Debug, Default)]
struct ExternalConfigHints {
    game_dir: Option<PathBuf>,
    larp_exe: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    cache_dir: Option<PathBuf>,
    bindings: Option<PathBuf>,
    mods_dir: Option<PathBuf>,
}

impl ExternalConfigHints {
    fn from_json_bytes(bytes: &[u8]) -> Option<Self> {
        let val: serde_json::Value = serde_json::from_slice(bytes).ok()?;
        let paths = val.get("paths")?.as_object()?;
        let get_path = |keys: &[&str]| -> Option<PathBuf> {
            for k in keys {
                if let Some(s) = paths.get(*k).and_then(|v| v.as_str()) {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        return Some(PathBuf::from(trimmed));
                    }
                }
            }
            None
        };
        Some(Self {
            game_dir: get_path(&["gameDir", "game_dir"]),
            larp_exe: get_path(&["larpExe", "larp_exe", "coreExe", "core_exe"]),
            data_dir: get_path(&["dataDir", "data_dir"]),
            cache_dir: get_path(&["cacheDir", "cache_dir"]),
            bindings: get_path(&["bindings"]),
            mods_dir: get_path(&["modsDir", "mods_dir"]),
        })
    }
}

fn canonical_or_owned(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

/// Resolves the external port's profile root, `data` folder, optional strict `Config`,
/// and lenient `ExternalConfigHints` (never losing `larpExe` / `modsDir` on schema mismatch).
fn resolve_vodka_layout(input: &Path) -> (PathBuf, PathBuf, Option<Config>, ExternalConfigHints) {
    let cfg_path = input.join("launcher-config.json");
    let raw_bytes = fs::read(&cfg_path).ok();
    let loaded_cfg = raw_bytes
        .as_deref()
        .and_then(|bytes| serde_json::from_slice::<Config>(bytes).ok());
    let hints = raw_bytes
        .as_deref()
        .and_then(ExternalConfigHints::from_json_bytes)
        .unwrap_or_default();

    let data_dir = if let Some(ref d) = hints.data_dir && d.is_dir() {
        d.clone()
    } else if let Some(ref cfg) = loaded_cfg
        && !cfg.paths.data_dir.as_os_str().is_empty()
        && cfg.paths.data_dir.is_dir()
    {
        cfg.paths.data_dir.clone()
    } else if input.join("data").is_dir() {
        input.join("data")
    } else if input.join(DEFAULT_TITLE).is_dir() {
        input.to_owned()
    } else {
        input.join("data")
    };

    (input.to_owned(), data_dir, loaded_cfg, hints)
}

fn title_dirs(data_dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(data_dir) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|ft| ft.is_dir()) {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !name.starts_with("backup-") && !name.starts_with("saves-backup-") {
                    names.push(name);
                }
            }
        }
    }
    if names.is_empty() && data_dir.join(DEFAULT_TITLE).is_dir() {
        names.push(DEFAULT_TITLE.to_owned());
    }
    names.sort();
    names
}

fn count_tree_stats(dir: &Path) -> (usize, usize, u64) {
    let mut slots = 0usize;
    let mut files = 0usize;
    let mut bytes = 0u64;
    let Ok(entries) = fs::read_dir(dir) else {
        return (0, 0, 0);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("SARC") {
            slots += 1;
        }
        let path = entry.path();
        if entry.file_type().is_ok_and(|ft| ft.is_dir()) {
            let (s, f, b) = count_tree_stats(&path);
            slots += s;
            files += f;
            bytes += b;
        } else if let Ok(meta) = entry.metadata() {
            files += 1;
            bytes += meta.len();
        }
    }
    (slots, files, bytes)
}

fn locate_bindings_ini(
    source_dir: &Path,
    data_dir: &Path,
    vodka_cfg: Option<&Config>,
    hints: &ExternalConfigHints,
) -> Option<PathBuf> {
    if let Some(ref b) = hints.bindings && b.is_file() {
        return Some(b.clone());
    }
    if let Some(ref g) = hints.game_dir {
        let in_game = g.join("bindings.ini");
        if in_game.is_file() {
            return Some(in_game);
        }
    }
    if let Some(cfg) = vodka_cfg {
        if !cfg.paths.bindings.as_os_str().is_empty() && cfg.paths.bindings.is_file() {
            return Some(cfg.paths.bindings.clone());
        }
        if !cfg.paths.game_dir.as_os_str().is_empty() {
            let in_game = cfg.paths.game_dir.join("bindings.ini");
            if in_game.is_file() {
                return Some(in_game);
            }
        }
    }
    for candidate in [source_dir.join("bindings.ini"), data_dir.join("bindings.ini")] {
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn summarize_launch_options(cfg: &Config) -> String {
    let l = &cfg.launch;
    let mut parts = Vec::new();
    parts.push(if l.console == "series-x" {
        "Series X".to_owned()
    } else {
        "Series S".to_owned()
    });
    if l.resolution != "default" && !l.resolution.is_empty() {
        parts.push(l.resolution.clone());
    }
    if l.ultrawide {
        parts.push("Ultrawide".to_owned());
    }
    if let Some(mb) = l.mip_bias {
        parts.push(format!("Mip Bias {mb:.1}"));
    }
    if let Some(km) = l.kept_mips_mb {
        parts.push(format!("Mip Cache {km} MB"));
    }
    parts.push(format!("{} workers", l.subrender_workers));
    parts.join(" · ")
}


/// Default LMB (`larp-more-better`) profile/install folder candidates.
pub fn default_lmb_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(appdata) = env::var_os("APPDATA").map(PathBuf::from) {
        candidates.push(appdata.join("larp-more-better"));
        candidates.push(appdata.join("lmb"));
    }
    if let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        candidates.push(local.join("larp-more-better"));
    }
    if let Some(home) = env::var_os("USERPROFILE").map(PathBuf::from) {
        candidates.push(home.join("Downloads").join("larp-more-better"));
        candidates.push(home.join("Downloads").join("Compressed").join("larp-more-better"));
    }
    if let Some(found) = candidates.iter().find(|p| {
        p.join("launcher-config.json").is_file()
            || p.join("data").is_dir()
            || p.join("mods").is_dir()
    }) {
        return Some(found.clone());
    }
    if let Some(found) = candidates.iter().find(|p| p.is_dir()) {
        return Some(found.clone());
    }
    candidates.into_iter().next()
}

fn is_core_mod_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("rsstudio")
        || lower.starts_with("rs-studio")
        || lower.starts_with("rinphetamin")
        || lower.ends_with(".bak_orig")
        || lower.ends_with(".bak_v071")
    {
        return true;
    }
    matches!(
        lower.as_str(),
        "vodka.exe"
            | "vodka-launcher.exe"
            | "vodka-continued.exe"
            | "tequila.exe"
            | "tequila-launcher.exe"
            | "darner.exe"
            | "hustler.exe"
            | "larp.exe"
            | "vise_core.dll"
            | "vise-luau.asi"
            | "vise-textures.asi"
            | "vise-vfs.asi"
            | "xinput1_4.dll"
            | "sdl3.dll"
    )
}

fn is_ignored_mod_subdir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "disabled" | "removed" | "backup" | "backups"
    )
}

fn is_companion_config_file(ext: &str) -> bool {
    matches!(
        ext,
        "ini" | "json" | "toml" | "cfg" | "txt" | "dat" | "dgtex" | "xml"
    )
}

#[derive(Clone, Debug)]
struct ExternalModRoots {
    /// Canonicalized `(sub_kind, source_folder)` pairs (`sub_kind` in `"mods"|"plugins"|"scripts"`).
    folders: Vec<(&'static str, PathBuf)>,
    /// Runtime roots that may contain root-level `mods.ini`.
    runtime_roots: Vec<PathBuf>,
}

fn has_mod_subdirs(dir: &Path) -> bool {
    dir.join("mods").is_dir()
        || dir.join("plugins").is_dir()
        || dir.join("scripts").is_dir()
        || dir.join("native").join("mods").is_dir()
        || dir.join("native").join("plugins").is_dir()
        || dir.join("native").join("scripts").is_dir()
}

fn detect_external_mod_roots(
    source_dir: &Path,
    cfg: Option<&Config>,
    hints: &ExternalConfigHints,
) -> ExternalModRoots {
    use std::collections::HashSet;
    let mut seen_folders: HashSet<PathBuf> = HashSet::new();
    let mut seen_runtimes: HashSet<PathBuf> = HashSet::new();
    let mut folders = Vec::new();
    let mut runtime_roots = Vec::new();

    let push_folder = |seen: &mut HashSet<PathBuf>, out: &mut Vec<(&'static str, PathBuf)>, sub: &'static str, dir: PathBuf| {
        if dir.is_dir() {
            let key = canonical_or_owned(&dir);
            if seen.insert(key) {
                out.push((sub, dir));
            }
        }
    };
    // 1. Explicit VODKA Continued `paths.modsDir` (`LARP_MODS_DIR`).
    if let Some(ref mods_dir) = hints.mods_dir && mods_dir.is_dir() {
        push_folder(&mut seen_folders, &mut folders, "mods", mods_dir.clone());
    }
    let mut push_runtime = |rt: PathBuf| {
        if !rt.as_os_str().is_empty() && rt.is_dir() {
            let key = canonical_or_owned(&rt);
            if seen_runtimes.insert(key) {
                runtime_roots.push(rt.clone());
                for sub in ["mods", "plugins", "scripts"] {
                    push_folder(&mut seen_folders, &mut folders, sub, rt.join(sub));
                    push_folder(&mut seen_folders, &mut folders, sub, rt.join("native").join(sub));
                }
            }
        }
    };
    // 2. Runtime root beside `paths.larpExe` (from lenient hints or strict Config).
    if let Some(ref exe) = hints.larp_exe
        && let Some(parent) = exe.parent()
        && !parent.as_os_str().is_empty()
    {
        push_runtime(parent.to_owned());
    } else if let Some(c) = cfg
        && !c.paths.larp_exe.as_os_str().is_empty()
        && let Some(parent) = c.paths.larp_exe.parent()
        && !parent.as_os_str().is_empty()
    {
        push_runtime(parent.to_owned());
    }
    // 3. `source_dir` itself: either a runtime root, or a direct `mods`/`plugins`/`scripts` folder.
    if has_mod_subdirs(source_dir) {
        push_runtime(source_dir.to_owned());
    } else if let Some(name) = source_dir.file_name().and_then(|n| n.to_str()) {
        match name.to_ascii_lowercase().as_str() {
            "mods" => push_folder(&mut seen_folders, &mut folders, "mods", source_dir.to_owned()),
            "plugins" => push_folder(&mut seen_folders, &mut folders, "plugins", source_dir.to_owned()),
            "scripts" => push_folder(&mut seen_folders, &mut folders, "scripts", source_dir.to_owned()),
            _ => {}
        }
    }

    ExternalModRoots {
        folders,
        runtime_roots,
    }
}

fn detect_external_runtime_dir(
    source_dir: &Path,
    cfg: Option<&Config>,
    hints: &ExternalConfigHints,
) -> Option<PathBuf> {
    let roots = detect_external_mod_roots(source_dir, cfg, hints);
    roots
        .runtime_roots
        .into_iter()
        .next()
        .or_else(|| roots.folders.into_iter().next().map(|(_, p)| p))
}

fn count_external_mods(roots: &ExternalModRoots) -> usize {
    let mut count = 0usize;
    for (sub, dir) in &roots.folders {
        let exts: &[&str] = match *sub {
            "mods" => &["dll", "asi"],
            "plugins" => &["asi", "dll"],
            "scripts" => &["lua", "luau"],
            _ => continue,
        };
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !is_ignored_mod_subdir(&name) && (*sub == "scripts" || *sub == "plugins") {
                    count += 1;
                }
                continue;
            }
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if is_core_mod_file(name) {
                continue;
            }
            let ext_ok = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| exts.iter().any(|want| e.eq_ignore_ascii_case(want)));
            if ext_ok {
                count += 1;
            }
        }
    }
    count
}

fn merge_load_order_file(src: &Path, dst: &Path) -> Result<bool> {
    if !src.is_file() {
        return Ok(false);
    }
    let incoming = fs::read_to_string(src).unwrap_or_default();
    let existing = fs::read_to_string(dst).unwrap_or_default();
    let mut seen: std::collections::HashSet<String> = existing
        .lines()
        .map(|l| l.trim().to_ascii_lowercase())
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with(';'))
        .collect();
    let mut added = Vec::new();
    for line in incoming.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if seen.insert(trimmed.to_ascii_lowercase()) {
            added.push(trimmed);
        }
    }
    if added.is_empty() && dst.is_file() {
        return Ok(false);
    }
    let nl = if existing.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = existing;
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(nl);
    }
    out.push_str(&added.join(nl));
    if !added.is_empty() {
        out.push_str(nl);
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(dst, out.as_bytes())?;
    Ok(true)
}

fn merge_mods_ini_file(src: &Path, dst: &Path) -> Result<()> {
    let incoming = fs::read_to_string(src).unwrap_or_default();
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    if dst.is_file() {
        let existing = fs::read_to_string(dst).unwrap_or_default();
        let merged = crate::mods::merge_ini_preserving_existing(&existing, &incoming);
        fs::write(dst, merged.as_bytes())?;
    } else {
        fs::write(dst, incoming.as_bytes())?;
    }
    Ok(())
}

fn copy_external_mods(
    roots: &ExternalModRoots,
    dst_runtime: &Path,
    dst_config: &Config,
) -> Result<(u64, usize)> {
    let mut copied = 0u64;
    let mut patched = 0usize;
    let native = crate::mods::native_mode(dst_config);
    let backup_dir = dst_runtime.join("mods").join("removed");

    for (sub, src_sub) in &roots.folders {
        if !src_sub.is_dir() {
            continue;
        }
        let exts: &[&str] = match *sub {
            "mods" => &["dll", "asi"],
            "plugins" => &["asi", "dll"],
            "scripts" => &["lua", "luau"],
            _ => continue,
        };
        let dst_sub = if *sub == "mods" {
            dst_runtime.join("mods")
        } else {
            crate::mods::host_folder(dst_runtime, sub, native)
                .unwrap_or_else(|_| dst_runtime.join(sub))
        };
        let Ok(entries) = fs::read_dir(src_sub) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if path.is_dir() {
                if is_ignored_mod_subdir(&name_str) {
                    continue;
                }
                copied += copy_tree_clean(&path, &dst_sub.join(&name))?;
                continue;
            }
            if !path.is_file() || is_core_mod_file(&name_str) {
                continue;
            }
            if name_str.eq_ignore_ascii_case("load-order.txt") && *sub == "mods" {
                if merge_load_order_file(&path, &dst_sub.join(&name))? {
                    copied += 1;
                }
                continue;
            }
            let ext_lower = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            let ok_code = exts.iter().any(|want| *want == ext_lower);
            let ok_companion = is_companion_config_file(&ext_lower);
            if !ok_code && !ok_companion {
                continue;
            }
            fs::create_dir_all(&dst_sub)?;
            let target = dst_sub.join(&name);
            fs::copy(&path, &target)
                .with_context(|| format!("Copying {} -> {}", path.display(), target.display()))?;
            copied += 1;
            if target.extension().is_some_and(|e| e.eq_ignore_ascii_case("asi"))
                && crate::mods::maybe_patch_asi_size_check(&target, &backup_dir).unwrap_or(false)
            {
                patched += 1;
            }
        }
    }

    for src_rt in &roots.runtime_roots {
        for rel in ["mods.ini", "native/mods.ini"] {
            let src_mods_ini = src_rt.join(rel);
            if !src_mods_ini.is_file() {
                continue;
            }
            let root_ini = dst_runtime.join("mods.ini");
            merge_mods_ini_file(&src_mods_ini, &root_ini)?;
            copied += 1;
            let native_dir = dst_runtime.join(crate::native::FOLDER);
            if native_dir.is_dir() {
                merge_mods_ini_file(&root_ini, &native_dir.join("mods.ini"))?;
            }
        }
    }
    Ok((copied, patched))
}

/// Inspects a VODKA profile folder (read-only) and returns a preview of everything available to import.
pub fn inspect_vodka_profile(
    rs_base: &Path,
    rs_data_dir: &Path,
    custom_dir: Option<&Path>,
) -> VodkaProfilePreview {
    inspect_external_profile("vodka", rs_base, rs_data_dir, custom_dir)
}

/// Inspects an LMB (`larp-more-better`) profile/install folder (read-only).
pub fn inspect_lmb_profile(
    rs_base: &Path,
    rs_data_dir: &Path,
    custom_dir: Option<&Path>,
) -> VodkaProfilePreview {
    inspect_external_profile("lmb", rs_base, rs_data_dir, custom_dir)
}

fn inspect_external_profile(
    kind: &str,
    rs_base: &Path,
    rs_data_dir: &Path,
    custom_dir: Option<&Path>,
) -> VodkaProfilePreview {
    let auto_detected = custom_dir.is_none();
    let candidate = custom_dir
        .map(Path::to_owned)
        .or_else(|| match kind {
            "lmb" => default_lmb_dir(),
            _ => default_vodka_dir(),
        })
        .unwrap_or_default();

    if candidate.as_os_str().is_empty() || !candidate.is_dir() {
        return VodkaProfilePreview {
            found: false,
            auto_detected,
            source_dir: candidate,
            data_dir: PathBuf::new(),
            same_as_current: false,
            save_slots: 0,
            save_files: 0,
            save_bytes: 0,
            has_settings_ini: false,
            has_bindings_ini: false,
            bindings_path: None,
            has_launcher_config: false,
            detected_game_dir: None,
            detected_cache_dir: None,
            detected_options_summary: String::new(),
            mods_count: 0,
            runtime_dir: None,
        };
    }

    let (source_dir, data_dir, vodka_cfg, hints) = resolve_vodka_layout(&candidate);
    let current_base_c = canonical_or_owned(rs_base);
    let current_data_c = canonical_or_owned(rs_data_dir);
    let src_c = canonical_or_owned(&source_dir);
    let data_c = canonical_or_owned(&data_dir);
    let same_as_current = src_c == current_base_c || data_c == current_data_c;

    let mut save_slots = 0usize;
    let mut save_files = 0usize;
    let mut save_bytes = 0u64;
    let mut has_settings_ini = false;

    for title in title_dirs(&data_dir) {
        let tdir = data_dir.join(&title);
        for sub in ["saves", "storage"] {
            let sub_path = tdir.join(sub);
            if sub_path.is_dir() {
                let (s, f, b) = count_tree_stats(&sub_path);
                save_slots += s;
                save_files += f;
                save_bytes += b;
            }
        }
        if tdir.join("settings.ini").is_file() {
            has_settings_ini = true;
        }
    }

    let bindings_path = locate_bindings_ini(&source_dir, &data_dir, vodka_cfg.as_ref(), &hints);
    let has_bindings_ini = bindings_path.is_some();
    let has_launcher_config = vodka_cfg.is_some() || hints.game_dir.is_some() || hints.larp_exe.is_some() || hints.mods_dir.is_some();
    let detected_game_dir = hints
        .game_dir
        .as_ref()
        .or_else(|| vodka_cfg.as_ref().map(|c| &c.paths.game_dir).filter(|p| !p.as_os_str().is_empty()))
        .map(|p| p.to_string_lossy().into_owned());
    let detected_cache_dir = hints
        .cache_dir
        .as_ref()
        .or_else(|| vodka_cfg.as_ref().map(|c| &c.paths.cache_dir).filter(|p| !p.as_os_str().is_empty()))
        .map(|p| p.to_string_lossy().into_owned());
    let detected_options_summary = vodka_cfg
        .as_ref()
        .map(summarize_launch_options)
        .unwrap_or_default();

    let mod_roots = detect_external_mod_roots(&source_dir, vodka_cfg.as_ref(), &hints);
    let runtime_dir = detect_external_runtime_dir(&source_dir, vodka_cfg.as_ref(), &hints);
    let mods_count = count_external_mods(&mod_roots);

    let found = !same_as_current
        && (save_files > 0 || has_settings_ini || has_bindings_ini || has_launcher_config || mods_count > 0);

    VodkaProfilePreview {
        found,
        auto_detected,
        source_dir,
        data_dir,
        same_as_current,
        save_slots,
        save_files,
        save_bytes,
        has_settings_ini,
        has_bindings_ini,
        bindings_path,
        has_launcher_config,
        detected_game_dir,
        detected_cache_dir,
        detected_options_summary,
        mods_count,
        runtime_dir,
    }
}

fn copy_tree_clean(from: &Path, to: &Path) -> Result<u64> {
    fs::create_dir_all(to)
        .with_context(|| format!("Creating directory {}", to.display()))?;
    let mut copied = 0u64;
    for entry in fs::read_dir(from)
        .with_context(|| format!("Reading directory {}", from.display()))?
    {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with("backup-") || name_str.starts_with("saves-backup-") {
            continue;
        }
        let target = to.join(&name);
        if entry.file_type()?.is_dir() {
            copied += copy_tree_clean(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target).with_context(|| {
                format!("Copying {} to {}", entry.path().display(), target.display())
            })?;
            copied += 1;
        }
    }
    Ok(copied)
}

fn timestamp_slug() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    // Convert Unix seconds into readable UTC YYYYMMDD-HHMMSS without external crates.
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    // Civil date from days since 1970-01-01 (Howard Hinnant algorithm).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}{m:02}{d:02}-{hh:02}{mm:02}{ss:02}")
}

fn backup_profile_for(kind: &str, rs_base: &Path, current_config: &Config) -> Result<PathBuf> {
    let stamp = timestamp_slug();
    let mut backup_dir = rs_base.join(format!("backup-before-{kind}-import-{stamp}"));
    let mut n = 1u32;
    while backup_dir.exists() {
        backup_dir = rs_base.join(format!("backup-before-{kind}-import-{stamp}-{n}"));
        n += 1;
    }
    fs::create_dir_all(&backup_dir)
        .with_context(|| format!("Creating backup folder {}", backup_dir.display()))?;

    let cfg_file = rs_base.join("launcher-config.json");
    if cfg_file.is_file() {
        fs::copy(&cfg_file, backup_dir.join("launcher-config.json"))?;
    }

    let existing_bindings = bindings::resolve_path(
        &current_config.paths.bindings,
        &current_config.paths.game_dir,
        rs_base,
    );
    if existing_bindings.is_file() {
        fs::copy(&existing_bindings, backup_dir.join("bindings.ini"))?;
    }

    let current_data = if current_config.paths.data_dir.as_os_str().is_empty() {
        rs_base.join("data")
    } else {
        current_config.paths.data_dir.clone()
    };
    if current_data.is_dir() {
        for title in title_dirs(&current_data) {
            let src_title = current_data.join(&title);
            let dst_title = backup_dir.join("data").join(&title);
            let settings_file = src_title.join("settings.ini");
            if settings_file.is_file() {
                fs::create_dir_all(&dst_title)?;
                fs::copy(&settings_file, dst_title.join("settings.ini"))?;
            }
            for sub in ["saves", "storage"] {
                let sub_dir = src_title.join(sub);
                if sub_dir.is_dir() {
                    let _ = copy_tree_clean(&sub_dir, &dst_title.join(sub))?;
                }
            }
        }
    }

    Ok(backup_dir)
}

/// Selectively imports data from a VODKA profile into R&S STUDIO.
///
/// Guarantees:
/// - **Copy-only**: never writes to, renames, or deletes any file in `source_dir`.
/// - **Automatic backup**: backs up existing R&S STUDIO profile files into
///   `<rs_base>/backup-before-vodka-import-<timestamp>` before writing anything.
/// - **Identity preserved**: never overwrites R&S STUDIO's `larpExe` (`rinphetamin.exe`),
///   isolated `dataDir`, `shaderReplace`, or launcher `theme`.
pub fn import_from_vodka(
    rs_base: &Path,
    current_config: Config,
    source_dir: &Path,
    options: &VodkaImportOptions,
) -> Result<VodkaImportReport> {
    import_from_external("vodka", rs_base, current_config, source_dir, options)
}

pub fn import_from_lmb(
    rs_base: &Path,
    current_config: Config,
    source_dir: &Path,
    options: &VodkaImportOptions,
) -> Result<VodkaImportReport> {
    import_from_external("lmb", rs_base, current_config, source_dir, options)
}

fn import_from_external(
    kind: &str,
    rs_base: &Path,
    mut current_config: Config,
    source_dir: &Path,
    options: &VodkaImportOptions,
) -> Result<VodkaImportReport> {
    let label = if kind == "lmb" { "LMB" } else { "VODKA" };
    ensure!(
        options.saves || options.settings || options.bindings || options.launcher_options || options.mods,
        "Select at least one item to import from {label}"
    );
    ensure!(
        source_dir.is_dir(),
        "{label} folder does not exist: {}",
        source_dir.display()
    );

    let current_data_dir = if current_config.paths.data_dir.as_os_str().is_empty() {
        rs_base.join("data")
    } else {
        current_config.paths.data_dir.clone()
    };

    let (resolved_root, vodka_data_dir, vodka_cfg, hints) = resolve_vodka_layout(source_dir);
    let current_base_c = canonical_or_owned(rs_base);
    let current_data_c = canonical_or_owned(&current_data_dir);
    let src_root_c = canonical_or_owned(&resolved_root);
    let src_data_c = canonical_or_owned(&vodka_data_dir);

    ensure!(
        src_root_c != current_base_c && src_data_c != current_data_c,
        "The selected folder is already R&S Studio's own profile folder"
    );

    let backup_path = backup_profile_for(kind, rs_base, &current_config)?;

    let mut files_copied = 0u64;
    let mut imported_sections = Vec::new();
    let titles = title_dirs(&vodka_data_dir);

    // 1. Game saves (`saves/` + `storage/` under each TitleID)
    if options.saves {
        let mut save_copied = 0u64;
        for title in &titles {
            let src_title = vodka_data_dir.join(title);
            let dst_title = current_data_dir.join(title);
            for sub in ["saves", "storage"] {
                let src_sub = src_title.join(sub);
                if src_sub.is_dir() {
                    save_copied += copy_tree_clean(&src_sub, &dst_title.join(sub))?;
                }
            }
        }
        if save_copied > 0 {
            files_copied += save_copied;
            imported_sections.push(format!("Game saves ({save_copied} files)"));
        }
    }

    // 2. Graphics & game settings (`settings.ini`)
    if options.settings {
        let mut settings_copied = 0u64;
        for title in &titles {
            let src_ini = vodka_data_dir.join(title).join("settings.ini");
            if src_ini.is_file() {
                let dst_title = current_data_dir.join(title);
                fs::create_dir_all(&dst_title)?;
                fs::copy(&src_ini, dst_title.join("settings.ini")).with_context(|| {
                    format!("Copying {}", src_ini.display())
                })?;
                settings_copied += 1;
            }
        }
        if settings_copied > 0 {
            files_copied += settings_copied;
            imported_sections.push("Graphics settings (settings.ini)".to_owned());
        }
    }

    // 3. Controls / keybinds (`bindings.ini`) — copied into R&S STUDIO's own profile folder
    // so R&S STUDIO never mutates VODKA's original bindings file.
    if options.bindings
        && let Some(src_bindings) = locate_bindings_ini(&resolved_root, &vodka_data_dir, vodka_cfg.as_ref(), &hints)
    {
        fs::create_dir_all(rs_base)?;
        let dst_bindings = rs_base.join("bindings.ini");
        if canonical_or_owned(&src_bindings) != canonical_or_owned(&dst_bindings) {
            fs::copy(&src_bindings, &dst_bindings).with_context(|| {
                format!("Copying {}", src_bindings.display())
            })?;
        }
        current_config.paths.bindings = dst_bindings;
        files_copied += 1;
        imported_sections.push("Controls (bindings.ini)".to_owned());
    }

    // 4. Launcher paths & launch options — strictly preserving R&S STUDIO's larpExe,
    // isolated dataDir, shaderReplace, and launcher theme!
    if options.launcher_options
        && let Some(vcfg) = vodka_cfg.clone()
    {
        // (Source may be one with a copy of the program alone: a folder here that holds all of the game stays then.)
        let whole = |dir: &Path| matches!(game_folder(dir), GameFolder::Whole);
        let theirs = vcfg.paths.game_dir;
        if !theirs.as_os_str().is_empty() && theirs.is_dir() && (whole(&theirs) || !whole(&current_config.paths.game_dir)) {
            current_config.paths.game_dir = theirs;
        }
        // Keep imported profiles isolated from the source shader cache.
        if current_config.paths.cache_dir.as_os_str().is_empty() {
            current_config.paths.cache_dir = rs_base.join("cache");
        }

        // Preserve R&S Studio's isolated dataDir (ensure non-empty)
        if current_config.paths.data_dir.as_os_str().is_empty() {
            current_config.paths.data_dir = current_data_dir.clone();
        }

        // Merge launch options with R&S Studio's safety invariants
        let mut launch = vcfg.launch;
        if matches!(kind, "vodka" | "lmb") {
            launch.engine = current_config.launch.engine.clone();
            launch.fg_camera = current_config.launch.fg_camera.clone();
        }
        if launch.subrender_workers != 0 {
            launch.subrender_workers = launch.subrender_workers.clamp(5, 8);
        }
        if launch.rt != "hardware" {
            launch.rt = "hardware".into();
        }
        current_config.launch = launch;
        current_config.discord.enabled = true;

        imported_sections.push("Game paths & launch options".to_owned());
    }

    // 5. External mods / plugins / scripts (excluding core engine binaries)
    if options.mods {
        let mod_roots = detect_external_mod_roots(&resolved_root, vodka_cfg.as_ref(), &hints);
        let dst_runtime = crate::process::runtime_dir(&current_config.paths.larp_exe)
            .ok()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| rs_base.to_owned());
        if !mod_roots.folders.is_empty() || !mod_roots.runtime_roots.is_empty() {
            let (mod_copied, mod_patched) = copy_external_mods(&mod_roots, &dst_runtime, &current_config)?;
            if mod_copied > 0 {
                files_copied += mod_copied;
                let suffix = if mod_patched > 0 {
                    format!(" ({mod_copied} files, {mod_patched} ASI auto-patched)")
                } else {
                    format!(" ({mod_copied} files)")
                };
                imported_sections.push(format!("Mods & scripts{suffix}"));
            }
        }
    }

    if imported_sections.is_empty() {
        bail!("None of the selected items were found in {}", source_dir.display());
    }

    current_config.save(rs_base)?;

    Ok(VodkaImportReport {
        files_copied,
        backup_path,
        imported_sections,
        config: current_config,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{LaunchOptions, Paths, Theme};

    #[test]
    fn inspect_and_import_preserves_source_and_rsstudio_identity() {
        let tmp = tempfile::tempdir().unwrap();
        let vodka_root = tmp.path().join("app.skuza.vodka");
        let vodka_data = vodka_root.join("data");
        let vodka_game = tmp.path().join("GameDir");
        let vodka_cache = tmp.path().join("SharedCache");
        fs::create_dir_all(&vodka_game).unwrap();
        fs::create_dir_all(&vodka_cache).unwrap();

        let save_slot = vodka_data
            .join(DEFAULT_TITLE)
            .join("saves")
            .join("0009000000000001")
            .join("t")
            .join("SARC0001~slot");
        let storage_dir = vodka_data.join(DEFAULT_TITLE).join("storage").join("slot0");
        fs::create_dir_all(&save_slot).unwrap();
        fs::create_dir_all(&storage_dir).unwrap();
        fs::write(save_slot.join("save.dat"), b"STORY_SAVE_BYTES").unwrap();
        fs::write(storage_dir.join("profile.bin"), b"STORAGE_BYTES").unwrap();
        fs::write(
            vodka_data.join(DEFAULT_TITLE).join("settings.ini"),
            b"[picture]\nhdr = on\n",
        )
        .unwrap();
        fs::write(vodka_root.join("bindings.ini"), b"[mouse]\nsensitivity = 1.5\n").unwrap();

        let vodka_cfg = Config {
            paths: Paths {
                game_dir: vodka_game.clone(),
                larp_exe: tmp.path().join("vodka.exe"),
                data_dir: vodka_data.clone(),
                cache_dir: vodka_cache.clone(),
                bindings: vodka_root.join("bindings.ini"),
                shader_replace: tmp.path().join("vodka-shaders"),
            },
            launch: LaunchOptions {
                console: "series-x".into(),
                ultrawide: true,
                mip_bias: Some(-0.6),
                kept_mips_mb: Some(2048),
                subrender_workers: 8,
                ..LaunchOptions::default()
            },
            theme: Theme {
                preset: "obsidian".into(),
                colors: Default::default(),
            },
            ..Config::default()
        };
        vodka_cfg.save(&vodka_root).unwrap();

        // Prepare existing R&S STUDIO profile
        let current_base = tmp.path().join("app.rinphetamin.rsstudio");
        let current_data = current_base.join("data");
        let current_exe = tmp.path().join("rinphetamin.exe");
        let current_shaders = tmp.path().join("rsstudio-shaders");
        fs::create_dir_all(current_data.join(DEFAULT_TITLE).join("saves")).unwrap();
        fs::write(current_data.join(DEFAULT_TITLE).join("settings.ini"), b"[picture]\nhdr = off\n").unwrap();
        fs::write(current_data.join(DEFAULT_TITLE).join("saves").join("old.dat"), b"OLD").unwrap();

        let current_cfg = Config {
            paths: Paths {
                game_dir: PathBuf::new(),
                larp_exe: current_exe.clone(),
                data_dir: current_data.clone(),
                cache_dir: current_base.join("cache"),
                bindings: PathBuf::new(),
                shader_replace: current_shaders.clone(),
            },
            launch: LaunchOptions {
                engine: crate::config::ENGINE_NATIVE.into(),
                fg_camera: crate::config::FG_CAMERA_PROJECTION.into(),
                ..LaunchOptions::default()
            },
            theme: Theme::default(), // sunset (default theme)
            ..Config::default()
        };
        current_cfg.save(&current_base).unwrap();

        // 1. Inspect (read-only)
        let preview = inspect_vodka_profile(&current_base, &current_data, Some(&vodka_root));
        assert!(preview.found);
        assert!(!preview.same_as_current);
        assert_eq!(preview.save_slots, 1);
        assert_eq!(preview.save_files, 2);
        assert!(preview.has_settings_ini);
        assert!(preview.has_bindings_ini);
        assert!(preview.has_launcher_config);
        assert!(preview.detected_options_summary.contains("Series X"));

        // 2. Import all 4 sections
        let report = import_from_vodka(
            &current_base,
            current_cfg,
            &vodka_root,
            &VodkaImportOptions {
                saves: true,
                settings: true,
                bindings: true,
                launcher_options: true,
                mods: false,
            },
        )
        .unwrap();

        assert_eq!(report.files_copied, 4); // 2 saves + settings.ini + bindings.ini
        assert_eq!(report.imported_sections.len(), 4);
        assert!(report.backup_path.is_dir());
        assert!(report.backup_path.join("launcher-config.json").is_file());
        assert!(
            report
                .backup_path
                .join("data")
                .join(DEFAULT_TITLE)
                .join("settings.ini")
                .is_file()
        );
        assert!(
            report
                .backup_path
                .join("data")
                .join(DEFAULT_TITLE)
                .join("saves")
                .join("old.dat")
                .is_file()
        );

        // Verify R&S STUDIO identity was strictly preserved
        assert_eq!(report.config.paths.larp_exe, current_exe);
        assert_eq!(report.config.paths.data_dir, current_data);
        assert_eq!(report.config.paths.shader_replace, current_shaders);
        assert_eq!(report.config.theme.preset, "ps5pro");
        assert_eq!(report.config.launch.engine, crate::config::ENGINE_NATIVE);
        assert_eq!(report.config.launch.fg_camera, crate::config::FG_CAMERA_PROJECTION);

        // Verify VODKA paths & options were imported
        assert_eq!(report.config.paths.game_dir, vodka_game);
        assert_eq!(report.config.paths.cache_dir, current_base.join("cache"));
        assert_eq!(report.config.launch.console, "series-x");
        assert!(report.config.launch.ultrawide);
        assert_eq!(report.config.launch.mip_bias, Some(-0.6));
        assert_eq!(report.config.paths.bindings, current_base.join("bindings.ini"));

        // Verify copied data
        assert_eq!(
            fs::read(current_data.join(DEFAULT_TITLE).join("settings.ini")).unwrap(),
            b"[picture]\nhdr = on\n"
        );
        assert_eq!(
            fs::read(
                current_data
                    .join(DEFAULT_TITLE)
                    .join("storage")
                    .join("slot0")
                    .join("profile.bin")
            )
            .unwrap(),
            b"STORAGE_BYTES"
        );

        // Verify VODKA source files are completely untouched (copy-only!)
        assert_eq!(
            fs::read(save_slot.join("save.dat")).unwrap(),
            b"STORY_SAVE_BYTES"
        );
        assert_eq!(
            fs::read(vodka_root.join("bindings.ini")).unwrap(),
            b"[mouse]\nsensitivity = 1.5\n"
        );
        assert_eq!(
            fs::read(vodka_data.join(DEFAULT_TITLE).join("settings.ini")).unwrap(),
            b"[picture]\nhdr = on\n"
        );
    }

    #[test]
    fn a_whole_game_folder_is_not_given_up_for_one_with_the_program_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let [ours, theirs] = ["ours", "theirs"].map(|name| tmp.path().join(name));
        let game = |dir: &Path, files: &[&str]| {
            for name in files {
                let file = dir.join(name.replace('\\', "/"));
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, b"x").unwrap();
            }
        };
        let all = ["game_scarlett_master.exe", "appdata0.rpf", r"data\ttdb\graphics\ttdb_graphics.ttpf"];
        game(&ours, &all);
        game(&theirs, &all[..1]);
        let vodka = tmp.path().join("app.skuza.vodka");
        let base = tmp.path().join("app.rinphetamin.rsstudio");
        let mut cfg = Config::initial(&vodka);
        cfg.paths.game_dir = theirs.clone();
        cfg.save(&vodka).unwrap();
        let import = || {
            let mut cfg = Config::initial(&base);
            cfg.paths.data_dir = base.join("data");
            cfg.paths.game_dir = ours.clone();
            let options = VodkaImportOptions { saves: false, settings: false, bindings: false, launcher_options: true, mods: false };
            import_from_vodka(&base, cfg, &vodka, &options).unwrap().config.paths.game_dir
        };
        assert_eq!(import(), ours);
        game(&theirs, &all);
        assert_eq!(import(), theirs);
    }

    #[test]
    fn import_refuses_rsstudio_own_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let current_base = tmp.path().join("app.rinphetamin.rsstudio");
        let current_data = current_base.join("data");
        fs::create_dir_all(&current_data).unwrap();
        let current_cfg = Config::initial(&current_base);
        let err = import_from_vodka(
            &current_base,
            current_cfg,
            &current_base,
            &VodkaImportOptions {
                saves: true,
                settings: false,
                bindings: false,
                launcher_options: false,
                mods: false,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("already R&S Studio's own"));
    }

    #[test]
    fn partial_import_only_copies_selected_sections() {
        let tmp = tempfile::tempdir().unwrap();
        let vodka_root = tmp.path().join("app.skuza.vodka");
        let vodka_data = vodka_root.join("data");
        fs::create_dir_all(vodka_data.join(DEFAULT_TITLE).join("saves")).unwrap();
        fs::write(vodka_data.join(DEFAULT_TITLE).join("saves").join("s1.bin"), b"S1").unwrap();
        fs::write(vodka_data.join(DEFAULT_TITLE).join("settings.ini"), b"[picture]\ngamma = 10\n").unwrap();

        let current_base = tmp.path().join("app.rinphetamin.rsstudio");
        let current_data = current_base.join("data");
        fs::create_dir_all(&current_data).unwrap();
        let mut current_cfg = Config::initial(&current_base);
        current_cfg.paths.data_dir = current_data.clone();
        current_cfg.save(&current_base).unwrap();

        let report = import_from_vodka(
            &current_base,
            current_cfg,
            &vodka_root,
            &VodkaImportOptions {
                saves: false,
                settings: true,
                bindings: false,
                launcher_options: false,
                mods: false,
            },
        )
        .unwrap();

        assert_eq!(report.files_copied, 1);
        assert!(current_data.join(DEFAULT_TITLE).join("settings.ini").is_file());
        assert!(!current_data.join(DEFAULT_TITLE).join("saves").join("s1.bin").exists());
    }

    #[test]
    fn import_custom_vodka_folder_preserves_rsstudio_identity_and_copies_mods() {
        let tmp = tempfile::tempdir().unwrap();
        let src_profile = tmp.path().join("custom-profile");
        let src_data = src_profile.join("data");
        let src_runtime = tmp.path().join("vodka-win64");
        let src_cache = tmp.path().join("studio-cache");
        fs::create_dir_all(src_data.join(DEFAULT_TITLE).join("saves")).unwrap();
        fs::create_dir_all(src_runtime.join("mods")).unwrap();
        fs::create_dir_all(src_runtime.join("plugins")).unwrap();
        fs::create_dir_all(&src_cache).unwrap();

        fs::write(src_data.join(DEFAULT_TITLE).join("saves").join("slot1.bin"), b"SAVE").unwrap();
        fs::write(src_data.join(DEFAULT_TITLE).join("settings.ini"), b"[picture]\nupscaler = dlss\n").unwrap();
        fs::write(src_runtime.join("mods").join("CustomAddon.dll"), b"MZmod").unwrap();
        fs::write(src_runtime.join("mods").join("rinphetamin-VietHoa.dll"), b"MZcore").unwrap();
        fs::write(src_runtime.join("plugins").join("vise-vfs.asi"), b"MZcore").unwrap();
        fs::write(src_runtime.join("plugins").join("UserPlugin.asi"), b"MZplugin").unwrap();

        let src_cfg = Config {
            paths: Paths {
                larp_exe: src_runtime.join("vodka.exe"),
                data_dir: src_data.clone(),
                cache_dir: src_cache.clone(),
                ..Paths::default()
            },
            theme: Theme { preset: "sunset".into(), colors: Default::default() },
            ..Config::default()
        };
        src_cfg.save(&src_profile).unwrap();

        let rs_base = tmp.path().join("rs-preview");
        let rs_data = rs_base.join("data");
        fs::create_dir_all(&rs_data).unwrap();
        let rs_exe = rs_base.join("rinphetamin.exe");
        let mut rs_cfg = Config::initial(&rs_base);
        rs_cfg.paths.larp_exe = rs_exe.clone();
        rs_cfg.paths.data_dir = rs_data.clone();
        rs_cfg.theme.preset = "ps5pro".into();
        rs_cfg.save(&rs_base).unwrap();

        let preview = inspect_vodka_profile(&rs_base, &rs_data, Some(&src_profile));
        assert!(preview.found);
        assert_eq!(preview.mods_count, 2); // CustomAddon.dll + UserPlugin.asi (core excluded)

        let report = import_from_vodka(
            &rs_base,
            rs_cfg,
            &src_profile,
            &VodkaImportOptions {
                saves: true,
                settings: true,
                bindings: false,
                launcher_options: true,
                mods: true,
            },
        )
        .unwrap();

        assert_eq!(report.config.paths.larp_exe, rs_exe);
        assert_eq!(report.config.theme.preset, "ps5pro");
        assert_ne!(report.config.paths.cache_dir, src_cache);
        assert!(rs_base.join("mods").join("CustomAddon.dll").is_file());
        assert!(!rs_base.join("mods").join("rinphetamin-VietHoa.dll").exists());
        assert!(rs_base.join("plugins").join("UserPlugin.asi").is_file());
        assert!(!rs_base.join("plugins").join("vise-vfs.asi").exists());
        assert!(rs_data.join(DEFAULT_TITLE).join("saves").join("slot1.bin").is_file());
    }

    #[test]
    fn inspect_and_import_lmb_profile_merges_root_mods_ini() {
        let tmp = tempfile::tempdir().unwrap();
        let src_dir = tmp.path().join("larp-more-better");
        fs::create_dir_all(src_dir.join("data").join(DEFAULT_TITLE).join("saves")).unwrap();
        fs::create_dir_all(src_dir.join("mods")).unwrap();
        fs::write(src_dir.join("data").join(DEFAULT_TITLE).join("saves").join("slot.bin"), b"LMB").unwrap();
        fs::write(src_dir.join("mods").join("LmbAddon.dll"), b"MZaddon").unwrap();
        fs::write(src_dir.join("mods.ini"), "intimacy.enabled = 1\n").unwrap();

        let rs_base = tmp.path().join("rs-home");
        let rs_data = rs_base.join("data");
        fs::create_dir_all(&rs_data).unwrap();
        fs::create_dir_all(rs_base.join("native")).unwrap();
        fs::write(rs_base.join("mods.ini"), "other.mod = 1\n").unwrap();
        let mut rs_cfg = Config::initial(&rs_base);
        rs_cfg.paths.larp_exe = rs_base.join("rinphetamin.exe");
        rs_cfg.paths.data_dir = rs_data.clone();
        rs_cfg.save(&rs_base).unwrap();

        let preview = inspect_lmb_profile(&rs_base, &rs_data, Some(&src_dir));
        assert!(preview.found);
        assert_eq!(preview.mods_count, 1);

        let report = import_from_lmb(
            &rs_base,
            rs_cfg,
            &src_dir,
            &VodkaImportOptions {
                saves: true,
                settings: false,
                bindings: false,
                launcher_options: false,
                mods: true,
            },
        )
        .unwrap();
        assert!(report.imported_sections.iter().any(|s| s.contains("Mods")));
        assert!(rs_base.join("mods").join("LmbAddon.dll").is_file());
        let merged = fs::read_to_string(rs_base.join("mods.ini")).unwrap();
        assert!(merged.contains("other.mod = 1") && merged.contains("intimacy.enabled = 1"));
        assert_eq!(merged, fs::read_to_string(rs_base.join("native/mods.ini")).unwrap());
    }

    #[test]
    fn vodka_transfer_keeps_vodka_carpacks_reads_mods_dir_and_copies_native_and_script_subdirs() {
        let tmp = tempfile::tempdir().unwrap();
        let src_profile = tmp.path().join("app.skuza.vodka");
        let src_runtime = tmp.path().join("vodka-continued");
        let extra_mods = tmp.path().join("extra-mods");
        fs::create_dir_all(src_runtime.join("mods")).unwrap();
        fs::create_dir_all(src_runtime.join("native/plugins")).unwrap();
        fs::create_dir_all(src_runtime.join("scripts/ExtendedShops")).unwrap();
        fs::create_dir_all(&extra_mods).unwrap();
        fs::write(src_runtime.join("mods/VODKA-CarPacks.dll"), b"MZcar").unwrap();
        fs::write(src_runtime.join("mods/vodka.exe"), b"MZcore").unwrap();
        fs::write(src_runtime.join("native/plugins/Custom.asi"), b"MZasi").unwrap();
        fs::write(src_runtime.join("scripts/ExtendedShops/init.luau"), b"return {}").unwrap();
        fs::write(src_runtime.join("scripts/ExtendedShops/config.json"), b"{\"ok\":true}").unwrap();
        fs::write(src_runtime.join("mods.ini"), "car.pack = 1\n").unwrap();
        fs::write(extra_mods.join("ExtraMod.dll"), b"MZextra").unwrap();
        fs::create_dir_all(&src_profile).unwrap();
        // Incompatible `launch.vsync` type forces strict Config deserialization to fail; hints must still succeed!
        let foreign_json = serde_json::json!({
            "paths": {
                "larpExe": src_runtime.join("vodka-continued.exe"),
                "modsDir": extra_mods
            },
            "launch": { "vsync": "incompatible-string" }
        });
        fs::write(src_profile.join("launcher-config.json"), serde_json::to_vec(&foreign_json).unwrap()).unwrap();

        let rs_base = tmp.path().join("rs-target");
        let rs_data = rs_base.join("data");
        fs::create_dir_all(rs_base.join("native/plugins")).unwrap();
        fs::create_dir_all(rs_base.join("native/scripts")).unwrap();
        fs::create_dir_all(&rs_data).unwrap();
        fs::write(rs_base.join("native/mods.ini"), "rs.custom = 1\n").unwrap();
        let mut rs_cfg = Config::initial(&rs_base);
        rs_cfg.paths.larp_exe = rs_base.join("rinphetamin.exe");
        rs_cfg.paths.data_dir = rs_data.clone();
        rs_cfg.launch.engine = crate::config::ENGINE_NATIVE.into();
        rs_cfg.save(&rs_base).unwrap();

        let preview = inspect_vodka_profile(&rs_base, &rs_data, Some(&src_profile));
        assert!(preview.found);
        assert_eq!(preview.mods_count, 4); // VODKA-CarPacks.dll + ExtraMod.dll + Custom.asi + ExtendedShops/

        let report = import_from_vodka(
            &rs_base,
            rs_cfg,
            &src_profile,
            &VodkaImportOptions {
                saves: false,
                settings: false,
                bindings: false,
                launcher_options: false,
                mods: true,
            },
        )
        .unwrap();
        assert!(report.files_copied >= 5);
        assert!(rs_base.join("mods/VODKA-CarPacks.dll").is_file());
        assert!(!rs_base.join("mods/vodka.exe").exists());
        assert!(rs_base.join("mods/ExtraMod.dll").is_file());
        assert!(rs_base.join("native/plugins/Custom.asi").is_file());
        assert!(rs_base.join("native/scripts/ExtendedShops/init.luau").is_file());
        assert!(rs_base.join("native/scripts/ExtendedShops/config.json").is_file());
        let native_ini = fs::read_to_string(rs_base.join("native/mods.ini")).unwrap();
        assert!(native_ini.contains("rs.custom = 1") && native_ini.contains("car.pack = 1"));
    }
}
