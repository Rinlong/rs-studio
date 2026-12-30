//! Live global light corona size and intensity multipliers.
//!
//! Verified directly against retail build 1.0.2.1 (`game_scarlett_master.exe`):
//! - `misc.coronas.sizeScaleGlobal` (`0x8e20f21c`): written at `+0x5783faa` to `+0x9fd625c`,
//!   read at `+0x4da1ae1` (`vmovss xmm15, [rip+0x5234773]`).
//! - `misc.coronas.intensityScaleGlobal` (`0xc4590d51`): written at `+0x5783fc4` to `+0x9fd6260`
//!   and at `+0x57820cf` to `+0x9164fd4` (read by `vmulss xmm0, xmm0, [rip+0x7f32133]` at `+0x1232e9c`).

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};

const BUILD_1021: &str = "b99f876b74d4a77f";
/// Sentinel distinguishing "unset / follow engine" from a real `0.0` ("Off").
const UNSET: u32 = u32::MAX;

mod verified {
    pub(super) const SITE1: usize = 0x5783f97;
    pub(super) const SITE1_BYTES: [u8; 32] = [
        0xb9, 0x1c, 0xf2, 0x20, 0x8e, 0xe8, 0xff, 0x6c, 0x89, 0xff, 0xb9, 0x51, 0x0d, 0x59, 0xc4, 0xc5,
        0xf8, 0x28, 0xcf, 0xc5, 0xfa, 0x11, 0x05, 0xaa, 0x22, 0x85, 0x04, 0xe8, 0xe9, 0x6c, 0x89, 0xff,
    ];
    pub(super) const INTENSITY_STORE1: usize = 0x5783fc4;
    pub(super) const INTENSITY_STORE1_BYTES: [u8; 8] = [0xc5, 0xfa, 0x11, 0x05, 0x94, 0x22, 0x85, 0x04];
    pub(super) const SITE2_CALL: usize = 0x5782076;
    pub(super) const SITE2_CALL_BYTES: [u8; 22] = [
        0xb9, 0x51, 0x0d, 0x59, 0xc4, 0xc5, 0xf8, 0x28, 0xce, 0xc5, 0xfa, 0x11, 0x05, 0x81, 0x2f, 0x9e,
        0x03, 0xe8, 0x14, 0x8c, 0x89, 0xff,
    ];
    pub(super) const INTENSITY_STORE2: usize = 0x57820cf;
    pub(super) const INTENSITY_STORE2_BYTES: [u8; 8] = [0xc5, 0x7a, 0x11, 0x05, 0xfd, 0x2e, 0x9e, 0x03];

    pub(super) const SIZE_GLOBAL: usize = 0x9fd625c;
    pub(super) const INTENSITY_GLOBAL1: usize = 0x9fd6260;
    pub(super) const INTENSITY_GLOBAL2: usize = 0x9164fd4;
}

struct Slot {
    at: AtomicUsize,
    want: AtomicU32,
    put: AtomicU32,
    own: AtomicU32,
}

impl Slot {
    const fn new() -> Self {
        Self { at: AtomicUsize::new(0), want: AtomicU32::new(UNSET), put: AtomicU32::new(UNSET), own: AtomicU32::new(UNSET) }
    }

    fn set_scale(&self, scale: Option<f64>) {
        let bits = scale.filter(|v| v.is_finite() && *v >= 0.0).map_or(UNSET, |v| (v.clamp(0.0, 4.0) as f32).to_bits());
        self.want.store(bits, Relaxed);
    }

    fn tick(&self) {
        let at = self.at.load(Acquire);
        let want = self.want.load(Relaxed);
        let put = self.put.load(Relaxed);
        if at == 0 || (want == UNSET && put == UNSET) {
            return;
        }
        // SAFETY: verified aligned `f32` global in the mapped title image.
        let cell = unsafe { AtomicU32::from_ptr(at as *mut u32) };
        let now = cell.load(Relaxed);
        let (write, next_own, next_put) = step(want, now, put, self.own.load(Relaxed));
        self.own.store(next_own, Relaxed);
        if let Some(val) = write {
            cell.store(val, Relaxed);
        }
        self.put.store(next_put, Relaxed);
    }
}

static SIZE: Slot = Slot::new();
static INTENSITY1: Slot = Slot::new();
static INTENSITY2: Slot = Slot::new();

/// Computes `(write_bits, next_own_bits, next_put_bits)` for one frame.
fn step(want: u32, now: u32, put: u32, own: u32) -> (Option<u32>, u32, u32) {
    let now_f = f32::from_bits(now);
    let own = if now != put && now_f.is_finite() && now_f > 0.0 { now } else { own };
    if want == UNSET {
        let restore = (put != UNSET && now == put && own != UNSET && own != now).then_some(own);
        return (restore, own, UNSET);
    }
    if own == UNSET {
        // Wait until the engine populates its own finite non-zero baseline value.
        return (None, own, put);
    }
    let target = (f32::from_bits(own) * f32::from_bits(want)).to_bits();
    ((now != target).then_some(target), own, target)
}

pub(crate) fn set_size(scale: Option<f64>) {
    SIZE.set_scale(scale);
}

pub(crate) fn set_intensity(scale: Option<f64>) {
    INTENSITY1.set_scale(scale);
    INTENSITY2.set_scale(scale);
}

pub(super) fn frame() {
    SIZE.tick();
    INTENSITY1.tick();
    INTENSITY2.tick();
}

/// # Safety
/// `base` is the mapped title image for `crate::title::BUILD`.
pub(super) unsafe fn install(base: usize) {
    if !crate::title::BUILD.starts_with(BUILD_1021) {
        return;
    }
    // SAFETY: read-only verification of fixed code bytes inside the mapped image.
    let matches = |rva: usize, expected: &[u8]| unsafe {
        std::slice::from_raw_parts((base + rva) as *const u8, expected.len()) == expected
    };
    if matches(verified::SITE1, &verified::SITE1_BYTES) {
        SIZE.at.store(base + verified::SIZE_GLOBAL, Release);
        tracing::info!("the engine: corona size control enabled (+{:#x})", verified::SIZE_GLOBAL);
    } else {
        tracing::warn!("the engine: corona size bytes mismatch at +{:#x}; control disabled", verified::SITE1);
    }
    let i1 = matches(verified::INTENSITY_STORE1, &verified::INTENSITY_STORE1_BYTES);
    let i2 = matches(verified::SITE2_CALL, &verified::SITE2_CALL_BYTES)
        && matches(verified::INTENSITY_STORE2, &verified::INTENSITY_STORE2_BYTES);
    if i1 {
        INTENSITY1.at.store(base + verified::INTENSITY_GLOBAL1, Release);
    }
    if i2 {
        INTENSITY2.at.store(base + verified::INTENSITY_GLOBAL2, Release);
    }
    if i1 || i2 {
        tracing::info!(
            "the engine: corona intensity control enabled (global1={i1} +{:#x}, global2={i2} +{:#x})",
            verified::INTENSITY_GLOBAL1,
            verified::INTENSITY_GLOBAL2
        );
    } else {
        tracing::warn!("the engine: corona intensity bytes mismatch; control disabled");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_multiplies_off_reloads_and_restores_own() {
        let two = 2.0f32.to_bits();
        let half = 0.5f32.to_bits();
        let zero = 0.0f32.to_bits();
        let one = 1.0f32.to_bits();

        // Wait until engine writes a positive finite baseline.
        assert_eq!(step(half, zero, UNSET, UNSET), (None, UNSET, UNSET));
        // Scale 2.0 * 0.5 = 1.0.
        assert_eq!(step(half, two, UNSET, UNSET), (Some(one), two, one));
        // Engine unchanged at our put value -> no write.
        assert_eq!(step(half, one, one, two), (None, two, one));
        // Zero multiplier ("off") writes real 0.0, not UNSET.
        assert_eq!(step(zero, one, one, two), (Some(zero), two, zero));
        // Engine reloads visual settings to 3.0 -> update own and re-apply 3.0 * 0.5 = 1.5.
        let three = 3.0f32.to_bits();
        let one_half = 1.5f32.to_bits();
        assert_eq!(step(half, three, zero, two), (Some(one_half), three, one_half));
        // Unset restores engine's own 3.0 and clears put.
        assert_eq!(step(UNSET, one_half, one_half, three), (Some(three), three, UNSET));
    }
}
