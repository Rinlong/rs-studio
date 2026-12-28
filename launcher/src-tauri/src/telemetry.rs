//! One-click anonymized diagnostic ZIP packager & developer log reporter
//! for R&S Studio — Legacy / GTX Edition.
//!
//! Collects only the just-finished session (redacting usernames, personal paths,
//! and secrets via [`crate::support::Anonymizer`]), compresses into a single
//! Deflate `.zip` hard-capped below Discord's attachment limit, and uploads a
//! rich Embed + attachment to the configured developer webhook (injected at
//! release build time via `RS_TELEMETRY_WEBHOOK`, never stored plaintext in Git).

use std::{
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use serde::Serialize;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    config::Config,
    hardware::Hardware,
    support::{self, Anonymizer},
};

include!(concat!(env!("OUT_DIR"), "/telemetry_endpoint.rs"));

/// Hard cap safely under Discord's 10 MiB free attachment limit.
const MAX_ZIP_BYTES: usize = 7_500 * 1024;
const MAX_NATIVE_HEAD: usize = 400;
const MAX_NATIVE_IMPORTANT: usize = 1_200;
const MAX_NATIVE_TAIL: usize = 1_500;
const MAX_PIPELINES_TAIL: usize = 400;
const MAX_CRASH_TAIL: usize = 400;
const MAX_LAUNCHER_TAIL: usize = 600;
const MAX_FRAME_LINES: usize = 100_000;
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendReportResult {
    pub sent: bool,
    pub archive_path: PathBuf,
    pub size_bytes: u64,
    pub summary_line: String,
    pub status_code: Option<u16>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameStats {
    pub samples: usize,
    pub duration_s: f64,
    pub mean_fps: f64,
    pub p50_fps: f64,
    pub p99_fps: f64,
    pub hitches_over_100ms: usize,
}

#[derive(Clone, Debug)]
struct EmbedMeta {
    filename: String,
    payload_json: String,
    summary_line: String,
}

fn decode_bytes(enc: &[u8], mask: &[u8; 8]) -> Option<String> {
    if enc.is_empty() {
        return None;
    }
    let decoded: Vec<u8> = enc
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ mask[i % mask.len()])
        .collect();
    String::from_utf8(decoded)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| s.starts_with("https://"))
}

/// Resolves the developer report endpoint: runtime `RS_TELEMETRY_WEBHOOK` override first,
/// then compile-time encoded release endpoint.
pub fn configured_endpoint() -> Option<String> {
    if let Ok(raw) = std::env::var("RS_TELEMETRY_WEBHOOK") {
        let trimmed = raw.trim();
        if trimmed.starts_with("https://") {
            return Some(trimmed.to_owned());
        }
    }
    decode_bytes(TELEMETRY_ENDPOINT_ENC, &TELEMETRY_MASK)
}

/// Parses `frame-times.log` in its `<epoch_ms> <frame_us_1> <frame_us_2> ...` format
/// (also accepting plain ms-per-line fallback) into summary FPS & hitch statistics.
pub fn parse_frame_times(raw: &str) -> Option<FrameStats> {
    let mut vals_ms: Vec<f64> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() >= 2 && tokens[0].parse::<u64>().is_ok_and(|t| t > 1_000_000_000_000) {
            for tok in &tokens[1..] {
                if let Ok(us) = tok.parse::<u64>() {
                    let ms = (us as f64) / 1000.0;
                    if ms > 0.1 && ms < 60_000.0 {
                        vals_ms.push(ms);
                    }
                }
            }
        } else if let Ok(ms) = trimmed.parse::<f64>()
            && ms.is_finite()
            && ms > 0.1
            && ms < 60_000.0
        {
            vals_ms.push(ms);
        }
    }
    if vals_ms.len() < 10 {
        return None;
    }
    let samples = vals_ms.len();
    let total_ms: f64 = vals_ms.iter().sum();
    let hitches_over_100ms = vals_ms.iter().filter(|&&v| v > 100.0).count();
    vals_ms.sort_by(|a, b| a.total_cmp(b));
    let pct = |p: f64| -> f64 {
        let idx = (((samples - 1) as f64) * p).round() as usize;
        vals_ms[idx.min(samples - 1)]
    };
    let mean_ms = total_ms / (samples as f64);
    let p50_ms = pct(0.50);
    let p99_ms = pct(0.99);
    Some(FrameStats {
        samples,
        duration_s: total_ms / 1000.0,
        mean_fps: 1000.0 / mean_ms.max(0.01),
        p50_fps: 1000.0 / p50_ms.max(0.01),
        p99_fps: 1000.0 / p99_ms.max(0.01),
        hitches_over_100ms,
    })
}

/// Extracts a high-signal excerpt from a potentially huge session log:
/// startup header (`MAX_NATIVE_HEAD`), key diagnostic/warning/error/hitch/pipeline lines
/// (`MAX_NATIVE_IMPORTANT`), and the final `MAX_NATIVE_TAIL` lines before exit/crash.
pub fn smart_native_excerpt(raw: &str) -> String {
    let lines: Vec<&str> = raw.lines().collect();
    if lines.len() <= MAX_NATIVE_HEAD + MAX_NATIVE_TAIL {
        return raw.to_owned();
    }
    let mut out = String::with_capacity(256 * 1024);
    let head_end = MAX_NATIVE_HEAD.min(lines.len());
    let tail_start = lines.len().saturating_sub(MAX_NATIVE_TAIL).max(head_end);
    for line in &lines[..head_end] {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str("\n--- [filtered middle diagnostic lines] ---\n");
    let mut mid_kept = 0usize;
    let mut mid_skipped = 0usize;
    for line in &lines[head_end..tail_start] {
        let important = line.contains(" ERROR ")
            || line.contains(" WARN ")
            || line.contains("long frame ")
            || line.contains("pipelines: ")
            || line.contains("space: ")
            || line.contains("prewarm")
            || line.contains("hydration")
            || line.contains("meshemu")
            || line.contains("with_miss_form")
            || line.contains("passed over")
            || line.contains("panicked")
            || line.contains("crash")
            || line.contains("DXGI_ERROR")
            || line.contains("device removed")
            || line.contains("the card's time per frame")
            || line.contains("everything is in place");
        if important && mid_kept < MAX_NATIVE_IMPORTANT {
            out.push_str(line);
            out.push('\n');
            mid_kept += 1;
        } else {
            mid_skipped += 1;
        }
    }
    out.push_str(&format!(
        "--- [skipped {mid_skipped} routine middle lines, kept {mid_kept} key lines; tail follows] ---\n\n"
    ));
    for line in &lines[tail_start..] {
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn tail_lines_of(raw: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = raw.lines().collect();
    if lines.len() <= max_lines {
        return raw.to_owned();
    }
    lines[lines.len() - max_lines..].join("\n")
}

fn latest_launcher_session_start(lines: &[&str]) -> usize {
    lines
        .iter()
        .rposition(|l| {
            l.contains("[launcher] Play")
                || l.contains("Launching ")
                || l.contains("=== ")
        })
        .unwrap_or(0)
}

/// Preserves both the startup/fallback header (first 150 lines) and the exit tail
/// (last 450 lines) of the latest session in `launcher.log`, preventing hitch spam
/// from evicting launch options or core-selection lines.
pub fn smart_launcher_excerpt(raw: &str) -> String {
    const SESSION_HEAD: usize = 150;
    const SESSION_TAIL: usize = 450;
    let lines: Vec<&str> = raw.lines().collect();
    let start = latest_launcher_session_start(&lines);
    let session = &lines[start..];
    if session.len() <= MAX_LAUNCHER_TAIL {
        return session.join("\n");
    }
    let head_end = SESSION_HEAD.min(session.len());
    let tail_start = session.len().saturating_sub(SESSION_TAIL).max(head_end);
    let skipped = tail_start.saturating_sub(head_end);
    let mut out = String::with_capacity(64 * 1024);
    for line in &session[..head_end] {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str(&format!("\n--- [skipped {skipped} routine middle lines] ---\n\n"));
    for line in &session[tail_start..] {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Fallback frame-stats parser reading Pascal / Legacy `times between presents over ...`
/// and `hitch: frame interval exceeded threshold ... dt_ms=...` lines from `launcher.log`
/// when `frame-times.log` is absent (e.g., prebuilt `rinphetamin-legacy.exe` or older cores).
pub fn parse_launcher_log_frame_stats(raw: &str) -> Option<FrameStats> {
    let lines: Vec<&str> = raw.lines().collect();
    let start = latest_launcher_session_start(&lines);
    let mut total_frames = 0usize;
    let mut total_us = 0u64;
    let mut medians_ms: Vec<f64> = Vec::new();
    let mut p99_weighted_sum = 0.0f64;
    let mut p99_weight = 0usize;
    let mut hitches_over_100ms = 0usize;

    for line in &lines[start..] {
        if line.contains("hitch: frame interval exceeded threshold")
            && let Some((_, rest)) = line.split_once("dt_ms=")
        {
            let num: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if let Ok(dt_ms) = num.parse::<f64>()
                && dt_ms.is_finite()
                && dt_ms >= 100.0
            {
                hitches_over_100ms += 1;
            }
            continue;
        }
        if let Some((_, after_over)) = line.split_once("times between presents over ")
            && let Some((count_str, after_frames)) = after_over.split_once(" frames: ")
            && let Some((_, after_med)) = after_frames.split_once("median ")
            && let Some((_, after_99)) = after_frames.split_once("99th ")
            && let Some((_, after_total)) = after_frames.split_once("total interval ")
        {
            let Ok(n) = count_str.trim().parse::<usize>() else {
                continue;
            };
            let med_str: String = after_med
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            let p99_str: String = after_99
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            let total_str: String = after_total
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            let (Ok(med_ms), Ok(p99_ms), Ok(interval_us)) = (
                med_str.parse::<f64>(),
                p99_str.parse::<f64>(),
                total_str.parse::<u64>(),
            ) else {
                continue;
            };
            if n == 0 || interval_us == 0 || !med_ms.is_finite() || !p99_ms.is_finite() {
                continue;
            }
            total_frames += n;
            total_us += interval_us;
            if med_ms > 0.1 {
                medians_ms.push(med_ms);
            }
            if p99_ms > 0.1 {
                p99_weighted_sum += p99_ms * (n as f64);
                p99_weight += n;
            }
        }
    }

    if total_frames < 10 || total_us == 0 || medians_ms.is_empty() || p99_weight == 0 {
        return None;
    }
    medians_ms.sort_by(|a, b| a.total_cmp(b));
    let p50_ms = medians_ms[(medians_ms.len() - 1) / 2];
    let p99_ms = p99_weighted_sum / (p99_weight as f64);
    let duration_s = (total_us as f64) / 1_000_000.0;
    Some(FrameStats {
        samples: total_frames,
        duration_s,
        mean_fps: (total_frames as f64) / duration_s.max(0.001),
        p50_fps: 1000.0 / p50_ms.max(0.01),
        p99_fps: 1000.0 / p99_ms.max(0.01),
        hitches_over_100ms,
    })
}

fn read_tail_bytes(path: &Path, max_bytes: usize) -> Option<String> {
    let data = fs::read(path).ok()?;
    let slice = if data.len() > max_bytes {
        let start = data.len() - max_bytes;
        let nl = data[start..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(start, |i| start + i + 1);
        &data[nl.min(data.len())..]
    } else {
        &data[..]
    };
    Some(String::from_utf8_lossy(slice).into_owned())
}

fn sanitize_slug(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let collapsed = out
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    collapsed.chars().take(28).collect()
}

fn pack_zip(entries: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    let mut cursor = Cursor::new(Vec::<u8>::with_capacity(256 * 1024));
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(6));
        for (name, bytes) in entries {
            zip.start_file(*name, opts)?;
            zip.write_all(bytes)?;
        }
        zip.finish()?;
    }
    Ok(cursor.into_inner())
}

fn clip_embed(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_owned();
    }
    let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn format_legacy_engine_field(config: &Config, root: &Path) -> String {
    let core_status = crate::legacy_core::status(config, root);
    let isa = if core_status.resolved == "pascal" {
        if core_status.using_avx1 {
            " (AVX1)"
        } else {
            " (AVX2)"
        }
    } else {
        ""
    };
    format!(
        "{}{} [choice: {}]",
        core_status.resolved_short_label, isa, core_status.choice
    )
}

fn build_diagnostic_zip(
    base: &Path,
    config: &Config,
    hardware: &Hardware,
    env: &[(String, String)],
    build_id: &str,
    failed: bool,
    exit_message: &str,
    experience: &str,
    user_note: &str,
) -> Result<(Vec<u8>, PathBuf, EmbedMeta)> {
    let anonymizer = Anonymizer::from_env();
    let (bundle_text, _saved) = support::collect(base, hardware, env, build_id)
        .context("Collecting anonymized support bundle")?;

    let logs_dir = base.join("logs");
    let _ = fs::create_dir_all(&logs_dir);

    let root = crate::process::runtime_dir(&config.paths.larp_exe)
        .unwrap_or_else(|_| base.to_path_buf());
    let engine = format_legacy_engine_field(config, &root);

    let native_raw = read_tail_bytes(&logs_dir.join("rinphetamin-native.log"), 12 << 20);
    let native_excerpt = native_raw
        .as_deref()
        .map(|s| anonymizer.clean(&smart_native_excerpt(s)));

    let pipelines_excerpt = read_tail_bytes(&logs_dir.join("rinphetamin-native-pipelines.log"), 2 << 20)
        .map(|s| anonymizer.clean(&tail_lines_of(&s, MAX_PIPELINES_TAIL)));

    let launcher_raw = read_tail_bytes(&logs_dir.join("launcher.log"), 4 << 20);
    let launcher_excerpt = launcher_raw
        .as_deref()
        .map(|s| anonymizer.clean(&smart_launcher_excerpt(s)));

    let frame_raw = read_tail_bytes(&logs_dir.join("frame-times.log"), 8 << 20);
    let frame_stats = frame_raw
        .as_deref()
        .and_then(parse_frame_times)
        .or_else(|| launcher_raw.as_deref().and_then(parse_launcher_log_frame_stats));
    let frame_excerpt = frame_raw
        .as_deref()
        .map(|s| tail_lines_of(s, MAX_FRAME_LINES));

    let settings_path = config.paths.data_dir.join("7952987A").join("settings.ini");
    let settings_excerpt = read_tail_bytes(&settings_path, 512 << 10)
        .map(|s| anonymizer.clean(&s));

    let crash_candidates = [
        config.paths.data_dir.join("7952987A").join("crashes.log"),
        base.join("data").join("7952987A").join("crashes.log"),
        root.join("data").join("7952987A").join("crashes.log"),
    ];
    let crash_excerpt = crash_candidates
        .iter()
        .find(|p| p.is_file())
        .and_then(|p| read_tail_bytes(p, 1 << 20))
        .map(|s| anonymizer.clean(&tail_lines_of(&s, MAX_CRASH_TAIL)));

    let meshemu_excerpt = read_tail_bytes(
        &root.join("cores").join("pascal").join("meshemu").join("meshemu.log"),
        512 << 10,
    )
    .map(|s| anonymizer.clean(&tail_lines_of(&s, 200)));

    let mut entries: Vec<(&str, Vec<u8>)> = vec![("support-bundle.txt", bundle_text.into_bytes())];
    if let Some(s) = settings_excerpt {
        entries.push(("settings.ini", s.into_bytes()));
    }
    if let Some(s) = native_excerpt {
        entries.push(("native-session.log", s.into_bytes()));
    }
    if let Some(s) = pipelines_excerpt {
        entries.push(("native-pipelines.log", s.into_bytes()));
    }
    if let Some(s) = frame_excerpt {
        entries.push(("frame-times.log", s.into_bytes()));
    }
    if let Some(s) = crash_excerpt {
        entries.push(("crashes.log", s.into_bytes()));
    }
    if let Some(s) = meshemu_excerpt {
        entries.push(("meshemu.log", s.into_bytes()));
    }
    if let Some(s) = launcher_excerpt {
        entries.push(("launcher-session.log", s.into_bytes()));
    }

    let entry_refs: Vec<(&str, &[u8])> = entries.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    let mut zip_bytes = pack_zip(&entry_refs).context("Compressing diagnostic ZIP")?;

    // Guarantee attachment always stays safely below Discord's 10 MiB limit.
    if zip_bytes.len() > MAX_ZIP_BYTES {
        let compact_refs: Vec<(&str, &[u8])> = entries
            .iter()
            .filter(|(name, _)| {
                matches!(*name, "support-bundle.txt" | "settings.ini" | "crashes.log")
            })
            .map(|(n, b)| (*n, b.as_slice()))
            .collect();
        zip_bytes = pack_zip(&compact_refs).context("Compressing compact diagnostic ZIP")?;
    }

    let archive_path = logs_dir.join("rs-studio-legacy-report-latest.zip");
    fs::write(&archive_path, &zip_bytes)
        .with_context(|| format!("Saving {}", archive_path.display()))?;

    let gpu_name = hardware.gpu.as_deref().unwrap_or("Unknown GPU");
    let vram_str = hardware
        .vram_bytes
        .map(|b| format!("{:.1} GB", b as f64 / (1u64 << 30) as f64))
        .unwrap_or_else(|| "?".into());
    let cpu_name = hardware.cpu.name.as_deref().unwrap_or("Unknown CPU");
    let ram_str = hardware
        .ram_bytes
        .map(|b| format!("{:.0} GB", b as f64 / (1u64 << 30) as f64))
        .unwrap_or_else(|| "?".into());
    let perf_field = match &frame_stats {
        Some(f) => format!(
            "Mean **{:.1} FPS** · P50 **{:.1}** · 1% Low **{:.1}** · Hitch>100ms: **{}** ({:.0}s, {} frames)",
            f.mean_fps, f.p50_fps, f.p99_fps, f.hitches_over_100ms, f.duration_s, f.samples
        ),
        None => "Chưa đủ mẫu khung hình (phiên ngắn hoặc crash sớm)".into(),
    };
    let clean_exit = anonymizer.clean(if exit_message.trim().is_empty() {
        if failed {
            "Crash / Thoát bất thường"
        } else {
            "Kết thúc phiên bình thường"
        }
    } else {
        exit_message
    });
    let clean_note = anonymizer.clean(user_note);
    let size_label = if zip_bytes.len() >= 1024 * 1024 {
        format!("{:.2} MB", zip_bytes.len() as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.0} KB", (zip_bytes.len() as f64 / 1024.0).max(1.0))
    };
    let tag = if failed { "crash" } else { "session" };
    let slug = sanitize_slug(gpu_name);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let filename = format!(
        "rs-studio-legacy-v{}-{}-{}-{}.zip",
        env!("CARGO_PKG_VERSION"),
        tag,
        if slug.is_empty() { "gpu" } else { &slug },
        ts % 100_000
    );

    let mut fields = vec![
        serde_json::json!({
            "name": "Build & Engine",
            "value": format!("`v{}` (`{}`) · **{}** · `{}`", env!("CARGO_PKG_VERSION"), build_id, engine, config.launch.resolution),
            "inline": false
        }),
        serde_json::json!({
            "name": "GPU / VRAM",
            "value": format!("{} ({})", clip_embed(gpu_name, 120), vram_str),
            "inline": true
        }),
        serde_json::json!({
            "name": "CPU / RAM",
            "value": format!("{} ({}T) · {}", clip_embed(cpu_name, 90), hardware.cpu.logical_cores, ram_str),
            "inline": true
        }),
        serde_json::json!({
            "name": "Hiệu năng (FPS thực)",
            "value": perf_field,
            "inline": false
        }),
        serde_json::json!({
            "name": if failed { "Lỗi / Nguyên nhân thoát" } else { "Trạng thái phiên" },
            "value": clip_embed(&clean_exit, 900),
            "inline": false
        }),
    ];
    let exp_label = match experience.trim() {
        "smooth" => Some("🟢 Rất mượt (Smooth)".to_owned()),
        "okay" => Some("🔵 Ổn định (Playable)".to_owned()),
        "stutter" => Some("🟠 Hơi giật / Lag (Lag / Stutter)".to_owned()),
        "crash" => Some("🔴 Lỗi / Văng game (Bug / Crash)".to_owned()),
        other if !other.is_empty() => Some(clip_embed(&anonymizer.clean(other), 120)),
        _ => None,
    };
    if let Some(exp) = exp_label {
        fields.push(serde_json::json!({
            "name": "Trải nghiệm người chơi",
            "value": exp,
            "inline": false
        }));
    }
    if !clean_note.trim().is_empty() {
        fields.push(serde_json::json!({
            "name": "Ghi chú người chơi",
            "value": clip_embed(&clean_note, 500),
            "inline": false
        }));
    }
    fields.push(serde_json::json!({
        "name": "Tệp đính kèm",
        "value": format!("`{filename}` ({size_label}) · Đã ẩn danh `<USER>`"),
        "inline": false
    }));

    let payload = serde_json::json!({
        "username": "R&S Studio Legacy Telemetry",
        "embeds": [{
            "title": if failed {
                format!("CRASH REPORT · R&S Studio Legacy v{}", env!("CARGO_PKG_VERSION"))
            } else {
                format!("SESSION REPORT · R&S Studio Legacy v{}", env!("CARGO_PKG_VERSION"))
            },
            "color": if failed { 0xEF4444u32 } else { 0x22C55Eu32 },
            "fields": fields,
            "footer": { "text": format!("OS: {} · Telemetry: {}", hardware.os, config.launch.perf_telemetry) }
        }]
    });
    let payload_json =
        serde_json::to_string(&payload).context("Encoding Discord webhook payload")?;
    let summary_line = format!("{filename} ({size_label})");

    Ok((
        zip_bytes,
        archive_path,
        EmbedMeta {
            filename,
            payload_json,
            summary_line,
        },
    ))
}

/// Builds a standards-compliant RFC 7578 `multipart/form-data` payload for Discord Webhooks
/// (`payload_json` + `files[0]` `.zip` attachment).
pub fn build_discord_multipart(
    payload_json: &str,
    filename: &str,
    zip_bytes: &[u8],
    boundary: &str,
) -> Vec<u8> {
    let mut body = Vec::with_capacity(payload_json.len() + zip_bytes.len() + 512);
    let _ = write!(
        body,
        "--{boundary}\r\nContent-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json; charset=utf-8\r\n\r\n{payload_json}\r\n"
    );
    let _ = write!(
        body,
        "--{boundary}\r\nContent-Disposition: form-data; name=\"files[0]\"; filename=\"{filename}\"\r\nContent-Type: application/zip\r\n\r\n"
    );
    body.extend_from_slice(zip_bytes);
    let _ = write!(body, "\r\n--{boundary}--\r\n");
    body
}

/// Packages anonymized session logs into `logs\rs-studio-legacy-report-latest.zip` and uploads
/// them to the configured developer webhook. Never exposes the webhook URL in errors or logs.
pub fn send_report(
    base: &Path,
    config: &Config,
    hardware: &Hardware,
    env: &[(String, String)],
    build_id: &str,
    failed: bool,
    exit_message: &str,
    experience: &str,
    user_note: &str,
) -> Result<SendReportResult> {
    let (zip_bytes, archive_path, meta) = build_diagnostic_zip(
        base,
        config,
        hardware,
        env,
        build_id,
        failed,
        exit_message,
        experience,
        user_note,
    )?;
    let size_bytes = zip_bytes.len() as u64;
    let Some(endpoint) = configured_endpoint() else {
        return Ok(SendReportResult {
            sent: false,
            archive_path,
            size_bytes,
            summary_line: meta.summary_line,
            status_code: None,
            error: Some(
                "Log upload endpoint is not configured in this dev build; saved ZIP locally."
                    .into(),
            ),
        });
    };

    let boundary = format!(
        "----RSStudioLegacyBoundary{:016x}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0x5253_5354_5544_494Fu64, |d| d.as_nanos() as u64)
    );
    let body = build_discord_multipart(&meta.payload_json, &meta.filename, &zip_bytes, &boundary);
    let content_type = format!("multipart/form-data; boundary={boundary}");

    let client = reqwest::blocking::Client::builder()
        .timeout(UPLOAD_TIMEOUT)
        .user_agent(format!(
            "RS-Studio-Legacy-Launcher/{}",
            env!("CARGO_PKG_VERSION")
        ))
        .build()
        .context("Building HTTP client")?;

    let response = client
        .post(&endpoint)
        .header(reqwest::header::CONTENT_TYPE, content_type)
        .body(body)
        .send();

    match response {
        Ok(resp) => {
            let status = resp.status().as_u16();
            if resp.status().is_success() {
                Ok(SendReportResult {
                    sent: true,
                    archive_path,
                    size_bytes,
                    summary_line: meta.summary_line,
                    status_code: Some(status),
                    error: None,
                })
            } else {
                let err_msg = match status {
                    429 => {
                        "Server is busy (rate limit). Please try again in a few seconds.".into()
                    }
                    413 => {
                        "Log archive exceeded size limit. Please share the saved .zip file manually."
                            .into()
                    }
                    _ => format!(
                        "Could not send automatically (HTTP {status}). The .zip archive was saved in your logs folder."
                    ),
                };
                Ok(SendReportResult {
                    sent: false,
                    archive_path,
                    size_bytes,
                    summary_line: meta.summary_line,
                    status_code: Some(status),
                    error: Some(err_msg),
                })
            }
        }
        Err(_) => Ok(SendReportResult {
            sent: false,
            archive_path,
            size_bytes,
            summary_line: meta.summary_line,
            status_code: None,
            error: Some(
                "No internet connection or upload timed out. The .zip archive was saved in your logs folder."
                    .into(),
            ),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xor_endpoint_round_trips_and_rejects_non_https() {
        let url = "https://discord.com/api/webhooks/123456/abcdef";
        let enc: Vec<u8> = url
            .bytes()
            .enumerate()
            .map(|(i, b)| b ^ TELEMETRY_MASK[i % TELEMETRY_MASK.len()])
            .collect();
        assert_ne!(enc, url.as_bytes());
        assert_eq!(decode_bytes(&enc, &TELEMETRY_MASK).as_deref(), Some(url));
        assert_eq!(decode_bytes(&[], &TELEMETRY_MASK), None);
        let http_enc: Vec<u8> = b"http://insecure"
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ TELEMETRY_MASK[i % TELEMETRY_MASK.len()])
            .collect();
        assert_eq!(decode_bytes(&http_enc, &TELEMETRY_MASK), None);
    }

    #[test]
    fn frame_times_parser_computes_mean_median_p99_and_hitches() {
        let mut line = String::from("1798375139024");
        for i in 0..100 {
            let us = if i >= 98 {
                125_000
            } else if i >= 95 {
                40_000
            } else {
                20_000
            };
            line.push_str(&format!(" {us}"));
        }
        let stats = parse_frame_times(&line).unwrap();
        assert_eq!(stats.samples, 100);
        assert_eq!(stats.hitches_over_100ms, 2);
        assert!((stats.p50_fps - 50.0).abs() < 0.2, "{stats:?}");
        assert!((stats.p99_fps - 8.0).abs() < 0.2, "{stats:?}");
        assert!(parse_frame_times("16.0\n16.0\n").is_none());
    }

    #[test]
    fn smart_native_excerpt_preserves_head_key_middle_and_tail() {
        let mut lines = Vec::new();
        for i in 0..4_000 {
            if i == 1_234 {
                lines.push("INFO vodka: long frame 999: 150.0 ms".to_owned());
            } else if i == 1_500 {
                lines.push("ERROR vodka: DXGI_ERROR_DEVICE_HUNG".to_owned());
            } else {
                lines.push(format!("INFO routine line {i}"));
            }
        }
        let excerpt = smart_native_excerpt(&lines.join("\n"));
        assert!(excerpt.contains("routine line 0"));
        assert!(excerpt.contains("long frame 999: 150.0 ms"));
        assert!(excerpt.contains("DXGI_ERROR_DEVICE_HUNG"));
        assert!(excerpt.contains("routine line 3999"));
        assert!(!excerpt.contains("routine line 1235"));
    }

    #[test]
    fn launcher_log_frame_stats_and_smart_excerpt_work_for_legacy_cores() {
        let mut log = String::from(
            "[launcher] Play \u{2022} C:\\old\\rinphetamin-pascal.exe\n\
             [stderr] INFO larp_gpu::host: times between presents over 30 frames: shortest 10.0 ms, median 10.0, 95th percentile 12.0, 99th 15.0, longest 20.0; change from one to the next: median 1.0 ms, 95th percentile 2.0, largest 3.0; total interval 300000 us\n\
             [launcher] Play \u{2022} C:\\new\\rinphetamin-pascal.exe\n\
             [launcher] Legacy Core: R&S Pascal Core\n",
        );
        for i in 0..700 {
            log.push_str(&format!("[stderr] INFO line {i}\n"));
        }
        log.push_str(
            "[stderr] WARN larp_gpu::host: dt_ms=145.2 present_ms=1.0 hitch: frame interval exceeded threshold\n\
             [stderr] INFO larp_gpu::host: times between presents over 60 frames: shortest 28.0 ms, median 33.3, 95th percentile 45.0, 99th 66.6, longest 145.2; change from one to the next: median 2.0 ms, 95th percentile 8.0, largest 50.0; total interval 2000000 us\n\
             [stderr] INFO larp_gpu::host: times between presents over 60 frames: shortest 30.0 ms, median 40.0, 95th percentile 50.0, 99th 100.0, longest 120.0; change from one to the next: median 2.0 ms, 95th percentile 8.0, largest 50.0; total interval 2400000 us\n",
        );
        let stats = parse_launcher_log_frame_stats(&log).unwrap();
        assert_eq!(stats.samples, 120);
        assert_eq!(stats.hitches_over_100ms, 1);
        assert!((stats.duration_s - 4.4).abs() < 0.01, "{stats:?}");
        assert!((stats.mean_fps - (120.0 / 4.4)).abs() < 0.2, "{stats:?}");
        assert!((stats.p50_fps - (1000.0 / 33.3)).abs() < 0.5, "{stats:?}");
        assert!((stats.p99_fps - (1000.0 / 83.3)).abs() < 0.5, "{stats:?}");

        let excerpt = smart_launcher_excerpt(&log);
        assert!(!excerpt.contains("C:\\old\\rinphetamin-pascal.exe"));
        assert!(excerpt.contains("Legacy Core: R&S Pascal Core"));
        assert!(excerpt.contains("skipped "));
        assert!(excerpt.contains("total interval 2400000 us"));
    }

    #[test]
    fn multipart_payload_contains_json_and_zip_attachment() {
        let body = build_discord_multipart(
            r#"{"username":"test"}"#,
            "rs-studio-legacy-v0.9.5-session-gpu-1.zip",
            b"PK\x03\x04dummy",
            "----TESTBOUNDARY",
        );
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("name=\"payload_json\""));
        assert!(text.contains("rs-studio-legacy-v0.9.5-session-gpu-1.zip"));
        assert!(text.contains("Content-Type: application/zip"));
        assert!(text.ends_with("----TESTBOUNDARY--\r\n"));
    }

    #[test]
    #[ignore = "live webhook smoke test when RS_TEST_LIVE_PREVIEW is set"]
    fn live_webhook_upload_smoke_test() {
        let Some(base) = std::env::var_os("RS_TEST_LIVE_PREVIEW").map(PathBuf::from) else {
            return;
        };
        let config = Config::load(&base).unwrap_or_else(|_| Config::initial(&base));
        let hardware = crate::hardware::detect();
        let res = send_report(
            &base,
            &config,
            &hardware,
            &[],
            env!("TEQUILA_BUILD_ID"),
            false,
            "Play finished (live v0.9.5-legacy telemetry verification test)",
            "smooth",
            "Kiểm thử tự động tính năng gửi Logs 1-Click trên bản Legacy / GTX Edition",
        )
        .unwrap();
        println!("LIVE WEBHOOK RESULT: {res:?}");
        assert!(res.sent, "{res:?}");
        assert!(res.size_bytes > 100 && res.size_bytes < MAX_ZIP_BYTES as u64);
    }
}
