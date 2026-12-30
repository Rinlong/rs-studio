//! What Windows has moved out of the card's memory.
//!
//! When programs briefly want more of the card than it has, Windows puts some of it into ordinary memory, where the card reads it over the bus,
//! and may leave it there once there is room again. DXGI's usage figure counts that as if it still lay on the card; Task Manager's GPU Process
//! Memory counters (`Dedicated Usage` and `Shared Usage`) know better.
//!
//! Adapted from Darner (trustno1-coder, GPL-3.0-or-later), commits dadeba34 and 8217d0a5.
use std::sync::Once;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use windows::Win32::Foundation::LUID;
use windows_sys::Win32::System::Performance::*;

use super::card;

/// How often the counters are read.
const EVERY: Duration = Duration::from_secs(3);

/// Less than this is not spoken of: the two answers it is the difference of are not from the same moment.
pub(crate) const WORTH_A_WORD: u64 = 64 << 20;

static BYTES: AtomicU64 = AtomicU64::new(0);

/// Bytes of ours that count as the card's and lie outside, when that was looked at last.
pub(crate) fn bytes() -> u64 {
    BYTES.load(Relaxed)
}

/// W3b eviction recovery policy (`LARP_PC_FETCH_BACK=0|pressure|1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FetchBackMode {
    Off,
    AfterPressure,
    Always,
}

fn parse_fetch_back(raw: Option<&str>) -> FetchBackMode {
    match raw.map(str::trim).unwrap_or("").to_ascii_lowercase().as_str() {
        "0" | "off" | "false" | "no" => FetchBackMode::Off,
        "1" | "on" | "force" | "always" => FetchBackMode::Always,
        _ => FetchBackMode::AfterPressure,
    }
}

pub(super) fn fetch_back_mode() -> FetchBackMode {
    static MODE: std::sync::OnceLock<FetchBackMode> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| parse_fetch_back(std::env::var("LARP_PC_FETCH_BACK").ok().as_deref()))
}

/// Looks at it from now on, on a thread of its own: Windows takes its time with its counters. (Wine and unified-memory cards have none to move back.)
pub(super) fn begin(card: LUID) {
    static BEGUN: Once = Once::new();
    BEGUN.call_once(|| {
        if !crate::panels::f1::base::rig::on_wine() && !card::is_uma() {
            let _ = std::thread::Builder::new().name("pc-strayed".into()).spawn(move || watch(card));
        }
    });
}

fn watch(luid: LUID) {
    let (mut counter, mut state) = (None, State::default());
    loop {
        std::thread::sleep(EVERY);
        if counter.is_none() {
            counter = Counter::of(luid);
        }
        // Sample DXGI first so monotonic growth during loading leaves `dedicated >= used` instead of inflating `used - dedicated`.
        let groups = card::groups();
        let reading = counter.as_ref().and_then(Counter::read);
        if reading.is_none() {
            counter = None;
        }
        if let Some(([[raw_room, used], [non_local_room, beside]], (shared, dedicated))) = groups.zip(reading) {
            let short = card::was_short() || raw_room == 0 || card::trim_short(false, used, raw_room, false, false);
            let bytes = measure(
                Reading { used, dedicated, shared, beside, non_local_room, uma: false, short },
                &mut state,
            );
            BYTES.store(bytes, Relaxed);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct State {
    was_short: bool,
    usual_shared: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
struct Reading {
    used: u64,
    dedicated: Option<u64>,
    shared: u64,
    beside: u64,
    non_local_room: u64,
    uma: bool,
    short: bool,
}

/// A real local-to-system demotion appears simultaneously as a deficit of `Dedicated Usage` below DXGI's `LOCAL` usage and as an excess of
/// `Shared Usage` above DXGI's `NON_LOCAL` usage plus the process's non-DXGI shared baseline.
fn measure(s: Reading, state: &mut State) -> u64 {
    if card::shares_memory(s.uma, Some([[0, s.used], [s.non_local_room, s.beside]])) {
        return 0;
    }
    let Some(dedicated) = s.dedicated else {
        let mut fallback = (state.was_short, state.usual_shared);
        let bytes = outside(s.shared, s.beside, s.short, &mut fallback);
        (state.was_short, state.usual_shared) = fallback;
        return bytes;
    };
    let more = s.shared.saturating_sub(s.beside);
    state.was_short |= s.short;
    let local_deficit = s.used.saturating_sub(dedicated);
    if local_deficit < WORTH_A_WORD {
        state.usual_shared = Some(more);
        return 0;
    }
    let least = match state.usual_shared {
        Some(u) => u.min(more),
        None => more.saturating_sub(local_deficit),
    };
    state.usual_shared = Some(least);
    local_deficit.min(more - least)
}

/// Fallback when only `Shared Usage` is available.
fn outside(shared: u64, beside: u64, short: bool, state: &mut (bool, Option<u64>)) -> u64 {
    let more = shared.saturating_sub(beside);
    state.0 |= short;
    if !state.0 {
        state.1 = Some(more);
        return 0;
    }
    let least = state.1.map_or(more, |u| u.min(more));
    state.1 = Some(least);
    more - least
}

/// `\GPU Process Memory(..)\Shared Usage` and `Dedicated Usage` of this process, sampled in one query. Its query is closed with it.
struct Counter {
    query: PDH_HQUERY,
    shared: PDH_HCOUNTER,
    dedicated: Option<PDH_HCOUNTER>,
}

impl Counter {
    fn of(card: LUID) -> Option<Counter> {
        let prefix = format!(
            "\\GPU Process Memory(pid_{}_luid_0x{:08X}_0x{:08X}_phys_0)\\",
            std::process::id(),
            card.HighPart,
            card.LowPart
        );
        let wide = |name: &str| format!("{prefix}{name}\0").encode_utf16().collect::<Vec<u16>>();
        let shared_path = wide("Shared Usage");
        let dedicated_path = wide("Dedicated Usage");
        let mut it = Counter { query: std::ptr::null_mut(), shared: std::ptr::null_mut(), dedicated: None };
        // SAFETY: room for the handles, and null-terminated UTF-16 counter paths.
        unsafe {
            if PdhOpenQueryW(std::ptr::null(), 0, &mut it.query) != 0 {
                return None;
            }
            (PdhAddEnglishCounterW(it.query, shared_path.as_ptr(), 0, &mut it.shared) == 0).then_some(())?;
            let mut dedicated = std::ptr::null_mut();
            if PdhAddEnglishCounterW(it.query, dedicated_path.as_ptr(), 0, &mut dedicated) == 0 {
                it.dedicated = Some(dedicated);
            }
        }
        it.read().map(|_| it)
    }

    fn read(&self) -> Option<(u64, Option<u64>)> {
        let value_of = |counter: PDH_HCOUNTER| -> Option<u64> {
            let mut value = PDH_FMT_COUNTERVALUE::default();
            // SAFETY: a counter of `self.query` after `PdhCollectQueryData`, asked for as a 64-bit integer.
            unsafe {
                let good = PdhGetFormattedCounterValue(counter, PDH_FMT_LARGE, std::ptr::null_mut(), &mut value) == 0
                    && value.CStatus <= 1;
                good.then(|| value.Anonymous.largeValue.max(0) as u64)
            }
        };
        // SAFETY: `self.query` is open and read exclusively by its owner.
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return None;
        }
        let shared = value_of(self.shared)?;
        let dedicated = self.dedicated.and_then(value_of);
        Some((shared, dedicated))
    }
}

impl Drop for Counter {
    fn drop(&mut self) {
        if !self.query.is_null() {
            // SAFETY: opened above, and nobody has it any more.
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testgpu::Gpu;
    use super::*;

    const MIB: u64 = 1 << 20;

    #[test]
    fn fetch_back_mode_defaults_to_after_pressure() {
        assert_eq!(parse_fetch_back(None), FetchBackMode::AfterPressure);
        assert_eq!(parse_fetch_back(Some("")), FetchBackMode::AfterPressure);
        assert_eq!(parse_fetch_back(Some("pressure")), FetchBackMode::AfterPressure);
        assert_eq!(parse_fetch_back(Some("0")), FetchBackMode::Off);
        assert_eq!(parse_fetch_back(Some("off")), FetchBackMode::Off);
        assert_eq!(parse_fetch_back(Some(" 1 ")), FetchBackMode::Always);
        assert_eq!(parse_fetch_back(Some("always")), FetchBackMode::Always);
    }

    #[test]
    fn what_is_always_there_does_not_count() {
        let mut state = (false, None);
        let seen = [(1748, 1720), (1717, 1689), (2607, 1745), (1773, 1745)].map(|(shared, beside)| outside(shared, beside, true, &mut state));
        assert_eq!(seen, [0, 0, 834, 0]);
    }

    #[test]
    fn dedicated_usage_catches_never_short_eviction_and_ignores_post_short_shared_growth() {
        let mut state = State::default();
        let discrete = |used_mb, ded_mb: Option<u64>, shared_mb, beside_mb, short| Reading {
            used: used_mb * MIB,
            dedicated: ded_mb.map(|d| d * MIB),
            shared: shared_mb * MIB,
            beside: beside_mb * MIB,
            non_local_room: 16_384 * MIB,
            uma: false,
            short,
        };
        assert_eq!(measure(discrete(1981, Some(2010), 1538, 1510, false), &mut state), 0);
        assert_eq!(measure(discrete(2450, Some(2450), 2414, 1583, false), &mut state), 0);
        assert_eq!(measure(discrete(8000, Some(7616), 2798, 1583, false), &mut state), 384 * MIB);
        assert_eq!(measure(discrete(8000, Some(8000), 2414, 1583, false), &mut state), 0);
        assert_eq!(measure(discrete(6500, Some(6500), 2414, 1583, true), &mut state), 0);
        assert_eq!(measure(discrete(6650, Some(6660), 2664, 1583, false), &mut state), 0);
        assert_eq!(measure(discrete(6850, Some(6650), 2864, 1583, true), &mut state), 200 * MIB);
        assert_eq!(measure(discrete(6850, Some(6850), 2664, 1583, false), &mut state), 0);
        assert_eq!(measure(discrete(6978, Some(6850), 2664, 1583, false), &mut state), 0);
        let mut fallback = State::default();
        assert_eq!(measure(discrete(2000, None, 2414, 1583, false), &mut fallback), 0);
        assert_eq!(measure(discrete(6800, None, 2714, 1583, true), &mut fallback), 300 * MIB);
    }

    #[test]
    fn bios_carveout_uma_adapters_never_report_shared_overflow_as_evicted() {
        let mut state = State::default();
        let carveout_no_nonlocal = Reading {
            used: 5120 * MIB,
            dedicated: Some(2048 * MIB),
            shared: 3072 * MIB,
            beside: 0,
            non_local_room: 0,
            uma: false,
            short: true,
        };
        assert_eq!(measure(carveout_no_nonlocal, &mut state), 0);
        let explicit_uma = Reading { non_local_room: 8192 * MIB, uma: true, ..carveout_no_nonlocal };
        assert_eq!(measure(explicit_uma, &mut state), 0);
    }

    #[test]
    fn windows_knows_what_this_process_has() {
        let Some(gpu) = Gpu::get() else { return };
        // SAFETY: a plain question.
        let luid = unsafe { gpu.device.GetAdapterLuid() };
        let counter = Counter::of(luid).expect("the counter of this process");
        let (shared, dedicated) = counter.read().expect("its value");
        println!(
            "{} MiB of the PC's memory for the card, {:?} MiB on the card itself",
            shared >> 20,
            dedicated.map(|d| d >> 20)
        );
    }
}
