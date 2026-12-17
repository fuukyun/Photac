use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub const GITHUB_REPO: &str = "fuukyun/Photac";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_size: u64,
    pub is_zip: bool,
    pub checksums_url: String,
}

#[derive(Debug, Clone)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate {
        latest_tag: String,
    },
    UpdateAvailable(ReleaseInfo),
    Downloading {
        tag: String,
        downloaded: u64,
        total: Option<u64>,
    },
    Verifying {
        tag: String,
    },
    Applying {
        tag: String,
    },
    Error(String),
}

pub enum UpdateEvent {
    CheckComplete {
        result: Result<ReleaseInfo, String>,
        silent: bool,
    },
    Progress {
        tag: String,
        downloaded: u64,
        total: Option<u64>,
    },
    Verifying {
        tag: String,
    },
    Applying {
        tag: String,
    },
    ReadyToRelaunch {
        exe_path: PathBuf,
    },
    Failed(String),
}

pub struct Updater {
    pub state: UpdateState,
    rx: Option<Receiver<UpdateEvent>>,
    pub pending_relaunch: Option<PathBuf>,
}

impl Default for Updater {
    fn default() -> Self {
        Self {
            state: UpdateState::Idle,
            rx: None,
            pending_relaunch: None,
        }
    }
}

impl Updater {
    pub fn is_busy(&self) -> bool {
        matches!(
            self.state,
            UpdateState::Checking
                | UpdateState::Downloading { .. }
                | UpdateState::Verifying { .. }
                | UpdateState::Applying { .. }
        )
    }

    pub fn start_check(&mut self, ctx: egui::Context) {
        self.start_check_internal(ctx, false);
    }

    pub fn start_silent_check(&mut self, ctx: egui::Context) {
        self.start_check_internal(ctx, true);
    }

    fn start_check_internal(&mut self, ctx: egui::Context, silent: bool) {
        if self.is_busy() {
            return;
        }
        if !silent {
            self.state = UpdateState::Checking;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        thread::spawn(move || {
            let result = fetch_latest_release();
            let _ = tx.send(UpdateEvent::CheckComplete { result, silent });
            ctx.request_repaint();
        });
    }

    /// Downloads, verifies SHA-256, and atomically swaps `photac.exe` in-place.
    /// If `known_release` is `None`, fetches the latest release first (used for Repair/Reinstall).
    pub fn start_install(&mut self, known_release: Option<ReleaseInfo>, ctx: egui::Context) {
        if self.is_busy() {
            return;
        }
        let initial_tag = known_release
            .as_ref()
            .map(|r| r.tag_name.clone())
            .unwrap_or_else(|| "latest".to_owned());
        self.state = UpdateState::Downloading {
            tag: initial_tag,
            downloaded: 0,
            total: known_release.as_ref().map(|r| r.asset_size),
        };

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        thread::spawn(move || {
            let release = match known_release {
                Some(r) => r,
                None => match fetch_latest_release() {
                    Ok(r) => r,
                    Err(e) => {
                        let _ = tx.send(UpdateEvent::Failed(e));
                        ctx.request_repaint();
                        return;
                    }
                },
            };

            let tag = release.tag_name.clone();
            let total_hint = (release.asset_size > 0).then_some(release.asset_size);

            // 1. Download SHA256SUMS.txt
            let sums_bytes = match http_get_bytes(&release.checksums_url, |_, _| {}) {
                Ok(b) => b,
                Err(e) => {
                    let _ = tx.send(UpdateEvent::Failed(format!(
                        "Failed to download SHA256SUMS.txt: {e}"
                    )));
                    ctx.request_repaint();
                    return;
                }
            };
            let sums_text = String::from_utf8_lossy(&sums_bytes);
            let Some(expected_hash) = parse_sha256sums(&sums_text, &release.asset_name) else {
                let _ = tx.send(UpdateEvent::Failed(format!(
                    "Checksum for '{}' not found in SHA256SUMS.txt",
                    release.asset_name
                )));
                ctx.request_repaint();
                return;
            };

            // 2. Download release asset with progress
            let mut last_emit = std::time::Instant::now();
            let asset_bytes = match http_get_bytes(&release.asset_url, |done, total| {
                if last_emit.elapsed().as_millis() >= 60 || total.is_some_and(|t| done >= t) {
                    let _ = tx.send(UpdateEvent::Progress {
                        tag: tag.clone(),
                        downloaded: done,
                        total: total.or(total_hint),
                    });
                    ctx.request_repaint();
                    last_emit = std::time::Instant::now();
                }
            }) {
                Ok(b) => b,
                Err(e) => {
                    let _ = tx.send(UpdateEvent::Failed(format!("Download failed: {e}")));
                    ctx.request_repaint();
                    return;
                }
            };

            // 3. Verify SHA-256
            let _ = tx.send(UpdateEvent::Verifying { tag: tag.clone() });
            ctx.request_repaint();

            let actual_hash = sha256_hex(&asset_bytes);
            if actual_hash != expected_hash {
                let _ = tx.send(UpdateEvent::Failed(format!(
                    "SHA-256 checksum mismatch (expected {}..., got {}...)",
                    &expected_hash[..12.min(expected_hash.len())],
                    &actual_hash[..12.min(actual_hash.len())]
                )));
                ctx.request_repaint();
                return;
            }

            // 4. Stage photac.exe.new and perform atomic swap
            let _ = tx.send(UpdateEvent::Applying { tag: tag.clone() });
            ctx.request_repaint();

            match apply_downloaded_update(&asset_bytes, release.is_zip) {
                Ok(exe_path) => {
                    let _ = tx.send(UpdateEvent::ReadyToRelaunch { exe_path });
                }
                Err(e) => {
                    let _ = tx.send(UpdateEvent::Failed(e));
                }
            }
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        let Some(ref rx) = self.rx else {
            return;
        };
        let mut clear_rx = false;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                UpdateEvent::CheckComplete {
                    result: Ok(info),
                    silent,
                } => {
                    if is_newer_version(CURRENT_VERSION, &info.tag_name) {
                        self.state = UpdateState::UpdateAvailable(info);
                    } else if silent {
                        self.state = UpdateState::Idle;
                    } else {
                        self.state = UpdateState::UpToDate {
                            latest_tag: info.tag_name,
                        };
                    }
                    clear_rx = true;
                }
                UpdateEvent::CheckComplete {
                    result: Err(e),
                    silent,
                } => {
                    if silent {
                        self.state = UpdateState::Idle;
                    } else {
                        self.state = UpdateState::Error(e);
                    }
                    clear_rx = true;
                }
                UpdateEvent::Progress {
                    tag,
                    downloaded,
                    total,
                } => {
                    self.state = UpdateState::Downloading {
                        tag,
                        downloaded,
                        total,
                    };
                }
                UpdateEvent::Verifying { tag } => {
                    self.state = UpdateState::Verifying { tag };
                }
                UpdateEvent::Applying { tag } => {
                    self.state = UpdateState::Applying { tag };
                }
                UpdateEvent::ReadyToRelaunch { exe_path } => {
                    self.pending_relaunch = Some(exe_path);
                    clear_rx = true;
                }
                UpdateEvent::Failed(e) => {
                    self.state = UpdateState::Error(e);
                    clear_rx = true;
                }
            }
        }
        if clear_rx {
            self.rx = None;
        }
    }
}

/// Removes leftover `photac.exe.old` / `photac.exe.new` files from a previous update.
pub fn cleanup_stale_update_files() {
    if let Ok(exe) = std::env::current_exe() {
        cleanup_stale_files_for(&exe);
    }
}

pub fn cleanup_stale_files_for(current_exe: &Path) {
    for suffix in ["old", "new"] {
        let p = sibling_with_suffix(current_exe, suffix);
        if p.exists() {
            let _ = fs::remove_file(&p);
        }
    }
}

fn sibling_with_suffix(exe: &Path, suffix: &str) -> PathBuf {
    let mut os = exe.as_os_str().to_os_string();
    os.push(".");
    os.push(suffix);
    PathBuf::from(os)
}

/// Atomically swaps `staged_new` into `current_exe` using `current_exe.old` as a backup.
/// Rolls back `current_exe.old` → `current_exe` if the second rename fails.
pub fn atomic_swap_executable(current_exe: &Path, staged_new: &Path) -> Result<(), String> {
    let backup = sibling_with_suffix(current_exe, "old");
    if backup.exists() {
        fs::remove_file(&backup)
            .map_err(|e| format!("Failed to remove old backup '{}': {e}", backup.display()))?;
    }

    fs::rename(current_exe, &backup)
        .map_err(|e| format!("Failed to rename running executable: {e}"))?;

    if let Err(e) = fs::rename(staged_new, current_exe) {
        let rollback_err = fs::rename(&backup, current_exe).err();
        let _ = fs::remove_file(staged_new);
        return match rollback_err {
            Some(re) => Err(format!(
                "Failed to move new binary into place ({e}); rollback also failed ({re})"
            )),
            None => Err(format!(
                "Failed to move new binary into place ({e}); original executable restored"
            )),
        };
    }

    Ok(())
}

fn apply_downloaded_update(asset_bytes: &[u8], is_zip: bool) -> Result<PathBuf, String> {
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed to resolve current executable path: {e}"))?;
    let staged_new = sibling_with_suffix(&current_exe, "new");

    if is_zip {
        extract_exe_from_zip(asset_bytes, &staged_new)?;
    } else {
        fs::write(&staged_new, asset_bytes)
            .map_err(|e| format!("Failed to write staged executable: {e}"))?;
    }

    atomic_swap_executable(&current_exe, &staged_new)?;
    Ok(current_exe)
}

#[cfg(windows)]
fn extract_exe_from_zip(zip_bytes: &[u8], dest_exe: &Path) -> Result<(), String> {
    use std::process::Command;

    let tmp_dir = std::env::temp_dir().join(format!("photac_update_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("Failed to create temp dir: {e}"))?;

    let zip_path = tmp_dir.join("release.zip");
    let extract_dir = tmp_dir.join("extracted");
    fs::write(&zip_path, zip_bytes).map_err(|e| format!("Failed to write temp zip: {e}"))?;

    let status = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!(
                "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                zip_path.display(),
                extract_dir.display()
            ),
        ])
        .status()
        .map_err(|e| format!("Failed to run Expand-Archive: {e}"))?;

    if !status.success() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err("Failed to extract release archive".to_owned());
    }

    let extracted_exe = extract_dir.join("photac.exe");
    if !extracted_exe.exists() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err("photac.exe not found inside release archive".to_owned());
    }

    let copy_res = fs::copy(&extracted_exe, dest_exe)
        .map(|_| ())
        .map_err(|e| format!("Failed to stage extracted photac.exe: {e}"));
    let _ = fs::remove_dir_all(&tmp_dir);
    copy_res
}

#[cfg(not(windows))]
fn extract_exe_from_zip(_zip_bytes: &[u8], _dest_exe: &Path) -> Result<(), String> {
    Err("Zip extraction is only supported on Windows".to_owned())
}

pub fn relaunch_executable(exe_path: &Path, current_image: Option<&Path>) -> Result<(), String> {
    let mut cmd = std::process::Command::new(exe_path);
    if let Some(img) = current_image {
        cmd.arg(img);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to relaunch Photac: {e}"))
}

fn fetch_latest_release() -> Result<ReleaseInfo, String> {
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let body = http_get_bytes(&url, |_, _| {})?;
    let release: GithubRelease = serde_json::from_slice(&body)
        .map_err(|e| format!("Invalid GitHub Releases JSON: {e}"))?;
    select_release_info(&release.tag_name, &release.assets)
}

pub fn select_release_info(tag_name: &str, assets: &[ReleaseAsset]) -> Result<ReleaseInfo, String> {
    let checksums = assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .ok_or_else(|| format!("Release {tag_name} is missing SHA256SUMS.txt"))?;

    // Prefer standalone Windows x64 .exe, fall back to .zip archive
    let exe_asset = assets.iter().find(|a| {
        let n = a.name.to_ascii_lowercase();
        n.ends_with(".exe") && (n.contains("win64") || n.contains("windows-x64") || n == "photac.exe")
    });
    let zip_asset = assets.iter().find(|a| {
        let n = a.name.to_ascii_lowercase();
        n.ends_with(".zip") && (n.contains("win64") || n.contains("windows-x64"))
    });

    let (chosen, is_zip) = match (exe_asset, zip_asset) {
        (Some(a), _) => (a, false),
        (None, Some(a)) => (a, true),
        (None, None) => {
            return Err(format!(
                "No Windows x64 release asset found in release {tag_name}"
            ));
        }
    };

    Ok(ReleaseInfo {
        tag_name: tag_name.to_owned(),
        asset_name: chosen.name.clone(),
        asset_url: chosen.browser_download_url.clone(),
        asset_size: chosen.size,
        is_zip,
        checksums_url: checksums.browser_download_url.clone(),
    })
}

pub fn parse_semver(s: &str) -> Option<(u64, u64, u64)> {
    let trimmed = s.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

pub fn parse_sha256sums(contents: &str, target_filename: &str) -> Option<String> {
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if name.eq_ignore_ascii_case(target_filename) && hash.len() == 64 {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Pure-Rust FIPS 180-4 SHA-256 returning lowercase 64-char hex digest.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity((data.len() + 9 + 63) & !63);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

#[cfg(windows)]
fn http_get_bytes<F: FnMut(u64, Option<u64>)>(
    url: &str,
    mut on_progress: F,
) -> Result<Vec<u8>, String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        WINHTTP_FLAG_SECURE, WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE,
    };

    struct WinHttpHandle(*mut core::ffi::c_void);
    impl Drop for WinHttpHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let to_wide = |s: &str| -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };

    let url_w = to_wide(url);
    let mut host_buf = vec![0u16; 256];
    let mut path_buf = vec![0u16; 2048];
    let mut comps = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: windows::core::PWSTR(host_buf.as_mut_ptr()),
        dwHostNameLength: host_buf.len() as u32,
        lpszUrlPath: windows::core::PWSTR(path_buf.as_mut_ptr()),
        dwUrlPathLength: path_buf.len() as u32,
        ..Default::default()
    };

    unsafe {
        WinHttpCrackUrl(&url_w[..url_w.len() - 1], 0, &mut comps)
            .map_err(|e| format!("Invalid URL: {e}"))?;
    }

    let host_w: Vec<u16> = host_buf[..comps.dwHostNameLength as usize]
        .iter()
        .copied()
        .chain(std::iter::once(0))
        .collect();
    let path_w: Vec<u16> = path_buf[..comps.dwUrlPathLength as usize]
        .iter()
        .copied()
        .chain(std::iter::once(0))
        .collect();

    let ua_w = to_wide(&format!("Photac/{CURRENT_VERSION}"));
    let verb_w = to_wide("GET");
    let headers_w = to_wide("Accept: application/vnd.github+json\r\n");

    let session = WinHttpHandle(unsafe {
        WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    });
    if session.0.is_null() {
        return Err("WinHttpOpen failed".to_owned());
    }

    let connect = WinHttpHandle(unsafe {
        WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), comps.nPort, 0)
    });
    if connect.0.is_null() {
        return Err("WinHttpConnect failed".to_owned());
    }

    // INTERNET_SCHEME_HTTPS == 2 in WinHttp
    let flags = if comps.nScheme.0 == 2 {
        WINHTTP_FLAG_SECURE
    } else {
        Default::default()
    };
    let request = WinHttpHandle(unsafe {
        WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        )
    });
    if request.0.is_null() {
        return Err("WinHttpOpenRequest failed".to_owned());
    }

    unsafe {
        WinHttpSendRequest(
            request.0,
            Some(&headers_w[..headers_w.len() - 1]),
            None,
            0,
            0,
            0,
        )
        .map_err(|e| format!("Network request failed: {e}"))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("No response from server: {e}"))?;
    }

    let mut status_code: u32 = 0;
    let mut status_len = std::mem::size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut _),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .map_err(|e| format!("Failed to read HTTP status: {e}"))?;
    }
    if !(200..300).contains(&status_code) {
        return Err(format!("GitHub returned HTTP {status_code}"));
    }

    let mut content_len: u32 = 0;
    let mut cl_size = std::mem::size_of::<u32>() as u32;
    let total = unsafe {
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut content_len as *mut u32 as *mut _),
            &mut cl_size,
            std::ptr::null_mut(),
        )
        .is_ok()
            && content_len > 0
        {
            Some(content_len as u64)
        } else {
            None
        }
    };

    let mut out = Vec::with_capacity(total.unwrap_or(16384) as usize);
    let mut buf = vec![0u8; 65_536];
    loop {
        let mut avail: u32 = 0;
        unsafe {
            WinHttpQueryDataAvailable(request.0, &mut avail)
                .map_err(|e| format!("WinHttpQueryDataAvailable failed: {e}"))?;
        }
        if avail == 0 {
            break;
        }
        let to_read = (avail as usize).min(buf.len()) as u32;
        let mut read: u32 = 0;
        unsafe {
            WinHttpReadData(request.0, buf.as_mut_ptr() as *mut _, to_read, &mut read)
                .map_err(|e| format!("WinHttpReadData failed: {e}"))?;
        }
        if read == 0 {
            break;
        }
        out.extend_from_slice(&buf[..read as usize]);
        on_progress(out.len() as u64, total);
    }

    Ok(out)
}

#[cfg(not(windows))]
fn http_get_bytes<F: FnMut(u64, Option<u64>)>(
    _url: &str,
    _on_progress: F,
) -> Result<Vec<u8>, String> {
    Err("Updater HTTP client is only supported on Windows".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(!is_newer_version("0.1.0", "v0.1.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(is_newer_version("0.1.0", "v1.0.0-rc1"));
    }

    #[test]
    fn parses_sha256sums_correctly() {
        let sample = "\
a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2  Photac-v0.2.0-windows-x64.zip
00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff *Photac-v0.2.0-windows-x64.exe
";
        assert_eq!(
            parse_sha256sums(sample, "Photac-v0.2.0-windows-x64.exe").as_deref(),
            Some("00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff")
        );
        assert_eq!(parse_sha256sums(sample, "missing.exe"), None);
    }

    #[test]
    fn atomic_swap_replaces_and_cleanup_removes_old() {
        let tmp = std::env::temp_dir().join(format!("photac_swap_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let exe = tmp.join("photac.exe");
        let staged = tmp.join("photac.exe.new");
        fs::write(&exe, b"old-binary").unwrap();
        fs::write(&staged, b"new-binary").unwrap();

        atomic_swap_executable(&exe, &staged).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new-binary");
        assert_eq!(fs::read(tmp.join("photac.exe.old")).unwrap(), b"old-binary");

        cleanup_stale_files_for(&exe);
        assert!(!tmp.join("photac.exe.old").exists());
        assert!(!tmp.join("photac.exe.new").exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn atomic_swap_rolls_back_when_staged_file_missing() {
        let tmp = std::env::temp_dir().join(format!("photac_rollback_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let exe = tmp.join("photac.exe");
        let missing_staged = tmp.join("photac.exe.new");
        fs::write(&exe, b"original-binary").unwrap();

        let err = atomic_swap_executable(&exe, &missing_staged);
        assert!(err.is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"original-binary");

        let _ = fs::remove_dir_all(&tmp);
    }
}
