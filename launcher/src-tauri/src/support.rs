//! Support bundle: one anonymized text report a tester can paste when asking
//! for help (version, hardware, launcher settings, `LARP_*` values and the end
//! last game session: its key lines, each warning and error once with a count,
//! and the end of the log without the periodic counters). The user folder and name become `<USER>`, other
//! personal paths are cut down to their file name, and anything that looks
//! like a token, webhook or password is replaced by `<REDACTED>`.

use std::{fmt::Write as _, fs, path::Path};

use anyhow::{Context, Result};

use crate::{config::Config, hardware::Hardware, native};

pub const LOG_TAIL_LINES: usize = 300;
/// How much of the end of `launcher.log` is read (it holds many sessions).
const LOG_READ_BYTES: usize = 24 << 20;
/// A line whose shape repeats this often in the session is a periodic counter:
/// it is left out of the tail (its count is in the summary).
const PERIODIC: usize = 10;
/// The most distinct warnings and errors listed.
const MOST_WARNINGS: usize = 80;
/// The most key lines (settings changes and the like) listed.
const MOST_KEY_LINES: usize = 120;
/// The most lines at the end of each native log, and of the list of what its pack lacks.
/// (`launcher.log` has the last native game's lines too.)
const NATIVE_TAIL_LINES: usize = 100;
/// The most native logs, newest first.
const MOST_NATIVE_LOGS: usize = 4;
/// Lines longer than this are cut in the summary.
const LINE_CUT: usize = 400;
/// Card timing summary lines can exceed LINE_CUT when listing many GPU passes.
const PERF_LINE_CUT: usize = 4096;
const SESSION_START: &str = "[launcher] Play \u{2022} ";
const KEY_MARKERS: &[&str] = &[
    "[launcher] ",
    "rsstudio build version",
    "rinphetamin build version",
    "options set:",
    "host device: selected hardware adapter",
    "settings       menu:",
    "thread policy:",
    "HDR mode:",
    "DLSS: NGX core",
    "frame generation by",
    "neural rendering:",
    "raw shadows:",
    "sun shadows:",
    "RT Ultra:",
    "sharpening:",
    "perf: groupshared",
    "barriers with ",
    "fps with generated ones",
    "the card's time per frame over ",
    "long frame ",
    "the game stands still:",
    "the driver took ",
    "panicked",
    "crash",
    "device removed",
    "exit code",
    "mods:",
    "mod loaded",
    "mod failed",
    "mod left to",
    // The native version's.
    "this version:",
    "the PC: ",
    "PC renderer: the card:",
    "PC renderer: structures",
    "recording threads:",
    "threads: the processors",
    "upscaler: ",
    "frame generation: ",
    "HDR: ",
    "Reflex: low latency",
    "settings: ",
    "the game begins",
];
const REDACTED: &str = "<REDACTED>";
const SECRET_WORDS: &[&str] = &[
    "token", "secret", "password", "passwd", "pwd", "webhook", "apikey", "api_key", "auth",
    "cookie", "session", "bearer", "private",
];

/// Replaces the user's identity and secrets in `text`.
pub struct Anonymizer {
    /// Lower-cased prefixes that are replaced by `<USER>` (user profile path).
    profiles: Vec<String>,
    /// Lower-cased user names, replaced by `<USER>` as whole words.
    names: Vec<String>,
}

impl Anonymizer {
    pub fn from_env() -> Self {
        let var = |key| std::env::var(key).ok().filter(|v| !v.trim().is_empty());
        let profile = var("USERPROFILE").or_else(|| var("HOME"));
        let name = var("USERNAME").or_else(|| var("USER")).or_else(|| {
            profile
                .as_deref()
                .and_then(|p| Path::new(p).file_name())
                .map(|n| n.to_string_lossy().into_owned())
        });
        Self::new(profile.as_deref(), name.as_deref())
    }

    pub fn new(profile: Option<&str>, name: Option<&str>) -> Self {
        let mut profiles = Vec::new();
        if let Some(profile) = profile {
            let back = profile.trim_end_matches(['\\', '/']).replace('/', "\\");
            if back.len() > 3 {
                profiles.push(back.to_lowercase());
                profiles.push(back.replace('\\', "/").to_lowercase());
                profiles.push(back.replace('\\', "\\\\").to_lowercase());
            }
        }
        let names = name
            .map(str::trim)
            .filter(|n| n.chars().count() >= 2)
            .map(|n| vec![n.to_lowercase()])
            .unwrap_or_default();
        Self { profiles, names }
    }

    pub fn clean(&self, text: &str) -> String {
        text.lines()
            .map(|line| self.clean_line(line))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn clean_line(&self, line: &str) -> String {
        let mut out = line.to_owned();
        for prefix in &self.profiles {
            out = replace_ci(&out, prefix, "<USER>");
        }
        for name in &self.names {
            out = replace_user_in_paths(&out, name);
        }
        redact_secrets(&out)
    }
}

/// ASCII case-insensitive replacement (paths and user names on Windows).
fn replace_ci(text: &str, needle: &str, with: &str) -> String {
    if needle.is_empty() {
        return text.to_owned();
    }
    let lower = text.to_lowercase();
    if lower.len() != text.len() {
        // Non-ASCII case folding changed byte offsets: fall back to exact case.
        return text.replace(needle, with);
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (at, _) in lower.match_indices(needle) {
        if at < last {
            continue;
        }
        out.push_str(&text[last..at]);
        out.push_str(with);
        last = at + needle.len();
    }
    out.push_str(&text[last..]);
    out
}

/// Replaces `needle` with `<USER>` ONLY when it appears as a username directory
/// segment right after `\Users\`, `/Users/`, `\\Users\\`, `\home\`, `/home/`, or `\\home\\`.
/// Standalone prose words (for example username `"PC"` in `"PC renderer:"`) are left untouched.
fn replace_user_in_paths(text: &str, needle: &str) -> String {
    const PREFIXES: &[&str] = &[
        r"\\users\\",
        r"\users\",
        "/users/",
        r"\\home\\",
        r"\home\",
        "/home/",
    ];
    let lower = text.to_lowercase();
    if needle.is_empty() || lower.len() != text.len() {
        return text.to_owned();
    }
    let bytes = lower.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let mut matched = None;
        for prefix in PREFIXES {
            if lower[i..].starts_with(prefix) {
                let name_start = i + prefix.len();
                let name_end = name_start + needle.len();
                if name_end <= text.len() && &lower[name_start..name_end] == needle {
                    let after_ok = name_end == bytes.len()
                        || matches!(
                            bytes[name_end],
                            b'\\' | b'/' | b'"' | b'\'' | b' ' | b'\t' | b')' | b']' | b'}' | b',' | b';' | b':'
                        );
                    if after_ok {
                        matched = Some((prefix.len(), name_end));
                        break;
                    }
                }
            }
        }
        if let Some((plen, name_end)) = matched {
            out.push_str(&text[i..i + plen]);
            out.push_str("<USER>");
            i = name_end;
        } else {
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn looks_secret(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    SECRET_WORDS.iter().any(|word| key.contains(word))
}

/// Redacts webhook URLs, `Bearer` values and `key=value` / `"key": "value"`
/// pairs whose key names a secret.
fn redact_secrets(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    if ["/api/webhooks/", "/webhooks/", "hooks.slack.com"]
        .iter()
        .any(|m| lower.contains(m))
    {
        return format!("{REDACTED} (line with a webhook URL removed)");
    }
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(pos) = rest.find(['=', ':']) {
        let (head, tail) = rest.split_at(pos);
        let sep = &tail[..1];
        let after = &tail[1..];
        let key = head
            .trim_end_matches(['"', '\''])
            .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            .next()
            .unwrap_or("");
        out.push_str(head);
        out.push_str(sep);
        // `C:\...` drive letters and `https://` are not key/value pairs.
        let is_pair = !key.is_empty() && !after.starts_with("//") && !after.starts_with('\\');
        if is_pair && looks_secret(key.trim_matches('"')) {
            let trimmed = after.trim_start();
            let skipped = after.len() - trimmed.len();
            let value_len = if let Some(inner) = trimmed.strip_prefix('"') {
                inner.find('"').map_or(trimmed.len(), |end| end + 2)
            } else {
                // `Authorization: Bearer <token>` hides the scheme and the token.
                let scheme = if trimmed.to_ascii_lowercase().starts_with("bearer ") {
                    "bearer ".len()
                } else {
                    0
                };
                scheme
                    + trimmed[scheme..]
                            .find(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == '}')
                        .unwrap_or(trimmed.len() - scheme)
            };
            if value_len > 0 {
                out.push_str(&after[..skipped]);
                out.push_str(REDACTED);
                rest = &trimmed[value_len..];
                continue;
            }
        }
        rest = after;
    }
    out.push_str(rest);
    redact_bearer(&out)
}

fn redact_bearer(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    match lower.find("bearer ") {
        Some(at) => {
            let start = at + "bearer ".len();
            let end = line[start..]
                .find(char::is_whitespace)
                .map_or(line.len(), |e| start + e);
            format!("{}{REDACTED}{}", &line[..start], &line[end..])
        }
        None => line.to_owned(),
    }
}

fn read_end(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    // Only the end matters; logs can grow large over many sessions.
    let start = bytes.len().saturating_sub(LOG_READ_BYTES);
    let text = String::from_utf8_lossy(&bytes[start..]);
    // Start on a whole line.
    let text = match (start > 0, text.find('\n')) {
        (true, Some(at)) => &text[at + 1..],
        _ => &text[..],
    };
    Some(text.to_owned())
}

/// The last game session in `log`: from its last `Play` line, or all of it.
pub fn last_session(log: &str) -> &str {
    match log.rfind(SESSION_START) {
        Some(at) => &log[log[..at].rfind('\n').map_or(0, |n| n + 1)..],
        None => log,
    }
}

/// A line without its stream and time prefix (`[stderr] 2026-...Z  `).
fn body(line: &str) -> &str {
    let rest = line.strip_prefix("[stderr] ").or_else(|| line.strip_prefix("[stdout] ")).unwrap_or(line);
    match rest.split_once(' ') {
        Some((stamp, after)) if stamp.len() >= 20 && stamp.ends_with('Z') && stamp.as_bytes()[0].is_ascii_digit() => {
            after.trim_start()
        }
        _ => rest,
    }
}

/// The shape of a line: its body with every run of digits as `#`.
fn shape(line: &str) -> String {
    let mut out = String::with_capacity(120);
    let mut digits = false;
    for c in body(line).chars().take(160) {
        if c.is_ascii_digit() {
            if !digits {
                out.push('#');
            }
            digits = true;
        } else {
            out.push(c);
            digits = false;
        }
    }
    out
}

fn level(line: &str) -> Option<&'static str> {
    let b = body(line);
    if b.starts_with("ERROR ") {
        Some("ERROR")
    } else if b.starts_with("WARN ") {
        Some("WARN")
    } else {
        None
    }
}

fn cut(line: &str) -> String {
    let limit = if line.contains("the card's time per frame over ") || line.contains("(LARP_CARD_TIMES)") {
        PERF_LINE_CUT
    } else {
        LINE_CUT
    };
    if line.chars().count() <= limit {
        return line.to_owned();
    }
    let mut out: String = line.chars().take(limit).collect();
    out.push_str(" [...]");
    out
}

/// What the bundle tells of the last session.
pub struct LogDigest {
    pub key_lines: Vec<String>,
    /// Each distinct warning or error: its count and its first line.
    pub warnings: Vec<(usize, String)>,
    pub warning_kinds: usize,
    pub lines: usize,
    pub periodic_left_out: usize,
    pub tail: String,
}

pub fn digest(log: &str, tail_lines: usize) -> LogDigest {
    use std::collections::HashMap;
    let session = last_session(log);
    let lines: Vec<&str> = session.lines().collect();
    let mut shapes: HashMap<String, usize> = HashMap::new();
    for line in &lines {
        *shapes.entry(shape(line)).or_default() += 1;
    }
    let mut key_lines = Vec::new();
    let mut seen_key: HashMap<String, ()> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut first: HashMap<String, (usize, String)> = HashMap::new();
    for line in &lines {
        let lower = line.to_ascii_lowercase();
        let key = KEY_MARKERS.iter().any(|m| lower.contains(&m.to_ascii_lowercase()));
        if let Some(level) = level(line) {
            let k = shape(line);
            match first.get_mut(&k) {
                Some(entry) => entry.0 += 1,
                None => {
                    let _ = level;
                    first.insert(k.clone(), (1, cut(line)));
                    order.push(k);
                }
            }
        } else if key && key_lines.len() < MOST_KEY_LINES && seen_key.insert(shape(line), ()).is_none()
            || key && line.contains("settings       menu:") && key_lines.len() < MOST_KEY_LINES
        {
            key_lines.push(cut(line));
        }
    }
    // Errors first, then the most frequent warnings, each in first-seen order within its count.
    let warning_kinds = order.len();
    let mut warnings: Vec<(usize, String)> = order.iter().map(|k| first[k].clone()).collect();
    warnings.sort_by_key(|(count, line)| (level(line) != Some("ERROR"), std::cmp::Reverse(*count)));
    warnings.truncate(MOST_WARNINGS);
    let mut kept: Vec<&str> = Vec::new();
    let mut periodic_left_out = 0;
    for line in lines.iter().rev() {
        if kept.len() == tail_lines {
            break;
        }
        if level(line).is_none() && shapes.get(&shape(line)).is_some_and(|n| *n >= PERIODIC) {
            periodic_left_out += 1;
            continue;
        }
        kept.push(line);
    }
    kept.reverse();
    LogDigest {
        key_lines,
        warnings,
        warning_kinds,
        lines: lines.len(),
        periodic_left_out,
        tail: kept.iter().map(|l| cut(l)).collect::<Vec<_>>().join("\n"),
    }
}

fn gib(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
}

pub struct Inputs<'a> {
    pub version: &'a str,
    pub build_id: &'a str,
    pub hardware: &'a Hardware,
    pub config: Option<&'a Config>,
    pub config_error: Option<String>,
    pub last_launch_env: &'a [(String, String)],
    pub inherited_env: &'a [(String, String)],
    pub log_name: &'a str,
    pub log: Option<LogDigest>,
}

pub fn build(inputs: &Inputs, anonymizer: &Anonymizer) -> String {
    let mut s = String::new();
    let hw = inputs.hardware;
    let _ = writeln!(s, "R&S Studio support bundle");
    let _ = writeln!(s, "Version: {}", inputs.version);
    let _ = writeln!(s, "Build id: {}", inputs.build_id);
    let _ = writeln!(s);

    let _ = writeln!(s, "== System ==");
    let _ = writeln!(s, "OS: {}", hw.os);
    let hybrid = match hw.cpu.hybrid {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    };
    let _ = writeln!(
        s,
        "CPU: {} ({} threads, hybrid: {hybrid}, X3D: {})",
        hw.cpu.name.as_deref().unwrap_or("unknown"),
        hw.cpu.logical_cores,
        if hw.cpu.x3d { "yes" } else { "no" },
    );
    let _ = writeln!(s, "GPU: {}", hw.gpu.as_deref().unwrap_or("unknown"));
    let vram = hw.vram_bytes.map(|b| gib(b as u64));
    let budget = hw.vram_budget_bytes.map(gib);
    let _ = writeln!(
        s,
        "VRAM: {} (budget {})",
        vram.as_deref().unwrap_or("unknown"),
        budget.as_deref().unwrap_or("unknown"),
    );
    let _ = writeln!(
        s,
        "RAM: {}",
        hw.ram_bytes.map(gib).as_deref().unwrap_or("unknown")
    );
    let _ = writeln!(s, "CPU Profile (Auto): {}", hw.cpu_auto.reason);
    let _ = writeln!(s);

    let _ = writeln!(s, "== Launcher settings ==");
    match (inputs.config, &inputs.config_error) {
        (Some(config), _) => {
            let json = serde_json::to_string_pretty(&serde_json::json!({
                "launch": &config.launch,
                "theme": &config.theme,
                "paths": {
                    "gameDir": file_name_only(&config.paths.game_dir),
                    "coreExe": file_name_only(&config.paths.larp_exe),
                    "dataDirSet": !config.paths.data_dir.as_os_str().is_empty(),
                    "cacheDirSet": !config.paths.cache_dir.as_os_str().is_empty(),
                    "customBindings": !config.paths.bindings.as_os_str().is_empty(),
                    "customShaderReplace": !config.paths.shader_replace.as_os_str().is_empty(),
                },
            }))
            .unwrap_or_default();
            let _ = writeln!(s, "{json}");
        }
        (None, Some(error)) => {
            let _ = writeln!(s, "Could not read launcher-config.json: {error}");
        }
        (None, None) => {
            let _ = writeln!(s, "No launcher-config.json yet.");
        }
    }
    let _ = writeln!(s);

    let _ = writeln!(s, "== LARP_* set by the launcher (last Play this session) ==");
    write_env(&mut s, inputs.last_launch_env, "No game launched since the launcher opened.");
    let _ = writeln!(s, "== LARP_* inherited from the environment ==");
    write_env(&mut s, inputs.inherited_env, "None.");

    write_log(&mut s, inputs.log_name, inputs.log.as_ref(), LOG_TAIL_LINES);
    anonymizer.clean(&s) + "\n"
}

fn write_log(s: &mut String, name: &str, log: Option<&LogDigest>, tail_lines: usize) {
    match log {
        Some(log) if log.lines > 0 => {
            let _ = writeln!(
                s,
                "== {name}: last game session ({} lines) ==",
                log.lines
            );
            for line in &log.key_lines {
                let _ = writeln!(s, "{line}");
            }
            let _ = writeln!(s);
            let _ = writeln!(
                s,
                "== Warnings and errors of the session ({} kinds, each once with its count) ==",
                log.warning_kinds
            );
            if log.warnings.is_empty() {
                let _ = writeln!(s, "None.");
            }
            for (count, line) in &log.warnings {
                let _ = writeln!(s, "{count:>6}x {line}");
            }
            let _ = writeln!(s);
            let _ = writeln!(
                s,
                "== {name} (last {tail_lines} lines; {} periodic counter lines left out) ==",
                log.periodic_left_out
            );
            let _ = writeln!(s, "{}", log.tail);
        }
        _ => {
            let _ = writeln!(s, "== {name} ==");
            let _ = writeln!(s, "No session log found.");
        }
    }
}

/// The native version: which of its files are there and how large, its logs, and what its pack lacks. Never a file
/// made from the game's, only that list of names. `None`: there is nothing of it.
fn native_section(config: &Config, logs: &Path) -> Option<String> {
    let folder = native::folder(&config.paths.larp_exe)?;
    // (A log the player asked for elsewhere has the native ones beside it.)
    let start_log = std::env::var_os("LARP_LOG_FILE").filter(|v| !v.is_empty()).map_or_else(|| logs.join(native::START_LOG), Into::into);
    let found = native::logs(&native::log_beside(&start_log));
    if !native::chosen(config) && !folder.is_dir() && found.is_empty() {
        return None;
    }
    let mut s = String::new();
    let _ = writeln!(s, "\n== Native version ==");
    if let Ok(state) = native::state(config) {
        let free = |bytes: Option<u64>| bytes.map_or_else(|| "unknown".into(), gib);
        let _ = writeln!(s, "Chosen: {}", if native::chosen(config) { "yes" } else { "no" });
        let _ = writeln!(s, "Files missing: {}", if state.missing.is_empty() { "none".into() } else { state.missing.join(", ") });
        let _ = writeln!(s, "Pack made: {}", if state.made { "yes" } else { "no" });
        let _ = writeln!(s, "Made files: {}, pipelines: {}", gib(state.made_bytes), gib(state.pipeline_bytes));
        let _ = writeln!(s, "Free: {} (native folder), {} (cache)", free(state.free_bytes), free(state.cache_free_bytes));
    }
    let list = read_end(&folder.join(native::MISSING_LIST));
    let lines: Vec<&str> = list.iter().flat_map(|text| text.lines()).collect();
    let _ = writeln!(s, "\n== {} ({} lines, the first {NATIVE_TAIL_LINES}) ==", native::MISSING_LIST, lines.len());
    match lines.is_empty() {
        true => _ = writeln!(s, "None."),
        false => lines.iter().take(NATIVE_TAIL_LINES).for_each(|line| _ = writeln!(s, "{}", cut(line))),
    }
    for log in found.into_iter().take(MOST_NATIVE_LOGS) {
        let name = log.file_name().unwrap_or_default().to_string_lossy();
        let _ = writeln!(s);
        write_log(&mut s, &name, read_end(&log).map(|text| digest(&text, NATIVE_TAIL_LINES)).as_ref(), NATIVE_TAIL_LINES);
    }
    Some(s)
}

fn write_env(s: &mut String, env: &[(String, String)], empty: &str) {
    if env.is_empty() {
        let _ = writeln!(s, "{empty}");
    }
    for (key, value) in env {
        let value = if looks_secret(key) {
            REDACTED.to_owned()
        } else if Path::new(value).is_absolute() {
            file_name_only(Path::new(value))
        } else {
            value.clone()
        };
        let _ = writeln!(s, "{key}={value}");
    }
    let _ = writeln!(s);
}

/// Personal folders are not needed to help: keep only the last component.
fn file_name_only(path: &Path) -> String {
    if path.as_os_str().is_empty() {
        return String::new();
    }
    match path.file_name() {
        Some(name) => format!("<path>\\{}", name.to_string_lossy()),
        None => "<path>".to_owned(),
    }
}

/// Inherited `LARP_*` variables, sorted.
pub fn inherited_larp_env() -> Vec<(String, String)> {
    let mut env: Vec<_> = std::env::vars()
        .filter(|(key, _)| key.to_ascii_uppercase().starts_with("LARP_"))
        .collect();
    env.sort();
    env
}

/// Summarizes microsecond frame times written by `LARP_FRAME_TIMES` (`<epoch_ms> <us_1> <us_2> ...`).
pub fn frame_times_summary(path: &Path) -> Option<String> {
    let text = read_end(path)?;
    let mut samples: Vec<u64> = Vec::new();
    let mut paused_spikes = 0usize;
    for line in text.lines() {
        let mut tokens = line.split_whitespace();
        // First column is epoch milliseconds.
        let Some(_) = tokens.next() else { continue };
        for tok in tokens {
            let Ok(us) = tok.parse::<u64>() else { continue };
            if us == 0 {
                continue;
            }
            if us > 10_000_000 {
                paused_spikes += 1;
            } else {
                samples.push(us);
            }
        }
    }
    if samples.is_empty() {
        return None;
    }
    let total_us: u128 = samples.iter().map(|&v| u128::from(v)).sum();
    let total_sec = total_us as f64 / 1_000_000.0;
    let count = samples.len();
    let mean_ms = (total_us as f64 / count as f64) / 1000.0;
    let hitches_33 = samples.iter().filter(|&&us| us > 33_300).count();
    let hitches_50 = samples.iter().filter(|&&us| us > 50_000).count();
    let hitches_100 = samples.iter().filter(|&&us| us > 100_000).count();
    samples.sort_unstable();
    let pct = |p: f64| -> f64 {
        let idx = ((count - 1) as f64 * p).round() as usize;
        samples[idx.min(count - 1)] as f64 / 1000.0
    };
    let fps = |ms: f64| if ms > 0.0 { 1000.0 / ms } else { 0.0 };
    let p50 = pct(0.50);
    let p95 = pct(0.95);
    let p99 = pct(0.99);
    let p999 = pct(0.999);
    let max_ms = samples[count - 1] as f64 / 1000.0;
    let mut out = String::new();
    let _ = writeln!(out, "Samples: {count} ({total_sec:.1} s)");
    let _ = writeln!(out, "Mean: {mean_ms:.2} ms ({:.1} FPS)", fps(mean_ms));
    let _ = writeln!(out, "P50: {p50:.2} ms ({:.1} FPS)", fps(p50));
    let _ = writeln!(out, "P95: {p95:.2} ms");
    let _ = writeln!(out, "P99: {p99:.2} ms (1% low: {:.1} FPS)", fps(p99));
    let _ = writeln!(out, "P99.9: {p999:.2} ms (0.1% low: {:.1} FPS)", fps(p999));
    let _ = writeln!(out, "Max: {max_ms:.2} ms");
    let _ = writeln!(out, "Hitches: >33.3 ms: {hitches_33}, >50 ms: {hitches_50}, >100 ms: {hitches_100}");
    if paused_spikes > 0 {
        let _ = writeln!(out, "Ignored >10s paused/suspended spikes: {paused_spikes}");
    }
    Some(out)
}

/// Extracts the latest GPU card-timing breakdown and recent long-frame lines from session logs.
/// Prioritizes the newest active native session log over older `-previous` logs.
fn gpu_timings_section(logs: &Path, native_logs: &[std::path::PathBuf]) -> Option<String> {
    let mut latest_card: Option<(String, String)> = None;
    let mut long_frames: Vec<(String, String)> = Vec::new();
    let mut sources: Vec<(String, std::path::PathBuf)> = Vec::new();
    for p in native_logs.iter().take(MOST_NATIVE_LOGS) {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !name.contains("pipelines") {
            sources.push((name, p.clone()));
        }
    }
    sources.push(("launcher.log".into(), logs.join("launcher.log")));
    for (name, path) in sources {
        let Some(text) = read_end(&path) else { continue };
        let session = last_session(&text);
        let mut file_latest_card: Option<String> = None;
        for line in session.lines() {
            if line.contains("the card's time per frame over ") || line.contains("(LARP_CARD_TIMES)") {
                file_latest_card = Some(cut(line));
            } else if line.contains("long frame ") && long_frames.len() < 32 {
                long_frames.push((name.clone(), cut(line)));
            }
        }
        if latest_card.is_none()
            && let Some(card_line) = file_latest_card
        {
            latest_card = Some((name, card_line));
        }
    }
    if latest_card.is_none() && long_frames.is_empty() {
        return None;
    }
    let mut out = String::from("\n== Performance & GPU Timing ==\n");
    if let Some((source, line)) = latest_card {
        let _ = writeln!(out, "Latest GPU timing ({source}):");
        for (i, part) in line.split(" | ").enumerate() {
            if i == 0 {
                let _ = writeln!(out, "{part}");
            } else {
                let _ = writeln!(out, "  | {part}");
            }
        }
    }
    if !long_frames.is_empty() {
        let start = long_frames.len().saturating_sub(20);
        let _ = writeln!(out, "\nRecent long frames ({} shown of {}):", long_frames.len() - start, long_frames.len());
        for (source, line) in &long_frames[start..] {
            let _ = writeln!(out, "[{source}] {line}");
        }
    }
    Some(out)
}

/// Appends OptiScaler proxy/marker presence and the tail of `OptiScaler.log` when active or present.
fn optiscaler_section(config: &Config) -> Option<String> {
    let root = crate::process::runtime_dir(&config.paths.larp_exe).ok()?;
    let native_dir = native::folder(&config.paths.larp_exe).filter(|d| d.is_dir());
    let active_dir = if native::chosen(config) {
        native_dir.as_deref().unwrap_or(root.as_path())
    } else {
        root.as_path()
    };
    let log_path = [
        active_dir.join("OptiScaler.log"),
        root.join("OptiScaler.log"),
    ]
    .into_iter()
    .find(|p| p.is_file());
    if !config.launch.optiscaler_xefg && log_path.is_none() {
        return None;
    }
    let has_dxgi = active_dir.join(crate::optiscaler_xefg::PROXY_DLL).is_file();
    let has_ini = active_dir.join(crate::optiscaler_xefg::CONFIG_FILE).is_file();
    let has_marker = active_dir
        .join(crate::optiscaler_xefg::OPTI_FOLDER)
        .join(crate::optiscaler_xefg::MARKER_NAME)
        .is_file();
    let mut out = String::from("\n== OptiScaler ==\n");
    let _ = writeln!(out, "Enabled: {}", config.launch.optiscaler_xefg);
    let _ = writeln!(out, "Active folder dxgi.dll: {has_dxgi}, OptiScaler.ini: {has_ini}, marker: {has_marker}");
    if let Some(path) = log_path
        && let Some(text) = read_end(&path)
    {
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(40);
        let _ = writeln!(out, "OptiScaler.log (last {} lines):", lines.len() - start);
        for line in &lines[start..] {
            let _ = writeln!(out, "{}", cut(line));
        }
    }
    Some(out)
}

/// Writes the bundle to `<base>/logs/support-bundle.txt` and returns it with
/// the saved path (anonymized for display).
pub fn collect(
    base: &Path,
    hardware: &Hardware,
    last_launch_env: &[(String, String)],
    build_id: &str,
) -> Result<(String, String)> {
    let (config, config_error) = if base.join("launcher-config.json").is_file() {
        match Config::load(base) {
            Ok(config) => (Some(config), None),
            Err(error) => (None, Some(format!("{error:#}"))),
        }
    } else {
        (None, None)
    };
    let logs = base.join("logs");
    let inherited = inherited_larp_env();
    let inputs = Inputs {
        version: env!("CARGO_PKG_VERSION"),
        build_id,
        hardware,
        config: config.as_ref(),
        config_error,
        last_launch_env,
        inherited_env: &inherited,
        log_name: "launcher.log",
        log: read_end(&logs.join("launcher.log")).map(|log| digest(&log, LOG_TAIL_LINES)),
    };
    let anonymizer = Anonymizer::from_env();
    let mut text = build(&inputs, &anonymizer);
    if let Some(native) = config.as_ref().and_then(|config| native_section(config, &logs)) {
        text += &(anonymizer.clean(&native) + "\n");
    }
    let start_log = std::env::var_os("LARP_LOG_FILE")
        .filter(|v| !v.is_empty())
        .map_or_else(|| logs.join(native::START_LOG), Into::into);
    let native_logs = native::logs(&native::log_beside(&start_log));
    if let Some(gpu_section) = gpu_timings_section(&logs, &native_logs) {
        text += &(anonymizer.clean(&gpu_section) + "\n");
    }
    if let Some(summary) = frame_times_summary(&logs.join("frame-times.log")) {
        let block = format!("\n== Frame Time Statistics (frame-times.log) ==\n{summary}");
        text += &(anonymizer.clean(&block) + "\n");
    }
    if let Some(config) = config.as_ref()
        && let Some(opti) = optiscaler_section(config)
    {
        text += &(anonymizer.clean(&opti) + "\n");
    }
    fs::create_dir_all(&logs).context("Creating the logs folder")?;
    let path = logs.join("support-bundle.txt");
    fs::write(&path, &text).context("Saving support-bundle.txt")?;
    let shown = anonymizer.clean(&path.display().to_string());
    Ok((text, shown))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anon() -> Anonymizer {
        Anonymizer::new(Some(r"C:\Users\Jane.Doe"), Some("Jane.Doe"))
    }

    #[test]
    fn the_native_version_is_told_by_its_logs_and_never_by_its_pack() {
        let temp = tempfile::tempdir().unwrap();
        let logs = temp.path().join("logs");
        fs::create_dir_all(&logs).unwrap();
        let mut config = Config::default();
        config.launch.engine = crate::config::ENGINE_CLASSIC.into();
        config.paths.larp_exe = temp.path().join("rinphetamin.exe");
        assert!(native_section(&config, &logs).is_none());
        let folder = temp.path().join("native");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("render.pack"), b"OF-THE-GAME\n").unwrap();
        fs::write(folder.join(native::MISSING_LIST), "0123456789abcdef pixel\n").unwrap();
        fs::write(logs.join("rinphetamin-native.log"), "2026-12-24T01:00:00.000000Z  INFO x: everything is in place; the game begins\n2026-12-24T01:00:01.000000Z ERROR x: gone\n").unwrap();
        // (A long session: what it began with is told all the same.)
        let long: String = (0..400).map(|n| format!("2026-12-24T01:00:02.000000Z  INFO x: line {}\n", ["a", "b", "c", "d"][n % 4].repeat(n + 1))).collect();
        fs::write(logs.join("rinphetamin-native-again3.log"), format!("2026-12-24T01:00:00.000000Z  INFO x: the PC: of some kind\n{long}")).unwrap();
        fs::write(logs.join("rinphetamin-native-again2.log"), "2026-12-24T01:00:00.000000Z  INFO x: a second time\n").unwrap();
        fs::write(logs.join("rinphetamin-native-pipelines.log"), "2026-12-24T01:00:00.000000Z  INFO x: compiled 12\n").unwrap();
        let text = native_section(&config, &logs).unwrap();
        for part in ["the PC: of some kind", "Pack made: yes", "0123456789abcdef pixel", "the game begins", "a second time", "compiled 12", "1x 2026-12-24T01:00:01.000000Z ERROR"] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(!text.contains("OF-THE-GAME"));
    }

    #[test]
    fn user_folder_and_name_become_user_in_both_slash_styles() {
        let a = anon();
        assert_eq!(
            a.clean(r"C:\Users\jane.doe\AppData\Roaming\x.log"),
            r"<USER>\AppData\Roaming\x.log"
        );
        assert_eq!(a.clean("c:/users/JANE.DOE/Desktop"), "<USER>/Desktop");
        assert_eq!(
            a.clean(r#"{"p":"C:\\Users\\Jane.Doe\\x"}"#),
            r#"{"p":"<USER>\\x"}"#
        );
        assert_eq!(
            a.clean(r"D:\Users\Jane.Doe\Games\x.log"),
            r"D:\Users\<USER>\Games\x.log"
        );
        assert_eq!(
            a.clean("/home/jane.doe/.local/share/x.log"),
            "/home/<USER>/.local/share/x.log"
        );
    }

    #[test]
    fn short_username_like_pc_does_not_corrupt_log_text() {
        let a = Anonymizer::new(Some(r"C:\Users\PC"), Some("PC"));
        assert_eq!(
            a.clean("INFO rinphetamin_pc: PC renderer: the PC: RTX 4070 SUPER"),
            "INFO rinphetamin_pc: PC renderer: the PC: RTX 4070 SUPER"
        );
        assert_eq!(a.clean("Open PC Setup"), "Open PC Setup");
        assert_eq!(
            a.clean(r"C:\Users\PC\AppData\Local\rs-studio\logs"),
            r"<USER>\AppData\Local\rs-studio\logs"
        );
        assert_eq!(
            a.clean(r"D:\Users\pc\Documents\save.dat"),
            r"D:\Users\<USER>\Documents\save.dat"
        );
        assert_eq!(
            a.clean("d:/users/PC/Desktop/file.txt"),
            "d:/users/<USER>/Desktop/file.txt"
        );
        assert_eq!(
            a.clean(r#"{"p":"D:\\Users\\PC\\x"}"#),
            r#"{"p":"D:\\Users\\<USER>\\x"}"#
        );
    }

    #[test]
    fn user_name_is_replaced_only_inside_user_paths() {
        let a = Anonymizer::new(None, Some("al"));
        assert_eq!(a.clean("normal value al"), "normal value al");
        assert_eq!(a.clean(r"C:\Users\al\x.log"), r"C:\Users\<USER>\x.log");
        assert_eq!(a.clean(r"C:\Users\alice\x.log"), r"C:\Users\alice\x.log");
    }

    #[test]
    fn secrets_are_redacted() {
        let a = anon();
        assert_eq!(a.clean("token=abc123 next=1"), "token=<REDACTED> next=1");
        assert_eq!(
            a.clean(r#"{"apiKey": "zzz", "ok": "yes"}"#),
            r#"{"apiKey": <REDACTED>, "ok": "yes"}"#
        );
        assert_eq!(a.clean("Authorization: Bearer abc.def"), "Authorization: <REDACTED>");
        assert_eq!(a.clean("header Bearer xyz end"), "header Bearer <REDACTED> end");
        assert!(
            !a.clean("posting to https://discord.com/api/webhooks/1/abc")
                .contains("abc")
        );
        assert_eq!(a.clean("LARP_PASSWORD=hunter2"), "LARP_PASSWORD=<REDACTED>");
    }

    #[test]
    fn ordinary_lines_are_untouched() {
        let a = anon();
        for line in [
            r"D:\Games\GTA\rinphetamin.exe",
            "fps: 60 frame time: 16.6 ms",
            "https://github.com/Rinlong/rs-studio",
            "LARP_SUBRENDER_WORKERS=5",
        ] {
            assert_eq!(a.clean(line), line);
        }
    }

    #[test]
    fn the_digest_covers_the_last_session_only() {
        let mut log = String::from("[launcher] Play \u{2022} D:\\old\\rinphetamin.exe\n[stderr] 2026-12-18T10:00:00.000000Z  WARN a: old warning\n");
        log.push_str("[launcher] Play \u{2022} D:\\new\\rinphetamin.exe\n");
        log.push_str("[stderr] 2026-12-19T01:28:44.550079Z  INFO rsstudio: rsstudio build version=\"0.4.3\"\n");
        for i in 0..30 {
            log.push_str(&format!("[stderr] 2026-12-19T01:30:{:02}.000000Z  INFO larp_gpu::t4: P78 counters n={i}\n", i % 60));
        }
        for i in 0..5 {
            log.push_str(&format!("[stderr] 2026-12-19T01:31:0{i}.000000Z  WARN larp_gpu::host: hitch: dt_ms={}.2\n", 60 + i));
        }
        log.push_str("[stderr] 2026-12-19T01:32:00.000000Z ERROR larp_gpu::streamline: missing tag\n");
        log.push_str("[stdout] settings       menu: neural_rendering off -> on, at once\n");
        log.push_str("[launcher] Play finished\n");
        let d = digest(&log, 300);
        assert!(!d.warnings.iter().any(|(_, l)| l.contains("old warning")));
        assert_eq!(d.warnings[0].0, 1);
        assert!(d.warnings[0].1.contains("missing tag"));
        assert_eq!(d.warnings[1].0, 5);
        assert!(d.key_lines.iter().any(|l| l.contains("build version")));
        assert!(d.key_lines.iter().any(|l| l.contains("neural_rendering off -> on")));
        assert!(d.key_lines.iter().any(|l| l.contains("Play finished")));
        assert_eq!(d.periodic_left_out, 30);
        assert!(!d.tail.contains("P78"));
        assert!(d.tail.contains("hitch"));
    }

    /// `RSSTUDIO_BUNDLE_SAMPLE=<launcher.log> cargo test -- --ignored print_a_real_digest --nocapture`
    #[test]
    #[ignore = "reads a real launcher.log named by RSSTUDIO_BUNDLE_SAMPLE"]
    fn print_a_real_digest() {
        let path = std::env::var("RSSTUDIO_BUNDLE_SAMPLE").expect("RSSTUDIO_BUNDLE_SAMPLE");
        let log = read_end(Path::new(&path)).expect("log");
        let d = digest(&log, LOG_TAIL_LINES);
        println!("lines={} kinds={} key={} periodic_out={}", d.lines, d.warning_kinds, d.key_lines.len(), d.periodic_left_out);
        for l in &d.key_lines {
            println!("K {l}");
        }
        for (n, l) in &d.warnings {
            println!("W {n:>6}x {}", l.chars().take(160).collect::<String>());
        }
        println!("TAIL {} bytes", d.tail.len());
    }

    #[test]
    fn shapes_ignore_numbers_and_the_time() {
        assert_eq!(
            shape("[stderr] 2026-12-19T01:31:01.000000Z  WARN larp_gpu::host: hitch: dt_ms=61.2"),
            shape("[stderr] 2026-12-19T01:39:55.123456Z  WARN larp_gpu::host: hitch: dt_ms=79.8")
        );
    }

    #[test]
    fn env_values_drop_personal_paths_and_secrets() {
        let mut s = String::new();
        write_env(
            &mut s,
            &[
                ("LARP_CACHE_DIR".into(), r"D:\Somewhere\cache".into()),
                ("LARP_TOKEN".into(), "x".into()),
                ("LARP_ASYNC_COMPUTE".into(), "0".into()),
            ],
            "",
        );
        assert!(s.contains(r"LARP_CACHE_DIR=<path>\cache"));
        assert!(s.contains("LARP_TOKEN=<REDACTED>"));
        assert!(s.contains("LARP_ASYNC_COMPUTE=0"));
        assert!(!s.contains("Somewhere"));
    }

    #[test]
    fn frame_times_summary_computes_percentiles_hitches_and_filters_paused_spikes() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("frame-times.log");
        let mut content = String::from("1700000000000 ");
        // 100 samples: 95x 16ms (16000us), 3x 35ms (35000us), 1x 60ms (60000us), 1x 120ms (120000us), plus 1x 15s pause spike.
        for _ in 0..95 {
            content.push_str("16000 ");
        }
        for _ in 0..3 {
            content.push_str("35000 ");
        }
        content.push_str("60000 120000 15000000\n");
        fs::write(&file, content).unwrap();
        let summary = frame_times_summary(&file).unwrap();
        assert!(summary.contains("Samples: 100 "), "{summary}");
        assert!(summary.contains("P50: 16.00 ms (62.5 FPS)"), "{summary}");
        assert!(summary.contains("P99: 60.00 ms (1% low: 16.7 FPS)"), "{summary}");
        assert!(summary.contains("P99.9: 120.00 ms (0.1% low: 8.3 FPS)"), "{summary}");
        assert!(summary.contains("Max: 120.00 ms"), "{summary}");
        assert!(summary.contains("Hitches: >33.3 ms: 5, >50 ms: 2, >100 ms: 1"), "{summary}");
        assert!(summary.contains("Ignored >10s paused/suspended spikes: 1"), "{summary}");
    }

    #[test]
    fn gpu_timings_section_preserves_long_card_line_and_splits_passes() {
        let temp = tempfile::tempdir().unwrap();
        let logs = temp.path().join("logs");
        fs::create_dir_all(&logs).unwrap();
        let passes: String = (0..40)
            .map(|i| format!("{:.3} ms (1.0x) pass_name_{i}_with_detail", 1.25 + i as f64 * 0.01))
            .collect::<Vec<_>>()
            .join("; ");
        let card_line = format!(
            "2026-12-26T10:00:00.000000Z  INFO clock: the card's time per frame over 120 frames (0 lists had no clock): the graphics queue worked 12.34 ms of 16.50 in 45 lists, 0.20 ms of it in 3 kinds more than these: | {passes} | no queue had work 1 times for 1 ms or longer, 1.2 ms in all; by queue 12.34 ms, 2.50 ms of the graphics queue's beside another;"
        );
        assert!(card_line.len() > LINE_CUT && card_line.len() < PERF_LINE_CUT);
        let slow_line = "2026-12-26T10:00:01.000000Z  INFO slow: long frame 42: 65.4 ms, usual 16.5; the longest of each kind: compile pipeline 40.2 ms (1), unexplained 25.2 ms";
        fs::write(logs.join("launcher.log"), format!("{card_line}\n{slow_line}\n")).unwrap();
        let section = gpu_timings_section(&logs, &[]).unwrap();
        assert!(section.contains("Latest GPU timing (launcher.log):"), "{section}");
        assert!(section.contains("\n  | 1.250 ms (1.0x) pass_name_0_with_detail"), "{section}");
        assert!(section.contains("pass_name_39_with_detail"), "{section}");
        assert!(section.contains("Recent long frames (1 shown of 1):"), "{section}");
        assert!(section.contains("long frame 42: 65.4 ms"), "{section}");

        // Newest native log must win over an older -previous log.
        let newer = logs.join("rinphetamin-native.log");
        let older = logs.join("rinphetamin-native-previous.log");
        fs::write(
            &newer,
            "2026-12-27T13:47:35Z INFO clock: the card's time per frame over 300 frames (0 lists had no clock): the graphics queue worked 16.71 ms of 25.10 in 58 lists\n",
        )
        .unwrap();
        fs::write(
            &older,
            "2026-12-27T13:42:40Z INFO clock: the card's time per frame over 300 frames (0 lists had no clock): the graphics queue worked 45.37 ms of 53.69 in 141 lists\n",
        )
        .unwrap();
        let prioritized = gpu_timings_section(&logs, &[newer, older]).unwrap();
        assert!(prioritized.contains("Latest GPU timing (rinphetamin-native.log):"), "{prioritized}");
        assert!(prioritized.contains("16.71 ms"), "{prioritized}");
        assert!(!prioritized.contains("45.37 ms"), "{prioritized}");
    }
}
