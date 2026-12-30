//! How much of the card's memory the game may take, and what goes beside it when that is not enough (`docs/PC_RENDER.md`, "A limit for the card's
//! memory").
//!
//! Windows says what it gives us of the card. The player may want the game to stay under less ([`set_most`]). And with [`set_beside`] the textures of the
//! files go into ordinary memory where the card would come nearer than a tenth to that: the card reads them there over the bus, which is slow, but
//! what it draws into and its structures for rays keep their places. (Without it Windows chooses what goes, and brings it back late.)
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};
use std::sync::{Once, OnceLock};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::{D3D12_CPU_PAGE_PROPERTY_NOT_AVAILABLE, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_CUSTOM, D3D12_MEMORY_POOL_L0};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// Bytes the player lets the game have (0: what Windows gives).
static MOST: AtomicU64 = AtomicU64::new(0);
static BESIDE: AtomicBool = AtomicBool::new(false);
/// So much stays free under the limit at the least.
const FREE: u64 = 512 << 20;
/// So much of the PC's memory, and of what Windows can promise of it, is left to others.
const OTHERS: u64 = 2 << 30;

/// Published by the files worker from its local DXGI sample, after the player's cap. The other allocators need no driver call or lock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Pressure {
    Normal,
    Small,
    Tight,
}

const SMALL: u64 = 10 << 30;
static PRESSURE: AtomicU8 = AtomicU8::new(Pressure::Normal as u8);

/// Use the effective budget, including a player's cap. Zero means DXGI has no sample.
pub(super) fn tuned(room: u64) -> bool {
    (1..=(8 << 30)).contains(&room) && trims().tune_8gb
}

/// What Windows gives the game of a card of 4 GB (e.g. RTX 3050 4GB Laptop, ~3.3 GiB DXGI budget)
/// needs compact heaps, tighter margins, and earlier spill reserve.
/// `LARP_PC_VRAM_4GB_OPT=0`: disables the dedicated 4 GB core tuning.
const FOUR_CARDS: std::ops::RangeInclusive<u64> = 1..=(4608 << 20);
const FREE_4GB: u64 = 256 << 20;

/// Whether the renderer's card is a 4 GB class GPU with dedicated 4 GB core tuning active.
pub(super) fn four() -> bool {
    super::card::get().is_some_and(|card| FOUR_CARDS.contains(&card.memory)) && trims().tune_4gb
}

/// What Windows gives the game of a card of 6 GB is 768 MiB less than the card has: 5,152 of an RTX 4050's 5,920 MiB. The game needs 5.0 to 5.6 GiB
/// there, so with the usual margins below that figure its memory was short all the time. So such a card counts as one with 5.5 GiB, while Windows
/// gives it what is usual and puts nothing of ours away.
/// `LARP_PC_VRAM_6GB_OPT=0`: what Windows says, with the usual margins.
const SIX_ROOM: u64 = 5632 << 20;
/// Cards of 6 GB by what they say they have. (Something stays for the desktop beside [`SIX_ROOM`].)
const SIX_CARDS: std::ops::RangeInclusive<u64> = 5888 << 20..=6400 << 20;
/// With less than this from Windows others want the card, too.
const SIX_LEAST: u64 = 5 << 30;
/// After Windows put some of ours away its own figure holds for so many milliseconds more.
const SIX_AWAY_MS: u64 = 30_000;

/// W7 / W7b hysteresis classifier (Inevitable 1.0.18 / research/official-r03/w7.py):
/// Edges at 8,192 MiB and 10,240 MiB, ±64 MiB deadband, 3 consecutive fresh samples to switch.
const HYST_EDGES: [u64; 2] = [8192 << 20, 10240 << 20];
const HYST_BAND: u64 = 64 << 20;
const HYST_NEED: u8 = 3;

#[derive(Clone, Copy, Debug)]
struct Hysteresis {
    tier: Option<u8>,
    target: Option<u8>,
    streak: u8,
    switches: u64,
}

impl Hysteresis {
    const NEW: Self = Self { tier: None, target: None, streak: 0, switches: 0 };

    fn raw_tier(bytes: u64) -> u8 {
        HYST_EDGES.iter().filter(|&&e| bytes > e).count() as u8
    }

    fn reset(&mut self) {
        self.target = None;
        self.streak = 0;
    }

    fn step(&mut self, bytes: u64, manual: bool) -> (Option<u8>, Option<(u8, u8)>) {
        if bytes == 0 {
            self.reset();
            return (self.tier, None);
        }
        if manual || self.tier.is_none() {
            let prev = self.tier;
            let next = Self::raw_tier(bytes);
            self.tier = Some(next);
            self.reset();
            let changed = prev.filter(|&p| p != next).map(|p| {
                self.switches += 1;
                (p, next)
            });
            return (self.tier, changed);
        }
        let mut z = self.tier.unwrap();
        while (z as usize) < HYST_EDGES.len() && bytes > HYST_EDGES[z as usize].saturating_add(HYST_BAND) {
            z += 1;
        }
        while z > 0 && bytes < HYST_EDGES[(z - 1) as usize].saturating_sub(HYST_BAND) {
            z -= 1;
        }
        if z == self.tier.unwrap() {
            self.reset();
            return (self.tier, None);
        }
        if self.target == Some(z) {
            self.streak += 1;
        } else {
            self.target = Some(z);
            self.streak = 1;
        }
        if self.streak >= HYST_NEED {
            let prev = self.tier.unwrap();
            self.tier = Some(z);
            self.switches += 1;
            self.reset();
            return (self.tier, Some((prev, z)));
        }
        (self.tier, None)
    }
}

static HYST_STATE: std::sync::Mutex<Hysteresis> = std::sync::Mutex::new(Hysteresis::NEW);
static STABLE_TIER: AtomicU8 = AtomicU8::new(255);
static TIER_SWITCHES: AtomicU64 = AtomicU64::new(0);
static LAST_DXGI_SEQ: AtomicU64 = AtomicU64::new(0);

pub(super) fn hyst_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var("LARP_PC_VRAM_HYSTERESIS")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
    })
}

/// Records a fresh DXGI local budget sample (after player cap). Deduplicated by `seq`
/// so repeated calls with the same sample never advance the hysteresis streak.
/// Physical VRAM queries (`limit::of`) MUST NEVER call this function.
pub(super) fn record_dxgi_budget(room: u64, seq: u64) -> u8 {
    if seq != 0 && LAST_DXGI_SEQ.swap(seq, Relaxed) == seq {
        return STABLE_TIER.load(Relaxed);
    }
    record_budget_sample(room, false)
}

/// Returns the stabilized VRAM tier (0: <=8 GiB, 1: 8-10 GiB, 2: >10 GiB) for cache sizing.
/// Falls back to `raw_tier(room)` if no DXGI sample has been recorded yet.
pub(super) fn cache_tier(room: u64) -> u8 {
    let t = STABLE_TIER.load(Relaxed);
    if t == 255 { Hysteresis::raw_tier(room) } else { t }
}

pub(super) fn record_budget_sample(room: u64, manual: bool) -> u8 {
    if !hyst_enabled() {
        let t = Hysteresis::raw_tier(room);
        STABLE_TIER.store(t, Relaxed);
        return t;
    }
    let mut h = HYST_STATE.lock().unwrap_or_else(|e| e.into_inner());
    let (tier, changed) = h.step(room, manual);
    let switches = h.switches;
    drop(h);
    TIER_SWITCHES.store(switches, Relaxed);
    if let Some((from, to)) = changed {
        tracing::info!(
            "PC renderer: VRAM tier hysteresis (W7b): tier {} -> {} (budget={} MiB, band=±64 MiB, switches={})",
            from,
            to,
            room >> 20,
            switches
        );
    }
    let t = tier.unwrap_or(255);
    STABLE_TIER.store(t, Relaxed);
    t
}

pub(super) fn stable_tier() -> u8 {
    STABLE_TIER.load(Relaxed)
}

pub(super) fn tier_switches() -> u64 {
    TIER_SWITCHES.load(Relaxed)
}

/// Whether nothing of ours lies outside the card (`outside` bytes do), nor did a while ago.
fn calm(outside: u64, now: u64, until: &AtomicU64) -> bool {
    if outside >= super::strayed::WORTH_A_WORD {
        until.store(now + SIX_AWAY_MS, Relaxed);
        return false;
    }
    now >= until.load(Relaxed)
}

/// Whether the renderer's card is one of 6 GB that may go up to [`SIX_ROOM`] now. (Under Wine nobody says what was put away.)
fn six() -> bool {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    static WINE: OnceLock<bool> = OnceLock::new();
    static UNTIL: AtomicU64 = AtomicU64::new(0);
    super::card::get().is_some_and(|card| SIX_CARDS.contains(&card.memory))
        && trims().tune_6gb
        && !*WINE.get_or_init(crate::panels::f1::base::rig::on_wine)
        && calm(super::strayed::bytes(), BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u64, &UNTIL)
}

/// Of `bytes` that Windows gives, what counts as the whole on such a card (`six`), and on any other.
fn raised(bytes: u64, six: bool) -> u64 {
    if six && bytes >= SIX_LEAST { bytes.max(SIX_ROOM) } else { bytes }
}

/// So much of `room` is left free, or memory is short; with generated pictures more, for caches only.
pub(super) fn margin(room: u64, fg: bool) -> u64 {
    margin_of_tier(fg, (SIX_LEAST..=SIX_ROOM).contains(&room) && six(), four())
}

/// (On a card of 6 GB it is short from 5 GiB on, just below what Windows gives; on 4 GB cards 256/384 MiB.)
#[cfg(test)]
fn margin_of(fg: bool, six: bool) -> u64 {
    margin_of_tier(fg, six, false)
}

fn margin_of_tier(fg: bool, six: bool, four: bool) -> u64 {
    match (four, six, fg) {
        (true, _, false) => 256 << 20,
        (true, _, true) => 384 << 20,
        (false, true, false) => 512 << 20,
        (false, true, true) | (false, false, false) => 768 << 20,
        (false, false, true) => 1024 << 20,
    }
}

/// Match card::trim_short's entry margin for burst checks and unused textures.
pub(super) fn headroom(room: u64, fg: bool) -> u64 {
    if tuned(room) {
        margin(room, fg)
    } else if room <= SMALL {
        1536 << 20
    } else {
        1 << 30
    }
}

impl Pressure {
    /// Reuse the worker's short-memory latch so heap release and cache trimming
    /// enter and leave Tight on the same sample, including the 256 MiB exit margin.
    pub(super) fn sample(room: u64, used: u64, was_short: bool, fg: bool) -> (Self, bool) {
        let tuned = tuned(room);
        let short = super::card::trim_short(was_short, used, room, fg, tuned || super::card::adaptive_trim());
        let tight = if tuned { short } else { room.saturating_sub(used) < headroom(room, fg) };
        let pressure = if room == 0 {
            Self::Normal
        } else if tight {
            Self::Tight
        } else if room <= SMALL {
            Self::Small
        } else {
            Self::Normal
        };
        (pressure, short)
    }

    pub(super) fn publish(self) {
        PRESSURE.store(self as u8, Relaxed);
    }
}

pub(super) fn pressure() -> Pressure {
    match PRESSURE.load(Relaxed) {
        _ if super::card::short() => Pressure::Tight,
        p if p == Pressure::Tight as u8 => Pressure::Tight,
        p if p == Pressure::Small as u8 => Pressure::Small,
        _ => Pressure::Normal,
    }
}

pub(super) struct Trims {
    pub tune_4gb: bool,
    pub tune_6gb: bool,
    pub tune_8gb: bool,
    pub cache: bool,
    pub burst: bool,
    pub heaps: bool,
    pub compact: bool,
    pub space: bool,
    pub targets: bool,
}

pub(super) fn trims() -> &'static Trims {
    static TRIMS: OnceLock<Trims> = OnceLock::new();
    TRIMS.get_or_init(|| {
        let on = |name| !std::env::var(name).is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"));
        Trims {
            tune_4gb: on("LARP_PC_VRAM_4GB_OPT"),
            tune_6gb: on("LARP_PC_VRAM_6GB_OPT"),
            tune_8gb: on("LARP_PC_8GB_TUNE"),
            cache: on("LARP_PC_VRAM_CACHE"),
            burst: on("LARP_PC_VRAM_BURST"),
            heaps: on("LARP_PC_VRAM_HEAPS"),
            compact: on("LARP_PC_VRAM_COMPACT"),
            space: on("LARP_PC_VRAM_SPACE"),
            targets: on("LARP_PC_VRAM_TARGETS"),
        }
    })
}

/// The game is to stay under so many MiB of the card's memory; none: under what Windows gives it. Counts at once.
pub(crate) fn set_most(mib: Option<u64>) {
    let bytes = mib.unwrap_or(0) << 20;
    if MOST.swap(bytes, Relaxed) != bytes {
        if bytes > 0 {
            record_budget_sample(bytes, true);
        }
        tracing::info!("PC renderer: the card's memory: {}", mib.map_or("as much as Windows gives".into(), |mib| format!("{mib} MiB at the most")));
    }
}

/// Textures of the files go into ordinary memory when the card's comes near its limit. Counts at once.
pub(crate) fn set_beside(on: bool) {
    if BESIDE.swap(on, Relaxed) != on {
        tracing::info!("PC renderer: textures go beside the card when its memory comes near the limit: {}", if on { "yes" } else { "no" });
    }
}

pub(crate) fn beside() -> bool {
    BESIDE.load(Relaxed)
}

/// Of so many bytes that there are, those the game may have.
pub(crate) fn of(bytes: u64) -> u64 {
    let whole = raised(bytes, six());
    if whole > bytes {
        static SAID: Once = Once::new();
        SAID.call_once(|| {
            tracing::info!("PC renderer: a card of 6 GB: Windows gives {} MiB, the game goes by {} (LARP_PC_VRAM_6GB_OPT=0: by what Windows gives)", bytes >> 20, whole >> 20);
        });
    }
    if four() {
        static SAID_4GB: Once = Once::new();
        SAID_4GB.call_once(|| {
            tracing::info!(
                "PC renderer: a card of 4 GB: Windows gives {} MiB, margin {} MiB, spill_free {} MiB (LARP_PC_VRAM_4GB_OPT=0 disables)",
                bytes >> 20,
                margin_of_tier(false, false, true) >> 20,
                FREE_4GB >> 20
            );
        });
    }
    capped(whole)
}

fn capped(bytes: u64) -> u64 {
    match MOST.load(Relaxed) {
        0 => bytes,
        most => bytes.min(most),
    }
}

/// What is left until textures go beside the card (below nought: what is over), with `used` bytes of a limit of `room`.
pub(super) fn left([used, room]: [u64; 2]) -> i64 {
    spill_at(room) as i64 - used as i64
}

fn spill_at(room: u64) -> u64 {
    let min_free = if four() || (room > 0 && room <= (4096 << 20)) { FREE_4GB } else { FREE };
    room.saturating_sub((room / 10).max(min_free))
}

/// Show a separate target only when a cap or the texture placement policy sets one.
pub(super) fn target(budget: u64, room: u64, spill: bool) -> Option<u64> {
    if spill { Some(spill_at(room)) } else { (room < budget).then_some(room) }
}

/// Memory of the PC's own that only the card uses.
pub(super) fn ordinary() -> D3D12_HEAP_PROPERTIES {
    D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_CUSTOM,
        CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_NOT_AVAILABLE,
        MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
        ..Default::default()
    }
}

/// How much of the PC's memory is left, and of what Windows can promise of it: the less of both.
pub(crate) fn ordinary_left() -> Option<u64> {
    // SAFETY: a plain question with a structure that says how large it is.
    let said = unsafe {
        let mut all: MEMORYSTATUSEX = std::mem::zeroed();
        all.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut all) != 0).then_some(all)
    };
    said.map(|all| all.ullAvailPhys.min(all.ullAvailPageFile))
}

/// Whether the PC has so many bytes of its memory for the card, with enough left for everybody else.
pub(super) fn ordinary_has(bytes: u64) -> bool {
    ordinary_left().is_some_and(|left| left >= bytes + OTHERS)
}

/// A mapped system heap consumes both Windows commit and the adapter's non-local budget.
/// Only ask on the slow path for a new heap. An unknown budget is no reason to risk paging.
pub(super) fn room_for_tiles(bytes: u64) -> bool {
    ordinary_has(bytes) && super::card::groups().is_some_and(|[_, non_local]| fits_beside(non_local, bytes))
}

fn fits_beside([budget, used]: [u64; 2], bytes: u64) -> bool {
    budget.saturating_sub(used).saturating_sub(FREE) >= bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapped_tiles_leave_room_in_the_non_local_budget_too() {
        const HEAP: u64 = 4 << 20;
        assert!(fits_beside([FREE + 2 * HEAP, HEAP], HEAP));
        assert!(!fits_beside([FREE + 2 * HEAP, HEAP + 1], HEAP));
        assert!(!fits_beside([0, 0], HEAP));
        assert!(!fits_beside([HEAP, 2 * HEAP], HEAP));
    }

    #[test]
    fn effective_budget_and_actual_headroom_both_count() {
        use Pressure::*;
        const GIB: u64 = 1 << 30;
        let pressure = |room, used, was_short| Pressure::sample(room, used, was_short, false).0;
        assert_eq!(pressure(0, GIB, true), Normal);
        assert_eq!(pressure(8 * GIB, 5 * GIB, false), Small);
        assert_eq!(pressure(8 * GIB, 9 * GIB, false), Tight);
        assert!(!tuned(0));
        assert!(!tuned(8 * GIB + 1));
        assert_eq!(pressure(10 * GIB, 10 * GIB - (1536 << 20), true), Small);
        assert_eq!(pressure(10 * GIB, 9 * GIB, false), Tight);
        for room in [12 * GIB, 16 * GIB, 24 * GIB] {
            assert_eq!(pressure(room, room - GIB, true), Normal);
            assert_eq!(pressure(room, room - GIB + 1, false), Tight);
        }
    }

    #[test]
    fn capped_eight_gib_budgets_recover_only_after_the_exit_margin() {
        use Pressure::*;
        const MIB: u64 = 1 << 20;
        for room in [7400 * MIB, 8 << 30] {
            for (fg, enter) in [(false, 768 * MIB), (true, 1024 * MIB)] {
                let mut short = false;
                let mut sample = |free| {
                    let (pressure, next) = Pressure::sample(room, room - free, short, fg);
                    short = next;
                    pressure
                };
                if !trims().tune_8gb {
                    assert_eq!(headroom(room, fg), 1536 * MIB);
                    assert_eq!(sample(1077 * MIB), Tight);
                    assert_eq!(sample(1536 * MIB), Small);
                    continue;
                }
                assert_eq!(headroom(room, fg), enter);
                assert_eq!(sample(1077 * MIB), Small);
                assert_eq!(sample(enter), Small);
                assert_eq!(sample(enter - 1), Tight);
                assert_eq!(sample(enter), Tight);
                assert_eq!(sample(enter + 256 * MIB - 1), Tight);
                assert_eq!(sample(enter + 256 * MIB), Small);
                assert_eq!(sample(enter + 1), Small);
            }
        }
    }

    #[test]
    fn the_panel_distinguishes_the_cap_and_spill_point_from_the_budget() {
        const GB: u64 = 1 << 30;
        assert_eq!(target(12 * GB, 12 * GB, false), None);
        assert_eq!(target(12 * GB, 10 * GB, false), Some(10 * GB));
        assert_eq!(target(12 * GB, 10 * GB, true), Some(9 * GB));
        assert_eq!(target(4 * GB, 4 * GB, true), Some(4 * GB - (4 * GB / 10).max(FREE_4GB)));
    }

    #[test]
    fn a_tenth_stays_free_and_half_a_gigabyte_at_the_least() {
        const GIB: u64 = 1 << 30;
        assert_eq!(left([4 * GIB, 10 * GIB]), 5 * GIB as i64);
        assert_eq!(left([4 * GIB, 4 * GIB]), -((4 * GIB / 10).max(FREE_4GB) as i64));
        assert_eq!(left([GIB, 0]), -(GIB as i64));
    }

    #[test]
    fn four_gb_margins_and_spill_reserve() {
        const MIB: u64 = 1 << 20;
        assert_eq!(margin_of_tier(false, false, true), 256 * MIB);
        assert_eq!(margin_of_tier(true, false, true), 384 * MIB);
        // 3.3 GiB (3379 MiB) DXGI budget reserves 337 MiB (10%, >= 256 MiB).
        assert_eq!(spill_at(3379 * MIB), 3379 * MIB - (3379 * MIB / 10));
        // 2.0 GiB reserves FREE_4GB (256 MiB).
        assert_eq!(spill_at(2048 * MIB), 2048 * MIB - FREE_4GB);
    }

    #[test]
    fn w7b_hysteresis_matches_r03_model() {
        const MIB: u64 = 1 << 20;
        let e = HYST_EDGES[0];
        // Swing ±1 MiB never switches.
        let mut h = Hysteresis { tier: Some(Hysteresis::raw_tier(e)), target: None, streak: 0, switches: 0 };
        for i in 0..12 {
            let b = if i % 2 == 0 { e - MIB } else { e + MIB };
            assert!(h.step(b, false).1.is_none());
        }
        assert_eq!(h.switches, 0);
        // Outside band for 3 consecutive fresh samples switches once.
        assert_eq!(h.step(e + 65 * MIB, false).1, None);
        assert_eq!(h.step(e + 65 * MIB, false).1, None);
        assert_eq!(h.step(e + 65 * MIB, false).1, Some((0, 1)));
        // Gap (0) resets partial streak.
        assert_eq!(h.step(e - 65 * MIB, false).1, None);
        assert_eq!(h.step(0, false).1, None);
        assert_eq!(h.step(e - 65 * MIB, false).1, None);
        assert_eq!(h.step(e - 65 * MIB, false).1, None);
        assert_eq!(h.step(e - 65 * MIB, false).1, Some((1, 0)));
        // Manual cap snaps immediately.
        assert_eq!(h.step(HYST_EDGES[1] + MIB, true).1, Some((0, 2)));
    }

    #[test]
    fn w7_physical_vram_never_perturbs_dxgi_hysteresis_and_dedups_seq() {
        const MIB: u64 = 1 << 20;
        let _ = record_budget_sample(10_000 * MIB, true);
        let sw_before = tier_switches();
        let t_before = stable_tier();
        // Calling pure limit::of with physical 12 GiB VRAM must cause 0 tier switches.
        for _ in 0..20 {
            let _ = of(12_084 * MIB);
        }
        assert_eq!(tier_switches(), sw_before);
        assert_eq!(stable_tier(), t_before);
        // Same sequence number must not advance the 3-sample streak.
        let seq = 900_001;
        for _ in 0..10 {
            let _ = record_dxgi_budget(11_000 * MIB, seq);
        }
        assert_eq!(tier_switches(), sw_before);
        // Cache tier reflects stabilized tier (1), not raw 12 GiB.
        assert_eq!(cache_tier(12_084 * MIB), t_before);
    }

    #[test]
    fn six_gb_tune_raises_budget_and_backs_off_when_windows_evicts() {
        const MIB: u64 = 1 << 20;
        const GIB: u64 = 1 << 30;
        assert_eq!(raised(5152 * MIB, true), SIX_ROOM);
        assert_eq!(raised(5152 * MIB, false), 5152 * MIB);
        assert_eq!(raised(5 * GIB - 1, true), 5 * GIB - 1);
        assert_eq!(raised(6 * GIB, true), 6 * GIB);
        assert_eq!(margin_of(false, true), 512 * MIB);
        assert_eq!(margin_of(true, true), 768 * MIB);
        assert_eq!(margin_of(false, false), 768 * MIB);
        assert_eq!(margin_of(true, false), 1024 * MIB);
        let until = AtomicU64::new(0);
        assert!(calm(0, 1000, &until));
        assert!(!calm(super::super::strayed::WORTH_A_WORD, 1000, &until));
        assert!(!calm(0, 1000 + SIX_AWAY_MS - 1, &until));
        assert!(calm(0, 1000 + SIX_AWAY_MS, &until));
    }
}
