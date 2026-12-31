use std::{
    cmp::Ordering,
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::{
    StatusCode, Url,
    blocking::{Client, Response},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use tempfile::NamedTempFile;
use zip::ZipArchive;

use crate::{config::Config, process};

pub const REPO: &str = match option_env!("RSSTUDIO_UPDATE_REPO") {
    Some(r) => r,
    None => match option_env!("RS_STUDIO_UPDATE_REPO") {
        Some(r) => r,
        None => "",
    },
};

/// Where releases are published when `RSSTUDIO_UPDATE_REPO` is configured at build time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    GitHub,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Source::GitHub => "GitHub",
        }
    }

    fn latest_api(self) -> String {
        match self {
            Source::GitHub => format!("https://api.github.com/repos/{REPO}/releases/latest"),
        }
    }

    fn latest_page(self) -> String {
        match self {
            Source::GitHub => format!("https://github.com/{REPO}/releases/latest"),
        }
    }
}
pub const ASSET_NAME: &str = "rs-studio-win64.zip";
pub const CHECKSUMS_NAME: &str = "SHA256SUMS.txt";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CURRENT_BUILD_ID: &str = env!("RSSTUDIO_BUILD_ID");

const MAX_RELEASE_ZIP: u64 = 256 * 1024 * 1024;
const MAX_RELEASE_MEMBER: u64 = 128 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub is_hotfix: bool,
    pub current_build_id: String,
    pub latest_build_id: Option<String>,
    pub release_name: String,
    pub release_url: String,
    pub notes: String,
    pub asset_url: Option<String>,
    pub asset_size: Option<u64>,
    pub checksums_url: Option<String>,
    /// Which release host this came from ("GitHub" or "git.gtahub.st").
    pub source: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub stage: String,
    pub message: String,
    pub bytes: u64,
    pub total: Option<u64>,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    updated_at: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: String,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_semver(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let (core, pre) = match stripped.split_once('-') {
        Some((c, p)) => (c, p.to_owned()),
        None => (stripped, String::new()),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
        pre,
    })
}

pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

/// Parses an exact 27-byte `<12 ascii hex>-<14 ascii digits>` build ID (`YYYYMMDDHHMMSS`).
/// Development IDs (e.g. `1.2.3-dev`) return `None`.
fn parse_build_id(raw: &str) -> Option<(&str, u64)> {
    let trimmed = raw.trim();
    if trimmed.len() != 27 {
        return None;
    }
    let bytes = trimmed.as_bytes();
    if bytes[12] != b'-'
        || !bytes[..12].iter().all(u8::is_ascii_hexdigit)
        || !bytes[13..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let ts: u64 = trimmed[13..].parse().ok()?;
    Some((&trimmed[..12], ts))
}

/// Scans text for bounded 27-byte `<12hex>-<14digits>` build IDs and returns the newest one.
fn extract_build_id(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.len() < 27 {
        return None;
    }
    let is_token_char = |b: u8| b.is_ascii_alphanumeric();
    let mut best: Option<(u64, &str)> = None;
    for i in 0..=bytes.len() - 27 {
        if bytes[i + 12] != b'-' {
            continue;
        }
        if i > 0 && is_token_char(bytes[i - 1]) {
            continue;
        }
        if i + 27 < bytes.len() && is_token_char(bytes[i + 27]) {
            continue;
        }
        let Ok(candidate) = std::str::from_utf8(&bytes[i..i + 27]) else {
            continue;
        };
        if let Some((_, ts)) = parse_build_id(candidate)
            && best.is_none_or(|(best_ts, _)| ts > best_ts)
        {
            best = Some((ts, candidate));
        }
    }
    best.map(|(_, s)| s.to_owned())
}

/// Howard Hinnant's civil-from-days inverse: UTC calendar date & time to Unix epoch seconds.
fn civil_utc_to_unix(year: i64, month: u32, day: u32, hour: u32, min: u32, sec: u32) -> Option<i64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || min > 59 || sec > 59 {
        return None;
    }
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400; // [0, 399]
    let m = i64::from(month);
    let d = i64::from(day);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + i64::from(hour) * 3_600 + i64::from(min) * 60 + i64::from(sec))
}

fn build_id_timestamp_seconds(ts: u64) -> Option<i64> {
    let year = (ts / 10_000_000_000) as i64;
    let month = ((ts / 100_000_000) % 100) as u32;
    let day = ((ts / 1_000_000) % 100) as u32;
    let hour = ((ts / 10_000) % 100) as u32;
    let min = ((ts / 100) % 100) as u32;
    let sec = (ts % 100) as u32;
    civil_utc_to_unix(year, month, day, hour, min, sec)
}

fn parse_utc_rfc3339_seconds(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.len() < 20 {
        return None;
    }
    let b = s.as_bytes();
    if b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' {
        return None;
    }
    let year: i64 = s[0..4].parse().ok()?;
    let month: u32 = s[5..7].parse().ok()?;
    let day: u32 = s[8..10].parse().ok()?;
    let hour: u32 = s[11..13].parse().ok()?;
    let min: u32 = s[14..16].parse().ok()?;
    let sec: u32 = s[17..19].parse().ok()?;
    civil_utc_to_unix(year, month, day, hour, min, sec)
}

fn is_same_version_hotfix(
    current_ver: &str,
    latest_ver: &str,
    current_build_id: &str,
    remote_build_id: Option<&str>,
    remote_asset_updated_at: Option<&str>,
) -> bool {
    let (Some(cur_sem), Some(lat_sem)) = (parse_semver(current_ver), parse_semver(latest_ver)) else {
        return false;
    };
    if cur_sem != lat_sem {
        return false;
    }
    let Some((cur_hash, cur_ts)) = parse_build_id(current_build_id) else {
        return false;
    };
    if let Some((rem_hash, rem_ts)) = remote_build_id.and_then(parse_build_id) {
        return !rem_hash.eq_ignore_ascii_case(cur_hash) && rem_ts > cur_ts;
    }
    if let (Some(cur_epoch), Some(asset_epoch)) = (
        build_id_timestamp_seconds(cur_ts),
        remote_asset_updated_at.and_then(parse_utc_rfc3339_seconds),
    ) {
        return asset_epoch - cur_epoch >= 3_600;
    }
    false
}

// Read the stamp without running the configured executable. Development
// builds have no unique release ID and must not authorize an automatic repair.
pub(crate) fn installed_build_id(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_RELEASE_MEMBER {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_RELEASE_MEMBER + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 != meta.len() || !bytes.starts_with(b"MZ") {
        return None;
    }
    let mut stamp = None;
    const PREFIX: &[u8] = b"RSSTUDIO-BUILD-ID:";
    for (offset, _) in bytes.iter().enumerate().filter(|(_, b)| **b == PREFIX[0]) {
        let Some(id) = bytes[offset..]
            .strip_prefix(PREFIX)
            .and_then(|t| t.get(..28))
        else {
            continue;
        };
        if id[..12].iter().all(u8::is_ascii_hexdigit)
            && id[12] == b'-'
            && id[13..27].iter().all(u8::is_ascii_digit)
            && id[27] == b';'
        {
            if stamp.is_some_and(|previous| previous != id) {
                return None;
            }
            stamp = Some(id);
        }
    }
    Some(std::str::from_utf8(&stamp?[..27]).ok()?.to_owned())
}

fn parse_checksum(contents: &str, filename: &str) -> Option<String> {
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next().unwrap_or("").trim_start_matches('*');
        if hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && (name.eq_ignore_ascii_case(filename)
                || Path::new(name)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(filename)))
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn allowed_update_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    matches!(
        host,
        "api.github.com"
            | "github.com"
            | "objects.githubusercontent.com"
            | "release-assets.githubusercontent.com"
            | "uploads.github.com"
            | "git.gtahub.st"
    )
}

fn http_client(timeout: Duration) -> Result<Client> {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout)
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() >= 10 || !allowed_update_url(attempt.url().as_str()) {
                attempt.error("Unexpected updater redirect")
            } else {
                attempt.follow()
            }
        }))
        .user_agent(format!("RSStudio-Launcher/{CURRENT_VERSION}"))
        .build()
        .context("Creating HTTP client for updater")
}

/// Remove any `.old` / `.new` launcher artifact left behind by a previous self-update.
pub fn cleanup_old_launcher() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let old = append_suffix(&exe, ".old");
    if old.is_file() {
        let _ = fs::remove_file(&old);
    }
    let staged = append_suffix(&exe, ".new");
    if staged.is_file() {
        let _ = fs::remove_file(&staged);
    }
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

/// The latest release, from GitHub when `RSSTUDIO_UPDATE_REPO` is configured.
pub fn check() -> Result<UpdateInfo> {
    if REPO.is_empty() {
        return Ok(UpdateInfo {
            current_version: CURRENT_VERSION.to_owned(),
            latest_version: CURRENT_VERSION.to_owned(),
            update_available: false,
            is_hotfix: false,
            current_build_id: CURRENT_BUILD_ID.to_owned(),
            latest_build_id: None,
            release_name: format!("R&S Studio by rinphetamin v{CURRENT_VERSION}"),
            release_url: String::new(),
            notes: "Standalone R&S Studio by rinphetamin preview build.".to_owned(),
            asset_url: None,
            asset_size: None,
            checksums_url: None,
            source: "Local".to_owned(),
        });
    }
    check_source(Source::GitHub)
}

fn check_source(source: Source) -> Result<UpdateInfo> {
    let client = http_client(Duration::from_secs(20))?;
    let response = client
        .get(source.latest_api())
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .with_context(|| format!("Checking {} for R&S Studio updates", source.name()))?;
    // Follow /latest without fetching the release HTML or spending another API request.
    check_response(source, response, || {
        client.head(source.latest_page()).send()
    })
}

// Only accept one version segment from the configured repository. Never splice
// arbitrary redirect paths, credentials or query strings into download URLs.
fn github_release_tag<'a>(repo: &str, url: &'a Url) -> Option<&'a str> {
    if url.scheme() != "https"
        || url.host_str() != Some("github.com")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let path = url.path().strip_suffix('/').unwrap_or(url.path());
    let (prefix, tag) = path.rsplit_once("/releases/tag/")?;
    if !prefix.strip_prefix('/')?.eq_ignore_ascii_case(repo)
        || !tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        || tag.ends_with('-')
    {
        return None;
    }
    parse_semver(tag)?;
    Some(tag)
}

// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.
// Pin both downloads to the same tag. The normal SHA-256 check is mandatory
// even when the REST API could not supply asset metadata.
fn github_page_info(page: Response) -> Result<UpdateInfo> {
    ensure!(
        page.status().is_success(),
        "GitHub releases page returned HTTP {}",
        page.status()
    );
    let tag = github_release_tag(REPO, page.url())
        .context("GitHub did not redirect to a valid release tag for this repository")?;
    let version = tag.trim_start_matches(['v', 'V']);
    let releases = format!("https://github.com/{REPO}/releases");
    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_owned(),
        latest_version: version.to_owned(),
        update_available: is_newer(CURRENT_VERSION, version),
        is_hotfix: false,
        current_build_id: CURRENT_BUILD_ID.to_owned(),
        latest_build_id: None,
        release_name: tag.to_owned(),
        release_url: format!("{releases}/tag/{tag}"),
        notes: String::new(),
        asset_url: Some(format!("{releases}/download/{tag}/{ASSET_NAME}")),
        asset_size: None,
        checksums_url: Some(format!("{releases}/download/{tag}/{CHECKSUMS_NAME}")),
        source: Source::GitHub.name().to_owned(),
    })
}

fn check_response(
    source: Source,
    response: Response,
    latest_page: impl FnOnce() -> reqwest::Result<Response>,
) -> Result<UpdateInfo> {
    let name = source.name();
    let status = response.status();
    if !status.is_success() {
        if matches!(
            status,
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
        ) || response
            .headers()
            .get("x-ratelimit-remaining")
            .is_some_and(|v| v == "0")
        {
            return latest_page()
                .context("Resolving the latest GitHub release")
                .and_then(github_page_info)
                .map_err(|e| {
                    anyhow!("{name} API returned HTTP {status}. Release fallback failed: {e:#}")
                });
        }
        bail!("{name} returned HTTP {status}");
    }
    let body = response
        .text()
        .with_context(|| format!("Reading the {name} release response"))?;
    let release: GitHubRelease = serde_json::from_str(&body)
        .with_context(|| format!("Parsing the {name} release metadata"))?;
    let latest_version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_owned();
    let asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(ASSET_NAME));
    let checksums = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(CHECKSUMS_NAME));
    let latest_build_id = extract_build_id(&release.body);
    let newer = is_newer(CURRENT_VERSION, &latest_version);
    let is_hotfix = !newer
        && asset.is_some()
        && is_same_version_hotfix(
            CURRENT_VERSION,
            &latest_version,
            CURRENT_BUILD_ID,
            latest_build_id.as_deref(),
            asset.map(|a| a.updated_at.as_str()),
        );
    let update_available = (newer || is_hotfix) && asset.is_some();

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_owned(),
        latest_version,
        update_available,
        is_hotfix,
        current_build_id: CURRENT_BUILD_ID.to_owned(),
        latest_build_id,
        release_name: if release.name.trim().is_empty() {
            release.tag_name
        } else {
            release.name
        },
        release_url: if release.html_url.is_empty() {
            source.latest_page()
        } else {
            release.html_url
        },
        notes: release.body,
        asset_url: asset.map(|a| a.browser_download_url.clone()),
        asset_size: asset.map(|a| a.size),
        checksums_url: checksums.map(|a| a.browser_download_url.clone()),
        source: name.to_owned(),
    })
}

fn emit_progress(app: &AppHandle, stage: &str, message: impl Into<String>, bytes: u64, total: Option<u64>) {
    let _ = app.emit(
        "update-progress",
        UpdateProgress {
            stage: stage.to_owned(),
            message: message.into(),
            bytes,
            total,
        },
    );
}

fn download_verified_zip(
    app: &AppHandle,
    client: &Client,
    info: &UpdateInfo,
    dir: &Path,
) -> Result<NamedTempFile> {
    let asset_url = info
        .asset_url
        .as_deref()
        .context("Release is missing rs-studio-win64.zip")?;
    ensure!(
        allowed_update_url(asset_url),
        "Refusing download from an unknown host"
    );

    let checksums_url = info
        .checksums_url
        .as_deref()
        .context("Release is missing SHA256SUMS.txt — cannot verify update integrity")?;
    ensure!(
        allowed_update_url(checksums_url),
        "Refusing checksums from an unknown host"
    );

    let label = if info.is_hotfix {
        format!("Hotfix v{}", info.latest_version)
    } else {
        format!("v{}", info.latest_version)
    };
    emit_progress(
        app,
        "checking",
        format!("Fetching checksums for {label}…"),
        0,
        info.asset_size,
    );
    let sums_resp = client
        .get(checksums_url)
        .send()
        .context("Downloading SHA256SUMS.txt")?;
    ensure!(
        sums_resp.status().is_success(),
        "SHA256SUMS.txt download returned HTTP {}",
        sums_resp.status()
    );
    let sums_text = sums_resp.text().context("Reading SHA256SUMS.txt")?;
    let expected_hash = parse_checksum(&sums_text, ASSET_NAME)
        .with_context(|| format!("SHA256SUMS.txt did not contain a SHA-256 entry for {ASSET_NAME}"))?;

    emit_progress(
        app,
        "downloading",
        format!("Downloading R&S Studio {label}…"),
        0,
        info.asset_size,
    );
    let mut response = client
        .get(asset_url)
        .send()
        .context("Downloading rs-studio-win64.zip")?;
    ensure!(
        response.status().is_success(),
        "Update download returned HTTP {}",
        response.status()
    );
    let total = response.content_length().or(info.asset_size);
    if let Some(len) = total {
        ensure!(len <= MAX_RELEASE_ZIP, "Update archive exceeds size limit");
    }

    let mut temp = NamedTempFile::new_in(dir)
        .or_else(|_| NamedTempFile::new())
        .context("Creating temporary download file")?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let mut last_emit = Instant::now();
    loop {
        let n = response
            .read(&mut buffer)
            .context("Reading update archive")?;
        if n == 0 {
            break;
        }
        downloaded += n as u64;
        ensure!(
            downloaded <= MAX_RELEASE_ZIP,
            "Update archive exceeded size limit"
        );
        hasher.update(&buffer[..n]);
        temp.write_all(&buffer[..n])
            .context("Writing update archive")?;
        if last_emit.elapsed() >= Duration::from_millis(100) {
            emit_progress(
                app,
                "downloading",
                format!("Downloading R&S Studio v{}…", info.latest_version),
                downloaded,
                total,
            );
            last_emit = Instant::now();
        }
    }
    temp.flush().context("Flushing update archive")?;
    temp.as_file_mut().seek(SeekFrom::Start(0))?;

    emit_progress(
        app,
        "verifying",
        "Verifying SHA-256 checksum…",
        downloaded,
        total,
    );
    let actual_hash = format!("{:x}", hasher.finalize());
    ensure!(
        actual_hash.eq_ignore_ascii_case(&expected_hash),
        "SHA-256 mismatch for {ASSET_NAME}: expected {expected_hash}, got {actual_hash}"
    );

    Ok(temp)
}

// Restrict shader-pack extraction to an explicit safe allowlist of current and
// planned plain-text declaration extensions (never a denylist that could miss
// shell-handled formats like .msc/.sct/.msix). apply_archive also requires
// a nonempty, matching DXIL in the same ZIP.
fn update_shader_name(name: &str) -> bool {
    let Some(ext) = crate::pcsetup::shader_extension(name) else {
        return false;
    };
    !name.bytes().any(|b| b.is_ascii_uppercase())
        && matches!(
            ext,
            "dxil"
                | "views"
                | "interface"
                | "cbvs"
                | "srvs"
                | "tsrvs"
                | "tuavs"
                | "uavs"
                | "samplers"
                | "roots"
                | "bindings"
                | "meta"
                | "manifest"
                | "json"
                | "toml"
                | "txt"
                | "cfg"
        )
}

fn allowed_mod_core_entry(trimmed: &str) -> bool {
    matches!(
        trimmed,
        "vise_core.dll"
            | "xinput1_4.dll"
            | "vise.ini"
            | "vise-bundle.json"
            | "profiles/1.0.2.1.json"
            | "profiles/natives.1.0.2.1.json"
            | "plugins/vise-luau.asi"
            | "plugins/vise-textures.asi"
            | "plugins/vise-vfs.asi"
            | "mods/ViceHook.dll"
            | "mods/ViceHook.ini"
            | "native/vise_core.dll"
            | "native/xinput1_4.dll"
            | "native/vise.ini"
            | "native/vise-bundle.json"
            | "native/profiles/1.0.2.1.json"
            | "native/profiles/natives.1.0.2.1.json"
            | "native/plugins/vise-luau.asi"
            | "native/plugins/vise-textures.asi"
            | "native/plugins/vise-vfs.asi"
    )
}

/// User-editable configs and optional toggleable DLLs that updates only seed when absent
/// (never overwriting user edits or re-enabling a disabled `ViceHook.dll`).
fn should_preserve_existing_mod_core_file(install_dir: &Path, rel: &Path) -> bool {
    let norm = rel.to_string_lossy().replace('\\', "/");
    match norm.as_str() {
        "vise.ini" | "native/vise.ini" | "mods/ViceHook.ini" => install_dir.join(rel).is_file(),
        "mods/ViceHook.dll" => {
            install_dir.join("mods/ViceHook.dll").is_file()
                || install_dir.join("mods/disabled/ViceHook.dll").is_file()
        }
        _ => false,
    }
}

/// Relative path allowed to be extracted from an R&S Studio release archive.
/// Never touches `data/`, `cache/`, runtime DLL folders, `launcher-config.json`, or game files. Of
/// `native/`, only the release's own files: what a start made there from the game (`render.pack` and
/// its like) stays, and `rinphetamin.exe` makes it again where a new version asks for that.
fn allowed_release_entry(raw: &str) -> Option<PathBuf> {
    let normalized = raw.replace('\\', "/");
    let trimmed = normalized.trim_start_matches("./");
    if trimmed.is_empty() || trimmed.ends_with('/') {
        return None;
    }
    let path = Path::new(trimmed);
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            _ => return None,
        }
    }
    if allowed_mod_core_entry(trimmed) {
        return Some(clean);
    }
    let mut iter = clean.components();
    let first = iter.next()?.as_os_str().to_str()?;
    let second = iter.next();
    match (first, second) {
        (
            "rinphetamin.exe" | "rinphetamin-launcher.exe" | "LICENSE" | "ATTRIBUTION.md"
            | "README.md" | "README.vi.md" | "CHANGELOG.md",
            None,
        ) => Some(clean),
        ("shader-replace", Some(file)) => {
            let name = file.as_os_str().to_str()?;
            let name = if crate::pcsetup::SHADER_SUBDIRS.contains(&name) {
                iter.next()?.as_os_str().to_str()?
            } else {
                name
            };
            (iter.next().is_none() && update_shader_name(name)).then_some(clean)
        }
        ("scripts" | "licenses" | "docs", Some(_)) => Some(clean),
        ("packages", Some(sub)) if sub.as_os_str() == "viethoa" && iter.next().is_some() => {
            Some(clean)
        }
        ("native", Some(_)) => crate::native::SHIPPED.contains(&trimmed).then_some(clean),
        _ => None,
    }
}

fn write_atomic_file(dest: &Path, bytes: &[u8]) -> Result<()> {
    let parent = dest
        .parent()
        .context("Missing destination parent directory")?;
    fs::create_dir_all(parent)
        .with_context(|| format!("Creating folder {}", parent.display()))?;
    let mut temp = NamedTempFile::new_in(parent)
        .with_context(|| format!("Creating temp file in {}", parent.display()))?;
    temp.write_all(bytes)
        .with_context(|| format!("Writing {}", dest.display()))?;
    temp.flush()?;
    temp.as_file().sync_all()?;
    match temp.persist(dest) {
        Ok(_) => Ok(()),
        Err(err) => {
            // On Windows `persist` fails if destination is read-only or locked; try explicit replace.
            let file = err.file;
            if dest.exists() {
                fs::remove_file(dest).with_context(|| {
                    format!(
                        "Could not replace {} — close R&S Studio / the game before updating",
                        dest.display()
                    )
                })?;
            }
            file.persist(dest)
                .map(|_| ())
                .map_err(|e| anyhow!("Replacing {}: {}", dest.display(), e.error))
        }
    }
}

// Keep the previous package until the new launcher actually starts.
// Publish the rollback directory with one rename, before the first live write.
const JOURNAL: &str = ".rsstudio-rollback";
#[derive(Serialize, Deserialize)]
struct Journal {
    launcher_sha: String,
    // Backups use indices, never paths from the ZIP.
    files: Vec<(PathBuf, Option<String>)>,
}

fn install_lock(root: &Path) -> Result<File> {
    let file = File::options().read(true).write(true).create(true).truncate(false)
        .open(root.join(".rsstudio-install.lock"))?;
    file.try_lock().context("Another R&S Studio installation is running")?;
    Ok(file)
}

fn sha_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn plan_rollback(root: &Path, launcher_sha: &str, paths: &[PathBuf]) -> Result<()> {
    let temp = tempfile::Builder::new().prefix(".rsstudio-backup-").tempdir_in(root)?;
    let mut files = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for path in paths {
        ensure!(seen.insert(path.as_os_str().to_ascii_lowercase()), "Duplicate update destination");
        let dest = root.join(path);
        let original = if dest.try_exists()? {
            let bytes = fs::read(&dest)?;
            let mut copy = File::create(temp.path().join(files.len().to_string()))?;
            copy.write_all(&bytes)?;
            copy.sync_all()?;
            Some(format!("{:x}", Sha256::digest(&bytes)))
        } else {
            None
        };
        files.push((path.clone(), original));
    }
    let journal = Journal { launcher_sha: launcher_sha.to_owned(), files };
    let mut manifest = File::create(temp.path().join("index.json"))?;
    serde_json::to_writer(&mut manifest, &journal)?;
    manifest.sync_all()?;
    drop(manifest);
    fs::rename(temp.path(), root.join(JOURNAL))?;
    Ok(())
}

fn recover(root: &Path, launched: Option<&Path>) -> Result<()> {
    let dir = root.join(JOURNAL);
    if !dir.try_exists()? { return Ok(()); }
    let info: Journal = serde_json::from_slice(&fs::read(dir.join("index.json"))?)?;
    let committed = match launched {
        Some(exe) => dir.join("complete").is_file() && format!("{:x}", Sha256::digest(fs::read(exe)?)) == info.launcher_sha,
        None => false,
    };
    if !committed {
        for (i, (path, old)) in info.files.iter().enumerate().rev() {
            let checked = allowed_release_entry(path.to_str().context("Invalid update path")?);
            // The journal also covers nested retired variants and pack markers.
            let retired = path.strip_prefix("shader-replace").is_ok_and(|inner| {
                inner
                    .components()
                    .all(|c| matches!(c, Component::Normal(_)))
                    && inner
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|name| {
                            name == ".shader-pack-version"
                                || update_shader_name(&name.to_ascii_lowercase())
                        })
            });
            ensure!(
                (checked.as_ref() == Some(path) || retired)
                    && path != Path::new("rinphetamin-launcher.exe"),
                "Unexpected rollback destination"
            );
            let dest = root.join(path);
            if let Some(expected) = old {
                let bytes = fs::read(dir.join(i.to_string()))?;
                ensure!(&format!("{:x}", Sha256::digest(&bytes)) == expected, "Damaged update backup");
                if fs::read(&dest).ok().as_ref() != Some(&bytes) {
                    write_atomic_file(&dest, &bytes)?;
                }
            } else if dest.try_exists()? {
                fs::remove_file(dest)?;
            }
        }
    }
    // A second interruption during cleanup can only leave an inert temp dir.
    let retired = tempfile::Builder::new().prefix(".rsstudio-done-").tempdir_in(root)?;
    fs::rename(dir, retired.path().join("completed"))?;
    Ok(())
}

pub fn recover_installation() -> Result<()> {
    let exe = std::env::current_exe()?;
    let root = exe.parent().context("Missing install directory")?;
    if root.join(JOURNAL).try_exists()? {
        let _lock = install_lock(root)?;
        recover(root, Some(&exe)).context("Restoring an interrupted R&S Studio update")?;
    }
    Ok(())
}
fn self_replace_executable(current_exe: &Path, new_bytes: &[u8]) -> Result<()> {
    let parent = current_exe
        .parent()
        .context("Current launcher path has no parent directory")?;
    let staged = append_suffix(current_exe, ".new");
    let backup = append_suffix(current_exe, ".old");

    {
        let mut f = File::create(&staged)
            .with_context(|| format!("Staging {}", staged.display()))?;
        f.write_all(new_bytes)
            .with_context(|| format!("Writing {}", staged.display()))?;
        f.sync_all()?;
    }

    if backup.exists() {
        let _ = fs::remove_file(&backup);
    }

    // Windows allows renaming a running executable on the same volume.
    fs::rename(current_exe, &backup).with_context(|| {
        format!(
            "Backing up running launcher in {} before replacement",
            parent.display()
        )
    })?;

    if let Err(err) = fs::rename(&staged, current_exe) {
        let _ = fs::rename(&backup, current_exe);
        let _ = fs::remove_file(&staged);
        return Err(err).with_context(|| format!("Installing updated {}", current_exe.display()));
    }

    Ok(())
}

// Walk only the packaged trees. Retired shaders use the same rollback
// journal as overwritten files. Never follow a symlink or junction.
fn collect_retired_shaders(
    root: &Path,
    relative: &Path,
    incoming: &std::collections::HashSet<std::ffi::OsString>,
    destinations: &mut Vec<PathBuf>,
) -> Result<()> {
    let dir = root.join("shader-replace").join(relative);
    let metadata = match fs::symlink_metadata(&dir) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        result => result?,
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            metadata.file_attributes() & 0x400 == 0,
            "Linked shader directory {}",
            dir.display()
        );
    }
    ensure!(
        metadata.is_dir(),
        "Invalid shader directory {}",
        dir.display()
    );
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let rel = relative.join(&name);
        let kind = entry.file_type()?;
        if (relative.as_os_str().is_empty()
            && crate::pcsetup::SHADER_SUBDIRS
                .iter()
                .any(|d| name.eq_ignore_ascii_case(d)))
            || (!relative.as_os_str().is_empty() && kind.is_dir())
        {
            collect_retired_shaders(root, &rel, incoming, destinations)?;
        } else if kind.is_file()
            && name.to_str().is_some_and(|n| {
                update_shader_name(&n.to_ascii_lowercase()) || n == ".shader-pack-version"
            })
            && !incoming.contains(&rel.as_os_str().to_ascii_lowercase())
        {
            destinations.push(Path::new("shader-replace").join(rel));
        }
    }
    Ok(())
}

/// Extract validated payload entries from `archive_file` into `install_dir`.
/// Returns any new `rinphetamin-launcher.exe` bytes separately so the caller can perform
/// self-replacement only after every non-launcher file (including `rinphetamin.exe`) succeeds.
fn apply_archive(archive_file: File, install_dir: &Path) -> Result<(Option<Vec<u8>>, bool)> {
    ensure!(!install_dir.join(JOURNAL).try_exists()?, "Restart R&S Studio to recover the previous update");
    let mut archive = ZipArchive::new(archive_file).context("Opening downloaded ZIP archive")?;
    let mut entries: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let mut launcher_bytes: Option<Vec<u8>> = None;
    let mut installed_vodka_exe = false;

    for i in 0..archive.len() {
        let mut member = archive.by_index(i).context("Reading ZIP entry")?;
        if member.is_dir() {
            continue;
        }
        let Some(rel) = allowed_release_entry(member.name()) else {
            // 0.5.1: a later release's new shader-replace/ folder is skipped, never the whole
            // update: 0.4.3 refused 0.5.0 that way for shader-replace/raw/. Nothing outside the
            // allow-list is written either way.
            if member.name().replace('\\', "/").trim_start_matches("./").starts_with("shader-replace/") {
                eprintln!("updater: skipping shader pack entry {} this launcher does not know", member.name());
            }
            continue;
        };
        if should_preserve_existing_mod_core_file(install_dir, &rel) {
            continue;
        }
        ensure!(
            member.size() <= MAX_RELEASE_MEMBER,
            "Archive member {} exceeds size limit",
            rel.display()
        );
        let mut bytes = Vec::with_capacity(member.size().min(MAX_RELEASE_MEMBER) as usize);
        member
            .by_ref()
            .take(MAX_RELEASE_MEMBER + 1)
            .read_to_end(&mut bytes)
            .with_context(|| format!("Extracting {}", rel.display()))?;
        ensure!(
            bytes.len() as u64 <= MAX_RELEASE_MEMBER,
            "Archive member {} exceeded size limit",
            rel.display()
        );
        if rel == Path::new("rinphetamin-launcher.exe") {
            launcher_bytes = Some(bytes);
        } else {
            if rel == Path::new("rinphetamin.exe") {
                installed_vodka_exe = true;
            }
            entries.push((rel, bytes));
        }
    }

    ensure!(
        !entries.is_empty() || launcher_bytes.is_some(),
        "Downloaded release archive contained no R&S Studio files"
    );

    // Replace rinphetamin.exe first so if an external game process holds a lock we abort cleanly
    // before touching shader-replace/ or the launcher executable.
    // The native version's files come next, for the same reason.
    entries.sort_by_key(|(rel, _)| match rel {
        rel if rel == Path::new("rinphetamin.exe") => 0,
        rel if rel.starts_with(crate::native::FOLDER) => 1,
        _ => 2,
    });

    // Track shipped shader-replace/ files so retired .dxil/.views files left over from
    // older releases are pruned once the new release is written.
    let mut new_shader_files = std::collections::HashSet::new();
    let mut destinations = Vec::new();
    for (rel, bytes) in &entries {
        destinations.push(rel.clone());
        if let Ok(inner) = rel.strip_prefix("shader-replace") {
            ensure!(!bytes.is_empty(), "Empty shader file {}", inner.display());
            new_shader_files.insert(inner.as_os_str().to_ascii_lowercase());
        }
    }
    let retained = destinations.len();
    if !new_shader_files.is_empty() {
        for name in &new_shader_files {
            let dxil = Path::new(name).file_name().context("Missing shader name")?;
            ensure!(
                new_shader_files.contains(Path::new(dxil).with_extension("dxil").as_os_str()),
                "Orphaned shader file {}",
                Path::new(name).display()
            );
        }
        collect_retired_shaders(
            install_dir,
            Path::new(""),
            &new_shader_files,
            &mut destinations,
        )?;
    }

    // The journal names the launcher that must start for the update to count: the new
    // one, or the running one when the archive carries none.
    let launcher_sha = match &launcher_bytes {
        Some(bytes) => sha_hex(bytes),
        None => sha_hex(&fs::read(std::env::current_exe()?)?),
    };
    plan_rollback(install_dir, &launcher_sha, &destinations)?;
    for (rel, bytes) in entries {
        write_atomic_file(&install_dir.join(rel), &bytes)?;
    }
    for rel in &destinations[retained..] {
        fs::remove_file(install_dir.join(rel))?;
    }
    File::create(install_dir.join(JOURNAL).join("complete"))?.sync_all()?;
    Ok((launcher_bytes, installed_vodka_exe))
}

/// Download, SHA-256 verify, extract, self-replace, and relaunch VODKA from the latest GitHub Release.
pub fn install_and_restart(app: &AppHandle, base: &Path, core_exe: &Path) -> Result<UpdateInfo> {
    let info = check()?;
    if !info.update_available {
        bail!("R&S Studio v{} is already up to date", info.current_version);
    }

    let current_exe = std::env::current_exe().context("Locating current launcher executable")?;
    let install_dir = if !core_exe.as_os_str().is_empty() {
        core_exe
            .parent()
            .map(Path::to_owned)
            .or_else(|| current_exe.parent().map(Path::to_owned))
            .context("Could not determine R&S Studio install directory")?
    } else {
        current_exe
            .parent()
            .map(Path::to_owned)
            .context("Could not determine R&S Studio install directory")?
    };

    let client = http_client(Duration::from_secs(300))?;
    let temp = download_verified_zip(app, &client, &info, &install_dir)?;

    emit_progress(
        app,
        "installing",
        format!("Installing R&S Studio v{}…", info.latest_version),
        0,
        None,
    );
    let archive_file = temp.reopen().context("Reopening downloaded update archive")?;
    let lock = install_lock(&install_dir)?;
    ensure!(!install_dir.join(JOURNAL).try_exists()?, "Restart to finish the previous update");
    let applied = apply_archive(archive_file, &install_dir).and_then(|(launcher_bytes, installed)| {
        if let Some(new_launcher) = &launcher_bytes {
            self_replace_executable(&current_exe, new_launcher)?;
        }
        Ok((launcher_bytes, installed))
    });
    let (launcher_bytes, installed_rinphetamin_exe) = match applied {
        Ok(done) => done,
        Err(error) => {
            recover(&install_dir, None).context("Update failed and recovery needs a restart")?;
            return Err(error);
        }
    };
    drop(temp);
    drop(lock);

    if installed_rinphetamin_exe {
        if let Ok(mut cfg) = Config::load(base) {
            if crate::config::migrate_core_exe(&mut cfg.paths, Some(&install_dir)) {
                let _ = cfg.save(base);
            }
        }
    }

    let mut relaunch_target = current_exe.clone();
    if let Some(new_launcher) = launcher_bytes {
        let canonical_launcher = install_dir.join("rinphetamin-launcher.exe");
        if canonical_launcher != current_exe {
            let _ = write_atomic_file(&canonical_launcher, &new_launcher);
            relaunch_target = canonical_launcher;
        }
    }

    emit_progress(
        app,
        "restarting",
        format!("Updated to v{} — restarting R&S Studio…", info.latest_version),
        0,
        None,
    );

    process::command(&relaunch_target)
        .spawn()
        .with_context(|| format!("Relaunching {}", relaunch_target.display()))?;
    app.exit(0);
    Ok(info)
}

/// Extract ONLY missing VISE / ViceHook mod-core files (and missing `scripts/lib/` helpers)
/// from a verified release archive without touching executables, saves, settings, or user mods.
fn extract_missing_mod_core_from_archive(
    archive_file: File,
    install_dir: &Path,
    missing: &[String],
) -> Result<Vec<String>> {
    let want: std::collections::HashSet<String> = missing
        .iter()
        .map(|s| s.replace('\\', "/").to_ascii_lowercase())
        .collect();
    let mut archive = ZipArchive::new(archive_file).context("Opening verified release archive")?;
    let mut restored = Vec::new();

    for i in 0..archive.len() {
        let mut member = archive.by_index(i).context("Reading ZIP entry")?;
        if member.is_dir() {
            continue;
        }
        let raw = member.name().replace('\\', "/");
        let trimmed = raw.trim_start_matches("./");
        let is_mod_core = allowed_mod_core_entry(trimmed);
        let is_luau_lib = trimmed.starts_with("scripts/lib/");
        if !is_mod_core && !is_luau_lib {
            continue;
        }
        let Some(rel) = allowed_release_entry(trimmed) else {
            continue;
        };
        let dest = install_dir.join(&rel);
        let key = trimmed.to_ascii_lowercase();
        let should_write = if is_luau_lib {
            !dest.is_file()
        } else if key == "mods/vicehook.dll" {
            want.contains(&key)
                && !install_dir.join("mods/ViceHook.dll").is_file()
                && !install_dir.join("mods/disabled/ViceHook.dll").is_file()
        } else if key == "mods/vicehook.ini" || key == "vise.ini" || key == "native/vise.ini" {
            !dest.is_file()
        } else {
            want.contains(&key) || !dest.is_file()
        };
        if !should_write {
            continue;
        }
        ensure!(
            member.size() <= MAX_RELEASE_MEMBER,
            "Archive member {} exceeds size limit",
            rel.display()
        );
        let mut bytes = Vec::with_capacity(member.size().min(MAX_RELEASE_MEMBER) as usize);
        member
            .by_ref()
            .take(MAX_RELEASE_MEMBER + 1)
            .read_to_end(&mut bytes)
            .with_context(|| format!("Reading {}", rel.display()))?;
        write_atomic_file(&dest, &bytes)?;
        if is_mod_core {
            restored.push(trimmed.replace('/', "\\"));
        }
    }
    Ok(restored)
}

/// Download the latest verified release archive from GitHub (`SHA256SUMS.txt` checked) and
/// restore only the missing mod-core files (VISE + ViceHook + Luau stdlib).
pub fn restore_missing_mod_core(
    app: &AppHandle,
    install_dir: &Path,
    missing: &[String],
) -> Result<Vec<String>> {
    if missing.is_empty() {
        return Ok(Vec::new());
    }
    let info = check()?;
    ensure!(
        info.asset_url.is_some() && info.checksums_url.is_some(),
        "Release server metadata is unavailable for mod-core repair"
    );
    let client = http_client(Duration::from_secs(300))?;
    let temp = download_verified_zip(app, &client, &info, install_dir)?;
    let archive_file = temp
        .reopen()
        .context("Reopening downloaded release archive")?;
    extract_missing_mod_core_from_archive(archive_file, install_dir, missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::ResponseBuilderExt;
    use tauri::http;
    use zip::write::SimpleFileOptions;


    #[test]
    fn shader_variant_folders_are_allowed() {
        for sub in ["nvidia-od", "raw"] {
            let entry = format!("shader-replace/{sub}/0123456789abcdef.compute.dxil");
            assert!(allowed_release_entry(&entry).is_some(), "{entry}");
        }
        assert!(allowed_release_entry("shader-replace/other/0123456789abcdef.compute.dxil").is_none());
        assert!(allowed_release_entry("shader-replace/raw/x/0123456789abcdef.compute.dxil").is_none());
    }
    #[test]
    fn latest_redirect_extracts_the_original_version_segment() {
        for (suffix, tag) in [
            ("v0.4.4", "v0.4.4"),
            ("V1.2.3-rc.1/", "V1.2.3-rc.1"),
            ("1.2.3?ref=latest#notes", "1.2.3"),
        ] {
            let url = Url::parse(&format!(
                "https://github.com/Owner/Port/releases/tag/{suffix}"
            ))
            .unwrap();
            assert_eq!(github_release_tag("owner/port", &url), Some(tag));
        }
    }

    #[test]
    fn latest_redirect_rejects_wrong_origin_repo_and_unsafe_tags() {
        for raw in [
            "http://github.com/o/p/releases/tag/v1",
            "https://github.com.evil.example/o/p/releases/tag/v1",
            "https://evil@github.com/o/p/releases/tag/v1",
            "https://github.com:8443/o/p/releases/tag/v1",
            "https://github.com/other/p/releases/tag/v1",
            "https://github.com/o/p2/releases/tag/v1",
            "https://github.com/o/p/releases/latest",
            "https://github.com/o/p/releases/tag/",
            "https://github.com/o/p/releases/tag/nightly",
            "https://github.com/o/p/releases/tag/v1.2.3-/file",
            "https://github.com/o/p/releases/tag/v1.2.3-rc%2Ffile",
            "https://github.com/o/p/releases/tag/v1.2.3-rc%5Cfile",
            "https://github.com/o/p/releases/tag/v1.2.3-",
        ] {
            assert_eq!(
                github_release_tag("o/p", &Url::parse(raw).unwrap()),
                None,
                "{raw}"
            );
        }
    }

    fn page_response(status: u16, path: &str) -> Response {
        http::Response::builder()
            .status(status)
            .url(Url::parse(&format!("https://github.com/{REPO}/releases/{path}")).unwrap())
            .body("")
            .unwrap()
            .into()
    }

    #[test]
    fn github_rate_limit_pins_both_downloads_to_the_redirect_tag() {
        for status in [403, 429, 503] {
            let mut api = http::Response::builder().status(status);
            if status == 503 {
                api = api.header("x-ratelimit-remaining", "0");
            }
            let info = check_response(Source::GitHub, api.body("limited").unwrap().into(), || {
                Ok(page_response(200, "tag/v99.1.2?ref=latest"))
            })
            .unwrap();
            let base = format!("https://github.com/{REPO}/releases");
            assert!(info.update_available);
            assert_eq!(info.latest_version, "99.1.2");
            assert_eq!(info.release_name, "v99.1.2");
            assert_eq!(info.release_url, format!("{base}/tag/v99.1.2"));
            assert_eq!(
                info.asset_url.unwrap(),
                format!("{base}/download/v99.1.2/rs-studio-win64.zip")
            );
            assert_eq!(
                info.checksums_url.unwrap(),
                format!("{base}/download/v99.1.2/SHA256SUMS.txt")
            );
            assert_eq!(info.asset_size, None);
            assert_eq!(info.source, Source::GitHub.name());
        }
        for version in ["0.0.0", CURRENT_VERSION] {
            let page = page_response(200, &format!("tag/v{version}"));
            assert!(!github_page_info(page).unwrap().update_available);
        }
    }

    #[test]
    fn github_fallback_reports_both_failures() {
        for (page, expected) in [
            (page_response(404, "tag/v1"), "404"),
            (page_response(200, "latest"), "valid release tag"),
        ] {
            let api = http::Response::builder().status(403).body("").unwrap();
            let err = check_response(Source::GitHub, api.into(), || Ok(page)).unwrap_err();
            let message = err.to_string();
            assert!(
                message.contains("403") && message.contains(expected),
                "{message}"
            );
        }
    }

    #[test]
    fn github_preserves_successful_metadata_and_unrelated_errors() {
        let no_page = || panic!("unexpected release fallback");
        let body = r#"{"tag_name":"v99.1.2","body":"notes","assets":[
            {"name":"rs-studio-win64.zip","browser_download_url":"https://github.com/zip","size":42}
        ]}"#;
        // The final request in the quota is still a successful API response.
        let api = http::Response::builder()
            .header("x-ratelimit-remaining", "0")
            .body(body)
            .unwrap();
        let info = check_response(Source::GitHub, api.into(), no_page).unwrap();
        assert_eq!(info.notes, "notes");
        assert_eq!(info.asset_size, Some(42));
        assert_eq!(info.asset_url.as_deref(), Some("https://github.com/zip"));
        assert!(info.checksums_url.is_none());
        for status in [200, 401, 404, 500, 503] {
            let api = http::Response::builder()
                .status(status)
                .body("invalid")
                .unwrap();
            assert!(check_response(Source::GitHub, api.into(), no_page).is_err());
        }
    }

    #[test]
    fn semver_ordering_handles_v_prefix_and_prereleases() {
        assert!(is_newer("0.1.1", "0.2.0"));
        assert!(is_newer("0.1.1", "v0.2.0"));
        assert!(is_newer("0.2.9", "0.2.10"));
        assert!(is_newer("0.2.0-beta.1", "0.2.0"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.2.0", "0.1.9"));
        assert!(!is_newer("0.2.0", "0.2.0-rc.1"));
        assert!(!is_newer("0.2.0", "not-a-version"));
    }

    // Run the exact updater replacement/launch path in a disposable directory.
    // A child running from the installed name replaces its own mapped image,
    // then launches the new one to process the committed journal.
    #[test]
    #[cfg(windows)]
    fn live_self_replace_and_relaunch() {
        const NAME: &str = "updater::tests::live_self_replace_and_relaunch";
        let exe = std::env::current_exe().unwrap();
        if exe.file_name().is_some_and(|n| n == "rinphetamin-launcher.exe")
            && exe.parent().unwrap().file_name().is_some_and(|n| n.to_string_lossy().starts_with("rsstudio-test-"))
        {
            let root = exe.parent().unwrap();
            if root.join(JOURNAL).exists() {
                recover_installation().unwrap();
                assert!(!root.join(JOURNAL).exists());
                assert_eq!(fs::read(root.join("rinphetamin.exe")).unwrap(), b"new core");
                fs::write(root.join("restarted"), b"ok").unwrap();
                return;
            }
            let mut bytes = fs::read(&exe).unwrap();
            // Harmless PE overlay distinguishes the two process images.
            bytes.extend_from_slice(b"RS-STUDIO test fixture");
            let lock = install_lock(root).unwrap();
            plan_rollback(root, &sha_hex(&bytes), &[PathBuf::from("rinphetamin.exe")]).unwrap();
            write_atomic_file(&root.join("rinphetamin.exe"), b"new core").unwrap();
            fs::write(root.join(JOURNAL).join("complete"), b"").unwrap();
            self_replace_executable(&exe, &bytes).unwrap();
            drop(lock);
            assert!(process::command(&exe).args(["--exact", NAME]).status().unwrap().success());
            return;
        }
        let temp = tempfile::Builder::new().prefix("rsstudio-test-").tempdir().unwrap();
        let target = temp.path().join("rinphetamin-launcher.exe");
        fs::copy(exe, &target).unwrap();
        fs::write(temp.path().join("rinphetamin.exe"), b"old core").unwrap();
        assert!(process::command(&target).args(["--exact", NAME]).status().unwrap().success());
        assert_eq!(fs::read(temp.path().join("restarted")).unwrap(), b"ok");
        assert!(append_suffix(&target, ".old").is_file());
    }

    #[test]
    fn recovery_is_repeatable_and_keeps_the_active_release_coherent() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let core = root.join("rinphetamin.exe");
        let launcher = root.join("rinphetamin-launcher.exe");
        let added = root.join("README.md");
        fs::write(&core, b"original").unwrap();
        fs::write(&launcher, b"old launcher").unwrap();
        let paths = vec![PathBuf::from("rinphetamin.exe"), PathBuf::from("README.md")];
        plan_rollback(root, &sha_hex(b"next"), &paths).unwrap();
        fs::write(&core, b"incomplete").unwrap();
        fs::write(&added, b"partial").unwrap();
        recover(root, Some(&launcher)).unwrap();
        recover(root, Some(&launcher)).unwrap();
        assert_eq!(fs::read(&core).unwrap(), b"original");
        assert!(!added.exists());
        plan_rollback(root, &sha_hex(b"next"), &paths).unwrap();
        fs::write(&core, b"complete").unwrap();
        fs::write(root.join(JOURNAL).join("complete"), b"").unwrap();
        fs::write(&launcher, b"next").unwrap();
        recover(root, Some(&launcher)).unwrap();
        assert_eq!(fs::read(&core).unwrap(), b"complete");
        assert!(!root.join(JOURNAL).exists());
        let _lock = install_lock(root).unwrap();
        assert!(install_lock(root).is_err());
    }

    #[test]
    fn parses_sha256sums_lines() {
        let hash = "6d8e088e9e26c112fccf49f4655b974637f537947412da59fe8942ec71a720ae";
        let text = format!("# release sums\n{hash}  rs-studio-win64.zip\n");
        assert_eq!(parse_checksum(&text, ASSET_NAME).as_deref(), Some(hash));
        let star = format!("{} *dist/rs-studio-win64.zip\n", hash.to_uppercase());
        assert_eq!(parse_checksum(&star, ASSET_NAME).as_deref(), Some(hash));
        assert_eq!(parse_checksum("badhash  rs-studio-win64.zip", ASSET_NAME), None);
    }

    #[test]
    fn release_stamps_reject_mixed_or_development_binaries() {
        let temp = tempfile::tempdir().unwrap();
        let exe = temp.path().join("rinphetamin.exe");
        let id = "123456abcdef-20261216000000";
        fs::write(&exe, format!("MZ...RSSTUDIO-BUILD-ID:{id};")).unwrap();
        assert_eq!(installed_build_id(&exe).as_deref(), Some(id));
        fs::write(
            &exe,
            format!("MZ...RSSTUDIO-BUILD-ID:{id};RSSTUDIO-BUILD-ID:000000abcdef-20261216000000;"),
        )
        .unwrap();
        assert_eq!(installed_build_id(&exe), None);
        fs::write(&exe, "MZ...RSSTUDIO-BUILD-ID:0.2.0-dev;").unwrap();
        assert_eq!(installed_build_id(&exe), None);
    }

    #[test]
    fn orphaned_sidecars_abort_before_the_update_is_published() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::write(root.join("rinphetamin.exe"), b"original").unwrap();
        let zip = root.join("partial.zip");
        let mut archive = zip::ZipWriter::new(File::create(&zip).unwrap());
        archive
            .start_file("rinphetamin.exe", SimpleFileOptions::default())
            .unwrap();
        archive.write_all(b"replacement").unwrap();
        archive
            .start_file(
                "shader-replace/0123456789abcdef.compute.tuavs",
                SimpleFileOptions::default(),
            )
            .unwrap();
        archive.write_all(b"declaration").unwrap();
        drop(archive.finish().unwrap());
        let error = apply_archive(File::open(zip).unwrap(), root).unwrap_err();
        assert!(error.to_string().contains("Orphaned shader file"));
        assert_eq!(fs::read(root.join("rinphetamin.exe")).unwrap(), b"original");
        assert!(!root.join(JOURNAL).exists());
    }

    #[test]
    fn shader_update_prunes_retired_variants_and_rolls_back_all_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let dir = root.join("shader-replace");
        fs::create_dir_all(dir.join("nvidia-od/old")).unwrap();
        let stale = [
            "123456789abcdef0.compute.cbvs",
            "nvidia-od/123456789abcdef0.compute.dxil",
            "nvidia-od/old/123456789abcdef0.compute.views",
            ".shader-pack-version",
        ];
        for name in stale {
            fs::write(dir.join(name), b"old").unwrap();
        }
        fs::write(dir.join("notes.txt"), b"keep").unwrap();
        let zip = root.join("release.zip");
        let mut archive = zip::ZipWriter::new(File::create(&zip).unwrap());
        let stem = "191ecaed66eea3b1.compute";
        for ext in [
            "dxil",
            "cbvs",
            "srvs",
            "tsrvs",
            "tuavs",
            "views",
            "interface",
        ] {
            archive
                .start_file(
                    format!("shader-replace/{stem}.{ext}"),
                    SimpleFileOptions::default(),
                )
                .unwrap();
            archive.write_all(b"new").unwrap();
        }
        archive
            .start_file(
                format!("shader-replace/nvidia-od/{stem}.dxil"),
                SimpleFileOptions::default(),
            )
            .unwrap();
        archive.write_all(b"variant").unwrap();
        drop(archive.finish().unwrap());
        apply_archive(File::open(zip).unwrap(), root).unwrap();
        for name in stale {
            assert!(!dir.join(name).exists());
        }
        assert_eq!(fs::read(dir.join("notes.txt")).unwrap(), b"keep");
        assert_eq!(
            fs::read(dir.join(format!("nvidia-od/{stem}.dxil"))).unwrap(),
            b"variant"
        );
        recover(root, None).unwrap();
        for name in stale {
            assert_eq!(fs::read(dir.join(name)).unwrap(), b"old");
        }
        assert!(!dir.join(format!("nvidia-od/{stem}.dxil")).exists());
    }

    /// A package as scripts/build-release.ps1 made it, over an older install: everything in it arrives, what it no longer
    /// has goes, and what is the player's stays. RSSTUDIO_TEST_ZIP names the package.
    #[test]
    #[ignore = "needs a built package"]
    fn a_built_package_updates_an_older_install() {
        let zip = std::env::var_os("RSSTUDIO_TEST_ZIP").expect("RSSTUDIO_TEST_ZIP");
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let put = |name: &str, bytes: &[u8]| {
            fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            fs::write(root.join(name), bytes).unwrap();
        };
        let mine = ["native/render.pack", "native/render.pack.from", "native/rinphetamin.exe", "native/prepared.txt", "mods/some.dll", "dlss/nvngx_dlss.dll", "ultrawide/uw-options.ini", "bindings.ini"];
        let retired = ["dxil", "cbvs", "srvs", "tsrvs"].map(|ext| format!("shader-replace/7e39ed4b99383eeb.pixel.{ext}"));
        let shipped = crate::native::SHIPPED;
        for name in mine.into_iter().chain(retired.iter().map(String::as_str)).chain(shipped).chain(["rinphetamin.exe"]) {
            put(name, b"old");
        }
        let (launcher, installed) = apply_archive(File::open(&zip).unwrap(), root).unwrap();
        assert!(installed && launcher.is_some_and(|bytes| bytes.starts_with(b"MZ")));
        let mut archive = ZipArchive::new(File::open(&zip).unwrap()).unwrap();
        let (mut arrived, mut left_out) = (0, Vec::new());
        for i in 0..archive.len() {
            let mut member = archive.by_index(i).unwrap();
            let (name, mut bytes) = (member.name().to_owned(), Vec::new());
            member.read_to_end(&mut bytes).unwrap();
            if fs::read(root.join(&name)).is_ok_and(|there| there == bytes) { arrived += 1 } else { left_out.push(name) }
        }
        assert_eq!(left_out, ["rinphetamin-launcher.exe"], "(that one is replaced on its own)");
        assert!(arrived > 400, "{arrived}");
        assert!(retired.iter().all(|name| !root.join(name).exists()));
        assert!(mine.iter().all(|name| fs::read(root.join(name)).unwrap() == b"old"));
        recover(root, None).unwrap();
        assert!(retired.iter().all(|name| fs::read(root.join(name)).unwrap() == b"old"));
        assert!(shipped.iter().all(|name| fs::read(root.join(name)).unwrap() == b"old"));
    }

    #[test]
    fn archive_extraction_updates_release_files_and_preserves_user_data() {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("data");
        fs::create_dir_all(&data_dir).unwrap();
        let save_file = data_dir.join("settings.ini");
        fs::write(&save_file, b"heat_haze=off\n").unwrap();

        let native = dir.path().join("native");
        fs::create_dir_all(&native).unwrap();
        for made in ["render.pack", "render.pipelines", "rinphetamin.exe"] {
            fs::write(native.join(made), b"MADE").unwrap();
        }
        fs::write(native.join("rinphetamin_native.dll"), b"OLD").unwrap();

        let zip_path = dir.path().join("release.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            zw.start_file("rinphetamin.exe", opts).unwrap();
            zw.write_all(b"NEW-RS-CORE").unwrap();
            zw.start_file("rinphetamin-launcher.exe", opts).unwrap();
            zw.write_all(b"NEW-LAUNCHER").unwrap();
            zw.start_file("shader-replace/0123456789abcdef.pixel.dxil", opts)
                .unwrap();
            zw.write_all(b"SHADER").unwrap();
            for name in crate::native::SHIPPED {
                zw.start_file(name, opts).unwrap();
                zw.write_all(b"NEW-NATIVE").unwrap();
            }
            // What a native start makes on the player's PC is never a release's to bring.
            for name in ["native/render.pack", "native/rinphetamin.exe", "native/D3D12/other.dll", "native/x/rinphetamin_native.dll"] {
                zw.start_file(name, opts).unwrap();
                zw.write_all(b"OVERWRITE").unwrap();
            }
            // Disallowed entries (traversal and user data) must be ignored.
            zw.start_file("../escape.txt", opts).unwrap();
            zw.write_all(b"NOPE").unwrap();
            zw.start_file("data/settings.ini", opts).unwrap();
            zw.write_all(b"OVERWRITE").unwrap();
            zw.finish().unwrap();
        }

        let (launcher, installed_core) =
            apply_archive(File::open(&zip_path).unwrap(), dir.path()).unwrap();
        assert!(installed_core);
        assert_eq!(launcher.as_deref(), Some(b"NEW-LAUNCHER".as_slice()));
        assert_eq!(fs::read(dir.path().join("rinphetamin.exe")).unwrap(), b"NEW-RS-CORE");
        assert_eq!(
            fs::read(dir.path().join("shader-replace/0123456789abcdef.pixel.dxil")).unwrap(),
            b"SHADER"
        );
        for name in crate::native::SHIPPED {
            assert_eq!(fs::read(dir.path().join(name)).unwrap(), b"NEW-NATIVE", "{name}");
        }
        for made in ["render.pack", "render.pipelines", "rinphetamin.exe"] {
            assert_eq!(fs::read(native.join(made)).unwrap(), b"MADE", "{made}");
        }
        assert!(!native.join("D3D12/other.dll").exists() && !native.join("x").exists());
        // User data untouched!
        assert_eq!(fs::read(&save_file).unwrap(), b"heat_haze=off\n");
        assert!(!dir.path().parent().unwrap().join("escape.txt").exists());
    }

    #[test]
    fn mod_core_update_and_repair_preserve_user_choices() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("mods/disabled")).unwrap();
        fs::write(root.join("vise.ini"), b"custom_vise_ini=1\n").unwrap();
        fs::write(root.join("mods/disabled/ViceHook.dll"), b"user-disabled-vh").unwrap();

        let zip_path = root.join("modcore.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            for (name, body) in [
                ("rinphetamin.exe", &b"CORE"[..]),
                ("vise_core.dll", &b"VISE-CORE"[..]),
                ("xinput1_4.dll", &b"XINPUT"[..]),
                ("vise.ini", &b"default_vise_ini=1\n"[..]),
                ("profiles/1.0.2.1.json", &b"{}"[..]),
                ("plugins/vise-luau.asi", &b"LUAU"[..]),
                ("mods/ViceHook.dll", &b"NEW-VH"[..]),
                ("mods/ViceHook.ini", &b"[updates]\ncheck=0\n"[..]),
                ("scripts/lib/vise_helpers.luau", &b"return {}"[..]),
            ] {
                zw.start_file(name, opts).unwrap();
                zw.write_all(body).unwrap();
            }
            zw.finish().unwrap();
        }

        // Targeted repair restores missing xinput1_4.dll & Luau stdlib, does NOT touch rinphetamin.exe
        // or overwrite user vise.ini or re-enable disabled ViceHook.dll.
        let restored = extract_missing_mod_core_from_archive(
            File::open(&zip_path).unwrap(),
            root,
            &["xinput1_4.dll".to_owned(), "mods\\ViceHook.dll".to_owned()],
        )
        .unwrap();
        assert!(restored.iter().any(|p| p == "xinput1_4.dll"));
        assert!(!root.join("rinphetamin.exe").exists());
        assert_eq!(fs::read(root.join("xinput1_4.dll")).unwrap(), b"XINPUT");
        assert_eq!(fs::read(root.join("vise.ini")).unwrap(), b"custom_vise_ini=1\n");
        assert!(!root.join("mods/ViceHook.dll").exists());
        assert!(root.join("mods/disabled/ViceHook.dll").is_file());
        assert_eq!(
            fs::read(root.join("scripts/lib/vise_helpers.luau")).unwrap(),
            b"return {}"
        );
    }

    #[test]
    fn allowed_github_hosts_rejects_untrusted_urls() {
        assert!(allowed_update_url(
            "https://github.com/skuza-oss/vodka/releases/download/v0.2.0/vodka-win64.zip"
        ));
        assert!(allowed_update_url(
            "https://objects.githubusercontent.com/abc/vodka-win64.zip"
        ));
        assert!(!allowed_update_url("http://github.com/skuza-oss/vodka"));
        assert!(allowed_update_url(
            "https://git.gtahub.st/attachments/0b5a598c-ceb8-453a-b96b-795148bcf850"
        ));
        assert!(!allowed_update_url("https://git.gtahub.st.evil.example/x.zip"));
        assert!(!allowed_update_url("https://evil.example.com/vodka-win64.zip"));
    }

    #[test]
    fn allowed_release_entry_permits_only_safe_viethoa_package_paths() {
        assert!(allowed_release_entry("packages/viethoa/rinphetamin-VietHoa.dll").is_some());
        assert!(allowed_release_entry("packages/viethoa/RSStudio-VietHoa/text/data.dtx").is_some());
        assert!(allowed_release_entry("packages/other/evil.dll").is_none());
        assert!(allowed_release_entry("packages/viethoa/../evil.dll").is_none());
    }

    #[test]
    fn bundled_mod_core_24_entries_all_allowed_and_extracted_safely() {
        let entries: &[(&str, &[u8])] = &[
            ("vise_core.dll", b"CORE"),
            ("xinput1_4.dll", b"XINPUT"),
            ("vise.ini", b"[vise]\ntick_hz=60\n"),
            ("vise-bundle.json", b"{}"),
            ("profiles/1.0.2.1.json", b"{}"),
            ("profiles/natives.1.0.2.1.json", b"{}"),
            ("plugins/vise-luau.asi", b"LUAU"),
            ("plugins/vise-textures.asi", b"TEX"),
            ("plugins/vise-vfs.asi", b"VFS"),
            ("mods/ViceHook.dll", b"VH"),
            ("mods/ViceHook.ini", b"[updates]\ncheck=1\n"),
            ("scripts/lib/vise_helpers.luau", b"return {}"),
            ("scripts/lib/vise_test.luau", b"return {}"),
            ("licenses/VISE.txt", b"MIT"),
            ("licenses/vicehook.txt", b"MIT"),
            ("native/vise_core.dll", b"CORE"),
            ("native/xinput1_4.dll", b"XINPUT"),
            ("native/vise.ini", b"[vise]\ntick_hz=60\n"),
            ("native/vise-bundle.json", b"{}"),
            ("native/profiles/1.0.2.1.json", b"{}"),
            ("native/profiles/natives.1.0.2.1.json", b"{}"),
            ("native/plugins/vise-luau.asi", b"LUAU"),
            ("native/plugins/vise-textures.asi", b"TEX"),
            ("native/plugins/vise-vfs.asi", b"VFS"),
        ];
        assert_eq!(entries.len(), 24);
        for (name, _) in entries {
            assert!(allowed_release_entry(name).is_some(), "disallowed entry: {name}");
        }

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("mods/disabled")).unwrap();
        fs::create_dir_all(root.join("native")).unwrap();
        fs::write(root.join("vise.ini"), b"user_vise=1\n").unwrap();
        fs::write(root.join("native/vise.ini"), b"user_native_vise=1\n").unwrap();
        fs::write(root.join("mods/ViceHook.ini"), b"user_vh=1\n").unwrap();
        fs::write(root.join("mods/disabled/ViceHook.dll"), b"DISABLED").unwrap();

        let zip_path = root.join("release.zip");
        {
            let mut zip = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            for (name, body) in entries {
                zip.start_file(*name, opts).unwrap();
                zip.write_all(body).unwrap();
            }
            zip.finish().unwrap();
        }
        let missing: Vec<String> = entries.iter().map(|(n, _)| (*n).to_owned()).collect();
        let restored = extract_missing_mod_core_from_archive(fs::File::open(&zip_path).unwrap(), root, &missing).unwrap();
        assert!(restored.contains(&"vise_core.dll".to_owned()));
        assert!(restored.contains(&"native\\plugins\\vise-vfs.asi".to_owned()));
        assert_eq!(fs::read(root.join("vise.ini")).unwrap(), b"user_vise=1\n");
        assert_eq!(fs::read(root.join("native/vise.ini")).unwrap(), b"user_native_vise=1\n");
        assert_eq!(fs::read(root.join("mods/ViceHook.ini")).unwrap(), b"user_vh=1\n");
        assert!(!root.join("mods/ViceHook.dll").exists());
        assert!(root.join("mods/disabled/ViceHook.dll").is_file());
    }

    #[test]
    fn extract_build_id_ignores_sha256_and_picks_newest() {
        let sha = "221d19be8f926aa64c3378d41c23f2915dca83eee1cd47965edfea3a40ada6f5";
        let glued = "aaaa5b2895efcfcb-20261230191254bbbb";
        let notes = format!(
            "Old build: `4a529cb0fe86-20261230181755`\n\
             Glued: {glued}\n\
             Current Build ID `abcdef123456-20261231063000`\n\
             SHA-256: `{sha}`"
        );
        assert_eq!(
            extract_build_id(&notes).as_deref(),
            Some("abcdef123456-20261231063000")
        );
        assert_eq!(extract_build_id(sha), None);
        assert_eq!(extract_build_id(glued), None);
        assert_eq!(parse_build_id("1.2.3-dev"), None);
    }

    #[test]
    fn same_version_hotfix_detects_newer_build_id_and_stops_after_update() {
        let cur = "5b2895efcfcb-20261230191254";
        let newer = "a1b2c3d4e5f6-20261231063000";
        let older = "4a529cb0fe86-20261230181755";
        assert!(is_same_version_hotfix("1.2.3", "1.2.3", cur, Some(newer), None));
        assert!(!is_same_version_hotfix("1.2.3", "1.2.3", newer, Some(newer), None));
        assert!(!is_same_version_hotfix("1.2.3", "1.2.3", cur, Some(cur), None));
        assert!(!is_same_version_hotfix("1.2.3", "1.2.3", cur, Some(older), None));
        assert!(!is_same_version_hotfix("1.2.3", "1.2.3", "1.2.3-dev", Some(newer), None));
        assert!(!is_same_version_hotfix("1.2.2", "1.2.3", cur, Some(newer), None));
        // Fallback to asset updated_at only when >= 1 hour newer than build timestamp.
        assert!(is_same_version_hotfix(
            "1.2.3",
            "1.2.3",
            cur,
            None,
            Some("2026-12-30T21:12:54Z")
        ));
        assert!(!is_same_version_hotfix(
            "1.2.3",
            "1.2.3",
            cur,
            None,
            Some("2026-12-30T19:27:54Z")
        ));
    }

    /// Network: `cargo test -- --ignored github_release_is_usable`.
    #[test]
    #[ignore]
    fn github_release_is_usable() {
        let source = Source::GitHub;
        let client = http_client(Duration::from_secs(20)).unwrap();
        let limited = http::Response::builder().status(403).body("").unwrap();
        let fallback = check_response(source, limited.into(), || {
            client.head(source.latest_page()).send()
        })
        .expect("GitHub release redirect");
        for url in [&fallback.asset_url, &fallback.checksums_url] {
            let response = client.head(url.as_deref().unwrap()).send().unwrap();
            assert!(response.status().is_success(), "{}", response.status());
        }
        for info in [
            fallback,
            check_source(source).expect("GitHub release check"),
        ] {
            assert_eq!(info.source, source.name());
            assert!(info.asset_url.as_deref().is_some_and(allowed_update_url));
            assert!(
                info.checksums_url
                    .as_deref()
                    .is_some_and(allowed_update_url)
            );
            println!(
                "github latest v{} {:?}",
                info.latest_version, info.asset_url
            );
        }
    }
}
