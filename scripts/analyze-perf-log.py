#!/usr/bin/env python3
"""Analyze R&S Studio performance logs (support-bundle.txt, frame-times.log, native/classic logs).

Requires Python 3.10+ and uses the standard library only.
"""

from __future__ import annotations

import argparse
import re
import sys
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path

PAUSED_SPIKE_US = 10_000_000  # >10s frames are treated as paused/suspended spikes

CARD_HEADER_RE = re.compile(
    r"the card's time per frame over (\d+) frames \((\d+) lists had no clock\):"
)
QUEUE_RE = re.compile(
    r"the (graphics|compute) queue worked ([0-9.]+) ms of ([0-9.]+) in (\d+) lists, "
    r"([0-9.]+) ms of it in (\d+) kinds more than these:"
)
PASS_RE = re.compile(r"([0-9.]+) ms \(([0-9.]+)x\) (.+?)(?:;|$)")
IDLE_RE = re.compile(
    r"no queue had work (\d+) times for 1 ms or longer, ([0-9.]+) ms in all;"
)
OVERLAP_RE = re.compile(
    r"by queue ([0-9.+]+) ms, ([0-9.]+) ms of the graphics queue's beside another;"
)
STRUCTURES_BESIDE_RE = re.compile(
    r"structures: .*?(\d+) lists of builds beside the graphics queue with (\d+) KiB copied for them, (\d+) times in its order;"
)
WORLD_FRAME_RE = re.compile(r"loading: first world frame\b.*?\bframe=(\d+)")
SLOW_RE = re.compile(
    r"long frame (\d+): ([0-9.]+) ms, usual ([0-9.]+); the longest of each kind:(.*)"
)
SLOW_ITEM_RE = re.compile(
    r"([A-Za-z][A-Za-z0-9 _'/:.-]*?) ([0-9.]+) ms \((\d+)(?:, together ([0-9.]+))?\)"
)
UNEXPLAINED_RE = re.compile(r"unexplained ([0-9.]+) ms")
VRAM_RE = re.compile(r"^VRAM:\s*(.+)$")
GPU_RE = re.compile(r"^GPU:\s*(.+)$")
LARP_ENV_RE = re.compile(r"^(LARP_[A-Z0-9_]+)=(.*)$")


@dataclass
class QueueReport:
    name: str
    busy_ms: float
    span_ms: float
    lists: int
    rest_ms: float
    rest_kinds: int
    passes: list[tuple[float, float, str]] = field(default_factory=list)


@dataclass
class CardReport:
    source: str
    frames: int
    without_clock: int
    queues: list[QueueReport] = field(default_factory=list)
    idle_times: int | None = None
    idle_ms: float | None = None
    by_queue_ms: str | None = None
    overlap_ms: float | None = None


@dataclass
class LongFrame:
    number: int
    took_ms: float
    usual_ms: float
    causes: list[tuple[str, float, int]] = field(default_factory=list)
    unexplained_ms: float | None = None


@dataclass
class Analysis:
    gpu: str | None = None
    vram: str | None = None
    larp_env: dict[str, str] = field(default_factory=dict)
    frame_samples_us: list[int] = field(default_factory=list)
    paused_spikes: int = 0
    latest_card: CardReport | None = None
    long_frames: list[LongFrame] = field(default_factory=list)
    bvh_beside_lists: int | None = None
    bvh_beside_kib: int | None = None
    bvh_inline_count: int | None = None
    first_world_frame: int | None = None


def percentile_ms(sorted_us: list[int], p: float) -> float:
    idx = int(round((len(sorted_us) - 1) * p))
    idx = max(0, min(len(sorted_us) - 1, idx))
    return sorted_us[idx] / 1000.0


def parse_frame_times_text(text: str, out: Analysis) -> None:
    for line in text.splitlines():
        parts = line.split()
        if len(parts) < 2:
            continue
        # First column is epoch ms; skip non-numeric headers.
        if not parts[0].isdigit():
            continue
        for tok in parts[1:]:
            if not tok.isdigit():
                continue
            us = int(tok)
            if us == 0:
                continue
            if us > PAUSED_SPIKE_US:
                out.paused_spikes += 1
            else:
                out.frame_samples_us.append(us)


def parse_card_line(raw_line: str, source: str) -> CardReport | None:
    m = CARD_HEADER_RE.search(raw_line)
    if not m:
        return None
    report = CardReport(source=source, frames=int(m.group(1)), without_clock=int(m.group(2)))
    segments = [seg.strip() for seg in raw_line.split(" | ")]
    current_queue: QueueReport | None = None
    for seg in segments:
        im = IDLE_RE.search(seg)
        if im:
            report.idle_times = int(im.group(1))
            report.idle_ms = float(im.group(2))
        om = OVERLAP_RE.search(seg)
        if om:
            report.by_queue_ms = om.group(1)
            report.overlap_ms = float(om.group(2))
        qm = QUEUE_RE.search(seg)
        if qm:
            current_queue = QueueReport(
                name=qm.group(1),
                busy_ms=float(qm.group(2)),
                span_ms=float(qm.group(3)),
                lists=int(qm.group(4)),
                rest_ms=float(qm.group(5)),
                rest_kinds=int(qm.group(6)),
            )
            report.queues.append(current_queue)
            continue
        if current_queue is not None:
            for pm in PASS_RE.finditer(seg):
                pass_name = pm.group(3).strip()
                # Strip trailing idle/overlap summary glued to the last pass segment.
                for stop in ("no queue had work ", "kept awake by ", "by queue "):
                    pos = pass_name.find(stop)
                    if pos != -1:
                        pass_name = pass_name[:pos].strip().rstrip(";")
                if pass_name:
                    current_queue.passes.append(
                        (float(pm.group(1)), float(pm.group(2)), pass_name)
                    )
    return report


def parse_slow_line(raw_line: str) -> LongFrame | None:
    m = SLOW_RE.search(raw_line)
    if not m:
        return None
    lf = LongFrame(
        number=int(m.group(1)),
        took_ms=float(m.group(2)),
        usual_ms=float(m.group(3)),
    )
    tail = m.group(4)
    um = UNEXPLAINED_RE.search(tail)
    if um:
        lf.unexplained_ms = float(um.group(1))
        tail = tail[: um.start()]
    for chunk in tail.split("),"):
        chunk = chunk.strip().strip(",")
        if not chunk:
            continue
        if not chunk.endswith(")"):
            chunk += ")"
        im = SLOW_ITEM_RE.search(chunk)
        if im:
            lf.causes.append((im.group(1).strip(), float(im.group(2)), int(im.group(3))))
    return lf


def rejoin_wrapped_card_lines(lines: list[str]) -> list[str]:
    """Rejoin `  | ` continuation lines emitted by support-bundle.txt."""
    merged: list[str] = []
    for line in lines:
        if line.startswith("  | ") and merged and CARD_HEADER_RE.search(merged[-1]):
            merged[-1] = f"{merged[-1]} | {line[4:].strip()}"
        else:
            merged.append(line)
    return merged


def parse_log_text(text: str, source: str, out: Analysis) -> None:
    lines = rejoin_wrapped_card_lines(text.splitlines())
    in_larp_env = False
    for line in lines:
        stripped = line.strip()
        if stripped.startswith("== LARP_* set by the launcher"):
            in_larp_env = True
            continue
        if stripped.startswith("== "):
            in_larp_env = False
        if out.gpu is None:
            gm = GPU_RE.match(stripped)
            if gm:
                out.gpu = gm.group(1).strip()
        if out.vram is None:
            vm = VRAM_RE.match(stripped)
            if vm:
                out.vram = vm.group(1).strip()
        if in_larp_env:
            em = LARP_ENV_RE.match(stripped)
            if em:
                out.larp_env[em.group(1)] = em.group(2)
        if "the card's time per frame over " in line:
            parsed = parse_card_line(line, source)
            if parsed is not None:
                out.latest_card = parsed
        if "lists of builds beside the graphics queue" in line:
            sm = STRUCTURES_BESIDE_RE.search(line)
            if sm:
                out.bvh_beside_lists = int(sm.group(1))
                out.bvh_beside_kib = int(sm.group(2))
                out.bvh_inline_count = int(sm.group(3))
        if "loading: first world frame" in line:
            wm = WORLD_FRAME_RE.search(line)
            if wm:
                out.first_world_frame = int(wm.group(1))
        if "long frame " in line:
            slow = parse_slow_line(line)
            if slow is not None:
                out.long_frames.append(slow)


def gather_inputs(paths: list[Path]) -> list[Path]:
    files: list[Path] = []
    seen: set[Path] = set()
    session_logs = [
        "support-bundle.txt",
        "rinphetamin-native.log",
        "rinphetamin.log",
    ]
    for p in paths:
        if p.is_dir():
            ft = p / "frame-times.log"
            if ft.is_file() and ft.resolve() not in seen:
                seen.add(ft.resolve())
                files.append(ft)
            found_session = False
            for name in session_logs:
                cand = p / name
                if cand.is_file() and cand.resolve() not in seen:
                    seen.add(cand.resolve())
                    files.append(cand)
                    found_session = True
            for cand in sorted(p.glob("rinphetamin-native-again*.log")):
                if cand.resolve() not in seen:
                    seen.add(cand.resolve())
                    files.append(cand)
                    found_session = True
            # Multi-session launcher.log can contain historical runs; only read it when no
            # single-session game log is present in the directory (explicit file paths still work).
            if not found_session:
                cand = p / "launcher.log"
                if cand.is_file() and cand.resolve() not in seen:
                    seen.add(cand.resolve())
                    files.append(cand)
        elif p.is_file() and p.resolve() not in seen:
            seen.add(p.resolve())
            files.append(p)
    return files


def analyze_paths(paths: list[Path]) -> Analysis:
    analysis = Analysis()
    for path in gather_inputs(paths):
        text = path.read_text(encoding="utf-8", errors="replace")
        if path.name.startswith("frame-times") and path.suffix == ".log":
            parse_frame_times_text(text, analysis)
        else:
            parse_log_text(text, path.name, analysis)
    return analysis


def render_markdown(a: Analysis) -> str:
    out: list[str] = ["# R&S Studio Performance Report", ""]

    if a.gpu or a.vram or a.larp_env:
        out.append("## System & Active Config")
        if a.gpu:
            out.append(f"- **GPU:** {a.gpu}")
        if a.vram:
            out.append(f"- **VRAM:** {a.vram}")
        if a.larp_env:
            interesting = [
                f"`{k}={v}`"
                for k, v in sorted(a.larp_env.items())
                if not k.endswith("_DIR") and not k.endswith("_PATH") and k != "LARP_FRAME_TIMES"
            ]
            if interesting:
                out.append(f"- **Active `LARP_*`:** {', '.join(interesting)}")
        out.append("")

    out.append("## Frame Time Percentiles")
    if a.frame_samples_us:
        samples = sorted(a.frame_samples_us)
        n = len(samples)
        total_s = sum(samples) / 1_000_000.0
        mean_ms = (sum(samples) / n) / 1000.0
        p50 = percentile_ms(samples, 0.50)
        p95 = percentile_ms(samples, 0.95)
        p99 = percentile_ms(samples, 0.99)
        p999 = percentile_ms(samples, 0.999)
        max_ms = samples[-1] / 1000.0
        h33 = sum(1 for u in samples if u > 33_300)
        h50 = sum(1 for u in samples if u > 50_000)
        h100 = sum(1 for u in samples if u > 100_000)
        fps = lambda ms: (1000.0 / ms) if ms > 0 else 0.0
        out.extend(
            [
                "| Metric | Value |",
                "| --- | --- |",
                f"| Samples | {n} ({total_s:.1f} s) |",
                f"| Mean | {mean_ms:.2f} ms ({fps(mean_ms):.1f} FPS) |",
                f"| P50 (Median) | {p50:.2f} ms ({fps(p50):.1f} FPS) |",
                f"| P95 | {p95:.2f} ms |",
                f"| P99 (1% low) | {p99:.2f} ms ({fps(p99):.1f} FPS) |",
                f"| P99.9 (0.1% low) | {p999:.2f} ms ({fps(p999):.1f} FPS) |",
                f"| Max | {max_ms:.2f} ms |",
                f"| Hitches | >33.3 ms: {h33}, >50 ms: {h50}, >100 ms: {h100} |",
            ]
        )
        if a.paused_spikes:
            out.append(f"| Ignored >10s spikes | {a.paused_spikes} |")
        steady_start = (a.first_world_frame + 150) if a.first_world_frame is not None else 2000
        if len(a.frame_samples_us) > steady_start + 200:
            steady = sorted(a.frame_samples_us[steady_start:])
            s_mean = (sum(steady) / len(steady)) / 1000.0
            s_p50 = percentile_ms(steady, 0.50)
            s_p95 = percentile_ms(steady, 0.95)
            s_p99 = percentile_ms(steady, 0.99)
            out.append(
                f"| Steady Gameplay (frame >= {steady_start}, n={len(steady)}) | "
                f"Mean {s_mean:.2f} ms ({fps(s_mean):.1f} FPS), "
                f"P50 {s_p50:.2f} ms ({fps(s_p50):.1f} FPS), "
                f"P95 {s_p95:.2f} ms, P99 {s_p99:.2f} ms ({fps(s_p99):.1f} FPS) |"
            )
    else:
        out.append("_No `frame-times.log` samples found._")
    out.append("")

    out.append("## GPU Passes (Top 20)")
    if a.latest_card:
        c = a.latest_card
        out.append(
            f"Source: `{c.source}` — over **{c.frames}** frames ({c.without_clock} lists without clock)."
        )
        out.append("")
        all_passes: list[tuple[str, float, float, str]] = []
        for q in c.queues:
            out.append(
                f"- **{q.name} queue:** {q.busy_ms:.2f} ms busy / {q.span_ms:.2f} ms span "
                f"in {q.lists} lists (+{q.rest_ms:.2f} ms across {q.rest_kinds} other kinds)"
            )
            for ms, cnt, name in q.passes:
                all_passes.append((q.name, ms, cnt, name))
        all_passes.sort(key=lambda item: item[1], reverse=True)
        if all_passes:
            out.extend(
                [
                    "",
                    "| # | Queue | ms/frame | Calls/frame | Pass |",
                    "| --- | --- | ---: | ---: | --- |",
                ]
            )
            for i, (qname, ms, cnt, name) in enumerate(all_passes[:20], start=1):
                out.append(f"| {i} | {qname} | {ms:.3f} | {cnt:.1f} | `{name}` |")
        out.append("")
        out.append("## Async Overlap & Idle Gaps")
        if c.idle_times is not None and c.idle_ms is not None:
            per_frame = c.idle_ms / max(c.frames, 1)
            out.append(
                f"- **Idle gaps (>=1 ms with no queue work):** {c.idle_times} times, "
                f"{c.idle_ms:.1f} ms total ({per_frame:.2f} ms/frame)"
            )
        if c.by_queue_ms is not None and c.overlap_ms is not None:
            out.append(
                f"- **By queue:** {c.by_queue_ms} ms; graphics running beside another queue: **{c.overlap_ms:.2f} ms**"
            )
        if a.bvh_beside_lists is not None and a.bvh_inline_count is not None:
            out.append(
                f"- **Async BVH builds (`BESIDE` queue):** {a.bvh_beside_lists} async list(s) "
                f"({a.bvh_beside_kib or 0} KiB copied), {a.bvh_inline_count} inline fallback(s)"
            )
        if c.idle_times is None and c.overlap_ms is None and a.bvh_beside_lists is None:
            out.append("_No async overlap or idle-gap summary in this log._")
    else:
        out.append("_No `LARP_CARD_TIMES` / `clock.rs` GPU timing line found._")
    out.append("")

    out.append("## Top Hitch Root Causes")
    if a.long_frames:
        totals: dict[str, list[float]] = defaultdict(list)
        unexplained: list[float] = []
        for lf in a.long_frames:
            for name, ms, _cnt in lf.causes:
                totals[name].append(ms)
            if lf.unexplained_ms is not None and lf.unexplained_ms > 0:
                unexplained.append(lf.unexplained_ms)
        out.append(f"Captured **{len(a.long_frames)}** long-frame event(s).")
        if totals:
            ranked = sorted(
                totals.items(), key=lambda kv: (sum(kv[1]), max(kv[1])), reverse=True
            )
            out.extend(
                [
                    "",
                    "| Cause | Hits | Total ms | Max ms |",
                    "| --- | ---: | ---: | ---: |",
                ]
            )
            for name, vals in ranked[:15]:
                out.append(f"| `{name}` | {len(vals)} | {sum(vals):.1f} | {max(vals):.1f} |")
        if unexplained:
            out.append(
                f"- **Unexplained time:** {len(unexplained)} hit(s), {sum(unexplained):.1f} ms total, max {max(unexplained):.1f} ms"
            )
        worst = sorted(a.long_frames, key=lambda lf: lf.took_ms, reverse=True)[:5]
        out.append("")
        out.append("Worst frames:")
        for lf in worst:
            cause_txt = ", ".join(f"{name} {ms:.1f} ms ({cnt}x)" for name, ms, cnt in lf.causes)
            if lf.unexplained_ms is not None:
                cause_txt = (
                    f"{cause_txt}, unexplained {lf.unexplained_ms:.1f} ms"
                    if cause_txt
                    else f"unexplained {lf.unexplained_ms:.1f} ms"
                )
            out.append(
                f"- Frame {lf.number}: **{lf.took_ms:.1f} ms** (usual {lf.usual_ms:.1f} ms) — {cause_txt}"
            )
    else:
        out.append("_No `long frame` hitch lines found._")
    out.append("")
    return "\n".join(out)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Summarize R&S Studio frame-times, GPU passes, async overlap, and hitch causes."
    )
    parser.add_argument(
        "paths",
        nargs="+",
        type=Path,
        help="Log directory or files (support-bundle.txt, frame-times.log, rinphetamin-native.log, ...)",
    )
    parser.add_argument("--out", type=Path, help="Optional output Markdown path.")
    args = parser.parse_args(argv)

    missing = [p for p in args.paths if not p.exists()]
    if missing:
        for p in missing:
            print(f"error: path not found: {p}", file=sys.stderr)
        return 2

    report = render_markdown(analyze_paths(args.paths))
    if args.out:
        args.out.write_text(report, encoding="utf-8")
        print(f"Wrote report to {args.out}")
    else:
        print(report)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
