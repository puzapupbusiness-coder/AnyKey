//! Finds new versions on the GitHub releases page, installs them, and finds
//! copies of older versions that are no longer needed.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::Command,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repos/puzapupbusiness-coder/AnyKey/releases/latest";
const DOWNLOADS: &str = "https://github.com/puzapupbusiness-coder/AnyKey/releases/download/";

type Result<T> = std::result::Result<T, String>;

fn text(error: impl ToString) -> String {
    error.to_string()
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    /// What changed, in Markdown.
    #[serde(default)]
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    /// `sha256:…`, calculated by GitHub.
    digest: Option<String>,
}

/// A newer version that can be downloaded.
#[derive(Clone, Debug)]
pub struct Update {
    pub version: String,
    pub notes: String,
    asset: Asset,
}

fn numbers(version: &str) -> Option<Vec<u32>> {
    let parts: Vec<u32> = version.trim_start_matches('v').split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    (parts.len() == 3).then_some(parts)
}

fn is_newer(version: &str, than: &str) -> bool {
    matches!((numbers(version), numbers(than)), (Some(a), Some(b)) if a > b)
}

/// Only files of this project's releases, with a checksum, are accepted.
fn pick(release: Release, file: &str, current: &str) -> Option<Update> {
    if !is_newer(&release.tag_name, current) {
        return None;
    }
    let asset = release.assets.into_iter().find(|a| {
        a.name == file
            && a.browser_download_url.starts_with(DOWNLOADS)
            && a.digest.as_ref().is_some_and(|d| d.starts_with("sha256:"))
    })?;
    let notes = release.body.unwrap_or_default();
    Some(Update { version: release.tag_name.trim_start_matches('v').into(), notes, asset })
}

#[cfg(not(windows))]
fn run(command: &mut Command) -> Result<Vec<u8>> {
    let out = command.output().map_err(text)?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn check() -> Result<Option<Update>> {
    let mut body = vec![];
    match web::get(API, 20, &mut body)? {
        200 => Ok(pick(serde_json::from_slice(&body).map_err(text)?, platform::file(), VERSION)),
        404 => Ok(None), // nothing is released yet
        status => Err(format!("GitHub answered {status}")),
    }
}

/// Downloads the update and compares its checksum with the one GitHub lists.
pub fn download(update: &Update, dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(dir).map_err(text)?;
    let file = dir.join(&update.asset.name);
    let digest = update.asset.digest.as_deref().unwrap_or_default();
    if checksum(&file).is_ok_and(|sum| sum == digest) {
        return Ok(file); // already here
    }
    let mut tries = 3;
    loop {
        tries -= 1;
        let mut to = File::create(&file).map_err(text)?;
        let error = match web::get(&update.asset.browser_download_url, 900, &mut to) {
            Ok(200) => break,
            Ok(status) => format!("GitHub answered {status}"),
            Err(error) => error,
        };
        if tries == 0 {
            let _ = fs::remove_file(&file);
            return Err(error);
        }
    }
    if checksum(&file).map_err(text)? != digest {
        let _ = fs::remove_file(&file);
        return Err("the checksum of the download does not match".into());
    }
    Ok(file)
}

/// macOS comes with curl.
#[cfg(not(windows))]
mod web {
    use super::*;

    /// Loads an https address into `to` and returns the status.
    pub fn get(url: &str, seconds: u32, to: &mut dyn io::Write) -> Result<u32> {
        let curl = if cfg!(target_os = "macos") { "/usr/bin/curl" } else { "curl" };
        let seconds = seconds.to_string();
        // The status comes last, in three digits.
        let mut out = run(Command::new(curl).args(["-sSL", "--proto", "=https", "--max-time", &seconds, "-w", "%{http_code}", url]))?;
        let status = out.split_off(out.len().saturating_sub(3));
        to.write_all(&out).map_err(text)?;
        String::from_utf8_lossy(&status).parse().map_err(text)
    }
}

/// Windows has its own web functions. Starting curl without a window looks like
/// malware to virus scanners.
#[cfg(windows)]
mod web {
    use super::*;
    use std::{ffi::c_void, ptr::null};
    use windows_sys::Win32::Networking::WinHttp::*;

    struct Handle(*mut c_void);

    impl Handle {
        fn new(handle: *mut c_void) -> Result<Self> {
            if handle.is_null() { Err(text(io::Error::last_os_error())) } else { Ok(Self(handle)) }
        }
    }

    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    fn done(result: i32) -> Result<()> {
        if result == 0 { Err(text(io::Error::last_os_error())) } else { Ok(()) }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// Loads an https address into `to` and returns the status.
    pub fn get(url: &str, seconds: u32, to: &mut dyn io::Write) -> Result<u32> {
        let address = url.strip_prefix("https://").ok_or("not https")?;
        let (host, path) = address.split_once('/').ok_or("no path")?;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds.into());
        unsafe {
            let agent = wide(&format!("AnyKey/{VERSION}"));
            let session = Handle::new(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
            done(WinHttpSetTimeouts(session.0, 10_000, 10_000, 20_000, 20_000))?;
            let server = Handle::new(WinHttpConnect(session.0, wide(host).as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
            // Redirects are followed, but never from https to http.
            let request = Handle::new(WinHttpOpenRequest(
                server.0,
                wide("GET").as_ptr(),
                wide(&format!("/{path}")).as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            done(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
            done(WinHttpReceiveResponse(request.0, std::ptr::null_mut()))?;
            let (mut status, mut size) = (0u32, size_of::<u32>() as u32);
            done(WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&raw mut status).cast(),
                &mut size,
                std::ptr::null_mut(),
            ))?;
            let mut buffer = vec![0u8; 64 * 1024];
            loop {
                let mut read = 0;
                done(WinHttpReadData(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut read))?;
                if read == 0 {
                    return Ok(status);
                }
                to.write_all(&buffer[..read as usize]).map_err(text)?;
                if std::time::Instant::now() > end {
                    return Err("this took too long".into());
                }
            }
        }
    }
}

fn checksum(file: &Path) -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut File::open(file)?, &mut hash)?;
    let hex: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("sha256:{hex}"))
}

pub use platform::install;

/// An older copy or a leftover installer.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OldCopy {
    pub path: PathBuf,
    pub name: String,
    /// The folder it is in.
    pub folder: String,
    pub version: Option<String>,
}

fn is_installer(name: &str) -> bool {
    let name = name.to_lowercase();
    name.starts_with("anykey-") && [".dmg", ".exe", ".zip"].iter().any(|end| name.ends_with(end))
}

/// Looks in the given folders only, not below them.
pub fn old_copies(folders: &[PathBuf]) -> Vec<OldCopy> {
    let running = platform::running_copy();
    let mut found = vec![];
    for folder in folders {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if Some(&path) == running.as_ref() || found.iter().any(|f: &OldCopy| f.path == path) {
                continue;
            }
            let version = platform::app_version(&path);
            // Never offer to delete something newer than this app.
            let old_app = version.as_ref().is_some_and(|v| !is_newer(v, VERSION));
            if old_app || (version.is_none() && path.is_file() && is_installer(&name)) {
                let folder = folder.file_name().map_or_else(String::new, |f| f.to_string_lossy().into_owned());
                found.push(OldCopy { path, name, folder, version });
            }
        }
    }
    found
}

pub use platform::trash;

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::os::unix::ffi::OsStrExt;

    /// The app's id is `<author>.anykey`; earlier test versions share the author part.
    const AUTHOR: &str = "io.github.puzapupbusiness-coder.";
    const ID: &str = "io.github.puzapupbusiness-coder.anykey";

    pub fn file() -> &'static str {
        "AnyKey-macOS.dmg"
    }

    fn info(app: &Path, key: &str) -> Option<String> {
        let plist = app.join("Contents/Info.plist");
        if !plist.is_file() {
            return None;
        }
        let out = run(Command::new("/usr/bin/plutil").args(["-extract", key, "raw", "-o", "-"]).arg(plist)).ok()?;
        Some(String::from_utf8(out).ok()?.trim().into())
    }

    /// …/AnyKey.app
    pub fn running_copy() -> Option<PathBuf> {
        let app = std::env::current_exe().ok()?.canonicalize().ok()?.ancestors().nth(3)?.to_path_buf();
        app.extension().is_some_and(|e| e == "app").then_some(app)
    }

    pub fn app_version(path: &Path) -> Option<String> {
        if path.extension()? != "app" || !info(path, "CFBundleIdentifier")?.starts_with(AUTHOR) {
            return None;
        }
        info(path, "CFBundleShortVersionString")
    }

    /// Swaps the app for the one in the disk image. Returns whether to quit now.
    pub fn install(dmg: &Path, version: &str) -> Result<bool> {
        let open_dmg = || run(Command::new("/usr/bin/open").arg(dmg)).map(|_| false);
        let Some(app) = running_copy() else { return open_dmg() };
        // Started from the disk image or the quarantine: it cannot replace itself.
        if app.starts_with("/Volumes") || app.to_string_lossy().contains("/AppTranslocation/") {
            return open_dmg();
        }
        let folder = app.parent().ok_or("no folder")?;
        let (new, old) = (folder.join(".AnyKey-new.app"), folder.join(".AnyKey-old.app"));
        let mount = std::env::temp_dir().join("anykey-update");
        let _ = fs::remove_dir_all(&new);
        let _ = fs::remove_dir_all(&old);
        run(Command::new("/usr/bin/hdiutil")
            .args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"])
            .arg(&mount)
            .arg(dmg))?;
        let copied = run(Command::new("/usr/bin/ditto").arg(mount.join("AnyKey.app")).arg(&new));
        let _ = run(Command::new("/usr/bin/hdiutil").args(["detach", "-force"]).arg(&mount));
        let ready = copied.and_then(|_| {
            run(Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(&new))?;
            if info(&new, "CFBundleIdentifier").as_deref() != Some(ID)
                || info(&new, "CFBundleShortVersionString").as_deref() != Some(version)
            {
                return Err("this is not the expected app".into());
            }
            fs::rename(&app, &old).map_err(text)?;
            fs::rename(&new, &app).map_err(|e| {
                let _ = fs::rename(&old, &app); // put the working app back
                text(e)
            })
        });
        if let Err(error) = ready {
            let _ = fs::remove_dir_all(&new);
            // For example no permission to change the Applications folder.
            return open_dmg().map_err(|_| error);
        }
        let _ = fs::remove_dir_all(&old);
        Command::new("/bin/sh")
            .args(["-c", "sleep 1; exec /usr/bin/open -n \"$0\""])
            .arg(&app)
            .spawn()
            .map_err(text)?;
        Ok(true)
    }

    /// macOS ties Accessibility access to the exact build. After an update the old
    /// entry looks switched on but does nothing, so remove it and ask again.
    pub fn forget_old_permission() {
        let _ = run(Command::new("/usr/bin/tccutil").args(["reset", "Accessibility", ID]));
    }

    pub fn trash(path: &Path) -> Result<()> {
        crate::input::move_to_trash(path.as_os_str().as_bytes())
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::*;

    pub fn running_copy() -> Option<PathBuf> {
        std::env::current_exe().ok()
    }

    fn is_installed() -> bool {
        running_copy().is_some_and(|exe| exe.with_file_name("uninstall.exe").is_file())
    }

    pub fn file() -> &'static str {
        if is_installed() { "AnyKey-Windows-Setup.exe" } else { "AnyKey-Windows-Portable.exe" }
    }

    pub fn app_version(_: &Path) -> Option<String> {
        None // the installer replaces old versions, only downloaded files remain
    }

    pub fn install(file: &Path, _version: &str) -> Result<bool> {
        if is_installed() {
            // Passive mode shows progress only; /R starts the app again.
            Command::new(file).args(["/P", "/R", "/UPDATE"]).spawn().map_err(text)?;
            return Ok(true);
        }
        // Windows lets a running program be renamed but not replaced.
        let exe = running_copy().ok_or("no path")?;
        let old = leftover(&exe);
        let _ = fs::remove_file(&old);
        fs::rename(&exe, &old).map_err(text)?;
        if let Err(error) = fs::copy(file, &exe) {
            let _ = fs::rename(&old, &exe); // put the working app back
            return Err(text(error));
        }
        Command::new(&exe).spawn().map_err(text)?;
        Ok(true)
    }

    fn leftover(exe: &Path) -> PathBuf {
        exe.with_extension("old")
    }

    /// Removes the previous portable version after an update.
    pub fn clean_up() {
        if let Some(exe) = running_copy() {
            let _ = fs::remove_file(leftover(&exe));
        }
    }

    pub fn trash(path: &Path) -> Result<()> {
        let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
        from.extend([0, 0]); // the list ends with an empty name
        let mut operation: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
        operation.wFunc = FO_DELETE;
        operation.pFrom = from.as_ptr();
        operation.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16;
        match unsafe { SHFileOperationW(&mut operation) } {
            0 if operation.fAnyOperationsAborted == 0 => Ok(()),
            code => Err(format!("error {code}")),
        }
    }
}

/// Development only.
#[cfg(target_os = "linux")]
mod platform {
    use super::*;

    pub fn file() -> &'static str {
        "AnyKey-Linux"
    }
    pub fn running_copy() -> Option<PathBuf> {
        std::env::current_exe().ok()
    }
    pub fn app_version(_: &Path) -> Option<String> {
        None
    }
    pub fn install(_: &Path, _: &str) -> Result<bool> {
        Err("not supported".into())
    }
    pub fn trash(path: &Path) -> Result<()> {
        fs::remove_file(path).map_err(text)
    }
}

/// Runs once at every start, before the permission check.
pub fn after_start(_updated: bool) {
    #[cfg(target_os = "macos")]
    if _updated && !crate::input::has_permission(false) {
        platform::forget_old_permission();
    }
    #[cfg(windows)]
    platform::clean_up();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_by_number() {
        assert!(is_newer("v1.10.0", "1.9.3"));
        assert!(!is_newer("1.1.0", "1.1.0"));
        assert!(!is_newer("1.0.9", "1.1.0"));
        assert!(!is_newer("2.0", "1.1.0"));
        assert!(!is_newer("nightly", "1.1.0"));
        assert!(numbers(VERSION).is_some());
    }

    #[test]
    fn takes_only_this_projects_files_with_a_checksum() {
        let release = |url: &str, digest: Option<&str>| Release {
            tag_name: "v9.0.0".into(),
            body: Some("- New".into()),
            assets: vec![Asset {
                name: "A.dmg".into(),
                browser_download_url: url.into(),
                digest: digest.map(Into::into),
            }],
        };
        let good = format!("{DOWNLOADS}v9.0.0/A.dmg");
        let sum = Some("sha256:00");
        assert_eq!(pick(release(&good, sum), "A.dmg", "1.0.0").unwrap().version, "9.0.0");
        assert!(pick(release(&good, None), "A.dmg", "1.0.0").is_none());
        assert!(pick(release(&good, sum), "B.exe", "1.0.0").is_none());
        assert!(pick(release(&good, sum), "A.dmg", "9.0.0").is_none());
        assert!(pick(release("https://example.com/A.dmg", sum), "A.dmg", "1.0.0").is_none());
    }

    /// CI runs it with `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs the internet"]
    fn loads_a_release_file() {
        let mut to = vec![];
        assert_eq!(web::get(&format!("{DOWNLOADS}v1.1.0/AnyKey-Windows-Setup.exe"), 60, &mut to).unwrap(), 200);
        assert_eq!((&to[..2], to.len()), (&b"MZ"[..], 2_318_106));
        assert_eq!(web::get(&format!("{DOWNLOADS}v0.0.0/none"), 60, &mut vec![]).unwrap(), 404);
        check().unwrap();
    }

    #[test]
    fn finds_and_trashes_leftover_installers_only() {
        let dir = std::env::temp_dir().join(format!("anykey-test-{}", std::process::id()));
        fs::create_dir_all(dir.join("AnyKey-folder.zip")).unwrap();
        for name in ["AnyKey-macOS (1).dmg", "AnyKey-Windows-Setup.exe", "notes.txt", "Other.dmg"] {
            fs::write(dir.join(name), "abc").unwrap();
        }
        let mut names: Vec<_> = old_copies(&[dir.clone(), dir.clone()]).into_iter().map(|c| c.name).collect();
        names.sort();
        assert_eq!(names, ["AnyKey-Windows-Setup.exe", "AnyKey-macOS (1).dmg"]);
        assert_eq!(
            checksum(&dir.join("notes.txt")).unwrap(),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        trash(&dir.join("AnyKey-macOS (1).dmg")).unwrap();
        assert_eq!(old_copies(&[dir.clone()]).len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
