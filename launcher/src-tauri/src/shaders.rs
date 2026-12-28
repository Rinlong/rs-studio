//! Shader Toolkit: 1-click Fix Shaders, Rebuild Shaders, and Overwrite Shaders.
//!
//! Operates strictly on shader replacement files and derived shader/pipeline caches.
//! Never touches the player's game directory, saves, settings, or mods.

use std::{
    fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

use crate::{config::Config, native, pcsetup};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShaderToolReport {
    pub action: String,
    pub summary: String,
    pub bytes_freed: u64,
    pub files_affected: usize,
    pub should_compile: bool,
}

fn dir_size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else { return 0 };
    if meta.is_dir() {
        fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| dir_size(&e.path()))
            .sum()
    } else {
        meta.len()
    }
}

fn remove_path_if_exists(path: &Path) -> Result<(usize, u64)> {
    let Ok(meta) = fs::symlink_metadata(path) else { return Ok((0, 0)) };
    let bytes = dir_size(path);
    if meta.is_dir() {
        fs::remove_dir_all(path).with_context(|| format!("Removing {}", path.display()))?;
    } else {
        fs::remove_file(path).with_context(|| format!("Removing {}", path.display()))?;
    }
    Ok((1, bytes))
}

fn clear_native_ready_markers(root: &Path, cache_dir: &Path) -> Result<(usize, u64)> {
    let mut files = 0usize;
    let mut bytes = 0u64;
    let native_dir = root.join(native::FOLDER);
    for name in ["prepared.txt", "making"] {
        let (f, b) = remove_path_if_exists(&native_dir.join(name))?;
        files += f;
        bytes += b;
    }
    if let Ok(entries) = fs::read_dir(&native_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("part")) {
                let (f, b) = remove_path_if_exists(&p)?;
                files += f;
                bytes += b;
            }
        }
    }
    let pc_dir = native::pipelines(cache_dir);
    if let Ok(entries) = fs::read_dir(&pc_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue };
            let lower = name.to_ascii_lowercase();
            if p.is_file() && lower.ends_with(".bin") && (lower.starts_with("ready-") || lower.starts_with("finished-")) {
                let (f, b) = remove_path_if_exists(&p)?;
                files += f;
                bytes += b;
            }
        }
    }
    Ok((files, bytes))
}

fn format_size(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    if bytes as f64 >= GIB {
        format!("{:.2} GiB", bytes as f64 / GIB)
    } else if bytes as f64 >= MIB {
        format!("{:.1} MiB", bytes as f64 / MIB)
    } else if bytes >= 1024 {
        format!("{:.0} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// Audits `shader-replace/`, removes foreign shaders, restores missing sidecars,
/// and clears partial/stale native preparation markers without deleting valid compiled blobs.
pub fn fix_shaders(config: &Config, root: &Path) -> Result<ShaderToolReport> {
    ensure!(!native::running(), native::RUNNING);
    let native_dir = root.join(native::FOLDER);
    if native_dir.is_dir() {
        native::stop_later(&native_dir)?;
    }

    let mut foreign_removed = 0usize;
    let mut sidecars_restored = 0usize;
    let mut bytes_freed = 0u64;

    if let Some(sr_dir) = pcsetup::resolve_shader_replace_dir(config, root) {
        let audit = pcsetup::audit_shader_replace(&sr_dir);
        for foreign in audit.foreign_files {
            let (f, b) = remove_path_if_exists(&foreign)?;
            foreign_removed += f;
            bytes_freed += b;
        }
        if config.paths.shader_replace.as_os_str().is_empty() && sr_dir == root.join("shader-replace") {
            if let Ok(restored) = pcsetup::repair_bundled_sidecars(config, &sr_dir) {
                sidecars_restored = restored;
            }
        }
    }

    let (markers_cleared, marker_bytes) = clear_native_ready_markers(root, &config.paths.cache_dir)?;
    bytes_freed += marker_bytes;
    let total_files = foreign_removed + sidecars_restored + markers_cleared;

    let summary = format!(
        "Shader check complete: removed {foreign_removed} foreign file(s), restored {sidecars_restored} sidecar(s), cleared {markers_cleared} stale/partial marker(s) ({} freed). Valid compiled caches were preserved.",
        format_size(bytes_freed)
    );
    Ok(ShaderToolReport {
        action: "fix".into(),
        summary,
        bytes_freed,
        files_affected: total_files,
        should_compile: false,
    })
}

/// Wipes both Classic and Native compiled shader/pipeline caches cleanly (preserving saves,
/// settings, mods, and release binaries) so shaders rebuild cleanly from scratch.
pub fn rebuild_shaders(config: &Config, root: &Path) -> Result<ShaderToolReport> {
    ensure!(!native::running(), native::RUNNING);
    let native_dir = root.join(native::FOLDER);
    if native_dir.is_dir() {
        native::stop_later(&native_dir)?;
    }

    let mut bytes_freed = 0u64;
    let mut files_affected = 0usize;

    // 1. Clean native made files (render.pack, render.pipelines, prepared.txt, making, native/rinphetamin.exe, cache/pipelines/pc).
    if config.paths.larp_exe.is_absolute() {
        if let Ok(freed) = native::clean(config) {
            bytes_freed += freed;
            if freed > 0 {
                files_affected += 1;
            }
        }
    }

    // 2. Clean Classic & Legacy dual-core shader/pipeline cache directories.
    if config.paths.cache_dir.is_absolute() {
        for sub in [
            "shaders",
            "pipelines",
            "pascal/shaders",
            "pascal/pipelines",
            "legacy/shaders",
            "legacy/pipelines",
        ] {
            let (f, b) = remove_path_if_exists(&config.paths.cache_dir.join(sub))?;
            files_affected += f;
            bytes_freed += b;
        }
    }

    // 3. Remove foreign shader-replace files so the fresh compile starts clean.
    if let Some(sr_dir) = pcsetup::resolve_shader_replace_dir(config, root) {
        let audit = pcsetup::audit_shader_replace(&sr_dir);
        for foreign in audit.foreign_files {
            let (f, b) = remove_path_if_exists(&foreign)?;
            files_affected += f;
            bytes_freed += b;
        }
        if config.paths.shader_replace.as_os_str().is_empty() && sr_dir == root.join("shader-replace") {
            let _ = pcsetup::repair_bundled_sidecars(config, &sr_dir);
        }
    }

    let summary = format!(
        "Cleared {} of old shader and pipeline caches (saves, settings & mods untouched). Ready to compile fresh shaders.",
        format_size(bytes_freed)
    );
    Ok(ShaderToolReport {
        action: "rebuild".into(),
        summary,
        bytes_freed,
        files_affected,
        should_compile: true,
    })
}

fn is_shader_replace_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "dxil" | "views" | "interface" | "cbvs" | "srvs" | "tsrvs" | "tuavs"
    )
}

fn is_native_pack_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "render.pack" | "render.pack.from" | "render.pipelines" | "render.pipelines.from"
    )
}

fn sanitize_rel_parts(raw: &str) -> Option<Vec<String>> {
    let norm = raw.replace('\\', "/");
    let mut parts = Vec::new();
    for comp in Path::new(&norm).components() {
        match comp {
            Component::Normal(p) => parts.push(p.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if parts.is_empty() { None } else { Some(parts) }
}

/// Maps a relative path from an archive or folder into its target destination inside R&S Studio.
fn route_overwrite_target(parts: &[String], root: &Path, shader_root: &Path, cache_dir: &Path) -> Option<(PathBuf, bool)> {
    let lower: Vec<String> = parts.iter().map(|s| s.to_ascii_lowercase()).collect();
    let file_name = parts.last()?;
    let file_lower = lower.last()?;

    // 1. Explicit `shader-replace/...` subtree anywhere in the path.
    if let Some(idx) = lower.iter().position(|p| p == "shader-replace") {
        let rest = &parts[idx + 1..];
        if !rest.is_empty() {
            let mut dest = shader_root.to_path_buf();
            for seg in rest {
                dest.push(seg);
            }
            return Some((dest, false));
        }
    }

    // 2. Explicit `pipelines/pc/...` subtree.
    if let Some(idx) = lower.windows(2).position(|w| w[0] == "pipelines" && w[1] == "pc") {
        let rest = &parts[idx + 2..];
        if !rest.is_empty() && cache_dir.is_absolute() {
            let mut dest = native::pipelines(cache_dir);
            for seg in rest {
                dest.push(seg);
            }
            return Some((dest, true));
        }
    }

    // 3. Explicit `shaders/...` cache subtree (e.g. `cache/shaders/...`).
    if let Some(idx) = lower.iter().position(|p| p == "shaders") {
        let rest = &parts[idx + 1..];
        if !rest.is_empty() && cache_dir.is_absolute() {
            let mut dest = cache_dir.join("shaders");
            for seg in rest {
                dest.push(seg);
            }
            return Some((dest, false));
        }
    }

    // 4. Native pack / pipeline list files (`render.pack`, `render.pipelines`, `.from`).
    if is_native_pack_name(file_lower) {
        return Some((root.join(native::FOLDER).join(file_name), true));
    }

    // 5. `nvidia-od/<file>.dxil` or flat shader-replace files.
    let ext = Path::new(file_name).extension().and_then(|e| e.to_str()).unwrap_or("");
    if is_shader_replace_ext(ext) {
        if parts.len() >= 2 && lower[parts.len() - 2] == "nvidia-od" {
            return Some((shader_root.join("nvidia-od").join(file_name), false));
        }
        return Some((shader_root.join(file_name), false));
    }

    None
}

fn copy_stream_atomic(mut reader: impl Read, dest: &Path) -> Result<u64> {
    let parent = dest.parent().context("Target file has no parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    let written = io::copy(&mut reader, &mut tmp)?;
    tmp.as_file().sync_all()?;
    tmp.persist(dest).with_context(|| format!("Overwriting {}", dest.display()))?;
    Ok(written)
}

fn collect_files(dir: &Path, base: &Path, out: &mut Vec<(Vec<String>, PathBuf)>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("Reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect_files(&path, base, out)?;
        } else if meta.is_file() {
            let rel = path.strip_prefix(base).unwrap_or(&path);
            let rel_str = rel.to_string_lossy();
            if let Some(parts) = sanitize_rel_parts(&rel_str) {
                out.push((parts, path));
            }
        }
    }
    Ok(())
}

/// Overwrites shaders/packs from a user-selected folder, `.zip` archive, or individual shader/pack file.
pub fn overwrite_shaders(config: &Config, root: &Path, source: &Path) -> Result<ShaderToolReport> {
    ensure!(!native::running(), native::RUNNING);
    ensure!(source.exists(), "Selected shader source does not exist: {}", source.display());
    let native_dir = root.join(native::FOLDER);
    if native_dir.is_dir() {
        native::stop_later(&native_dir)?;
    }

    let mut files_written = 0usize;
    let mut bytes_written = 0u64;
    let mut touched_native = false;
    let shader_root = if !config.paths.shader_replace.as_os_str().is_empty() {
        config.paths.shader_replace.clone()
    } else if crate::legacy_core::has_dual_cores(root) {
        let active = crate::legacy_core::resolve_active_core(config, root);
        crate::legacy_core::core_shader_dir(root, active)
    } else {
        root.join("shader-replace")
    };

    if source.is_dir() {
        let mut items = Vec::new();
        // Preserve the selected folder's own name as top component if it's e.g. `shader-replace` or `pc`.
        let root_name = source.file_name().and_then(|n| n.to_str()).unwrap_or("");
        collect_files(source, source, &mut items)?;
        for (mut parts, full) in items {
            if matches!(root_name.to_ascii_lowercase().as_str(), "shader-replace" | "shaders" | "native" | "pipelines") {
                parts.insert(0, root_name.to_owned());
            }
            if let Some((dest, is_native)) = route_overwrite_target(&parts, root, &shader_root, &config.paths.cache_dir) {
                let f = fs::File::open(&full).with_context(|| format!("Opening {}", full.display()))?;
                bytes_written += copy_stream_atomic(f, &dest)?;
                files_written += 1;
                touched_native |= is_native;
            }
        }
    } else if source.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        let file = fs::File::open(source).with_context(|| format!("Opening {}", source.display()))?;
        let mut archive = zip::ZipArchive::new(file).with_context(|| format!("Reading ZIP {}", source.display()))?;
        for i in 0..archive.len() {
            let entry = archive.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            let Some(parts) = sanitize_rel_parts(entry.name()) else {
                bail!("Archive contains unsafe path: {}", entry.name());
            };
            if let Some((dest, is_native)) = route_overwrite_target(&parts, root, &shader_root, &config.paths.cache_dir) {
                bytes_written += copy_stream_atomic(entry, &dest)?;
                files_written += 1;
                touched_native |= is_native;
            }
        }
    } else {
        let name = source.file_name().and_then(|n| n.to_str()).context("Invalid source filename")?;
        let parts = vec![name.to_owned()];
        if let Some((dest, is_native)) = route_overwrite_target(&parts, root, &shader_root, &config.paths.cache_dir) {
            let f = fs::File::open(source).with_context(|| format!("Opening {}", source.display()))?;
            bytes_written += copy_stream_atomic(f, &dest)?;
            files_written += 1;
            touched_native |= is_native;
        }
    }

    if files_written == 0 {
        bail!(
            "No recognized shader files found in {}. Select a shader-replace folder, render.pack / render.pipelines, cache/pipelines folder, or a .zip archive containing them.",
            source.display()
        );
    }

    if touched_native {
        let _ = clear_native_ready_markers(root, &config.paths.cache_dir);
    }

    let summary = format!(
        "Overwrote {files_written} shader/cache file(s) ({}).{}",
        format_size(bytes_written),
        if touched_native { " Native pipeline readiness markers refreshed." } else { "" }
    );
    Ok(ShaderToolReport {
        action: "overwrite".into(),
        summary,
        bytes_freed: bytes_written,
        files_affected: files_written,
        should_compile: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn test_config(root: &Path) -> Config {
        let mut cfg = Config::default();
        cfg.paths.larp_exe = root.join("rinphetamin.exe");
        cfg.paths.cache_dir = root.join("cache");
        cfg.paths.data_dir = root.join("data");
        cfg
    }

    #[test]
    fn fix_shaders_clears_foreign_and_markers_but_keeps_pack_and_saves() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let cfg = test_config(root);
        fs::create_dir_all(root.join("shader-replace")).unwrap();
        fs::create_dir_all(root.join("native/making")).unwrap();
        fs::create_dir_all(root.join("cache/pipelines/pc")).unwrap();
        fs::create_dir_all(root.join("data/7952987A/saves")).unwrap();
        fs::write(root.join("shader-replace/.shader-pack-version"), b"victory").unwrap();
        fs::write(root.join("shader-replace/aaaaaaaaaaaaaaaa.compute.dxil"), b"legacy-shader").unwrap();
        fs::write(root.join("native/render.pack"), b"HUSTLER2keepme").unwrap();
        fs::write(root.join("native/prepared.txt"), b"stale").unwrap();
        fs::write(root.join("native/making/partial"), b"part").unwrap();
        fs::write(root.join("cache/pipelines/pc/ready-1234.bin"), b"r").unwrap();
        fs::write(root.join("cache/pipelines/pc/pipelines.bin"), b"compiled").unwrap();
        fs::write(root.join("data/7952987A/saves/save1.bin"), b"mysave").unwrap();

        let rep = fix_shaders(&cfg, root).unwrap();
        assert_eq!(rep.action, "fix");
        assert!(!root.join("shader-replace/.shader-pack-version").exists());
        assert!(root.join("shader-replace/aaaaaaaaaaaaaaaa.compute.dxil").is_file());
        assert!(!root.join("native/prepared.txt").exists());
        assert!(!root.join("native/making").exists());
        assert!(!root.join("cache/pipelines/pc/ready-1234.bin").exists());
        // Valid pack, compiled pipeline blobs, and saves must stay untouched.
        assert!(root.join("native/render.pack").is_file());
        assert!(root.join("cache/pipelines/pc/pipelines.bin").is_file());
        assert_eq!(fs::read(root.join("data/7952987A/saves/save1.bin")).unwrap(), b"mysave");
    }

    #[test]
    fn rebuild_shaders_wipes_all_caches_and_preserves_saves_and_mods() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let cfg = test_config(root);
        fs::create_dir_all(root.join("native")).unwrap();
        fs::create_dir_all(root.join("cache/shaders")).unwrap();
        fs::create_dir_all(root.join("cache/pipelines/pc")).unwrap();
        fs::create_dir_all(root.join("mods")).unwrap();
        fs::create_dir_all(root.join("data/7952987A/saves")).unwrap();
        fs::write(root.join("native/render.pack"), b"HUSTLER2pack").unwrap();
        fs::write(root.join("cache/shaders/foo.bin"), b"classic").unwrap();
        fs::write(root.join("cache/pipelines/pc/pipelines.bin"), b"native").unwrap();
        fs::write(root.join("mods/rinphetamin-VietHoa.dll"), b"mod").unwrap();
        fs::write(root.join("data/7952987A/saves/save1.bin"), b"mysave").unwrap();

        let rep = rebuild_shaders(&cfg, root).unwrap();
        assert!(rep.should_compile);
        assert!(!root.join("native/render.pack").exists());
        assert!(!root.join("cache/shaders").exists());
        assert!(!root.join("cache/pipelines").exists());
        assert!(root.join("mods/rinphetamin-VietHoa.dll").is_file());
        assert_eq!(fs::read(root.join("data/7952987A/saves/save1.bin")).unwrap(), b"mysave");
    }

    #[test]
    fn overwrite_shaders_supports_zip_and_rejects_path_traversal() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("app");
        fs::create_dir_all(&root).unwrap();
        let cfg = test_config(&root);
        fs::create_dir_all(root.join("native")).unwrap();
        fs::write(root.join("native/prepared.txt"), b"old").unwrap();

        let good_zip = tmp.path().join("good.zip");
        {
            let f = fs::File::create(&good_zip).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            z.start_file("shader-replace/0123456789abcdef.compute.dxil", opts).unwrap();
            z.write_all(b"DXBC_NEW").unwrap();
            z.start_file("native/render.pack", opts).unwrap();
            z.write_all(b"HUSTLER2_NEW").unwrap();
            z.finish().unwrap();
        }
        let rep = overwrite_shaders(&cfg, &root, &good_zip).unwrap();
        assert_eq!(rep.files_affected, 2);
        assert_eq!(fs::read(root.join("shader-replace/0123456789abcdef.compute.dxil")).unwrap(), b"DXBC_NEW");
        assert_eq!(fs::read(root.join("native/render.pack")).unwrap(), b"HUSTLER2_NEW");
        assert!(!root.join("native/prepared.txt").exists());

        let bad_zip = tmp.path().join("bad.zip");
        {
            let f = fs::File::create(&bad_zip).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            z.start_file("../escape.dxil", opts).unwrap();
            z.write_all(b"evil").unwrap();
            z.finish().unwrap();
        }
        assert!(overwrite_shaders(&cfg, &root, &bad_zip).is_err());
    }
}
