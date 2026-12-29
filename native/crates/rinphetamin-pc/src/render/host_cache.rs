//! X1 — Opt-in RAM static texture cache adapted from Shiraz (`host_cache.rs`).
//! Default OFF (`LARP_PC_HOST_CACHE=0`); set `LARP_PC_HOST_CACHE=auto` (caps 256–512 MiB
//! with 2 GiB free RAM & commit reserve) or a fixed MiB value (e.g. `512`).
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

const MIB: u64 = 1 << 20;
const RESERVE: u64 = 2 << 30;
const MAX_AUTO: u64 = 512 << 20;
const MIN_AUTO: u64 = 256 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stats {
    pub limit: u64,
    pub used: u64,
    pub entries: u64,
    pub hits: u64,
    pub misses: u64,
    pub captures: u64,
    pub evictions: u64,
    pub skipped: u64,
}

#[derive(Default)]
struct Store {
    limit: u64,
    used: u64,
    map: HashMap<u64, Vec<u8>>,
    lru: VecDeque<u64>,
    hits: u64,
    misses: u64,
    captures: u64,
    evictions: u64,
    skipped: u64,
}

static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
static ENABLED_LIMIT: AtomicU64 = AtomicU64::new(0);

fn parse_limit(raw: Option<&str>, avail_bytes: Option<u64>) -> u64 {
    let s = raw.map(str::trim).unwrap_or("0").to_ascii_lowercase();
    match s.as_str() {
        "" | "0" | "off" | "false" | "no" => 0,
        "auto" => {
            let Some(avail) = avail_bytes else { return 0 };
            if avail < RESERVE + MIN_AUTO {
                return 0;
            }
            ((avail - RESERVE) / 4).clamp(MIN_AUTO, MAX_AUTO)
        }
        other => other.parse::<u64>().ok().map(|m| m.saturating_mul(MIB)).unwrap_or(0),
    }
}

fn available_memory() -> Option<u64> {
    // SAFETY: valid MEMORYSTATUSEX with dwLength initialized.
    unsafe {
        let mut st: MEMORYSTATUSEX = std::mem::zeroed();
        st.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut st) != 0).then(|| st.ullAvailPhys.min(st.ullAvailPageFile))
    }
}

fn store() -> std::sync::MutexGuard<'static, Store> {
    STORE
        .get_or_init(|| {
            let raw = std::env::var("LARP_PC_HOST_CACHE")
                .ok()
                .or_else(|| std::env::var("DARNER_HOST_CACHE").ok());
            let limit = parse_limit(raw.as_deref(), available_memory());
            ENABLED_LIMIT.store(limit, Relaxed);
            if limit > 0 {
                tracing::info!(
                    "PC renderer: host RAM texture cache (X1) enabled limit={} MiB (LARP_PC_HOST_CACHE=0 disables)",
                    limit >> 20
                );
            }
            Mutex::new(Store { limit, ..Store::default() })
        })
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn limit_mib() -> u64 {
    // Touch lazy init once.
    drop(store());
    ENABLED_LIMIT.load(Relaxed) >> 20
}

pub(crate) fn capture(key: u64, bytes: Vec<u8>) -> bool {
    let mut s = store();
    if s.limit == 0 || bytes.is_empty() || bytes.len() as u64 > s.limit {
        if s.limit > 0 {
            s.skipped += 1;
        }
        return false;
    }
    let len = bytes.len() as u64;
    if let Some(old) = s.map.remove(&key) {
        s.used = s.used.saturating_sub(old.len() as u64);
        s.lru.retain(|&k| k != key);
    }
    while s.used.saturating_add(len) > s.limit {
        let Some(oldest) = s.lru.pop_front() else { break };
        if let Some(gone) = s.map.remove(&oldest) {
            s.used = s.used.saturating_sub(gone.len() as u64);
            s.evictions += 1;
        }
    }
    s.used += len;
    s.captures += 1;
    s.lru.push_back(key);
    s.map.insert(key, bytes);
    true
}

pub(crate) fn get(key: u64) -> Option<Vec<u8>> {
    let mut s = store();
    if s.limit == 0 {
        return None;
    }
    if let Some(data) = s.map.get(&key).cloned() {
        s.hits += 1;
        s.lru.retain(|&k| k != key);
        s.lru.push_back(key);
        Some(data)
    } else {
        s.misses += 1;
        None
    }
}

pub(crate) fn stats() -> Stats {
    let s = store();
    Stats {
        limit: s.limit,
        used: s.used,
        entries: s.map.len() as u64,
        hits: s.hits,
        misses: s.misses,
        captures: s.captures,
        evictions: s.evictions,
        skipped: s.skipped,
    }
}

pub(crate) fn stats_line() -> String {
    let st = stats();
    if st.limit == 0 {
        return "off".into();
    }
    format!(
        "{}/{}MiB entries={} hit={} miss={} evict={}",
        st.used >> 20,
        st.limit >> 20,
        st.entries,
        st.hits,
        st.misses,
        st.evictions
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_limit_defaults_off_and_respects_reserve() {
        assert_eq!(parse_limit(None, Some(16 << 30)), 0);
        assert_eq!(parse_limit(Some("0"), Some(16 << 30)), 0);
        assert_eq!(parse_limit(Some("off"), Some(16 << 30)), 0);
        assert_eq!(parse_limit(Some("auto"), Some(2 << 30)), 0);
        assert_eq!(parse_limit(Some("auto"), Some(3 << 30)), MIN_AUTO);
        assert_eq!(parse_limit(Some("auto"), Some(4 << 30)), MAX_AUTO);
        assert_eq!(parse_limit(Some("auto"), Some(32 << 30)), MAX_AUTO);
        assert_eq!(parse_limit(Some("384"), Some(16 << 30)), 384 * MIB);
    }

    #[test]
    fn lru_evicts_oldest_under_cap() {
        let mut s = Store { limit: 10, ..Store::default() };
        let put = |s: &mut Store, k: u64, v: Vec<u8>| {
            let len = v.len() as u64;
            while s.used + len > s.limit {
                let oldest = s.lru.pop_front().unwrap();
                let gone = s.map.remove(&oldest).unwrap();
                s.used -= gone.len() as u64;
                s.evictions += 1;
            }
            s.used += len;
            s.lru.push_back(k);
            s.map.insert(k, v);
        };
        put(&mut s, 1, vec![1; 4]);
        put(&mut s, 2, vec![2; 4]);
        put(&mut s, 3, vec![3; 4]);
        assert!(!s.map.contains_key(&1));
        assert!(s.map.contains_key(&2) && s.map.contains_key(&3));
        assert_eq!(s.evictions, 1);
        assert_eq!(s.used, 8);
    }
}
