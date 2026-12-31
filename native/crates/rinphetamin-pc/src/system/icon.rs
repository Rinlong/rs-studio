//! The icon of the game's window, and so of its button on the taskbar: the game's own, made while it runs from the pictures its folder has. Its
//! manifest (`MicrosoftGame.config`, beside its program) names them in the `ShellVisuals` element. Nothing of them is kept. If there are none, the
//! window stays as Windows makes it, and the log says so. From Darner's `icon.rs` (GPL-3.0-or-later). (`darner.exe`, which starts the game, has Darner's.)

use std::path::{Component, Path, PathBuf};

/// `ShellVisuals` logo attributes in order of preference, with the edge
/// length each one is nominally drawn at.
const LOGOS: [(&str, u32); 3] = [
    ("Square44x44Logo", 44),
    ("Square150x150Logo", 150),
    ("Square480x480Logo", 480),
];
/// Only when none of [`LOGOS`] is there.
const LAST_RESORT: (&str, u32) = ("StoreLogo", 50);

/// The attributes of the first element called `element`, as written in the
/// text (a `>` inside a quoted value does not end the tag).
fn element_attributes(xml: &str, element: &str) -> Vec<(String, String)> {
    let open = format!("<{element}");
    let mut from = 0;
    let start = loop {
        let Some(at) = xml[from..].find(&open) else {
            return Vec::new();
        };
        let after = from + at + open.len();
        match xml[after..].chars().next() {
            Some(c) if c.is_whitespace() || c == '/' || c == '>' => break after,
            _ => from = after,
        }
    };
    let mut quote = None;
    let mut end = xml.len();
    for (i, c) in xml[start..].char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '>') => {
                end = start + i;
                break;
            }
            _ => {}
        }
    }
    let mut rest = &xml[start..end];
    let mut out = Vec::new();
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].trim().to_owned();
        let value = rest[eq + 1..].trim_start();
        let Some(q) = value.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let Some(close) = value[1..].find(q) else { break };
        out.push((name, value[1..1 + close].replace("&amp;", "&")));
        rest = &value[close + 2..];
    }
    out
}

/// The logo files a manifest names: `(nominal size, relative path)`.
fn logos_from_manifest(xml: &str) -> Vec<(u32, String)> {
    let attrs = element_attributes(xml, "ShellVisuals");
    let get = |key: &str| {
        attrs
            .iter()
            .find(|(k, v)| k == key && !v.trim().is_empty())
            .map(|(_, v)| v.trim().to_owned())
    };
    let mut found: Vec<(u32, String)> = LOGOS
        .iter()
        .filter_map(|(key, size)| get(key).map(|v| (*size, v)))
        .collect();
    if found.is_empty()
        && let Some(v) = get(LAST_RESORT.0)
    {
        found.push((LAST_RESORT.1, v));
    }
    found
}

/// `relative` as a path below the game folder, or `None` if it is absolute,
/// has a drive or share, or leaves the folder (`..`).
fn safe_relative(relative: &str) -> Option<PathBuf> {
    let text = relative.trim().replace('/', "\\");
    if text.is_empty() || text.starts_with('\\') || text.contains(':') {
        return None;
    }
    let path = PathBuf::from(&text);
    path.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
        .then_some(path)
}

/// Which logo to scale to `want` pixels: the smallest that is not smaller,
/// else the largest there is.
fn pick_source(sizes: &[u32], want: u32) -> Option<usize> {
    sizes
        .iter()
        .enumerate()
        .filter(|(_, s)| **s >= want)
        .min_by_key(|(_, s)| **s)
        .or_else(|| sizes.iter().enumerate().max_by_key(|(_, s)| **s))
        .map(|(i, _)| i)
}

/// The manifest in `dir`, whatever the case of its name.
fn find_manifest(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        e.file_name()
            .to_str()
            .is_some_and(|n| n.eq_ignore_ascii_case("MicrosoftGame.config"))
            .then(|| e.path())
    })
}

/// The logo files that exist inside `dir`, with their nominal sizes.
fn game_logos(dir: &Path) -> Vec<(u32, PathBuf)> {
    let Some(text) = find_manifest(dir).and_then(|p| std::fs::read(p).ok()) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&text);
    let text = text.trim_start_matches('\u{feff}');
    let root = dir.canonicalize().ok();
    logos_from_manifest(text)
        .into_iter()
        .filter_map(|(size, rel)| {
            let Some(rel) = safe_relative(&rel) else {
                tracing::warn!("icon: the manifest names a path outside the game folder; skipped");
                return None;
            };
            let full = dir.join(rel).canonicalize().ok()?;
            // A link must not lead out of the folder either.
            root.as_ref().is_some_and(|r| full.starts_with(r)).then_some((size, full))
        })
        .collect()
}

pub use imp::{build_ico_for_game, notify_shell_icon_changed};
pub(crate) use imp::{cached, dress, ensure, prewarm};
#[cfg(test)]
pub(crate) use imp::fallback_ico_bytes;

mod imp {
    use super::*;
    use std::sync::{Mutex, PoisonError};
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA,
        IWICBitmapSource, IWICImagingFactory, IWICPalette, WICBitmapDitherTypeNone,
        WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::core::{Interface, PCWSTR};
    use windows_sys::Win32::Foundation::{HWND, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject, GetDC, ReleaseDC,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::Shell::{SHCNE_UPDATEITEM, SHCNF_FLUSHNOWAIT, SHCNF_PATHW, SHChangeNotify};
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;

    const FALLBACK_PNG: &[u8] = include_bytes!("../../../../../launcher/src-tauri/icons/128x128.png");
    const FALLBACK_ICO: &[u8] = include_bytes!("../../../../../launcher/src-tauri/icons/icon.ico");
    const ICO_SIZES: [u32; 6] = [16, 24, 32, 48, 64, 128];

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum IconSource {
        PeResource,
        GameLogos,
        Fallback,
    }

    impl IconSource {
        fn describe(self) -> &'static str {
            match self {
                Self::PeResource => "the embedded PE resource",
                Self::GameLogos => "the game's own",
                Self::Fallback => "R&S Studio fallback",
            }
        }
    }

    static CACHED: Mutex<Option<([u32; 2], [isize; 2], IconSource)>> = Mutex::new(None);

    #[cfg(test)]
    pub(crate) fn fallback_ico_bytes() -> &'static [u8] {
        FALLBACK_ICO
    }

    pub(crate) fn cached() -> Option<[isize; 2]> {
        CACHED.lock().unwrap_or_else(PoisonError::into_inner).map(|(_, icons, _)| icons)
    }

    /// Loads icons from the current executable's embedded PE `RT_GROUP_ICON` (ID 1).
    fn pe_resource_icons(sizes: [u32; 2]) -> Option<[isize; 2]> {
        // SAFETY: querying our own module handle and loading icon resource ID 1.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            if module.is_null() {
                return None;
            }
            let big = wm::LoadImageW(
                module,
                1 as *const u16,
                wm::IMAGE_ICON,
                sizes[0] as i32,
                sizes[0] as i32,
                wm::LR_DEFAULTCOLOR,
            );
            let small = wm::LoadImageW(
                module,
                1 as *const u16,
                wm::IMAGE_ICON,
                sizes[1] as i32,
                sizes[1] as i32,
                wm::LR_DEFAULTCOLOR,
            );
            if !big.is_null() && !small.is_null() {
                Some([big as isize, small as isize])
            } else {
                if !big.is_null() {
                    wm::DestroyIcon(big as wm::HICON);
                }
                if !small.is_null() {
                    wm::DestroyIcon(small as wm::HICON);
                }
                None
            }
        }
    }

    /// Creates an `HICON` directly from PNG bytes using the OS-native decoder.
    fn png_bytes_icon(bytes: &[u8], size: u32) -> Option<isize> {
        let len = u32::try_from(bytes.len()).ok()?;
        // SAFETY: `bytes` is a valid slice for the duration of the call; `0x0003_0000` is the Win32 icon version.
        let icon = unsafe {
            wm::CreateIconFromResourceEx(
                bytes.as_ptr(),
                len,
                1,
                0x0003_0000,
                size as i32,
                size as i32,
                wm::LR_DEFAULTCOLOR,
            )
        };
        (!icon.is_null()).then_some(icon as isize)
    }

    fn load_or_cache(game: &Path, sizes: [u32; 2]) -> Result<([isize; 2], IconSource), String> {
        {
            let guard = CACHED.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some((cached_sizes, icons, source)) = *guard
                && (cached_sizes == sizes || icons[0] != 0)
            {
                return Ok((icons, source));
            }
        }
        let (made, source) = if let Some(pe_icons) = pe_resource_icons(sizes) {
            (pe_icons, IconSource::PeResource)
        } else {
            match icons(game, sizes) {
                Ok(game_icons) => (game_icons, IconSource::GameLogos),
                Err(why) => {
                    tracing::warn!("window: game icon unavailable ({why}); using embedded R&S Studio fallback");
                    (fallback_icons(sizes)?, IconSource::Fallback)
                }
            }
        };
        let mut guard = CACHED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, existing, ex_src)) = *guard {
            Ok((existing, ex_src))
        } else {
            *guard = Some((sizes, made, source));
            Ok((made, source))
        }
    }

    /// Ensures the icon is decoded and cached synchronously using system DPI metrics.
    pub(crate) fn ensure(game: &Path) -> Option<[isize; 2]> {
        // SAFETY: plain DPI/metric queries.
        let sizes = unsafe {
            let dpi = GetDpiForSystem().max(96);
            [wm::SM_CXICON, wm::SM_CXSMICON].map(|which| GetSystemMetricsForDpi(which, dpi).max(16) as u32)
        };
        load_or_cache(game, sizes).ok().map(|(icons, _)| icons)
    }

    /// Pre-decodes the game (or embedded fallback) icon early at startup so `RegisterClassExA`,
    /// `CreateWindowExA`, and `ShowWindow` can apply it synchronously with zero delay.
    pub(crate) fn prewarm(game: &Path) {
        let game = game.to_owned();
        let _ = std::thread::Builder::new().name("pc-icon-prewarm".into()).spawn(move || {
            // SAFETY: plain DPI/metric queries.
            let sizes = unsafe {
                let dpi = GetDpiForSystem().max(96);
                [wm::SM_CXICON, wm::SM_CXSMICON].map(|which| GetSystemMetricsForDpi(which, dpi).max(16) as u32)
            };
            match load_or_cache(&game, sizes) {
                Ok((_, source)) => {
                    tracing::info!("window: prewarmed {} icon, {} and {} pixels wide", source.describe(), sizes[0], sizes[1]);
                }
                Err(why) => tracing::warn!("window: icon prewarm failed: {why}"),
            }
        });
    }

    /// Applies the cached (or freshly decoded) icon synchronously on the calling thread so the
    /// taskbar and Alt-Tab immediately see a real `HICON`.
    pub(crate) fn dress(window: HWND, game: &Path) {
        // SAFETY: plain questions; Windows takes any number for a window.
        let sizes = unsafe {
            let dpi = GetDpiForWindow(window).max(96);
            [wm::SM_CXICON, wm::SM_CXSMICON].map(|which| GetSystemMetricsForDpi(which, dpi).max(16) as u32)
        };
        match load_or_cache(game, sizes) {
            Ok(([large, little], source)) => {
                if apply(window, [large, little]) {
                    let (wm_big, wm_small, cls_big, cls_small) = read_back(window);
                    tracing::info!(
                        "window: icon applied source={} size={}x{} big={wm_big:#x} small={wm_small:#x} cls_big={cls_big:#x} cls_sm={cls_small:#x}",
                        source.describe(),
                        sizes[0],
                        sizes[1],
                    );
                }
            }
            Err(why) => tracing::warn!("window: it has no icon: {why}"),
        }
    }

    fn read_back(window: HWND) -> (isize, isize, usize, usize) {
        // SAFETY: querying icon handles on a live window.
        unsafe {
            let mut wm_big = 0usize;
            let mut wm_small = 0usize;
            let _ = wm::SendMessageTimeoutW(
                window,
                wm::WM_GETICON,
                wm::ICON_BIG as WPARAM,
                0,
                wm::SMTO_ABORTIFHUNG,
                250,
                &mut wm_big,
            );
            let _ = wm::SendMessageTimeoutW(
                window,
                wm::WM_GETICON,
                wm::ICON_SMALL as WPARAM,
                0,
                wm::SMTO_ABORTIFHUNG,
                250,
                &mut wm_small,
            );
            let cls_big = wm::GetClassLongPtrW(window, wm::GCLP_HICON);
            let cls_small = wm::GetClassLongPtrW(window, wm::GCLP_HICONSM);
            (wm_big as isize, wm_small as isize, cls_big, cls_small)
        }
    }

    /// Encodes `bgra` (top-down straight-alpha 32bpp) as a classic bottom-up 32bpp ICO DIB entry
    /// with a DWORD-aligned 1-bpp AND mask.
    fn encode_dib_entry(bgra: &[u8], size: u32) -> Vec<u8> {
        let s = size as usize;
        let color_stride = s * 4;
        let mask_stride = s.div_ceil(32) * 4;
        let image_bytes = color_stride * s + mask_stride * s;
        let mut out = Vec::with_capacity(40 + image_bytes);

        // BITMAPINFOHEADER (40 bytes); biHeight is doubled for XOR + AND masks in ICO entries.
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&(size as i32).to_le_bytes());
        out.extend_from_slice(&((size * 2) as i32).to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
        out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
        out.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
        out.extend_from_slice(&(image_bytes as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // biXPelsPerMeter
        out.extend_from_slice(&0u32.to_le_bytes()); // biYPelsPerMeter
        out.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
        out.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

        // XOR colour bitmap (bottom-up BGRA).
        for y in (0..s).rev() {
            let row = y * color_stride;
            out.extend_from_slice(&bgra[row..row + color_stride]);
        }

        // 1-bpp AND mask (bottom-up, DWORD-aligned; bit = 1 only where alpha == 0).
        let mut mask = vec![0u8; mask_stride * s];
        for dst_y in 0..s {
            let src_y = s - 1 - dst_y;
            for x in 0..s {
                let alpha = bgra[(src_y * s + x) * 4 + 3];
                if alpha == 0 {
                    mask[dst_y * mask_stride + (x / 8)] |= 0x80 >> (x % 8);
                }
            }
        }
        out.extend_from_slice(&mask);
        out
    }

    /// Builds a multi-size `.ico` file (`16, 24, 32, 48, 64, 128`) from the game's
    /// `MicrosoftGame.config` logos, or returns the embedded R&S Studio `icon.ico` if none exist.
    pub fn build_ico_for_game(game: &Path) -> Vec<u8> {
        let sources = game_logos(game);
        if sources.is_empty() {
            return FALLBACK_ICO.to_vec();
        }
        let sizes: Vec<u32> = sources.iter().map(|(s, _)| *s).collect();
        let mut entries: Vec<(u32, Vec<u8>)> = Vec::with_capacity(ICO_SIZES.len());
        for &target in &ICO_SIZES {
            let Some(idx) = pick_source(&sizes, target) else { continue };
            let (_, path) = &sources[idx];
            if let Ok(pixels) = decode(path, target)
                && pixels.len() == (target * target * 4) as usize
            {
                entries.push((target, encode_dib_entry(&pixels, target)));
            }
        }
        if entries.is_empty() {
            return FALLBACK_ICO.to_vec();
        }
        let header_len = 6 + entries.len() * 16;
        let total_len: usize = header_len + entries.iter().map(|(_, d)| d.len()).sum::<usize>();
        let mut ico = Vec::with_capacity(total_len);
        ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // type = icon
        ico.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        let mut offset = header_len as u32;
        for (dim, data) in &entries {
            let dim_byte = if *dim >= 256 { 0u8 } else { *dim as u8 };
            ico.push(dim_byte);
            ico.push(dim_byte);
            ico.push(0); // color count
            ico.push(0); // reserved
            ico.extend_from_slice(&1u16.to_le_bytes()); // planes
            ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
            ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
            ico.extend_from_slice(&offset.to_le_bytes());
            offset += data.len() as u32;
        }
        for (_, data) in entries {
            ico.extend_from_slice(&data);
        }
        ico
    }

    /// Notifies Windows Explorer that `path`'s embedded icon has changed so cached generic icons are flushed.
    pub fn notify_shell_icon_changed(path: &Path) {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: NUL-terminated wide path valid for the duration of the call.
        unsafe {
            SHChangeNotify(
                SHCNE_UPDATEITEM as i32,
                SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
                wide.as_ptr().cast(),
                std::ptr::null(),
            );
        }
    }

    /// Sets both class (A & W) and window icons synchronously when on the owning thread, then
    /// nudges DWM/Taskbar if the window is already visible.
    pub(super) fn apply(window: HWND, [large, little]: [isize; 2]) -> bool {
        // SAFETY: icons that are never destroyed. Calling SendMessageW directly when on the
        // owning thread avoids cross-thread delays and ensures taskbar icon updates immediately.
        unsafe {
            if wm::IsWindow(window) == 0 {
                return false;
            }
            wm::SetClassLongPtrW(window, wm::GCLP_HICON, large);
            wm::SetClassLongPtrW(window, wm::GCLP_HICONSM, little);
            wm::SetClassLongPtrA(window, wm::GCLP_HICON, large);
            wm::SetClassLongPtrA(window, wm::GCLP_HICONSM, little);
            let same_thread = wm::GetWindowThreadProcessId(window, std::ptr::null_mut()) == GetCurrentThreadId();
            for (which, icon) in [(wm::ICON_BIG, large), (wm::ICON_SMALL, little)] {
                if same_thread {
                    wm::SendMessageW(window, wm::WM_SETICON, which as WPARAM, icon);
                } else {
                    let mut ignored = 0usize;
                    let sent = wm::SendMessageTimeoutW(
                        window,
                        wm::WM_SETICON,
                        which as WPARAM,
                        icon,
                        wm::SMTO_ABORTIFHUNG,
                        1000,
                        &mut ignored,
                    );
                    if sent == 0 {
                        wm::PostMessageW(window, wm::WM_SETICON, which as WPARAM, icon);
                    }
                }
            }
            if wm::IsWindowVisible(window) != 0 {
                wm::SetWindowPos(
                    window,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    wm::SWP_NOMOVE | wm::SWP_NOSIZE | wm::SWP_NOZORDER | wm::SWP_NOACTIVATE | wm::SWP_FRAMECHANGED,
                );
            }
        }
        true
    }

    pub(super) fn icons(game: &Path, sizes: [u32; 2]) -> Result<[isize; 2], String> {
        let sources = game_logos(game);
        if sources.is_empty() {
            return Err("the game's folder names no picture for one".into());
        }
        Ok([png_icon(&sources, sizes[0])?, png_icon(&sources, sizes[1])?])
    }

    pub(super) fn fallback_icons(sizes: [u32; 2]) -> Result<[isize; 2], String> {
        let make = |size: u32| -> Result<isize, String> {
            if let Some(icon) = png_bytes_icon(FALLBACK_PNG, size) {
                return Ok(icon);
            }
            let pixels = decode_memory(FALLBACK_PNG, size).map_err(|e| format!("fallback PNG ({size}): {e}"))?;
            make_icon(&pixels, size)
        };
        Ok([make(sizes[0])?, make(sizes[1])?])
    }

    fn png_icon(sources: &[(u32, PathBuf)], size: u32) -> Result<isize, String> {
        let sizes: Vec<u32> = sources.iter().map(|(s, _)| *s).collect();
        let (_, path) = &sources[pick_source(&sizes, size).ok_or("no source")?];
        if let Ok(bytes) = std::fs::read(path)
            && let Some(icon) = png_bytes_icon(&bytes, size)
        {
            return Ok(icon);
        }
        let pixels = decode(path, size).map_err(|e| format!("{}: {e}", path.display()))?;
        make_icon(&pixels, size)
    }

    fn scale_frame(factory: &IWICImagingFactory, frame: &IWICBitmapSource, size: u32) -> windows::core::Result<Vec<u8>> {
        // SAFETY: COM calls on an initialized WIC factory and live frame source.
        unsafe {
            // Scale premultiplied, so edges do not pick up the colour behind clear pixels.
            let to_pre = factory.CreateFormatConverter()?;
            to_pre.Initialize(
                frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None::<&IWICPalette>,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(&to_pre, size, size, WICBitmapInterpolationModeFant)?;
            let to_straight = factory.CreateFormatConverter()?;
            to_straight.Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None::<&IWICPalette>,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let source: IWICBitmapSource = to_straight.cast()?;
            let mut pixels = vec![0u8; (size * size * 4) as usize];
            source.CopyPixels(std::ptr::null(), size * 4, &mut pixels)?;
            Ok(pixels)
        }
    }

    /// The image scaled to `size` square, straight-alpha BGRA.
    fn decode(path: &Path, size: u32) -> windows::core::Result<Vec<u8>> {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: COM calls on this thread, with a NUL-terminated path that outlives them.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let decoder = factory.CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame: IWICBitmapSource = decoder.GetFrame(0)?.cast()?;
            scale_frame(&factory, &frame, size)
        }
    }

    /// An in-memory PNG scaled to `size` square, straight-alpha BGRA.
    fn decode_memory(bytes: &[u8], size: u32) -> windows::core::Result<Vec<u8>> {
        // SAFETY: COM calls on this thread; `bytes` outlives the stream and decoder.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = factory.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
            let frame: IWICBitmapSource = decoder.GetFrame(0)?.cast()?;
            scale_frame(&factory, &frame, size)
        }
    }

    /// A standard bottom-up 32-bit colour DIB section and an all-zero 1-bpp AND mask, as one icon.
    pub(super) fn make_icon(bgra: &[u8], size: u32) -> Result<isize, String> {
        let expected = (size as usize)
            .checked_mul(size as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or("icon size overflows")?;
        if size == 0 || bgra.len() != expected {
            return Err("unexpected icon pixel buffer size".into());
        }
        // SAFETY: GDI calls with a header we fill in; `bits` is written by the
        // system and holds `expected` bytes. Rows are copied bottom-up (`biHeight > 0`)
        // to match classic Win32 icon DIB expectations. Each row of the 1-bpp AND mask
        // is padded to a 16-bit WORD boundary and zeroed so alpha comes from the 32-bit colour bitmap.
        unsafe {
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of_val(&info.bmiHeader) as u32;
            info.bmiHeader.biWidth = size as i32;
            info.bmiHeader.biHeight = size as i32; // bottom-up
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let dc = GetDC(std::ptr::null_mut());
            let mut bits = std::ptr::null_mut();
            let colour = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            ReleaseDC(std::ptr::null_mut(), dc);
            if colour.is_null() || bits.is_null() {
                if !colour.is_null() {
                    DeleteObject(colour);
                }
                return Err("no DIB section".into());
            }
            let row_bytes = (size as usize) * 4;
            let dst = bits.cast::<u8>();
            for y in 0..size as usize {
                let src_row = (size as usize - 1 - y) * row_bytes;
                std::ptr::copy_nonoverlapping(bgra.as_ptr().add(src_row), dst.add(y * row_bytes), row_bytes);
            }
            let mask_stride = (size as usize).div_ceil(16) * 2;
            let mask_bits = vec![0u8; mask_stride * size as usize];
            let mask = CreateBitmap(size as i32, size as i32, 1, 1, mask_bits.as_ptr().cast());
            if mask.is_null() {
                DeleteObject(colour);
                return Err("no mask bitmap".into());
            }
            let icon_info = wm::ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: colour };
            let icon = wm::CreateIconIndirect(&icon_info);
            // The icon holds its own copies.
            DeleteObject(colour);
            DeleteObject(mask);
            if icon.is_null() { Err("CreateIconIndirect failed".into()) } else { Ok(icon as isize) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?>
<Game configVersion="1">
  <ShellVisualsExtra Square44x44Logo="no.png"/>
  <ShellVisuals DefaultDisplayName="A > B" Square44x44Logo="Assets/small.png"
     Square150x150Logo='Assets\mid.png' Square480x480Logo="big.png"
     StoreLogo="store.png" SplashScreenImage="splash.png"/>
</Game>"#;

    #[test]
    fn reads_shell_visuals_attributes() {
        let a = element_attributes(XML, "ShellVisuals");
        assert!(a.iter().any(|(k, v)| k == "DefaultDisplayName" && v == "A > B"));
        assert_eq!(
            logos_from_manifest(XML),
            vec![
                (44, "Assets/small.png".to_owned()),
                (150, "Assets\\mid.png".to_owned()),
                (480, "big.png".to_owned())
            ]
        );
    }

    #[test]
    fn store_logo_only_as_a_last_resort() {
        let xml = r#"<ShellVisuals StoreLogo="s.png" SplashScreenImage="x.png"/>"#;
        assert_eq!(logos_from_manifest(xml), vec![(50, "s.png".to_owned())]);
        assert!(logos_from_manifest("<Game/>").is_empty());
        assert!(logos_from_manifest(r#"<ShellVisuals Square44x44Logo=""/>"#).is_empty());
    }

    #[test]
    fn paths_stay_inside_the_game_folder() {
        assert!(safe_relative("Assets/a.png").is_some());
        assert!(safe_relative("a.png").is_some());
        assert!(safe_relative("../a.png").is_none());
        assert!(safe_relative("Assets\\..\\..\\a.png").is_none());
        assert!(safe_relative("C:\\a.png").is_none());
        assert!(safe_relative("\\\\host\\share\\a.png").is_none());
        assert!(safe_relative("/a.png").is_none());
        assert!(safe_relative("").is_none());
    }

    #[test]
    fn picks_the_nearest_larger_source() {
        let s = [44, 150, 480];
        assert_eq!(pick_source(&s, 16), Some(0));
        assert_eq!(pick_source(&s, 32), Some(0));
        assert_eq!(pick_source(&s, 44), Some(0));
        assert_eq!(pick_source(&s, 48), Some(1));
        assert_eq!(pick_source(&s, 64), Some(1));
        assert_eq!(pick_source(&s, 200), Some(2));
        assert_eq!(pick_source(&s, 900), Some(2));
        assert_eq!(pick_source(&[], 32), None);
    }

    #[test]
    fn make_icon_uses_zeroed_mask_and_applies_to_window() {
        use windows_sys::Win32::Graphics::Gdi::{DeleteObject, GetBitmapBits};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging as wm;

        let size = 32u32;
        let pixels = vec![0xFFu8; (size * size * 4) as usize];
        let big = imp::make_icon(&pixels, size).unwrap();
        let small = imp::make_icon(&vec![0x80u8; (16 * 16 * 4) as usize], 16).unwrap();
        assert_ne!(big, 0);
        assert_ne!(small, 0);

        // SAFETY: inspecting the test icon's own bitmaps and registering a private test window class.
        unsafe {
            let mut info: wm::ICONINFO = std::mem::zeroed();
            assert_ne!(wm::GetIconInfo(big as wm::HICON, &mut info), 0);
            assert_eq!(info.fIcon, 1);
            assert!(!info.hbmColor.is_null());
            assert!(!info.hbmMask.is_null());
            let mask_bytes = (size as usize).div_ceil(16) * 2 * size as usize;
            let mut mask = vec![0xAAu8; mask_bytes];
            assert_eq!(GetBitmapBits(info.hbmMask, mask.len() as i32, mask.as_mut_ptr().cast()) as usize, mask.len());
            assert!(mask.iter().all(|&b| b == 0), "AND mask must be all zeros");
            DeleteObject(info.hbmColor);
            DeleteObject(info.hbmMask);

            let class_name: Vec<u16> = format!("rinphetamin-pc-icon-test-{}\0", std::process::id()).encode_utf16().collect();
            let title: Vec<u16> = "test\0".encode_utf16().collect();
            let instance = GetModuleHandleW(std::ptr::null());
            let class = wm::WNDCLASSEXW {
                cbSize: size_of::<wm::WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wm::DefWindowProcW),
                hInstance: instance,
                lpszClassName: class_name.as_ptr(),
                ..std::mem::zeroed()
            };
            assert_ne!(wm::RegisterClassExW(&class), 0);
            let hwnd = wm::CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                wm::WS_POPUP,
                0,
                0,
                16,
                16,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            );
            assert!(!hwnd.is_null());
            assert!(imp::apply(hwnd, [big, small]));
            assert_eq!(wm::SendMessageW(hwnd, wm::WM_GETICON, wm::ICON_BIG as usize, 0), big);
            assert_eq!(wm::SendMessageW(hwnd, wm::WM_GETICON, wm::ICON_SMALL as usize, 0), small);
            assert_eq!(wm::GetClassLongPtrW(hwnd, wm::GCLP_HICON), big as usize);
            assert_eq!(wm::GetClassLongPtrW(hwnd, wm::GCLP_HICONSM), small as usize);
            wm::DestroyWindow(hwnd);
            wm::UnregisterClassW(class_name.as_ptr(), instance);
            wm::DestroyIcon(big as wm::HICON);
            wm::DestroyIcon(small as wm::HICON);
        }
    }

    #[test]
    fn make_icon_rejects_bad_buffer_size() {
        assert!(imp::make_icon(&[], 0).is_err());
        assert!(imp::make_icon(&[0u8; 4], 16).is_err());
    }

    #[test]
    fn fallback_png_decodes_to_valid_icons() {
        use windows_sys::Win32::UI::WindowsAndMessaging as wm;
        let [big, small] = imp::fallback_icons([32, 16]).unwrap();
        assert_ne!(big, 0);
        assert_ne!(small, 0);
        // SAFETY: freeing icons created above.
        unsafe {
            wm::DestroyIcon(big as wm::HICON);
            wm::DestroyIcon(small as wm::HICON);
        }
    }

    #[test]
    fn build_ico_for_game_fallback_is_valid_ico() {
        let missing = std::env::temp_dir().join(format!("rsstudio-no-game-{}", std::process::id()));
        let ico = build_ico_for_game(&missing);
        assert_eq!(ico.as_slice(), fallback_ico_bytes());
        assert_eq!(u16::from_le_bytes([ico[0], ico[1]]), 0);
        assert_eq!(u16::from_le_bytes([ico[2], ico[3]]), 1);
        assert!(u16::from_le_bytes([ico[4], ico[5]]) >= 1);
    }

    #[test]
    fn build_ico_for_game_produces_valid_multi_size_dib_ico() {
        use windows_sys::Win32::UI::WindowsAndMessaging as wm;

        let dir = std::env::temp_dir().join(format!("rsstudio-ico-synth-{}-multi", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let manifest = r#"<Game configVersion="1"><ShellVisuals Square44x44Logo="logo.png"/></Game>"#;
        std::fs::write(dir.join("MicrosoftGame.config"), manifest).unwrap();
        // Reuse the valid embedded 128x128 PNG as our synthetic logo.
        std::fs::write(dir.join("logo.png"), include_bytes!("../../../../../launcher/src-tauri/icons/128x128.png")).unwrap();

        let ico = build_ico_for_game(&dir);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(ico.len() >= 6);
        assert_eq!(u16::from_le_bytes([ico[0], ico[1]]), 0);
        assert_eq!(u16::from_le_bytes([ico[2], ico[3]]), 1);
        let count = usize::from(u16::from_le_bytes([ico[4], ico[5]]));
        assert_eq!(count, 6);
        let expected_dims = [16u32, 24, 32, 48, 64, 128];
        for (i, &dim) in expected_dims.iter().enumerate() {
            let entry = 6 + i * 16;
            assert_eq!(u32::from(ico[entry]), dim);
            assert_eq!(u32::from(ico[entry + 1]), dim);
            let sz = u32::from_le_bytes(ico[entry + 8..entry + 12].try_into().unwrap()) as usize;
            let off = u32::from_le_bytes(ico[entry + 12..entry + 16].try_into().unwrap()) as usize;
            assert!(off + sz <= ico.len());
            // SAFETY: decoding our own synthesized DIB icon entry.
            let h = unsafe {
                wm::CreateIconFromResourceEx(ico[off..].as_ptr(), sz as u32, 1, 0x0003_0000, dim as i32, dim as i32, wm::LR_DEFAULTCOLOR)
            };
            assert!(!h.is_null(), "CreateIconFromResourceEx failed for {dim}x{dim}");
            // SAFETY: destroying the icon we just created.
            unsafe { wm::DestroyIcon(h) };
        }
    }

    /// With the game's folder in `LARP_GAME_DIR`: both sizes can be made from what is there.
    #[test]
    #[ignore = "needs the game's files"]
    fn the_games_own_pictures_make_icons() {
        let game = std::env::var_os("LARP_GAME_DIR").expect("LARP_GAME_DIR");
        let made = imp::icons(Path::new(&game), [32, 16]).unwrap();
        assert!(made.iter().all(|&icon| icon != 0));
    }
}
