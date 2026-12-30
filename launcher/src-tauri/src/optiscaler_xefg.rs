//! OptiScaler v10 + `dlssg-to-xefg` + Intel XeSS Multi-Frame Generation (2x–6x) for NVIDIA RTX 20/30 GPUs.
//!
//! Layout placed beside the target executable (`rinphetamin.exe` for Classic, `native/rinphetamin.exe` for Native):
//!
//! - `dxgi.dll` (copy of `OptiScaler.dll` — conflict-free with R&S Studio's `xinput1_4.dll` / `winmm.dll` / `dinput8.dll` / `version.dll` mod proxies)
//! - `OptiScaler.ini` (configured with `FGInput=nvngxfg`, `FGNvngxReplacement=dlssg-to-xefg`, and `InterpolationCount = multiplier - 1`)
//! - `OptiScaler\libxess_fg.dll` & `OptiScaler\libxell.dll` (reused from R&S Studio's existing `xess` runtime)
//! - `OptiScaler\custom\dlssg-to-xefg\dlssg\dlssg_to_xefg_intel_is_better.dll` (from `FakeMichau/dlssg-to-xefg`)
//! - `OptiScaler\.rs-studio-optiscaler-xefg.txt` (ownership marker listing every file R&S Studio wrote)
//!
//! Every file written by R&S Studio is recorded in the marker file. Player-owned `dxgi.dll`, `OptiScaler.ini`, or
//! `OptiScaler\` files are never overwritten or deleted. Turning this mode off removes every marked file and any
//! subdirectories left empty.

use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use tempfile::NamedTempFile;

pub const PROXY_DLL: &str = "dxgi.dll";
pub const CONFIG_FILE: &str = "OptiScaler.ini";
pub const OPTI_FOLDER: &str = "OptiScaler";
pub const MARKER_NAME: &str = ".rs-studio-optiscaler-xefg.txt";
pub const MARKER_HEADER: &str = "# RS-STUDIO-OPTISCALER-XEFG v1";
pub const XESS_FILES: [&str; 2] = ["libxess_fg.dll", "libxell.dll"];
pub const OPTI_DLL_NAME: &str = "OptiScaler.dll";
pub const PLUGIN_DLL_NAME: &str = "dlssg_to_xefg_intel_is_better.dll";
pub const PLUGIN_REL: &str = "OptiScaler/custom/dlssg-to-xefg/dlssg/dlssg_to_xefg_intel_is_better.dll";

pub const MIN_MULTIPLIER: u32 = 2;
pub const MAX_MULTIPLIER: u32 = 6;
pub const DEFAULT_MULTIPLIER: u32 = 2;

/// Whether a multiplier is in the supported 2x–6x range.
pub const fn valid_multiplier(multiplier: u32) -> bool {
    multiplier >= MIN_MULTIPLIER && multiplier <= MAX_MULTIPLIER
}

/// Verified source paths from R&S Studio's runtime directories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sources {
    pub optiscaler_dll: PathBuf,
    pub plugin_dll: PathBuf,
    pub xess_dir: PathBuf,
    pub dlss_dir: Option<PathBuf>,
}

fn find_file(candidates: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    candidates.into_iter().find(|path| path.is_file())
}

fn has_xess_pair(dir: &Path) -> bool {
    XESS_FILES.iter().all(|name| dir.join(name).is_file())
}

/// Runtime cache folder name for `OptiScaler.dll` (kept distinct from `OptiScaler\` because Windows is case-insensitive).
pub const OPTI_RUNTIME_FOLDER: &str = "optiscaler-runtime";

/// Locates `OptiScaler.dll`, `dlssg_to_xefg_intel_is_better.dll`, and the `libxess_fg.dll` + `libxell.dll` pair.
pub fn find_sources(root: &Path, game_dir: &Path) -> Option<Sources> {
    let optiscaler_dll = find_file([
        root.join(OPTI_RUNTIME_FOLDER).join(OPTI_DLL_NAME),
        game_dir.join("bin").join(OPTI_RUNTIME_FOLDER).join(OPTI_DLL_NAME),
    ])?;
    let plugin_dll = find_file([
        root.join("dlssg-to-xefg").join(PLUGIN_DLL_NAME),
        game_dir.join("bin").join("dlssg-to-xefg").join(PLUGIN_DLL_NAME),
    ])?;
    let xess_dir = [root.join("xess"), game_dir.join("bin").join("xess")]
        .into_iter()
        .find(|dir| has_xess_pair(dir))?;
    let dlss_dir = [root.join("dlss"), game_dir.join("bin").join("dlss")]
        .into_iter()
        .find(|dir| dir.join("nvngx_dlss.dll").is_file());
    Some(Sources {
        optiscaler_dll,
        plugin_dll,
        xess_dir,
        dlss_dir,
    })
}

/// Generates `OptiScaler.ini` for OptiScaler v10 + `dlssg-to-xefg` at the requested multiplier (2x–6x).
pub fn render_ini(multiplier: u32) -> String {
    render_ini_with_paths(multiplier, None, None)
}

/// Generates `OptiScaler.ini` with explicit library paths so OptiScaler never loses DLSS/DLSSD/XeSS
/// and falls back to built-in FSR 2.1.2 (which breaks Ray Reconstruction, Max RT, and Path Tracing).
pub fn render_ini_with_paths(
    multiplier: u32,
    dlss_dir: Option<&Path>,
    xess_dir: Option<&Path>,
) -> String {
    render_ini_with_options(multiplier, dlss_dir, xess_dir, "dlss", true)
}

/// Generates `OptiScaler.ini` with explicit library paths and selected DX12 upscaler.
/// When Ray Reconstruction is inactive and the user picked `xess` (or `fsr`), route
/// OptiScaler's `Dx12Upscaler` accordingly while keeping `FGInput=nvngxfg` so `dlssg-to-xefg`
/// still drives 2x–6x Intel XeSS Multi-Frame Generation.
pub fn render_ini_with_options(
    multiplier: u32,
    dlss_dir: Option<&Path>,
    xess_dir: Option<&Path>,
    upscaler: &str,
    rr_active: bool,
) -> String {
    let clamped = multiplier.clamp(MIN_MULTIPLIER, MAX_MULTIPLIER);
    let interp = clamped - 1;
    let dx12_upscaler = if !rr_active && upscaler.eq_ignore_ascii_case("xess") {
        "xess"
    } else if !rr_active && upscaler.eq_ignore_ascii_case("fsr") {
        "fsr31"
    } else {
        "dlss"
    };
    let rr_upscaler = if dlss_dir.is_some_and(|dir| dir.join("nvngx_dlssd.dll").is_file()) {
        "dlssd"
    } else {
        "auto"
    };
    let mut lines = vec![
        "; Written by R&S Studio for OptiScaler + dlssg-to-xefg Multi-Frame Generation (RTX 20/30).".to_owned(),
        "; Turning this mode off in the launcher removes these files and restores the folder.".to_owned(),
        "[Upscalers]".to_owned(),
        format!("Dx12Upscaler={dx12_upscaler}"),
        format!("RRUpscaler={rr_upscaler}"),
        String::new(),
        "[FrameGen]".to_owned(),
        "Enabled=true".to_owned(),
        "FGInput=nvngxfg".to_owned(),
        "FGOutput=auto".to_owned(),
        "FGNvngxReplacement=dlssg-to-xefg".to_owned(),
        String::new(),
        "[DLSSG]".to_owned(),
        format!("InterpolationCount={interp}"),
        format!("OverrideInterpolationCount={interp}"),
        String::new(),
        "[XeFG]".to_owned(),
        format!("InterpolationCount={interp}"),
        format!("OverrideInterpolationCount={interp}"),
        String::new(),
        "[Spoofing]".to_owned(),
        "Dxgi=false".to_owned(),
        "SpoofHAGS=true".to_owned(),
        String::new(),
        "[Menu]".to_owned(),
        "DisableSplash=true".to_owned(),
        "ShowFps=false".to_owned(),
        String::new(),
        "[Libraries]".to_owned(),
        "OptiDllPath=.\\OptiScaler".to_owned(),
    ];
    if let Some(dir) = dlss_dir {
        lines.push(format!("NvngxFeaturePath={}", dir.display()));
        let dlss_dll = dir.join("nvngx_dlss.dll");
        if dlss_dll.is_file() {
            lines.push(format!("NvngxDlssPath={}", dlss_dll.display()));
        }
    }
    if let Some(dir) = xess_dir {
        let xess_dll = dir.join("libxess.dll");
        if xess_dll.is_file() {
            lines.push(format!("XeSSPath={}", xess_dll.display()));
        }
    }
    lines.extend([
        "XeFGPath=.\\OptiScaler\\libxess_fg.dll".to_owned(),
        "XeLLPath=.\\OptiScaler\\libxell.dll".to_owned(),
        String::new(),
        "[Log]".to_owned(),
        "LogToFile=true".to_owned(),
        "LogLevel=2".to_owned(),
        "SingleFile=true".to_owned(),
        String::new(),
    ]);
    lines.join("\r\n")
}

/// Returns `true` when `filename` inside `dir` is explicitly owned by R&S Studio's OptiScaler marker.
pub fn is_managed_proxy(dir: &Path, filename: &str) -> bool {
    matches!(
        read_marker(dir),
        Ok(Some(owned)) if owned.iter().any(|entry| entry.eq_ignore_ascii_case(filename))
    )
}

fn marker_path(target_dir: &Path) -> PathBuf {
    target_dir.join(OPTI_FOLDER).join(MARKER_NAME)
}

fn is_safe_rel(rel: &str) -> bool {
    let path = Path::new(rel);
    !rel.is_empty()
        && !path.is_absolute()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

fn read_marker(target_dir: &Path) -> Result<Option<Vec<String>>> {
    let path = marker_path(target_dir);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("Reading {}", path.display())),
    };
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some(MARKER_HEADER) {
        return Ok(None);
    }
    let files = lines
        .map(str::trim)
        .filter(|line| !line.is_empty() && is_safe_rel(line))
        .map(str::to_owned)
        .collect();
    Ok(Some(files))
}

fn write_marker(target_dir: &Path, files: &[&str]) -> Result<()> {
    let mut text = String::from(MARKER_HEADER);
    text.push_str("\r\n");
    for rel in files {
        text.push_str(rel);
        text.push_str("\r\n");
    }
    atomic_write(&marker_path(target_dir), text.as_bytes())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().context("Path has no parent directory")?;
    fs::create_dir_all(dir)?;
    let mut temp = NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.persist(path)
        .with_context(|| format!("Writing {}", path.display()))?;
    Ok(())
}

fn same_file_bytes(a: &Path, b: &Path) -> bool {
    let len = |path: &Path| fs::metadata(path).map(|m| m.len()).ok();
    len(a).is_some()
        && len(a) == len(b)
        && matches!((fs::read(a), fs::read(b)), (Ok(a), Ok(b)) if a == b)
}

fn remove_if_exists(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("Removing {}", path.display())),
    }
}

/// Relative paths R&S Studio manages inside `target_dir`.
const MANAGED_FILES: [&str; 5] = [
    PROXY_DLL,
    CONFIG_FILE,
    "OptiScaler/libxess_fg.dll",
    "OptiScaler/libxell.dll",
    PLUGIN_REL,
];

/// Empty subdirectories removed bottom-up on cleanup.
const MANAGED_DIRS: [&str; 4] = [
    "OptiScaler/custom/dlssg-to-xefg/dlssg",
    "OptiScaler/custom/dlssg-to-xefg",
    "OptiScaler/custom",
    OPTI_FOLDER,
];

/// Installs or updates OptiScaler + `dlssg-to-xefg` + XeSS pair + `OptiScaler.ini` in `target_dir`.
///
/// Refuses to overwrite any existing managed file that was not previously recorded in R&S Studio's marker file,
/// protecting player-owned OptiScaler or proxy installations.
pub fn install(target_dir: &Path, sources: &Sources, multiplier: u32) -> Result<()> {
    install_with_options(target_dir, sources, multiplier, "dlss", true)
}

/// Same as [`install`], selecting `Dx12Upscaler` based on the player's upscaler and Ray Reconstruction state.
pub fn install_with_options(
    target_dir: &Path,
    sources: &Sources,
    multiplier: u32,
    upscaler: &str,
    rr_active: bool,
) -> Result<()> {
    ensure!(
        valid_multiplier(multiplier),
        "OptiScaler XeFG multiplier must be between {MIN_MULTIPLIER}x and {MAX_MULTIPLIER}x (got {multiplier}x)"
    );
    ensure!(
        sources.optiscaler_dll.is_file(),
        "Missing {}",
        sources.optiscaler_dll.display()
    );
    ensure!(
        sources.plugin_dll.is_file(),
        "Missing {}",
        sources.plugin_dll.display()
    );
    ensure!(
        has_xess_pair(&sources.xess_dir),
        "{} is missing {} or {}",
        sources.xess_dir.display(),
        XESS_FILES[0],
        XESS_FILES[1]
    );

    let mut owned = read_marker(target_dir)?.unwrap_or_default();
    let is_rs_managed_unmarked = |rel: &str, dest: &Path| -> bool {
        match rel {
            CONFIG_FILE => fs::read_to_string(dest).ok().is_some_and(|text| {
                text.lines().next().is_some_and(|first| {
                    let trimmed = first.trim_start_matches('\u{feff}');
                    trimmed.starts_with("; Written by R&S Studio")
                        || trimmed.starts_with("; Written by Tequila")
                })
            }),
            PROXY_DLL => same_file_bytes(&sources.optiscaler_dll, dest),
            "OptiScaler/libxess_fg.dll" => {
                same_file_bytes(&sources.xess_dir.join(XESS_FILES[0]), dest)
            }
            "OptiScaler/libxell.dll" => {
                same_file_bytes(&sources.xess_dir.join(XESS_FILES[1]), dest)
            }
            PLUGIN_REL => same_file_bytes(&sources.plugin_dll, dest),
            _ => false,
        }
    };
    for rel in MANAGED_FILES {
        let dest = target_dir.join(rel);
        if dest.exists() && !owned.iter().any(|entry| entry.eq_ignore_ascii_case(rel)) {
            if is_rs_managed_unmarked(rel, &dest) {
                owned.push(rel.to_owned());
            } else {
                anyhow::bail!(
                    "Preserving existing player-owned file {} (not managed by R&S Studio)",
                    dest.display()
                );
            }
        }
    }

    // Write the ownership marker first so a partial install can always be cleanly rolled back.
    write_marker(target_dir, &MANAGED_FILES)?;

    let copies = [
        (sources.optiscaler_dll.as_path(), PROXY_DLL),
        (&sources.xess_dir.join(XESS_FILES[0]), "OptiScaler/libxess_fg.dll"),
        (&sources.xess_dir.join(XESS_FILES[1]), "OptiScaler/libxell.dll"),
        (sources.plugin_dll.as_path(), PLUGIN_REL),
    ];
    for (from, rel) in copies {
        let to = target_dir.join(rel);
        if !same_file_bytes(from, &to) {
            atomic_write(&to, &fs::read(from).with_context(|| format!("Reading {}", from.display()))?)?;
        }
    }

    let ini = render_ini_with_options(
        multiplier,
        sources.dlss_dir.as_deref(),
        Some(sources.xess_dir.as_path()),
        upscaler,
        rr_active,
    );
    let ini_path = target_dir.join(CONFIG_FILE);
    let current = fs::read_to_string(&ini_path).ok();
    if current.as_deref() != Some(ini.as_str()) {
        atomic_write(&ini_path, ini.as_bytes())?;
    }
    Ok(())
}

/// Removes every file listed in R&S Studio's marker file inside `target_dir`, the marker itself, and any empty
/// subdirectories created for OptiScaler. Does nothing when no R&S Studio marker is present.
pub fn cleanup(target_dir: &Path) -> Result<()> {
    let Some(owned) = read_marker(target_dir)? else {
        return Ok(());
    };
    for rel in owned {
        remove_if_exists(&target_dir.join(rel))?;
    }
    remove_if_exists(&marker_path(target_dir))?;
    for rel in MANAGED_DIRS {
        // Only removes the directory when completely empty so player files stay intact.
        let _ = fs::remove_dir(target_dir.join(rel));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_owned()];
        while let Some(folder) = stack.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    out.push((path.strip_prefix(dir).unwrap().to_owned(), fs::read(&path).unwrap()));
                }
            }
        }
        out.sort();
        out
    }

    struct Fixture {
        _temp: tempfile::TempDir,
        root: PathBuf,
        target: PathBuf,
        sources: Sources,
    }

    impl Fixture {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().join("root");
            let target = temp.path().join("native");
            fs::create_dir_all(root.join(OPTI_RUNTIME_FOLDER)).unwrap();
            fs::create_dir_all(root.join("dlssg-to-xefg")).unwrap();
            fs::create_dir_all(root.join("xess")).unwrap();
            fs::create_dir_all(&target).unwrap();
            let optiscaler_dll = root.join(OPTI_RUNTIME_FOLDER).join(OPTI_DLL_NAME);
            let plugin_dll = root.join("dlssg-to-xefg").join(PLUGIN_DLL_NAME);
            let xess_dir = root.join("xess");
            fs::write(&optiscaler_dll, b"optiscaler-v10").unwrap();
            fs::write(&plugin_dll, b"dlssg-to-xefg-b34").unwrap();
            fs::write(xess_dir.join("libxess_fg.dll"), b"xess-fg").unwrap();
            fs::write(xess_dir.join("libxell.dll"), b"xell").unwrap();
            Self {
                _temp: temp,
                root,
                target,
                sources: Sources {
                    optiscaler_dll,
                    plugin_dll,
                    xess_dir,
                    dlss_dir: None,
                },
            }
        }
    }

    #[test]
    fn render_ini_writes_expected_keys_for_2x_through_6x() {
        for mult in 2..=6u32 {
            let interp = mult - 1;
            let ini = render_ini(mult);
            assert!(ini.contains("[Upscalers]\r\nDx12Upscaler=dlss\r\nRRUpscaler=auto\r\n"), "{ini}");
            assert!(ini.contains("[FrameGen]\r\nEnabled=true\r\nFGInput=nvngxfg\r\nFGOutput=auto\r\nFGNvngxReplacement=dlssg-to-xefg\r\n"), "{ini}");
            assert!(ini.contains(&format!("[DLSSG]\r\nInterpolationCount={interp}\r\nOverrideInterpolationCount={interp}\r\n")), "{ini}");
            assert!(ini.contains(&format!("[XeFG]\r\nInterpolationCount={interp}\r\nOverrideInterpolationCount={interp}\r\n")), "{ini}");
            assert!(ini.contains("[Spoofing]\r\nDxgi=false\r\nSpoofHAGS=true\r\n"), "{ini}");
            assert!(ini.contains("[Menu]\r\nDisableSplash=true\r\nShowFps=false\r\n"), "{ini}");
            assert!(ini.contains("OptiDllPath=.\\OptiScaler\r\n"), "{ini}");
            assert!(ini.contains("XeFGPath=.\\OptiScaler\\libxess_fg.dll\r\n"), "{ini}");
            assert!(ini.contains("XeLLPath=.\\OptiScaler\\libxell.dll\r\n"), "{ini}");
        }
        // Out-of-range inputs clamp cleanly.
        assert!(render_ini(1).contains("InterpolationCount=1\r\n"));
        assert!(render_ini(9).contains("InterpolationCount=5\r\n"));
    }

    #[test]
    fn render_ini_with_paths_wires_dlss_dlssd_and_xess_libraries() {
        let fx = Fixture::new();
        let dlss_dir = fx.root.join("dlss");
        fs::create_dir_all(&dlss_dir).unwrap();
        fs::write(dlss_dir.join("nvngx_dlss.dll"), b"dlss").unwrap();
        fs::write(dlss_dir.join("nvngx_dlssd.dll"), b"dlssd").unwrap();
        fs::write(fx.sources.xess_dir.join("libxess.dll"), b"xess-sr").unwrap();

        let ini = render_ini_with_paths(4, Some(&dlss_dir), Some(&fx.sources.xess_dir));
        assert!(ini.contains("Dx12Upscaler=dlss\r\n"), "{ini}");
        assert!(ini.contains("RRUpscaler=dlssd\r\n"), "{ini}");
        assert!(ini.contains("DisableSplash=true\r\nShowFps=false\r\n"), "{ini}");
        assert!(ini.contains(&format!("NvngxFeaturePath={}\r\n", dlss_dir.display())), "{ini}");
        assert!(ini.contains(&format!("NvngxDlssPath={}\r\n", dlss_dir.join("nvngx_dlss.dll").display())), "{ini}");
        assert!(ini.contains(&format!("XeSSPath={}\r\n", fx.sources.xess_dir.join("libxess.dll").display())), "{ini}");
    }

    #[test]
    fn is_managed_proxy_tracks_only_marker_owned_files() {
        let fx = Fixture::new();
        assert!(!is_managed_proxy(&fx.target, PROXY_DLL));
        fs::write(fx.target.join(PROXY_DLL), b"foreign").unwrap();
        assert!(!is_managed_proxy(&fx.target, PROXY_DLL));
        fs::remove_file(fx.target.join(PROXY_DLL)).unwrap();

        install(&fx.target, &fx.sources, 3).unwrap();
        assert!(is_managed_proxy(&fx.target, PROXY_DLL));
        assert!(is_managed_proxy(&fx.target, "DXGI.DLL"));
        assert!(!is_managed_proxy(&fx.target, "d3d12.dll"));

        cleanup(&fx.target).unwrap();
        assert!(!is_managed_proxy(&fx.target, PROXY_DLL));
    }

    #[test]
    fn install_update_and_cleanup_are_fully_reversible() {
        let fx = Fixture::new();
        assert_eq!(find_sources(&fx.root, &fx.root), Some(fx.sources.clone()));

        install(&fx.target, &fx.sources, 3).unwrap();
        assert_eq!(fs::read(fx.target.join(PROXY_DLL)).unwrap(), b"optiscaler-v10");
        assert_eq!(fs::read(fx.target.join("OptiScaler/libxess_fg.dll")).unwrap(), b"xess-fg");
        assert_eq!(fs::read(fx.target.join("OptiScaler/libxell.dll")).unwrap(), b"xell");
        assert_eq!(fs::read(fx.target.join(PLUGIN_REL)).unwrap(), b"dlssg-to-xefg-b34");
        assert!(fs::read_to_string(fx.target.join(CONFIG_FILE)).unwrap().contains("InterpolationCount=2\r\n"));
        assert!(marker_path(&fx.target).is_file());

        // Re-running with the same multiplier is idempotent.
        let before = snapshot(&fx.target);
        install(&fx.target, &fx.sources, 3).unwrap();
        assert_eq!(snapshot(&fx.target), before);

        // Changing multiplier updates OptiScaler.ini without touching DLLs.
        install(&fx.target, &fx.sources, 6).unwrap();
        assert!(fs::read_to_string(fx.target.join(CONFIG_FILE)).unwrap().contains("InterpolationCount=5\r\n"));
        assert!(fs::read_to_string(fx.target.join(CONFIG_FILE)).unwrap().contains("OverrideInterpolationCount=5\r\n"));

        // Invalid multipliers are rejected.
        assert!(install(&fx.target, &fx.sources, 1).is_err());
        assert!(install(&fx.target, &fx.sources, 7).is_err());

        // Cleanup removes every managed file and empty folder.
        cleanup(&fx.target).unwrap();
        assert!(snapshot(&fx.target).is_empty());
        assert!(!fx.target.join(OPTI_FOLDER).exists());
    }

    #[test]
    fn player_owned_files_are_never_overwritten_or_deleted() {
        for existing in [PROXY_DLL, CONFIG_FILE, "OptiScaler/libxess_fg.dll"] {
            let fx = Fixture::new();
            let path = fx.target.join(existing);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"player-owned").unwrap();
            let before = snapshot(&fx.target);
            assert!(install(&fx.target, &fx.sources, 4).is_err(), "{existing} should block overwrite");
            assert_eq!(snapshot(&fx.target), before);
            cleanup(&fx.target).unwrap();
            assert_eq!(snapshot(&fx.target), before);
        }

        // Extra player file inside OptiScaler/ survives cleanup of R&S Studio's managed files.
        let fx = Fixture::new();
        install(&fx.target, &fx.sources, 2).unwrap();
        let note = fx.target.join("OptiScaler/my-notes.txt");
        fs::write(&note, b"keep me").unwrap();
        cleanup(&fx.target).unwrap();
        assert_eq!(fs::read(&note).unwrap(), b"keep me");
        assert!(!fx.target.join(PROXY_DLL).exists());
        assert!(!fx.target.join(CONFIG_FILE).exists());
        assert!(!fx.target.join(PLUGIN_REL).exists());
    }

    #[test]
    fn find_sources_requires_all_three_runtimes() {
        let fx = Fixture::new();
        fs::remove_file(fx.sources.xess_dir.join("libxell.dll")).unwrap();
        assert_eq!(find_sources(&fx.root, &fx.root), None);
    }

    #[test]
    fn render_ini_with_options_routes_upscaler_when_rr_off() {
        let xess_ini = render_ini_with_options(6, None, None, "xess", false);
        assert!(xess_ini.contains("Dx12Upscaler=xess\r\n"));
        assert!(xess_ini.contains("FGInput=nvngxfg\r\n"));
        assert!(xess_ini.contains("FGNvngxReplacement=dlssg-to-xefg\r\n"));
        assert!(xess_ini.contains("InterpolationCount=5\r\n"));

        let fsr_ini = render_ini_with_options(4, None, None, "fsr", false);
        assert!(fsr_ini.contains("Dx12Upscaler=fsr31\r\n"));

        let rr_ini = render_ini_with_options(6, None, None, "xess", true);
        assert!(rr_ini.contains("Dx12Upscaler=dlss\r\n"));
    }

    #[test]
    fn auto_adopts_unmarked_rs_studio_files_but_preserves_foreign_dxgi() {
        let fx = Fixture::new();
        // Simulate an upgrade where files were copied without the ownership marker.
        fs::create_dir_all(fx.target.join("OptiScaler/custom/dlssg-to-xefg/dlssg")).unwrap();
        fs::copy(&fx.sources.optiscaler_dll, fx.target.join(PROXY_DLL)).unwrap();
        fs::copy(fx.sources.xess_dir.join("libxess_fg.dll"), fx.target.join("OptiScaler/libxess_fg.dll")).unwrap();
        fs::copy(fx.sources.xess_dir.join("libxell.dll"), fx.target.join("OptiScaler/libxell.dll")).unwrap();
        fs::copy(&fx.sources.plugin_dll, fx.target.join(PLUGIN_REL)).unwrap();
        fs::write(fx.target.join(CONFIG_FILE), "; Written by R&S Studio for OptiScaler\r\n").unwrap();
        assert!(!marker_path(&fx.target).exists());

        install(&fx.target, &fx.sources, 6).unwrap();
        assert!(marker_path(&fx.target).is_file());
        assert!(fs::read_to_string(fx.target.join(CONFIG_FILE)).unwrap().contains("InterpolationCount=5\r\n"));

        // Foreign dxgi.dll without marker must still be preserved.
        let fx2 = Fixture::new();
        fs::write(fx2.target.join(PROXY_DLL), b"reshade-dxgi-foreign").unwrap();
        assert!(install(&fx2.target, &fx2.sources, 4).is_err());
        assert_eq!(fs::read(fx2.target.join(PROXY_DLL)).unwrap(), b"reshade-dxgi-foreign");
    }
}
