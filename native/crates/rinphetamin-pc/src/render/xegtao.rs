//! X2 — Opt-in Intel XeGTAO compute contact-AO fallback for non-DXR / GTX setups.
//! Default OFF (`LARP_PC_XEGTAO=1` to opt in). Automatically skipped whenever DXR
//! Path Tracing or Standalone RTAO is active, and auto-disables if GPU pass cost
//! exceeds 5% of frame time.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;

pub(crate) const SHADER_DXIL: &[u8] = include_bytes!("../../shaders/xegtao/xegtao_pass.dxil");
const MAX_FRAME_SHARE: f32 = 0.05;
const OVER_BUDGET_LIMIT: u32 = 8;

static DISABLED_FOR_COST: AtomicBool = AtomicBool::new(false);
static OVER_BUDGET_STREAK: AtomicU32 = AtomicU32::new(0);

fn parse_enabled(raw: Option<&str>) -> bool {
    raw.map(str::trim)
        .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
}

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| parse_enabled(std::env::var("LARP_PC_XEGTAO").ok().as_deref()))
}

pub(crate) fn should_run(opt_in: bool, dxr_pt_or_rtao_active: bool, cost_disabled: bool) -> bool {
    opt_in && !dxr_pt_or_rtao_active && !cost_disabled
}

pub(crate) fn active(dxr_pt_or_rtao_active: bool) -> bool {
    should_run(enabled(), dxr_pt_or_rtao_active, DISABLED_FOR_COST.load(Relaxed))
}

/// Checks whether the measured XeGTAO GPU pass stays within the 5% frame-time cap.
pub(crate) fn observe_cost(pass_ms: f32, frame_ms: f32) -> bool {
    if frame_ms <= 0.0 {
        return true;
    }
    if pass_ms / frame_ms > MAX_FRAME_SHARE {
        let streak = OVER_BUDGET_STREAK.fetch_add(1, Relaxed) + 1;
        if streak >= OVER_BUDGET_LIMIT && !DISABLED_FOR_COST.swap(true, Relaxed) {
            tracing::warn!(
                "PC renderer: XeGTAO (X2) auto-disabled — pass {:.2}ms exceeded 5% of frame {:.2}ms",
                pass_ms,
                frame_ms
            );
        }
        return false;
    }
    OVER_BUDGET_STREAK.store(0, Relaxed);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_off_and_mutually_exclusive_with_dxr_ao() {
        assert!(!parse_enabled(None));
        assert!(!parse_enabled(Some("0")));
        assert!(parse_enabled(Some("1")));
        assert!(should_run(true, false, false));
        assert!(!should_run(false, false, false));
        assert!(!should_run(true, true, false));
        assert!(!should_run(true, false, true));
    }

    #[test]
    fn cost_guard_flags_passes_above_five_percent() {
        OVER_BUDGET_STREAK.store(0, Relaxed);
        DISABLED_FOR_COST.store(false, Relaxed);
        assert!(observe_cost(0.8, 20.0)); // 4%
        for _ in 0..OVER_BUDGET_LIMIT {
            assert!(!observe_cost(1.5, 20.0)); // 7.5%
        }
        assert!(DISABLED_FOR_COST.load(Relaxed));
        DISABLED_FOR_COST.store(false, Relaxed);
        OVER_BUDGET_STREAK.store(0, Relaxed);
    }
}
