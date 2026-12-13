use serde::Deserialize;
use std::fs;
use std::ptr;
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{GetLastError, HWND};
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
    WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
    WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_OWNER: &str = "thahnpahm";
pub const GITHUB_REPO: &str = "unikey-rs";

const MAX_API_BYTES: usize = 2 * 1024 * 1024;
const MAX_DOWNLOAD_BYTES: usize = 100 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub setup_url: Option<String>,
    pub portable_url: Option<String>,
    pub html_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckResult {
    UpToDate { current: String },
    UpdateAvailable(ReleaseInfo),
    Error(String),
}

static PENDING_UPDATE_RESULT: Mutex<Option<(UpdateCheckResult, bool)>> = Mutex::new(None);

#[derive(Deserialize)]
struct GitHubAsset {
    name: Option<String>,
    browser_download_url: Option<String>,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: Option<String>,
    body: Option<String>,
    html_url: Option<String>,
    assets: Option<Vec<GitHubAsset>>,
}

/// Parses a semantic version tag like `"v1.2.3"`, `"V1.2.3"`, or `"1.2.3"` into `(major, minor, patch)`.
pub fn parse_version(tag: &str) -> Option<(u32, u32, u32)> {
    let trimmed = tag.trim();
    let without_v = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let core = without_v.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major_str = parts.next()?;
    let minor_str = parts.next()?;
    let patch_str = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    if !is_ascii_digits(major_str) || !is_ascii_digits(minor_str) || !is_ascii_digits(patch_str) {
        return None;
    }
    let major: u32 = major_str.parse().ok()?;
    let minor: u32 = minor_str.parse().ok()?;
    let patch: u32 = patch_str.parse().ok()?;
    Some((major, minor, patch))
}

fn is_ascii_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// Returns `true` if `latest` parses to a strictly higher `(major, minor, patch)` than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_version(current), parse_version(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

/// Parses a GitHub Releases API JSON payload into `ReleaseInfo`.
pub fn parse_release_json(json: &str) -> Result<ReleaseInfo, String> {
    let raw: GitHubRelease =
        serde_json::from_str(json).map_err(|e| format!("Invalid release JSON: {e}"))?;

    let tag = raw.tag_name.unwrap_or_default().trim().to_string();
    if tag.is_empty() {
        return Err("Missing release tag_name".to_string());
    }
    let (maj, min, pat) =
        parse_version(&tag).ok_or_else(|| format!("Invalid release version tag: {tag}"))?;
    let version = format!("{maj}.{min}.{pat}");

    let notes = raw.body.unwrap_or_default();
    let html_url = raw
        .html_url
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| {
            format!("https://github.com/{GITHUB_OWNER}/{GITHUB_REPO}/releases/tag/{tag}")
        });

    let mut setup_url: Option<String> = None;
    let mut setup_fallback_exe: Option<String> = None;
    let mut portable_url: Option<String> = None;

    for asset in raw.assets.unwrap_or_default() {
        let name = asset.name.unwrap_or_default();
        let url = asset.browser_download_url.unwrap_or_default();
        if name.trim().is_empty() || url.trim().is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".exe") {
            if lower.contains("setup") || lower.contains("installer") {
                if setup_url.is_none() {
                    setup_url = Some(url);
                }
            } else if lower.contains("portable") {
                if portable_url.is_none() {
                    portable_url = Some(url);
                }
            } else if setup_fallback_exe.is_none() {
                setup_fallback_exe = Some(url);
            }
        } else if lower.ends_with(".zip") || lower.contains("portable") {
            if portable_url.is_none() {
                portable_url = Some(url);
            }
        }
    }

    Ok(ReleaseInfo {
        version,
        tag,
        notes,
        setup_url: setup_url.or(setup_fallback_exe),
        portable_url,
        html_url,
    })
}

/// Synchronously checks GitHub Releases for a newer version of UniKey-RS.
pub fn check_for_updates_sync() -> UpdateCheckResult {
    let url = format!("https://api.github.com/repos/{GITHUB_OWNER}/{GITHUB_REPO}/releases/latest");
    let bytes = match winhttp_get_bytes(
        &url,
        Some("Accept: application/vnd.github+json\r\n"),
        MAX_API_BYTES,
        30_000,
    ) {
        Ok(b) => b,
        Err(e) => return UpdateCheckResult::Error(e),
    };

    let body = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => return UpdateCheckResult::Error(format!("Invalid UTF-8 response: {e}")),
    };

    match parse_release_json(&body) {
        Ok(info) => {
            if is_newer_version(CURRENT_VERSION, &info.version) {
                UpdateCheckResult::UpdateAvailable(info)
            } else {
                UpdateCheckResult::UpToDate {
                    current: CURRENT_VERSION.to_string(),
                }
            }
        }
        Err(e) => UpdateCheckResult::Error(e),
    }
}

/// Spawns a background thread to check for updates, stores `(result, silent)` in a mutex,
/// and notifies `hwnd` with `PostMessageW(hwnd, msg_id, 0, 0)`.
pub fn check_for_updates_async(hwnd: isize, msg_id: u32, silent: bool) {
    std::thread::spawn(move || {
        let result = check_for_updates_sync();
        {
            let mut guard = PENDING_UPDATE_RESULT
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = Some((result, silent));
        }
        if hwnd != 0 {
            unsafe {
                PostMessageW(hwnd as HWND, msg_id, 0, 0);
            }
        }
    });
}

/// Takes the most recent pending asynchronous update check result, if any.
pub fn take_pending_update_result() -> Option<(UpdateCheckResult, bool)> {
    let mut guard = PENDING_UPDATE_RESULT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.take()
}

/// Downloads the installer from `info.setup_url` into `%TEMP%\UniKey-RS-Setup-<version>.exe`,
/// verifies the PE `MZ` header, and launches it silently.
pub fn download_and_install_update(info: &ReleaseInfo) -> Result<String, String> {
    let setup_url = info
        .setup_url
        .as_deref()
        .filter(|u| !u.trim().is_empty())
        .ok_or_else(|| "No installer asset URL available for this release.".to_string())?;

    if !setup_url.starts_with("https://") {
        return Err("Installer download URL must use HTTPS.".to_string());
    }

    let bytes = winhttp_get_bytes(setup_url, None, MAX_DOWNLOAD_BYTES, 120_000)?;
    if bytes.len() < 2 || &bytes[..2] != b"MZ" {
        return Err("Downloaded installer is empty or not a valid Windows executable.".to_string());
    }

    let safe_ver: String = info
        .version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let version_part = if safe_ver.is_empty() {
        "latest"
    } else {
        &safe_ver
    };

    let dest_path = std::env::temp_dir().join(format!("UniKey-RS-Setup-{version_part}.exe"));
    fs::write(&dest_path, &bytes)
        .map_err(|e| format!("Failed to write installer to {}: {e}", dest_path.display()))?;

    std::process::Command::new(&dest_path)
        .args(["/SILENT", "/CLOSEAPPLICATIONS", "/RESTARTAPPLICATIONS"])
        .spawn()
        .map_err(|e| format!("Failed to launch installer {}: {e}", dest_path.display()))?;

    Ok(dest_path.to_string_lossy().into_owned())
}

struct WinHttpHandle(*mut core::ffi::c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn winhttp_error(context: &str) -> String {
    let code = unsafe { GetLastError() };
    format!("{context} (WinHTTP error {code})")
}

fn parse_https_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| format!("Only HTTPS URLs are supported: {url}"))?;
    let without_fragment = rest.split('#').next().unwrap_or(rest);

    let (authority, path) = if let Some(idx) = without_fragment.find('/') {
        (&without_fragment[..idx], without_fragment[idx..].to_string())
    } else if let Some(idx) = without_fragment.find('?') {
        (
            &without_fragment[..idx],
            format!("/{}", &without_fragment[idx..]),
        )
    } else {
        (without_fragment, "/".to_string())
    };

    if authority.is_empty() {
        return Err(format!("Missing host in URL: {url}"));
    }

    let (host, port) = if authority.starts_with('[') {
        if let Some(end) = authority.find(']') {
            let host_part = &authority[..=end];
            let rem = &authority[end + 1..];
            if let Some(port_str) = rem.strip_prefix(':') {
                let port = port_str
                    .parse::<u16>()
                    .map_err(|_| format!("Invalid port in URL: {url}"))?;
                (host_part.to_string(), port)
            } else if rem.is_empty() {
                (host_part.to_string(), 443)
            } else {
                return Err(format!("Invalid host authority in URL: {url}"));
            }
        } else {
            return Err(format!("Malformed IPv6 host in URL: {url}"));
        }
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        let port = p
            .parse::<u16>()
            .map_err(|_| format!("Invalid port in URL: {url}"))?;
        (h.to_string(), port)
    } else {
        (authority.to_string(), 443)
    };

    if host.is_empty() {
        return Err(format!("Empty host in URL: {url}"));
    }

    Ok((host, port, path))
}

fn resolve_redirect_url(current_host: &str, current_port: u16, location: &str) -> Result<String, String> {
    let loc = location.trim();
    if loc.starts_with("https://") {
        Ok(loc.to_string())
    } else if loc.starts_with("http://") {
        Err("Insecure HTTP redirect is not allowed.".to_string())
    } else if loc.starts_with("//") {
        Ok(format!("https:{loc}"))
    } else if loc.starts_with('/') {
        if current_port == 443 {
            Ok(format!("https://{current_host}{loc}"))
        } else {
            Ok(format!("https://{current_host}:{current_port}{loc}"))
        }
    } else {
        Err(format!("Unsupported redirect Location: {loc}"))
    }
}

fn query_location_header(hrequest: *mut core::ffi::c_void) -> Result<String, String> {
    let mut byte_len: u32 = 0;
    unsafe {
        WinHttpQueryHeaders(
            hrequest,
            WINHTTP_QUERY_LOCATION,
            ptr::null(),
            ptr::null_mut(),
            &mut byte_len,
            ptr::null_mut(),
        );
    }
    if byte_len == 0 {
        return Err(winhttp_error("Missing Location header on redirect"));
    }
    let mut buf = vec![0u16; (byte_len as usize / 2) + 1];
    let ok = unsafe {
        WinHttpQueryHeaders(
            hrequest,
            WINHTTP_QUERY_LOCATION,
            ptr::null(),
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            &mut byte_len,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(winhttp_error("Failed to read Location header"));
    }
    let len_u16 = (byte_len as usize / 2).min(buf.len());
    Ok(String::from_utf16_lossy(&buf[..len_u16])
        .trim_end_matches('\0')
        .to_string())
}

fn winhttp_get_bytes(
    initial_url: &str,
    extra_headers: Option<&str>,
    max_bytes: usize,
    receive_timeout_ms: i32,
) -> Result<Vec<u8>, String> {
    let agent = to_wide(&format!("UniKey-RS/{CURRENT_VERSION}"));
    let mut session_raw = unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        )
    };
    if session_raw.is_null() {
        session_raw = unsafe {
            WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                ptr::null(),
                ptr::null(),
                0,
            )
        };
    }
    if session_raw.is_null() {
        return Err(winhttp_error("WinHttpOpen failed"));
    }
    let session = WinHttpHandle(session_raw);

    unsafe {
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, receive_timeout_ms);
    }

    let verb = to_wide("GET");
    let mut current_url = initial_url.to_string();

    for _ in 0..=MAX_REDIRECTS {
        let (host, port, path) = parse_https_url(&current_url)?;
        let host_w = to_wide(&host);
        let path_w = to_wide(&path);

        let connect_raw = unsafe { WinHttpConnect(session.0, host_w.as_ptr(), port, 0) };
        if connect_raw.is_null() {
            return Err(winhttp_error("WinHttpConnect failed"));
        }
        let connect = WinHttpHandle(connect_raw);

        let request_raw = unsafe {
            WinHttpOpenRequest(
                connect.0,
                verb.as_ptr(),
                path_w.as_ptr(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                WINHTTP_FLAG_SECURE,
            )
        };
        if request_raw.is_null() {
            return Err(winhttp_error("WinHttpOpenRequest failed"));
        }
        let request = WinHttpHandle(request_raw);

        let redirect_policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        unsafe {
            WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                &redirect_policy as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }

        if let Some(headers) = extra_headers {
            let headers_w = to_wide(headers);
            let ok = unsafe {
                WinHttpAddRequestHeaders(
                    request.0,
                    headers_w.as_ptr(),
                    (headers_w.len() - 1) as u32,
                    WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
                )
            };
            if ok == 0 {
                return Err(winhttp_error("WinHttpAddRequestHeaders failed"));
            }
        }

        if unsafe { WinHttpSendRequest(request.0, ptr::null(), 0, ptr::null(), 0, 0, 0) } == 0 {
            return Err(winhttp_error("WinHttpSendRequest failed"));
        }
        if unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) } == 0 {
            return Err(winhttp_error("WinHttpReceiveResponse failed"));
        }

        let mut status_code: u32 = 0;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        if unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                ptr::null(),
                &mut status_code as *mut u32 as *mut core::ffi::c_void,
                &mut status_size,
                ptr::null_mut(),
            )
        } == 0
        {
            return Err(winhttp_error("WinHttpQueryHeaders status failed"));
        }

        if matches!(status_code, 301 | 302 | 303 | 307 | 308) {
            let loc = query_location_header(request.0)?;
            current_url = resolve_redirect_url(&host, port, &loc)?;
            continue;
        }

        if !(200..300).contains(&status_code) {
            return Err(format!("GitHub returned HTTP {status_code}"));
        }

        let mut body = Vec::new();
        loop {
            let mut available: u32 = 0;
            if unsafe { WinHttpQueryDataAvailable(request.0, &mut available) } == 0 {
                return Err(winhttp_error("WinHttpQueryDataAvailable failed"));
            }
            if available == 0 {
                break;
            }
            let to_read = (available as usize).min(64 * 1024);
            if body.len().saturating_add(to_read) > max_bytes {
                return Err("Response exceeded maximum allowed size.".to_string());
            }
            let mut chunk = vec![0u8; to_read];
            let mut read: u32 = 0;
            if unsafe {
                WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr() as *mut core::ffi::c_void,
                    to_read as u32,
                    &mut read,
                )
            } == 0
            {
                return Err(winhttp_error("WinHttpReadData failed"));
            }
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }

        return Ok(body);
    }

    Err("Too many HTTP redirects.".to_string())
}
