//! X4 — Opt-in AMD FidelityFX swap-chain frame generation (`LARP_FSR_SWAP_CHAIN=1`).
//! Adapted from VODKA `native/crates/hustler-pc/src/render/fsrfg/swap.rs` (GPL-3.0-or-later).
//!
//! **CRITICAL:** Default is **OFF** (`false`). Only active when `LARP_FSR_SWAP_CHAIN`
//! is explicitly set to `1`/`on`/`true`/`yes`, so NVIDIA Streamline and Intel XeSS
//! swap chains are never intercepted by default.
use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::*};

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::{DXGI_SWAP_CHAIN_DESC1, IDXGIFactory2, IDXGISwapChain3, IDXGISwapChain4};
use windows::core::Interface;

use super::fsr::{self, Header, alone};

const CREATE_FOR_HWND: u64 = 0x0003_0006;
const CREATE_VERSION: u64 = 0x0003_000B;
/// `FFX_FRAMEGENERATION_SWAPCHAIN_DX12_VERSION` (4.0.0).
const SWAP_CHAIN_VERSION: u32 = 4 << 22;

#[repr(C)]
struct CreateVersion {
    header: Header,
    version: u32,
}

/// `ffxCreateContextDescFrameGenerationSwapChainForHwndDX12`.
#[repr(C)]
struct CreateForHwnd {
    header: Header,
    swap_chain: *mut *mut c_void,
    window: HWND,
    desc: *const DXGI_SWAP_CHAIN_DESC1,
    fullscreen: *const c_void,
    factory: *mut c_void,
    queue: *mut c_void,
}

const _: () = {
    assert!(size_of::<CreateForHwnd>() == 64);
    assert!(size_of::<CreateVersion>() == 24);
};

static PRESENTS: AtomicBool = AtomicBool::new(false);

fn parse_wanted(raw: Option<&str>) -> bool {
    raw.map(str::trim)
        .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
}

/// Opt-in gate: returns `false` unless `LARP_FSR_SWAP_CHAIN` is explicitly `1`/`on`/`true`/`yes`.
pub(crate) fn wanted() -> bool {
    static WANTED: OnceLock<bool> = OnceLock::new();
    *WANTED.get_or_init(|| parse_wanted(std::env::var("LARP_FSR_SWAP_CHAIN").ok().as_deref()))
}

/// Whether AMD's swap chain currently owns presentation.
pub(crate) fn presents() -> bool {
    PRESENTS.load(Acquire)
}

/// Handle owning an opt-in AMD FidelityFX swap-chain context.
pub(crate) struct Running {
    handle: *mut c_void,
}

// SAFETY: used under the screen lock alone.
unsafe impl Send for Running {}

impl Drop for Running {
    fn drop(&mut self) {
        PRESENTS.store(false, Release);
        if let Some(fsr) = fsr::library() {
            // SAFETY: context created by AMD's library, dropped after swap chain idle.
            let code = unsafe { (fsr.destroy)(&mut self.handle, std::ptr::null()) };
            if code != 0 {
                tracing::warn!(code, "FSR frame generation (X4): swap chain destroy returned non-zero");
            }
        }
    }
}

/// Creates an opt-in AMD FidelityFX DX12 frame-generation swap chain for `window`.
/// Refuses immediately unless [`wanted()`] is `true`.
#[allow(dead_code)]
pub(crate) fn swap_chain(
    factory: &IDXGIFactory2,
    queue: &ID3D12CommandQueue,
    window: HWND,
    desc: &DXGI_SWAP_CHAIN_DESC1,
) -> Result<(IDXGISwapChain3, Running), String> {
    if !wanted() {
        return Err("FSR swap chain (X4) is off by default; set LARP_FSR_SWAP_CHAIN=1 to opt in".into());
    }
    let fsr = fsr::library().ok_or("AMD's library is not loaded")?;
    let mut made = std::ptr::null_mut();
    let mut version = CreateVersion { header: alone(CREATE_VERSION), version: SWAP_CHAIN_VERSION };
    let mut create = CreateForHwnd {
        header: Header { kind: CREATE_FOR_HWND, next: &mut version.header },
        swap_chain: &mut made,
        window,
        desc,
        fullscreen: std::ptr::null(),
        factory: factory.as_raw(),
        queue: queue.as_raw(),
    };
    let mut handle = std::ptr::null_mut();
    // SAFETY: live COM objects and stack descriptors valid for the duration of the call.
    let code = unsafe { (fsr.create)(&mut handle, &mut create.header, std::ptr::null()) };
    if code != 0 || handle.is_null() || made.is_null() {
        return Err(format!("AMD's swap chain could not be made ({code})"));
    }
    // SAFETY: ownership transferred by ffxCreateContext.
    let proxy = unsafe { IDXGISwapChain4::from_raw(made) };
    let chain = proxy.cast().map_err(|e| format!("AMD's swap chain cast failed: {e}"))?;
    PRESENTS.store(true, Release);
    tracing::info!("FSR frame generation (X4): AMD's opt-in swap chain presents");
    Ok((chain, Running { handle }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_off_and_requires_explicit_opt_in() {
        assert!(!parse_wanted(None));
        assert!(!parse_wanted(Some("")));
        assert!(!parse_wanted(Some("0")));
        assert!(!parse_wanted(Some("off")));
        assert!(!parse_wanted(Some("false")));
        assert!(parse_wanted(Some("1")));
        assert!(parse_wanted(Some("on")));
        assert!(parse_wanted(Some("true")));
        assert!(parse_wanted(Some("YES")));
        assert_eq!(size_of::<CreateForHwnd>(), 64);
        assert_eq!(size_of::<CreateVersion>(), 24);
    }
}
