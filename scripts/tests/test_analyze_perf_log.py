import importlib.util
import tempfile
import unittest
from pathlib import Path

MODULE_PATH = Path(__file__).resolve().parent.parent / "analyze-perf-log.py"
SPEC = importlib.util.spec_from_file_location("analyze_perf_log", MODULE_PATH)
assert SPEC and SPEC.loader
analyzer = importlib.util.module_from_spec(SPEC)
import sys

sys.modules["analyze_perf_log"] = analyzer
SPEC.loader.exec_module(analyzer)


class AnalyzePerfLogTests(unittest.TestCase):
    def test_parses_clock_slow_frames_and_support_bundle(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            logs = Path(tmp)
            # frames.rs::times_line format: <epoch_ms> <us_1> <us_2> ...
            frame_samples = [16000] * 95 + [36000] * 3 + [62000, 115000, 12_500_000]
            (logs / "frame-times.log").write_text(
                "1735200000000 " + " ".join(str(x) for x in frame_samples) + "\n",
                encoding="utf-8",
            )
            # clock.rs::line format wrapped like support-bundle.txt (`  | `)
            bundle = "\n".join(
                [
                    "GPU: NVIDIA GeForce RTX 4070 SUPER",
                    "VRAM: 12.0 GB (budget 11.2 GB)",
                    "== LARP_* set by the launcher (last Play this session) ==",
                    "LARP_RAW_SHADOWS=sun",
                    "LARP_ANISO_ALL=1",
                    "LARP_SHARPEN_RCAS_TILE=1",
                    "== Performance & GPU Timing ==",
                    "Latest GPU timing (rinphetamin-native.log):",
                    "2026-12-26T10:00:00.000000Z  INFO clock: the card's time per frame over 180 frames (2 lists had no clock): the graphics queue worked 14.20 ms of 18.50 in 52 lists, 0.45 ms of it in 4 kinds more than these:",
                    "  | 3.120 ms (1.0x) shadows_sun_raytrace",
                    "  | 2.450 ms (1.0x) reflections_dlss_rr",
                    "  | 0.850 ms (2.0x) rcas_sharpen; the compute queue worked 3.10 ms of 6.40 in 12 lists, 0.10 ms of it in 1 kinds more than these:",
                    "  | 1.800 ms (1.0x) bvh_update; no queue had work 2 times for 1 ms or longer, 3.4 ms in all; by queue 14.20+3.10 ms, 2.35 ms of the graphics queue's beside another;",
                    # slow.rs::went_to exact format
                    "2026-12-26T10:00:05.000000Z  INFO slow: long frame 5: 340.0 ms, usual 16.0; the longest of each kind: compiling programs 300.0 ms (2), uploading textures 16.0 ms (3, together 22.5), unexplained 24.0 ms",
                    "2026-12-26T10:00:08.000000Z  INFO slow: long frame 12: 68.5 ms, usual 16.2; the longest of each kind: compiling programs 45.0 ms (1), unexplained 23.5 ms",
                ]
            )
            (logs / "support-bundle.txt").write_text(bundle, encoding="utf-8")

            report = analyzer.render_markdown(analyzer.analyze_paths([logs]))

            self.assertIn("NVIDIA GeForce RTX 4070 SUPER", report)
            self.assertIn("12.0 GB", report)
            self.assertIn("`LARP_RAW_SHADOWS=sun`", report)
            self.assertIn("`LARP_ANISO_ALL=1`", report)
            self.assertIn("| Samples | 100 ", report)
            self.assertIn("| P50 (Median) | 16.00 ms (62.5 FPS) |", report)
            self.assertIn("| P99 (1% low) | 62.00 ms (16.1 FPS) |", report)
            self.assertIn("| Hitches | >33.3 ms: 5, >50 ms: 2, >100 ms: 1 |", report)
            self.assertIn("| Ignored >10s spikes | 1 |", report)
            self.assertIn("`shadows_sun_raytrace`", report)
            self.assertIn("`reflections_dlss_rr`", report)
            self.assertIn("`bvh_update`", report)
            self.assertIn("2 times, 3.4 ms total", report)
            self.assertIn("**2.35 ms**", report)
            self.assertIn("`compiling programs` | 2 | 345.0 | 300.0", report)
            self.assertIn("`uploading textures` | 1 | 16.0 | 16.0", report)
            self.assertIn("unexplained 24.0 ms", report)

    def test_handles_single_line_clock_output_from_native_log(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "rinphetamin-native.log"
            log.write_text(
                "2026-12-26T10:00:00.000000Z  INFO clock: the card's time per frame over 60 frames (0 lists had no clock): "
                "the graphics queue worked 10.50 ms of 12.00 in 30 lists, 0.00 ms of it in 0 kinds more than these: "
                "| 4.200 ms (1.0x) gbuffer_main | 1.100 ms (3.0x) lighting_pass; "
                "no queue had work 0 times for 1 ms or longer, 0.0 ms in all;\n",
                encoding="utf-8",
            )
            report = analyzer.render_markdown(analyzer.analyze_paths([log]))
            self.assertIn("over **60** frames", report)
            self.assertIn("| 1 | graphics | 4.200 | 1.0 | `gbuffer_main` |", report)
            self.assertIn("| 2 | graphics | 1.100 | 3.0 | `lighting_pass` |", report)


if __name__ == "__main__":
    unittest.main()
