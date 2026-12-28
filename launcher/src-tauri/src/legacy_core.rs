//! Dual Legacy / GTX core resolution & VISE synchronization for R&S Studio — Legacy / GTX Edition.
//!
//! Ships two isolated, GPL-3.0-or-later Legacy cores under `<install_root>\cores\`:
//! - `cores\pascal\` — **PascalVODKA v0.9.17** (CheatoOfficial/PascalVODKA): GTX 10-series (Pascal),
//!   GTX 16-series, Volta, `meshemu` `d3d12.dll` proxy, MVFG 2×–4× frame generation, `ambient-live.txt`
//!   lighting, and `vodka-avx1.exe` for pre-AVX2 Sandy Bridge / Ivy Bridge CPUs.
//! - `cores\legacy\` — **Vodka Legacy v0.9.2-a** (cgz12345/vodka-legacy): built-in compute NoMesh
//!   (no external `d3d12.dll` proxy) supporting AMD RDNA 1 (RX 5500/5600/5700 XT), Vega, Polaris,
//!   Volta, Intel Arc/iGPU, and GTX fallback.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

pub const CORE_AUTO: &str = "auto";
pub const CORE_PASCAL: &str = "pascal";
pub const CORE_LEGACY: &str = "legacy";

pub const VENDOR_NVIDIA: u32 = 0x10de;
pub const VENDOR_AMD: u32 = 0x1002;
pub const VENDOR_INTEL: u32 = 0x8086;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CoreKind {
    Pascal,
    Legacy,
}

impl CoreKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            CoreKind::Pascal => CORE_PASCAL,
            CoreKind::Legacy => CORE_LEGACY,
        }
    }

    pub const fn folder(self) -> &'static str {
        self.as_str()
    }

    pub const fn label(self) -> &'static str {
        match self {
            CoreKind::Pascal => "R&S Pascal Core · GTX 10/16 & MVFG",
            CoreKind::Legacy => "R&S Legacy Core · AMD RDNA1 / NoMesh",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            CoreKind::Pascal => "R&S Pascal Core",
            CoreKind::Legacy => "R&S Legacy Core",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyCoreStatus {
    pub choice: String,
    pub resolved: &'static str,
    pub resolved_label: &'static str,
    pub resolved_short_label: &'static str,
    pub cpu_avx2: bool,
    pub using_avx1: bool,
    pub pascal_available: bool,
    pub legacy_available: bool,
    pub pascal_avx1_available: bool,
    pub meshemu_present: bool,
    pub active_exe: PathBuf,
    pub active_shader_dir: PathBuf,
    pub active_cache_dir: PathBuf,
    pub gpu_vendor: &'static str,
    pub gpu_name: Option<String>,
    pub gpu_is_rtx: bool,
}

/// Returns `true` if the host CPU supports x86-64-v3 instructions required by `vodka.exe`
/// (AVX2 + BMI2 + FMA). Older Sandy Bridge / Ivy Bridge CPUs return `false` and automatically
/// run `cores\pascal\vodka-avx1.exe`.
#[cfg(target_arch = "x86_64")]
pub fn cpu_supports_avx2() -> bool {
    std::arch::is_x86_feature_detected!("avx2")
        && std::arch::is_x86_feature_detected!("bmi2")
        && std::arch::is_x86_feature_detected!("fma")
}

#[cfg(not(target_arch = "x86_64"))]
pub fn cpu_supports_avx2() -> bool {
    true
}

pub fn gpu_is_rtx(gpu_name: Option<&str>) -> bool {
    let Some(name) = gpu_name else { return false };
    let lower = name.to_ascii_lowercase();
    lower.contains("rtx ") || lower.contains("rtx-") || lower.ends_with("rtx")
}

pub fn vendor_name(vendor_id: Option<u32>) -> &'static str {
    match vendor_id {
        Some(VENDOR_NVIDIA) => "nvidia",
        Some(VENDOR_AMD) => "amd",
        Some(VENDOR_INTEL) => "intel",
        _ => "unknown",
    }
}

pub fn core_dir(root: &Path, core: CoreKind) -> PathBuf {
    root.join("cores").join(core.folder())
}

pub fn core_exe(root: &Path, core: CoreKind, cpu_avx2: bool) -> PathBuf {
    let dir = core_dir(root, core);
    match core {
        CoreKind::Pascal => {
            if !cpu_avx2 {
                for name in ["rinphetamin-pascal-avx1.exe", "vodka-avx1.exe"] {
                    let cand = dir.join(name);
                    if cand.is_file() {
                        return cand;
                    }
                }
            }
            for name in ["rinphetamin-pascal.exe", "vodka.exe"] {
                let cand = dir.join(name);
                if cand.is_file() {
                    return cand;
                }
            }
            dir.join("rinphetamin-pascal.exe")
        }
        CoreKind::Legacy => {
            for name in ["rinphetamin-legacy.exe", "vodka.exe"] {
                let cand = dir.join(name);
                if cand.is_file() {
                    return cand;
                }
            }
            dir.join("rinphetamin-legacy.exe")
        }
    }
}

pub fn core_shader_dir(root: &Path, core: CoreKind) -> PathBuf {
    core_dir(root, core).join("shader-replace")
}

pub fn core_cache_dir(base_cache: &Path, core: CoreKind) -> PathBuf {
    base_cache.join(core.folder())
}

/// Given an executable path (either `<root>\cores\<pascal|legacy>\vodka*.exe` or `<root>\vodka.exe`),
/// returns the R&S Studio Legacy install root directory.
pub fn install_root_from_exe(exe: &Path) -> Option<PathBuf> {
    let parent = exe.parent()?;
    let parent_name = parent.file_name().and_then(|s| s.to_str()).unwrap_or_default();
    if parent_name.eq_ignore_ascii_case(CORE_PASCAL) || parent_name.eq_ignore_ascii_case(CORE_LEGACY) {
        if let Some(cores) = parent.parent()
            && cores
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case("cores"))
            && let Some(root) = cores.parent()
        {
            return Some(root.to_path_buf());
        }
    }
    Some(parent.to_path_buf())
}

/// Checks if `root` uses the dual-core Legacy layout (`cores\pascal\rinphetamin-pascal*.exe` or `cores\legacy\rinphetamin-legacy.exe`).
pub fn has_dual_cores(root: &Path) -> bool {
    let p = core_dir(root, CoreKind::Pascal);
    let l = core_dir(root, CoreKind::Legacy);
    p.join("rinphetamin-pascal.exe").is_file()
        || p.join("rinphetamin-pascal-avx1.exe").is_file()
        || l.join("rinphetamin-legacy.exe").is_file()
        || p.join("vodka.exe").is_file()
        || p.join("vodka-avx1.exe").is_file()
        || l.join("vodka.exe").is_file()
}

pub fn resolve_core_for(
    choice: &str,
    vendor_id: Option<u32>,
    cpu_avx2: bool,
    root: Option<&Path>,
) -> CoreKind {
    let pascal_ok = root.is_none_or(|r| {
        let p = core_dir(r, CoreKind::Pascal);
        p.join("rinphetamin-pascal.exe").is_file()
            || p.join("rinphetamin-pascal-avx1.exe").is_file()
            || p.join("vodka.exe").is_file()
            || p.join("vodka-avx1.exe").is_file()
    });
    let legacy_ok = root.is_none_or(|r| {
        let l = core_dir(r, CoreKind::Legacy);
        l.join("rinphetamin-legacy.exe").is_file() || l.join("vodka.exe").is_file()
    });

    let preferred = match choice.trim().to_ascii_lowercase().as_str() {
        CORE_PASCAL => CoreKind::Pascal,
        CORE_LEGACY => CoreKind::Legacy,
        _ => {
            if !cpu_avx2 {
                CoreKind::Pascal
            } else if matches!(vendor_id, Some(VENDOR_AMD | VENDOR_INTEL)) {
                CoreKind::Legacy
            } else {
                CoreKind::Pascal
            }
        }
    };

    match preferred {
        CoreKind::Pascal if pascal_ok => CoreKind::Pascal,
        CoreKind::Legacy if legacy_ok => CoreKind::Legacy,
        CoreKind::Pascal if legacy_ok => CoreKind::Legacy,
        CoreKind::Legacy if pascal_ok => CoreKind::Pascal,
        other => other,
    }
}

pub fn resolve_active_core(config: &crate::config::Config, root: &Path) -> CoreKind {
    let hw = crate::hardware::detect();
    resolve_core_for(
        &config.launch.legacy_core,
        hw.vendor_id,
        cpu_supports_avx2(),
        Some(root),
    )
}

pub fn status(config: &crate::config::Config, root: &Path) -> LegacyCoreStatus {
    let hw = crate::hardware::detect();
    let avx2 = cpu_supports_avx2();
    let resolved = resolve_core_for(&config.launch.legacy_core, hw.vendor_id, avx2, Some(root));
    let pascal_dir = core_dir(root, CoreKind::Pascal);
    let legacy_dir = core_dir(root, CoreKind::Legacy);
    let pascal_available = pascal_dir.join("rinphetamin-pascal.exe").is_file()
        || pascal_dir.join("vodka.exe").is_file();
    let pascal_avx1_available = pascal_dir.join("rinphetamin-pascal-avx1.exe").is_file()
        || pascal_dir.join("vodka-avx1.exe").is_file();
    let legacy_available = legacy_dir.join("rinphetamin-legacy.exe").is_file()
        || legacy_dir.join("vodka.exe").is_file();
    let active_exe = if has_dual_cores(root) {
        core_exe(root, resolved, avx2)
    } else {
        config.paths.larp_exe.clone()
    };
    let using_avx1 = active_exe
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|n| {
            n.eq_ignore_ascii_case("rinphetamin-pascal-avx1.exe")
                || n.eq_ignore_ascii_case("vodka-avx1.exe")
        });
    let active_shader_dir = if !config.paths.shader_replace.as_os_str().is_empty() {
        config.paths.shader_replace.clone()
    } else if has_dual_cores(root) {
        core_shader_dir(root, resolved)
    } else {
        root.join("shader-replace")
    };
    let active_cache_dir = if has_dual_cores(root) {
        core_cache_dir(&config.paths.cache_dir, resolved)
    } else {
        config.paths.cache_dir.clone()
    };
    let meshemu_present = pascal_dir.join("d3d12.dll").is_file() && pascal_dir.join("meshemu").is_dir();

    LegacyCoreStatus {
        choice: config.launch.legacy_core.clone(),
        resolved: resolved.as_str(),
        resolved_label: resolved.label(),
        resolved_short_label: resolved.short_label(),
        cpu_avx2: avx2,
        using_avx1,
        pascal_available,
        legacy_available,
        pascal_avx1_available,
        meshemu_present,
        active_exe,
        active_shader_dir,
        active_cache_dir,
        gpu_vendor: vendor_name(hw.vendor_id),
        gpu_is_rtx: gpu_is_rtx(hw.gpu.as_deref()),
        gpu_name: hw.gpu,
    }
}

fn copy_if_newer_or_missing(src: &Path, dst: &Path) {
    let Ok(src_meta) = fs::metadata(src) else { return };
    if !src_meta.is_file() {
        return;
    }
    let needs_copy = match fs::metadata(dst) {
        Ok(dst_meta) => {
            dst_meta.len() != src_meta.len()
                || src_meta
                    .modified()
                    .ok()
                    .zip(dst_meta.modified().ok())
                    .is_some_and(|(s, d)| s > d)
        }
        Err(_) => true,
    };
    if needs_copy {
        if let Some(parent) = dst.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::copy(src, dst);
    }
}

fn mirror_tree(src: &Path, dst: &Path) {
    let Ok(entries) = fs::read_dir(src) else { return };
    let _ = fs::create_dir_all(dst);
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            mirror_tree(&from, &to);
        } else if from.is_file() {
            copy_if_newer_or_missing(&from, &to);
        }
    }
}

/// Mirrors root runtime assets (`SDL3.dll`, `D3D12\D3D12Core.dll`, `fsr/`, `xess/`) into both
/// `cores\pascal\` and `cores\legacy\` without touching `cores\pascal\d3d12.dll` (`meshemu`).
pub fn sync_runtimes_into_cores(root: &Path) {
    for core in [CoreKind::Pascal, CoreKind::Legacy] {
        let dir = core_dir(root, core);
        if !dir.is_dir() {
            continue;
        }
        for file in ["SDL3.dll", r"D3D12\D3D12Core.dll"] {
            let src = root.join(file);
            if src.is_file() {
                copy_if_newer_or_missing(&src, &dir.join(file));
            }
        }
        for sub in ["fsr", "xess"] {
            let src = root.join(sub);
            if src.is_dir() {
                mirror_tree(&src, &dir.join(sub));
            }
        }
    }
}

/// Mirrors root VISE core DLLs/configs (`xinput1_4.dll`, `vise_core.dll`, `vise.ini`,
/// `vise-bundle.json`) and `profiles/`, `plugins/`, `scripts/` trees into both
/// `cores\pascal\` and `cores\legacy\` whenever those core folders exist, so VISE + Luau +
/// texture/VFS plugins work seamlessly regardless of which Legacy core runs.
pub fn sync_vise_into_cores(root: &Path) {
    for core in [CoreKind::Pascal, CoreKind::Legacy] {
        let dir = core_dir(root, core);
        if !dir.is_dir() {
            continue;
        }
        for file in crate::mods::VISE_NATIVE_MIRROR_FILES {
            let src = root.join(file);
            if src.is_file() {
                copy_if_newer_or_missing(&src, &dir.join(file));
            }
        }
        for sub in ["profiles", "plugins", "scripts"] {
            let src = root.join(sub);
            if src.is_dir() {
                mirror_tree(&src, &dir.join(sub));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_core_routes_nvidia_to_pascal_and_amd_intel_to_legacy() {
        assert_eq!(resolve_core_for("auto", Some(VENDOR_NVIDIA), true, None), CoreKind::Pascal);
        assert_eq!(resolve_core_for("auto", Some(VENDOR_AMD), true, None), CoreKind::Legacy);
        assert_eq!(resolve_core_for("auto", Some(VENDOR_INTEL), true, None), CoreKind::Legacy);
        // Non-AVX2 CPU always routes to Pascal (vodka-avx1.exe).
        assert_eq!(resolve_core_for("auto", Some(VENDOR_AMD), false, None), CoreKind::Pascal);
        assert_eq!(resolve_core_for("pascal", Some(VENDOR_AMD), true, None), CoreKind::Pascal);
        assert_eq!(resolve_core_for("legacy", Some(VENDOR_NVIDIA), true, None), CoreKind::Legacy);
    }

    #[test]
    fn install_root_unwraps_cores_subdirectories() {
        let root = Path::new(r"C:\Games\RS-Studio-Legacy");
        assert_eq!(
            install_root_from_exe(&root.join(r"cores\pascal\rinphetamin-pascal.exe")).as_deref(),
            Some(root)
        );
        assert_eq!(
            install_root_from_exe(&root.join(r"cores\pascal\rinphetamin-pascal-avx1.exe")).as_deref(),
            Some(root)
        );
        assert_eq!(
            install_root_from_exe(&root.join(r"cores\legacy\rinphetamin-legacy.exe")).as_deref(),
            Some(root)
        );
        assert_eq!(
            install_root_from_exe(&root.join(r"cores\pascal\vodka.exe")).as_deref(),
            Some(root)
        );
        assert_eq!(
            install_root_from_exe(&root.join(r"cores\pascal\vodka-avx1.exe")).as_deref(),
            Some(root)
        );
        assert_eq!(
            install_root_from_exe(&root.join(r"cores\legacy\vodka.exe")).as_deref(),
            Some(root)
        );
        assert_eq!(
            install_root_from_exe(&root.join("rinphetamin.exe")).as_deref(),
            Some(root)
        );
    }

    #[test]
    fn avx1_exe_selected_automatically_when_cpu_lacks_avx2() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let pascal = core_dir(root, CoreKind::Pascal);
        fs::create_dir_all(&pascal).unwrap();
        fs::write(pascal.join("rinphetamin-pascal.exe"), b"avx2").unwrap();
        fs::write(pascal.join("rinphetamin-pascal-avx1.exe"), b"avx1").unwrap();
        assert_eq!(core_exe(root, CoreKind::Pascal, true), pascal.join("rinphetamin-pascal.exe"));
        assert_eq!(core_exe(root, CoreKind::Pascal, false), pascal.join("rinphetamin-pascal-avx1.exe"));
    }

    #[test]
    fn sync_vise_mirrors_dlls_and_plugins_into_both_cores() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("cores/pascal")).unwrap();
        fs::create_dir_all(root.join("cores/legacy")).unwrap();
        fs::create_dir_all(root.join("plugins")).unwrap();
        fs::create_dir_all(root.join("scripts/lib")).unwrap();
        fs::write(root.join("xinput1_4.dll"), b"xinput").unwrap();
        fs::write(root.join("vise_core.dll"), b"vise").unwrap();
        fs::write(root.join("plugins/vise-luau.asi"), b"luau").unwrap();
        fs::write(root.join("scripts/lib/shop.luau"), b"return {}").unwrap();

        sync_vise_into_cores(root);

        for core in ["pascal", "legacy"] {
            assert!(root.join(format!("cores/{core}/xinput1_4.dll")).is_file());
            assert!(root.join(format!("cores/{core}/vise_core.dll")).is_file());
            assert!(root.join(format!("cores/{core}/plugins/vise-luau.asi")).is_file());
            assert!(root.join(format!("cores/{core}/scripts/lib/shop.luau")).is_file());
        }
    }

    #[test]
    fn sync_runtimes_mirrors_agility_sdl_fsr_xess_without_touching_meshemu() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("cores/pascal")).unwrap();
        fs::create_dir_all(root.join("cores/legacy")).unwrap();
        fs::create_dir_all(root.join("D3D12")).unwrap();
        fs::create_dir_all(root.join("fsr")).unwrap();
        fs::create_dir_all(root.join("xess")).unwrap();
        fs::write(root.join("cores/pascal/d3d12.dll"), b"meshemu").unwrap();
        fs::write(root.join("SDL3.dll"), b"sdl3").unwrap();
        fs::write(root.join("D3D12/D3D12Core.dll"), b"agility").unwrap();
        fs::write(root.join("fsr/amd_fidelityfx_loader_dx12.dll"), b"fsr").unwrap();
        fs::write(root.join("xess/libxess.dll"), b"xess").unwrap();

        sync_runtimes_into_cores(root);

        assert_eq!(fs::read(root.join("cores/pascal/d3d12.dll")).unwrap(), b"meshemu");
        for core in ["pascal", "legacy"] {
            assert!(root.join(format!("cores/{core}/SDL3.dll")).is_file());
            assert!(root.join(format!("cores/{core}/D3D12/D3D12Core.dll")).is_file());
            assert!(root.join(format!("cores/{core}/fsr/amd_fidelityfx_loader_dx12.dll")).is_file());
            assert!(root.join(format!("cores/{core}/xess/libxess.dll")).is_file());
        }
    }
}
