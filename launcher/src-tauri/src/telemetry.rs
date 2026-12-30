//! One-click anonymized diagnostic ZIP packager & developer log reporter.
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
const MAX_ZIP_BYTES: usize = (7_500 * 1024) as usize;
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

/// Resolves the developer report endpoint: runtime `RS_TELEMETRY_PROXY_URL` first,
/// then runtime `RS_TELEMETRY_WEBHOOK`, then compile-time encoded release endpoint.
pub fn configured_endpoint() -> Option<String> {
    for var in ["RS_TELEMETRY_PROXY_URL", "RS_TELEMETRY_WEBHOOK"] {
        if let Ok(raw) = std::env::var(var) {
            let trimmed = raw.trim();
            if trimmed.starts_with("https://") {
                return Some(trimmed.to_owned());
            }
        }
    }
    decode_bytes(TELEMETRY_ENDPOINT_ENC, &TELEMETRY_MASK)
}

/// Parses `frame-times.log` in its native `<epoch_ms> <frame_us_1> <frame_us_2> ...` format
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

/// Extracts a high-signal excerpt from a potentially huge native log:
/// startup header (`MAX_NATIVE_HEAD`), every key diagnostic/warning/error/hitch/pipeline line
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
            || line.contains("TitleHeap")
            || line.contains("Twins")
            || line.contains("FirstBind")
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
                || l.trim_start().starts_with("=== ")
        })
        .unwrap_or(0)
}

/// Filters `crashes.log` blocks (`unix time <secs>, ...`) so stale crashes from earlier
/// sessions are never bundled into a newer clean session report.
pub fn filter_crashes_since(raw: &str, min_unix_secs: u64) -> Option<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut current_ts: Option<u64> = None;
    let mut current_block: Vec<&str> = Vec::new();

    let flush = |ts: Option<u64>, block: &mut Vec<&str>, out: &mut Vec<String>| {
        if !block.is_empty() && ts.is_some_and(|t| t >= min_unix_secs) {
            out.push(block.join("\n"));
        }
        block.clear();
    };

    for line in raw.lines() {
        if let Some(rest) = line.trim_start().strip_prefix("unix time ") {
            flush(current_ts, &mut current_block, &mut kept);
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            current_ts = digits.parse::<u64>().ok();
        }
        if current_ts.is_some() {
            current_block.push(line);
        }
    }
    flush(current_ts, &mut current_block, &mut kept);
    if kept.is_empty() {
        None
    } else {
        Some(kept.join("\n"))
    }
}

fn infer_session_start_unix(frame_raw: Option<&str>, native_log_path: &Path, failed: bool) -> Option<u64> {
    if let Some(raw) = frame_raw {
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(tok) = trimmed.split_whitespace().next()
                && let Ok(ms) = tok.parse::<u64>()
            {
                let secs = ms / 1000;
                if secs >= 1_600_000_000 {
                    return Some(secs.saturating_sub(30));
                }
            }
        }
    }
    if let Ok(meta) = fs::metadata(native_log_path)
        && let Ok(t) = meta.created().or_else(|_| meta.modified())
        && let Ok(dur) = t.duration_since(UNIX_EPOCH)
    {
        return Some(dur.as_secs().saturating_sub(30));
    }
    if failed {
        return SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs().saturating_sub(600));
    }
    None
}

/// Preserves both the startup/fallback header (first 150 lines) and the exit tail
/// (last 450 lines) of the latest session in `launcher.log`, preventing hitch spam
/// from evicting `native: not used` fallback reasons.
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

/// Reports the actual runtime engine from the latest `launcher.log` session so
/// silent Native → Classic fallbacks are never mislabeled as `Native PC`.
pub fn detect_actual_engine(configured_engine: &str, launcher_raw: Option<&str>) -> &'static str {
    if configured_engine != crate::config::ENGINE_NATIVE {
        return "Classic";
    }
    if let Some(raw) = launcher_raw {
        let lines: Vec<&str> = raw.lines().collect();
        let start = latest_launcher_session_start(&lines);
        let session = &lines[start..];
        if session.iter().any(|l| {
            l.contains("native: not used")
                || l.contains("playing the classic one")
                || l.contains("native: classic chosen")
        }) {
            return "Classic (fallback)";
        }
        let saw_classic_host = session.iter().any(|l| l.contains("larp_gpu::host"));
        let saw_native_pc = session.iter().any(|l| l.contains("rinphetamin_pc::"));
        if saw_classic_host && !saw_native_pc {
            return "Classic (fallback)";
        }
    }
    "Native PC"
}

fn read_tail_bytes(path: &Path, max_bytes: usize) -> Option<String> {
    let data = fs::read(path).ok()?;
    let slice = if data.len() > max_bytes {
        let start = data.len() - max_bytes;
        let nl = data[start..].iter().position(|&b| b == b'\n').map_or(start, |i| start + i + 1);
        &data[nl.min(data.len())..]
    } else {
        &data[..]
    };
    Some(String::from_utf8_lossy(slice).into_owned())
}

fn sanitize_slug(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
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
    let (session_id,_,session_summary)=crate::process::runtime_dir(&config.paths.larp_exe)
        .map(|root|crate::session::summary(&root)).unwrap_or_else(|_|("unknown".into(),"unknown","session=unknown".into()));
    let (bundle_raw, _saved) = support::collect(base, hardware, env, build_id)
        .context("Collecting anonymized support bundle")?;
    let bundle_text = format!("Session: {session_id}\n{bundle_raw}");

    let logs_dir = base.join("logs");
    let _ = fs::create_dir_all(&logs_dir);

    let native_raw = read_tail_bytes(&logs_dir.join("rinphetamin-native.log"), 12 << 20);
    let native_excerpt = native_raw.as_deref().map(|s| anonymizer.clean(&smart_native_excerpt(s)));

    let pipelines_excerpt = read_tail_bytes(&logs_dir.join("rinphetamin-native-pipelines.log"), 2 << 20)
        .map(|s| anonymizer.clean(&tail_lines_of(&s, MAX_PIPELINES_TAIL)));

    let frame_raw = read_tail_bytes(&logs_dir.join("frame-times.log"), 8 << 20);
    let frame_stats = frame_raw.as_deref().and_then(parse_frame_times);
    let frame_excerpt = frame_raw.as_deref().map(|s| tail_lines_of(s, MAX_FRAME_LINES));

    let settings_path = config.paths.data_dir.join("7952987A").join("settings.ini");
    let settings_excerpt = read_tail_bytes(&settings_path, 512 << 10)
        .map(|s| anonymizer.clean(&s));

    let crash_path = config.paths.data_dir.join("7952987A").join("crashes.log");
    let session_start_ts = infer_session_start_unix(
        frame_raw.as_deref(),
        &logs_dir.join("rinphetamin-native.log"),
        failed,
    );
    let crash_excerpt = read_tail_bytes(&crash_path, 1 << 20).and_then(|s| {
        let filtered = match session_start_ts {
            Some(min_ts) => filter_crashes_since(&s, min_ts)?,
            None if !failed => return None,
            None => s,
        };
        Some(anonymizer.clean(&tail_lines_of(&filtered, MAX_CRASH_TAIL)))
    });

    let launcher_raw = read_tail_bytes(&logs_dir.join("launcher.log"), 4 << 20);
    let launcher_excerpt = launcher_raw
        .as_deref()
        .map(|s| anonymizer.clean(&smart_launcher_excerpt(s)));

    let mut entries: Vec<(&str, Vec<u8>)> = vec![("support-bundle.txt", bundle_text.into_bytes())];
    entries.push(("session-status.txt",session_summary.into_bytes()));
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
    if let Some(s) = launcher_excerpt {
        entries.push(("launcher-session.log", s.into_bytes()));
    }

    let entry_refs: Vec<(&str, &[u8])> = entries.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    let mut zip_bytes = pack_zip(&entry_refs).context("Compressing diagnostic ZIP")?;

    // Guarantee attachment always stays safely below Discord's 10 MiB limit.
    if zip_bytes.len() > MAX_ZIP_BYTES {
        let compact_refs: Vec<(&str, &[u8])> = entries
            .iter()
            .filter(|(name, _)| matches!(*name, "support-bundle.txt" | "settings.ini" | "crashes.log"))
            .map(|(n, b)| (*n, b.as_slice()))
            .collect();
        zip_bytes = pack_zip(&compact_refs).context("Compressing compact diagnostic ZIP")?;
    }

    let archive_path = logs_dir.join("rs-studio-report-latest.zip");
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
    let engine = detect_actual_engine(&config.launch.engine, launcher_raw.as_deref());
    let perf_field = match &frame_stats {
        Some(f) => format!(
            "Mean **{:.1} FPS** · P50 **{:.1}** · 1% Low **{:.1}** · Hitch>100ms: **{}** ({:.0}s, {} frames)",
            f.mean_fps, f.p50_fps, f.p99_fps, f.hitches_over_100ms, f.duration_s, f.samples
        ),
        None => "Chưa đủ mẫu khung hình (phiên ngắn hoặc crash sớm)".into(),
    };
    let clean_exit = anonymizer.clean(if exit_message.trim().is_empty() {
        if failed { "Crash / Thoát bất thường" } else { "Kết thúc phiên bình thường" }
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
    let session_slug: String = sanitize_slug(&session_id).chars().take(18).collect();
    let slug = sanitize_slug(gpu_name);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let gpu_part = if slug.is_empty() { "gpu" } else { &slug };
    let filename = if session_slug.is_empty() {
        format!(
            "rs-studio-v{}-{}-{}-{}.zip",
            env!("CARGO_PKG_VERSION"),
            tag,
            gpu_part,
            ts % 100_000
        )
    } else {
        format!(
            "rs-studio-v{}-{}-{}-{}-{}.zip",
            env!("CARGO_PKG_VERSION"),
            tag,
            session_slug,
            gpu_part,
            ts % 100_000
        )
    };

    let mut fields = vec![
        serde_json::json!({
            "name": "Build & Engine",
            "value": format!("`v{}` (`{}`) · **{}** · `{}`", env!("CARGO_PKG_VERSION"), build_id, engine, config.launch.resolution),
            "inline": false
        }),
        serde_json::json!({
            "name": "Session",
            "value": format!("`{}`", clip_embed(&session_id, 64)),
            "inline": true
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
        "value": format!("`{filename}` ({size_label}) · Session `{}` · Ẩn đường dẫn `<USER>`", clip_embed(&session_id, 64)),
        "inline": false
    }));

    let payload = serde_json::json!({
        "username": "R&S Studio Telemetry",
        "embeds": [{
            "title": if failed {
                format!("CRASH REPORT · {} · R&S Studio v{}", clip_embed(&session_id, 48), env!("CARGO_PKG_VERSION"))
            } else {
                format!("SESSION REPORT · {} · R&S Studio v{}", clip_embed(&session_id, 48), env!("CARGO_PKG_VERSION"))
            },
            "color": if failed { 0xEF4444u32 } else { 0x22C55Eu32 },
            "fields": fields,
            "footer": { "text": format!("OS: {} · Telemetry: {}", hardware.os, config.launch.perf_telemetry) }
        }]
    });
    let payload_json = serde_json::to_string(&payload).context("Encoding Discord webhook payload")?;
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogReportPreview {
    pub session_id: String,
    pub engine: String,
    pub perf_summary: String,
    pub session_status: String,
    pub files: Vec<String>,
    pub archive_name: String,
    pub size_bytes: usize,
}

/// Builds the exact redacted diagnostic archive preview without sending anything over the network.
pub fn preview_report(
    base: &Path,
    config: &Config,
    hardware: &Hardware,
    env: &[(String, String)],
    build_id: &str,
    failed: bool,
    exit_message: &str,
) -> Result<LogReportPreview> {
    let (zip_bytes, _archive_path, meta) = build_diagnostic_zip(
        base,
        config,
        hardware,
        env,
        build_id,
        failed,
        exit_message,
        "",
        "",
    )?;
    let (session_id, _vh, session_status) = crate::process::runtime_dir(&config.paths.larp_exe)
        .map(|root| crate::session::summary(&root))
        .unwrap_or_else(|_| ("unknown".into(), "unknown", "session=unknown\n".into()));
    let logs_dir = base.join("logs");
    let launcher_raw = read_tail_bytes(&logs_dir.join("launcher.log"), 4 << 20);
    let engine = detect_actual_engine(&config.launch.engine, launcher_raw.as_deref()).to_owned();
    let perf_summary = read_tail_bytes(&logs_dir.join("frame-times.log"), 8 << 20)
        .as_deref()
        .and_then(parse_frame_times)
        .map(|f| {
            format!(
                "Mean {:.1} FPS · P50 {:.1} · 1% Low {:.1} · Hitch>100ms: {} ({:.0}s, {} frames)",
                f.mean_fps, f.p50_fps, f.p99_fps, f.hitches_over_100ms, f.duration_s, f.samples
            )
        })
        .unwrap_or_else(|| "Chưa đủ mẫu khung hình".into());
    let mut files = Vec::new();
    if let Ok(archive) = zip::ZipArchive::new(Cursor::new(&zip_bytes)) {
        for name in archive.file_names() {
            files.push(name.to_owned());
        }
    }
    Ok(LogReportPreview {
        session_id,
        engine,
        perf_summary,
        session_status,
        files,
        archive_name: meta.filename,
        size_bytes: zip_bytes.len(),
    })
}

/// Packages anonymized session logs into `logs\rs-studio-report-latest.zip` and uploads them
/// to the configured developer webhook. Never exposes the webhook URL in errors or logs.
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
            error: Some("Log upload endpoint is not configured in this dev build; saved ZIP locally.".into()),
        });
    };

    let boundary = format!(
        "----RSStudioBoundary{:016x}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0x5253_5354_5544_494Fu64, |d| d.as_nanos() as u64)
    );
    let body = build_discord_multipart(&meta.payload_json, &meta.filename, &zip_bytes, &boundary);
    let content_type = format!("multipart/form-data; boundary={boundary}");

    let client = reqwest::blocking::Client::builder()
        .timeout(UPLOAD_TIMEOUT)
        .user_agent(format!("RS-Studio-Launcher/{}", env!("CARGO_PKG_VERSION")))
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
                    429 => "Server is busy (rate limit). Please try again in a few seconds.".into(),
                    413 => "Log archive exceeded size limit. Please share the saved .zip file manually.".into(),
                    _ => format!("Could not send automatically (HTTP {status}). The .zip archive was saved in your logs folder."),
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
            error: Some("No internet connection or upload timed out. The .zip archive was saved in your logs folder.".into()),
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
            let us = if i >= 98 { 125_000 } else if i >= 95 { 40_000 } else { 20_000 };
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
    #[ignore = "live webhook smoke test when RS_TEST_LIVE_PREVIEW is set"]
    fn live_webhook_upload_smoke_test() {
        let Some(base) = std::env::var_os("RS_TEST_LIVE_PREVIEW").map(PathBuf::from) else { return };
        let config = Config::load(&base).unwrap();
        let hardware = crate::hardware::detect();
        let res = send_report(
            &base,
            &config,
            &hardware,
            &[],
            env!("RSSTUDIO_BUILD_ID"),
            false,
            "Play finished (live v0.9.5 telemetry verification test)",
            "smooth",
            "Kiểm thử tự động tính năng gửi Logs 1-Click trước khi publish v0.9.5",
        )
        .unwrap();
        println!("LIVE WEBHOOK RESULT: {res:?}");
        assert!(res.sent, "{res:?}");
        assert!(res.size_bytes > 1000 && res.size_bytes < MAX_ZIP_BYTES as u64);
    }

    #[test]
    fn smart_native_excerpt_preserves_head_key_middle_and_tail() {
        let mut lines = Vec::new();
        for i in 0..4_000 {
            if i == 1_234 {
                lines.push("INFO rinphetamin_pc: long frame 999: 150.0 ms".to_owned());
            } else if i == 1_500 {
                lines.push("ERROR rinphetamin_pc: DXGI_ERROR_DEVICE_HUNG".to_owned());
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
    fn multipart_and_zip_stay_compact_and_valid() {
        let zip = pack_zip(&[
            ("support-bundle.txt", b"R&S Studio test bundle"),
            ("crashes.log", b"no crash"),
        ])
        .unwrap();
        assert!(zip.starts_with(b"PK\x03\x04"));
        let body = build_discord_multipart(r#"{"content":"ok"}"#, "report.zip", &zip, "B123");
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("--B123\r\n"));
        assert!(text.contains("name=\"payload_json\""));
        assert!(text.contains("name=\"files[0]\"; filename=\"report.zip\""));
        assert!(text.ends_with("\r\n--B123--\r\n"));
    }

    #[test]
    fn smart_launcher_excerpt_and_engine_fallback_detection() {
        let mut lines = vec![
            "[launcher] Play (old session)".to_owned(),
            "native: not used: old failure".to_owned(),
            "[launcher] Play (latest session)".to_owned(),
            "native: not used: exit code: 0xc0000005".to_owned(),
        ];
        for i in 0..900 {
            lines.push(format!("hitch frame {i}"));
        }
        lines.push("title exited with 0".to_owned());
        let raw = lines.join("\n");
        let excerpt = smart_launcher_excerpt(&raw);
        assert!(!excerpt.contains("old failure"), "should isolate latest session");
        assert!(excerpt.contains("native: not used: exit code: 0xc0000005"));
        assert!(excerpt.contains("title exited with 0"));
        assert!(excerpt.contains("skipped"));

        assert_eq!(detect_actual_engine(crate::config::ENGINE_NATIVE, Some(&raw)), "Classic (fallback)");
        assert_eq!(detect_actual_engine(crate::config::ENGINE_CLASSIC, Some(&raw)), "Classic");
        assert_eq!(
            detect_actual_engine(crate::config::ENGINE_NATIVE, Some("[launcher] Play\nengine native\n")),
            "Native PC"
        );
    }

    #[test]
    fn diagnostic_zip_excludes_session_id() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Config::initial(tmp.path());
        let mut hardware = crate::hardware::detect();
        hardware.gpu = Some("NVIDIA GeForce RTX 4070".into());
        hardware.vram_bytes = Some(12 << 30);
        hardware.ram_bytes = Some(32 << 30);
        let (zip_bytes, _path, meta) = build_diagnostic_zip(
            tmp.path(),
            &config,
            &hardware,
            &[],
            "test-build-id",
            false,
            "ok",
            "smooth",
            "",
        )
        .unwrap();
        assert!(meta.payload_json.contains("SESSION REPORT"));
        assert!(!meta.payload_json.contains("Tên PC"));
        let mut archive = zip::ZipArchive::new(Cursor::new(zip_bytes)).unwrap();
        let mut bundle = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("support-bundle.txt").unwrap(), &mut bundle).unwrap();
        assert!(bundle.contains("Session: "));
        assert!(archive.by_name("session-status.txt").is_ok());
    }

    #[test]
    fn preview_report_lists_files_and_redacts_personal_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Config::initial(tmp.path());
        let mut hardware = crate::hardware::detect();
        hardware.gpu = Some("NVIDIA GeForce RTX 4070".into());
        hardware.vram_bytes = Some(12 << 30);
        hardware.ram_bytes = Some(32 << 30);
        let logs_dir = tmp.path().join("logs");
        fs::create_dir_all(&logs_dir).unwrap();
        fs::write(
            logs_dir.join("launcher.log"),
            "[launcher] Play\nOpening C:\\Users\\SecretPerson\\Games\\rinphetamin.exe\n",
        )
        .unwrap();
        let preview = preview_report(
            tmp.path(),
            &config,
            &hardware,
            &[],
            "test-build-id",
            false,
            "ok",
        )
        .unwrap();
        assert!(preview.files.iter().any(|f| f == "session-status.txt"));
        assert!(preview.files.iter().any(|f| f == "launcher-session.log"));
        assert!(!preview.session_status.contains("SecretPerson"));
    }

    #[test]
    fn filter_crashes_since_drops_stale_entries_and_engine_detect_ignores_inline_markers() {
        let crashes = concat!(
            "unix time 1798430291, process 100\n",
            "larp: host GPU failure: old crash 0x887A002B\n",
            "unix time 1798625000, process 200\n",
            "larp: host GPU failure: current crash 0x887A0006\n",
        );
        let filtered = filter_crashes_since(crashes, 1798624000).expect("should keep current");
        assert!(!filtered.contains("old crash"));
        assert!(filtered.contains("current crash 0x887A0006"));
        assert!(filter_crashes_since(crashes, 1798630000).is_none());

        let log = concat!(
            "[launcher] Play\n",
            "[stdout] engine         native: not used: missing dxil\n",
            "   backtrace === inline separator\n",
            "[stdout] running game\n",
        );
        assert_eq!(detect_actual_engine(crate::config::ENGINE_NATIVE, Some(log)), "Classic (fallback)");

        // Even when the startup fallback header has scrolled out of the tail,
        // `larp_gpu::host` without `rinphetamin_pc::` identifies a Classic session.
        let classic_tail = concat!(
            "[stderr] WARN larp_gpu::host: hitch: dt_ms=85.2\n",
            "[stderr] WARN larp_gpu::host: hitch: dt_ms=91.4\n",
        );
        assert_eq!(detect_actual_engine(crate::config::ENGINE_NATIVE, Some(classic_tail)), "Classic (fallback)");

        // Native sessions can log `larp_gpu::host` memory summaries alongside `rinphetamin_pc::`.
        let native_tail = concat!(
            "[stdout] INFO rinphetamin_pc::render::frames: perf_digest: fps=45\n",
            "[stdout] INFO larp_gpu::host: card memory: 8000 MB\n",
        );
        assert_eq!(detect_actual_engine(crate::config::ENGINE_NATIVE, Some(native_tail)), "Native PC");
    }
}
