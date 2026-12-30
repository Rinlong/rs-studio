//! What a player has to make NVIDIA's libraries do more on a card than they offer for it, as R&S Studio loads it (`crates/larp-gpu/src/streamline.rs`,
//! GPL-3.0-or-later). None of it comes with this program.
//!
//! - `LARP_MFG_UNLOCKER`, the path of a library (the launcher's option): loaded before anything of NVIDIA's. DLSS then makes up to three pictures to a
//!   frame whatever it says of the card, unless `LARP_MFG_STREAMLINE_MOST=1`.
//! - `LARP_DLSS_INT8`, `LARP_DLSS_INT8_DIR`, `LARP_DLSS_INT8_FG`: the package with models in whole numbers for an RTX 20 or 30.
//!
//! R&S Studio also passes over a check in the loaded `nvngx_dlssg.dll` on an RTX 40 by itself (`framewarp/mfg.rs`), after which Streamline still offers
//! such a card one picture to a frame. Tried here on an RTX 4080, the library then makes the same picture, the one half way, three times: that is left out.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::*};

use super::generate::MOST;

/// The player's own library is there.
static UNLOCKER: AtomicBool = AtomicBool::new(false);
/// The package with models in whole numbers is there, and makes pictures too.
static INT8_MAKES: AtomicBool = AtomicBool::new(false);

pub(super) fn loaded() -> bool {
    UNLOCKER.load(Relaxed)
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

/// The library `LARP_MFG_UNLOCKER` names. (A switch's word is none: there is nothing of ours to switch.)
fn unlocker(value: Option<String>) -> Option<PathBuf> {
    value.filter(|v| !["auto", "0", "1", "false", "true", "off", "on"].contains(&v.to_ascii_lowercase().as_str())).map(PathBuf::from)
}

/// The two modes of the package (DLSS's and Ray Reconstruction's) for one of the option's.
fn int8_modes(value: &str) -> Option<[&'static str; 2]> {
    Some(match value.to_ascii_lowercase().as_str() {
        "auto-precision" | "auto-int8" => ["Auto-INT8", "Mixed"],
        "auto-performance" | "auto-perf" => ["Auto-PERF", "Performance"],
        "m-int8" | "preset-m-precision" => ["M-INT8", "Mixed"],
        "m-perf" | "preset-m-performance" => ["M-PERF", "Performance"],
        "l-int8" | "preset-l-precision" => ["L-INT8", "Mixed"],
        "l-perf" | "preset-l-performance" => ["L-PERF", "Performance"],
        _ => return None,
    })
}

/// Whether the library is wanted on a card that is not NVIDIA's too.
pub(super) fn xemfg_wanted() -> bool {
    !optiscaler_xefg_active() && var("LARP_XEMFG").as_deref() == Some("1")
}

/// Whether OptiScaler v10 + `dlssg-to-xefg` Multi-Frame Generation is active for this launch.
/// While true, MFG-Unlocker is strictly suppressed so the two frame-gen layers never conflict.
pub(super) fn optiscaler_xefg_active() -> bool {
    var("LARP_OPTISCALER_XEFG").as_deref() == Some("1")
}

fn optiscaler_allows_unlocker(optiscaler_xefg: bool) -> bool {
    !optiscaler_xefg
}

fn json_u32(json: &str, key: &str) -> Option<u32> {
    let quoted = format!("\"{key}\"");
    let after = json[json.find(&quoted)? + quoted.len()..].trim_start().strip_prefix(':')?.trim_start();
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// Diagnostic status for XeMFG standalone: whether `xemfgStandalone=1` is set in `RTXMFG-Universal.json` and where
/// Intel's `libxess_fg.dll` + `libxell.dll` pair sits. Returns `(ready, message)`.
fn xemfg_status(program: &Path, unlocker: &Path) -> (bool, String) {
    const FOLDER: &str = "MFG-Unlocker";
    const CONTROL: &str = "RTXMFG-Universal.json";
    let pair = |dir: &Path| dir.join("libxess_fg.dll").is_file() && dir.join("libxell.dll").is_file();
    let pair_dir = [unlocker.with_file_name("RTXMFG-XeSS"), unlocker.parent().unwrap_or(program).to_owned(), program.to_owned()]
        .into_iter()
        .find(|dir| pair(dir));
    let configs = [program.to_owned(), program.join(FOLDER)];
    let config = configs
        .iter()
        .find_map(|dir| std::fs::read(dir.join(CONTROL)).ok().map(|b| (dir.join(CONTROL), String::from_utf8_lossy(&b).into_owned())));
    let switched_on = config.as_ref().is_some_and(|(_, text)| json_u32(text, "xemfgStandalone") == Some(1));
    let has_multiplier = config.as_ref().is_some_and(|(_, text)| json_u32(text, "multiplier").is_some());
    match (switched_on && has_multiplier, pair_dir) {
        (true, Some(dir)) => (true, format!("XeMFG standalone is on (xemfgStandalone=1); Intel XeSS FG pair in {}", dir.display())),
        (false, _) => (
            false,
            format!(
                "XeMFG standalone requested (LARP_XEMFG=1), but {CONTROL} in {} has no xemfgStandalone=1 with multiplier",
                program.join(FOLDER).display()
            ),
        ),
        (true, None) => (
            false,
            format!(
                "XeMFG standalone is on, but libxess_fg.dll and libxell.dll were not found together in {}",
                unlocker.with_file_name("RTXMFG-XeSS").display()
            ),
        ),
    }
}

/// Whether the package is asked for: it brings an RTX 20 or 30 what model M needs.
pub(super) fn int8_wanted() -> bool {
    var("LARP_DLSS_INT8").is_some_and(|v| int8_modes(&v).is_some())
}

/// Whether the package makes the pictures between two as well. It and an unlocker do not bear each other, so it does where both are asked for;
/// `LARP_DLSS_INT8_FG` says otherwise.
fn int8_makes() -> bool {
    match var("LARP_DLSS_INT8_FG").as_deref() {
        Some("1") => true,
        Some("0") => false,
        _ => unlocker(var("LARP_MFG_UNLOCKER")).is_some(),
    }
}

/// The package reads this when it is loaded.
fn int8_ini([dlss, rays]: [&str; 2], makes: bool) -> String {
    format!(
        "; Written by R&S Studio from LARP_DLSS_INT8\n[General]\nEnabled={}\n\n[SuperResolution]\nMode={dlss}\n\n[RayReconstruction]\nMode={rays}\n\n\
         [Logging]\nLevel=2\nDirectory=dlssg_sm86\\logs\n",
        u8::from(makes)
    )
}

/// Loads a library the player names, for good.
fn load(path: &Path) -> Result<PathBuf, String> {
    use std::os::windows::ffi::OsStrExt;
    let path = std::path::absolute(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a whole path with an end, of a library the player asked for by name.
    let library = unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(name.as_ptr()) };
    if library.is_null() { Err(format!("{}: {}", path.display(), std::io::Error::last_os_error())) } else { Ok(path) }
}

fn load_int8(modes: [&str; 2]) -> Result<PathBuf, String> {
    let beside = || crate::mods::beside("dlss-int8").ok_or("the program's folder is not known".to_owned());
    let folder = var("LARP_DLSS_INT8_DIR").map_or_else(beside, |f| Ok(f.into()))?;
    let library = folder.join("dlssg_sm86.dll");
    if let Some(missing) = [library.clone(), folder.join(r"dlssg_sm86\backend\sm86_backend.dll")].iter().find(|f| !f.is_file()) {
        return Err(format!("there is no {} (LARP_DLSS_INT8_DIR names the package's folder)", missing.display()));
    }
    let ini = folder.join("dlssg_sm86.ini");
    std::fs::write(&ini, int8_ini(modes, int8_makes())).map_err(|e| format!("{}: {e}", ini.display()))?;
    load(&library)
}

fn log_optiscaler_dxgi_module() {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
    let name: Vec<u16> = "dxgi.dll\0".encode_utf16().collect();
    // SAFETY: NUL-terminated static literal; buffer length passed explicitly.
    let path = unsafe {
        let module = GetModuleHandleW(name.as_ptr());
        if module.is_null() {
            None
        } else {
            let mut buf = vec![0u16; 1024];
            let len = GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) as usize;
            (len > 0 && len < buf.len()).then(|| String::from_utf16_lossy(&buf[..len]))
        }
    };
    match path {
        Some(p) => {
            let lower = p.to_ascii_lowercase();
            if lower.contains("\\system32\\") || lower.contains("\\syswow64\\") {
                tracing::warn!(
                    "OptiScaler + dlssg-to-xefg: dxgi.dll resolved to system DLL ({p}) instead of OptiScaler proxy; 2x-6x XeFG will not activate"
                );
            } else {
                tracing::info!("OptiScaler + dlssg-to-xefg: active dxgi.dll module = {p}");
            }
        }
        None => tracing::warn!("OptiScaler + dlssg-to-xefg: dxgi.dll is not loaded yet"),
    }
}

/// Loads what the player asks for. To be called before there is a device on a card of NVIDIA's, once.
pub(super) fn before_the_device() {
    let optiscaler_xefg = optiscaler_xefg_active();
    let allow_unlocker = optiscaler_allows_unlocker(optiscaler_xefg);
    if optiscaler_xefg {
        let mult = var("LARP_OPTISCALER_XEFG_MULT").unwrap_or_else(|| "auto".into());
        tracing::info!("OptiScaler + dlssg-to-xefg MFG is active ({mult}x); MFG-Unlocker is suppressed for this launch");
        log_optiscaler_dxgi_module();
    }
    let int8 = var("LARP_DLSS_INT8").filter(|v| !v.eq_ignore_ascii_case("off"));
    let modes = int8.as_deref().and_then(int8_modes);
    let program = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_owned()));
    if let Some(path) = unlocker(var("LARP_MFG_UNLOCKER")) {
        if !allow_unlocker {
            tracing::info!("MFG Unlocker: suppressed because OptiScaler + dlssg-to-xefg MFG is active");
        } else if modes.is_some() && int8_makes() {
            tracing::info!("MFG Unlocker: not loaded: the DLSS INT8 package makes the pictures (LARP_DLSS_INT8_FG)");
        } else {
            match load(&path) {
                Ok(path) => {
                    UNLOCKER.store(true, Relaxed);
                    tracing::info!("MFG Unlocker: loaded ({})", path.display());
                    if let Some(program) = &program
                        && xemfg_wanted()
                    {
                        let (ok, message) = xemfg_status(program, &path);
                        if ok {
                            tracing::info!("MFG Unlocker: {message}");
                        } else {
                            tracing::warn!("MFG Unlocker: {message}");
                        }
                    }
                }
                Err(why) => tracing::warn!("MFG Unlocker: not loaded: {why}"),
            }
        }
    }
    match (int8, modes) {
        (None, _) => {}
        (Some(value), None) => tracing::warn!("DLSS INT8: LARP_DLSS_INT8 has no mode {value:?}"),
        (Some(value), Some(modes)) => match load_int8(modes) {
            Ok(path) => {
                INT8_MAKES.store(int8_makes(), Relaxed);
                tracing::info!("DLSS INT8: loaded ({}), {value}: {modes:?}, frame generation {}", path.display(), if int8_makes() { "too" } else { "not" });
            }
            Err(why) => tracing::warn!("DLSS INT8: not loaded: {why}"),
        },
    }
}

/// The player's library is there, or SM86 INT8 frame generation is enabled (`LARP_MFG_STREAMLINE_MOST=1`: no more than the card is offered).
pub(super) fn makes_most() -> bool {
    (UNLOCKER.load(Relaxed) || INT8_MAKES.load(Relaxed)) && var("LARP_MFG_STREAMLINE_MOST").as_deref() != Some("1")
}

/// How many pictures there are to a frame at the most, where the library says `most`.
pub(super) fn most(most: u32) -> u32 {
    if makes_most() { MOST } else { most }
}

/// Whether pictures beyond what the card is offered, or all of them, are somebody else's work: `each` to a frame.
pub(super) fn at_work(each: u32, offered: u32) -> bool {
    INT8_MAKES.load(Relaxed) || UNLOCKER.load(Relaxed) && each > offered
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Alone in its process, with `LARP_STREAMLINE_DIR` for the folder with NVIDIA's file, and any of the options above.
    #[test]
    #[ignore = "needs a card and a driver that have it, and NVIDIA's files"]
    fn as_many_pictures_as_are_offered_come_at_even_steps() {
        use super::super::{dlss, nvidia_files, testgpu::Gpu};
        before_the_device();
        let gpu = Gpu::get().expect("a card");
        println!("{:?}", dlss::prepare(&gpu.device, &nvidia_files::folders()));
        let offers = super::super::generate::offers();
        println!("unlocker {UNLOCKER:?}, package {INT8_MAKES:?}; {offers:?}");
        bars(&gpu, offers.0.expect("frame generation") as usize);
    }

    /// A white bar goes eighty points to the right each frame: where it is in the pictures between two.
    fn bars(gpu: &super::super::testgpu::Gpu, each: usize) {
        use super::super::dlssg::{Feature, For, Work};
        use super::super::fsrfg::tests::{fill, half, middle_row};
        use super::super::generate::{Copies, Inputs, Lie, tests::*, turn};
        use windows::Win32::Graphics::Dxgi::Common::*;
        let (size, format) = ([1280, 720], DXGI_FORMAT_R8G8B8A8_UNORM);
        let of = |format| super::super::passes::texture(&gpu.device, size, format).unwrap();
        let copies = std::sync::Arc::new(Copies::for_tests(of(DXGI_FORMAT_R32_FLOAT), of(DXGI_FORMAT_R16G16_FLOAT)));
        let mut feature = Err(String::new());
        gpu.run(|l| feature = Feature::new(l, For { size, format, render: size }));
        let feature = feature.expect("a feature");
        let (picture, into) = (of(format), (0..each).map(|_| of(format)).collect::<Vec<_>>());
        for n in 0..6u32 {
            let x = 200 + 80 * n;
            let inside = move |px: u32| (x..x + 80).contains(&px);
            fill(gpu, &picture, format, |px, _| if inside(px) { 0xffff_ffff } else { 0xff00_0000 });
            fill(gpu, &copies.vectors, DXGI_FORMAT_R16G16_FLOAT, |px, _| if inside(px) { half(-80.0) } else { 0 });
            fill(gpu, &copies.depth, DXGI_FORMAT_R32_FLOAT, |px, _| if inside(px) { 0.5f32.to_bits() } else { 0.1f32.to_bits() });
            let (inputs, view) = (Inputs { copies: copies.clone(), said: SAID_LARGE, moves: true, view: None, consumed: Default::default() }, view_at(0.0));
            let work = Work { picture: &picture, into: &into, inputs: &inputs, view: &view, earlier: &view, reset: n == 0, bright: false, field: None };
            let (reads, writes) = ([&picture, &copies.depth, &copies.vectors], into.iter().collect::<Vec<_>>());
            let mut done = Err(String::new());
            // SAFETY: an open list; all live until it has run.
            gpu.run(|l| unsafe {
                turn(l, &reads, Lie::Home, Lie::Read);
                turn(l, &writes, Lie::Home, Lie::Written);
                done = feature.record(l, &work);
                turn(l, &writes, Lie::Written, Lie::Home);
                turn(l, &reads, Lie::Read, Lie::Home);
            });
            done.expect("pictures");
            let at: Vec<Option<usize>> = into.iter().map(|t| { let row = middle_row(gpu, t, format); (0..1280).find(|&px| row[4 * px] > 128) }).collect();
            println!("{n}: the bar is at {x}; in the pictures before that at {at:?}");
            for (i, at) in at.iter().enumerate().filter(|_| n > 1) {
                let meant = (x - 80) as usize + 80 * (i + 1) / (each + 1);
                assert!(at.expect("a bar").abs_diff(meant) <= 6, "picture {i}: {at:?} for {meant}");
            }
        }
    }

    #[test]
    fn the_options_say_what_they_say_in_rsstudio() {
        assert!([None, Some("auto"), Some("0"), Some("On")].into_iter().all(|v| unlocker(v.map(str::to_owned)).is_none()));
        assert_eq!(unlocker(Some(r"C:\t\mfg\MFGUnlocker.dll".into())), Some(r"C:\t\mfg\MFGUnlocker.dll".into()));
        assert_eq!((int8_modes("Auto-Precision"), int8_modes("preset-l-performance")), (Some(["Auto-INT8", "Mixed"]), Some(["L-PERF", "Performance"])));
        assert_eq!((int8_modes("off"), int8_modes("yes")), (None, None));
        let ini = int8_ini(["M-INT8", "Mixed"], true);
        assert!(ini.contains("[General]\nEnabled=1\n") && ini.contains("[SuperResolution]\nMode=M-INT8\n") && ini.contains("[RayReconstruction]\nMode=Mixed\n"));
    }

    #[test]
    fn sm86_int8_fg_enables_makes_most_without_mfg_unlocker() {
        let was_unlocker = UNLOCKER.swap(false, Relaxed);
        let was_int8 = INT8_MAKES.swap(true, Relaxed);
        assert!(makes_most());
        assert!(at_work(3, 0));
        UNLOCKER.store(was_unlocker, Relaxed);
        INT8_MAKES.store(was_int8, Relaxed);
    }

    #[test]
    fn optiscaler_xefg_suppresses_mfg_unlocker() {
        assert!(optiscaler_allows_unlocker(false));
        assert!(!optiscaler_allows_unlocker(true));
    }

    #[test]
    fn xemfg_status_reports_missing_pair_and_config() {
        let base = std::env::temp_dir().join(format!("rs-studio-xemfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let mfg = base.join("mfg").join("MFGUnlocker.dll");
        std::fs::create_dir_all(mfg.parent().unwrap()).unwrap();
        let (ok, msg) = xemfg_status(&base, &mfg);
        assert!(!ok && msg.contains("no xemfgStandalone=1"), "{msg}");
        std::fs::create_dir_all(base.join("MFG-Unlocker")).unwrap();
        std::fs::write(base.join("MFG-Unlocker/RTXMFG-Universal.json"), r#"{"multiplier":2,"xemfgStandalone":1}"#).unwrap();
        let (ok, msg) = xemfg_status(&base, &mfg);
        assert!(!ok && msg.contains("were not found together"), "{msg}");
        let pair = mfg.with_file_name("RTXMFG-XeSS");
        std::fs::create_dir_all(&pair).unwrap();
        std::fs::write(pair.join("libxess_fg.dll"), b"fg").unwrap();
        std::fs::write(pair.join("libxell.dll"), b"ll").unwrap();
        let (ok, msg) = xemfg_status(&base, &mfg);
        assert!(ok && msg.contains("xemfgStandalone=1"), "{msg}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
