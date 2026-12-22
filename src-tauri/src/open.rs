//! Opens web addresses and apps for a task.

use std::{
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, String>;

const TIMEOUT: Duration = Duration::from_secs(20);

/// Only http and https addresses and the names or paths of apps.
pub fn open(target: &str, active: &dyn Fn() -> bool) -> Result<()> {
    let target = target.trim();
    if is_url(target)? {
        platform::url(target, active)
    } else {
        platform::app(target, active)
    }
}

fn is_url(target: &str) -> Result<bool> {
    if target.is_empty() || target.starts_with('-') || target.chars().any(char::is_control) {
        return Err("not an address or app".into());
    }
    let lower = target.to_lowercase();
    if ["http://", "https://"].iter().any(|s| lower.starts_with(s)) {
        return if target.contains(char::is_whitespace) { Err("not an address".into()) } else { Ok(true) };
    }
    // Other schemes could do anything. The colon of C:\ is fine.
    if target.char_indices().any(|(i, c)| c == ':' && i != 1) {
        return Err("only web addresses and apps can be opened".into());
    }
    Ok(false)
}

/// Runs a helper program, but not longer than the macro. Returns what it printed.
#[allow(dead_code)]
fn run(command: &mut Command, active: &dyn Fn() -> bool) -> Result<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    // Read meanwhile; a full pipe would block the program.
    let mut out = child.stdout.take().ok_or("no output")?;
    let reader = thread::spawn(move || {
        let mut bytes = vec![];
        let _ = std::io::Read::read_to_end(&mut out, &mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let end = Instant::now() + TIMEOUT;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if !active() || Instant::now() > end {
            let _ = child.kill();
            let _ = child.wait();
            return Err("stopped".into());
        }
        thread::sleep(Duration::from_millis(15));
    };
    if !status.success() {
        return Err(format!("ended with {status}"));
    }
    reader.join().map_err(|_| "no output".into())
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    pub fn url(url: &str, active: &dyn Fn() -> bool) -> Result<()> {
        run(Command::new("/usr/bin/open").arg(url), active).map(drop)
    }

    pub fn app(name: &str, active: &dyn Fn() -> bool) -> Result<()> {
        let open = |app: &str| run(Command::new("/usr/bin/open").arg("-a").arg(app), active).map(drop);
        open(name).or_else(|error| open(&by_display_name(name, active).ok_or(error)?))
    }

    /// Finder shows apps under names in the user's language, such as Notlar for
    /// Notes. Spotlight knows them.
    pub fn by_display_name(name: &str, active: &dyn Fn() -> bool) -> Option<String> {
        // Nothing that means something in a query.
        let name: String = name.chars().filter(|c| !r#""'\*"#.contains(*c)).collect();
        let find = |pattern: &str| {
            let query = format!(
                "kMDItemContentType == \"com.apple.application-bundle\" && kMDItemDisplayName == \"{pattern}\"cd"
            );
            let found = run(Command::new("/usr/bin/mdfind").arg(query), active).ok()?;
            // The shortest path is the app itself and not a helper inside another one.
            found.lines().filter(|l| l.starts_with('/')).min_by_key(|l| l.len()).map(String::from)
        };
        find(&name)
            .or_else(|| find(&format!("{name}.app")))
            .or_else(|| (name.chars().count() > 2).then(|| find(&format!("{name}*")))?)
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{os::windows::process::CommandExt, path::Path, ptr::null, sync::mpsc};
    use windows_sys::Win32::{
        System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE},
        UI::{
            Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    };

    pub fn url(url: &str, active: &dyn Fn() -> bool) -> Result<()> {
        shell(url, active)
    }

    pub fn app(name: &str, active: &dyn Fn() -> bool) -> Result<()> {
        // Knows paths and names such as chrome or notepad.
        shell(name, active).or_else(|_| shell(&format!(r"shell:AppsFolder\{}", start_menu(name, active)?), active))
    }

    fn shell(file: &str, active: &dyn Fn() -> bool) -> Result<()> {
        let file: Vec<u16> = file.encode_utf16().chain([0]).collect();
        let (send, receive) = mpsc::channel();
        // The call can take long, and a stop must not wait for it.
        thread::spawn(move || unsafe {
            let com = CoInitializeEx(null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
            let mut info = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
                lpFile: file.as_ptr(),
                nShow: SW_SHOWNORMAL,
                ..std::mem::zeroed()
            };
            let done = ShellExecuteExW(&mut info) != 0;
            let error = std::io::Error::last_os_error();
            if com >= 0 {
                CoUninitialize();
            }
            let _ = send.send(if done { Ok(()) } else { Err(error.to_string()) });
        });
        let end = Instant::now() + TIMEOUT;
        while active() && Instant::now() < end {
            if let Ok(result) = receive.recv_timeout(Duration::from_millis(25)) {
                return result;
            }
        }
        Err("stopped".into())
    }

    /// Finds an app by its name in the Start menu, which is in the user's language.
    pub fn start_menu(name: &str, active: &dyn Fn() -> bool) -> Result<String> {
        // The name comes in through the environment, so it is never part of the script.
        const SCRIPT: &str = "\
            [Console]::OutputEncoding = [Text.Encoding]::UTF8; \
            $n = $env:ANYKEY_APP; $c = 'CurrentCultureIgnoreCase'; \
            $apps = @(Get-StartApps | Sort-Object { $_.Name.Length }); \
            $app = $apps | Where-Object { $_.Name.Equals($n, $c) } | Select-Object -First 1; \
            if (!$app -and $n.Length -gt 2) { $app = $apps | Where-Object { $_.Name.StartsWith($n, $c) } | Select-Object -First 1 }; \
            if (!$app -and $n.Length -gt 2) { $app = $apps | Where-Object { $_.Name.IndexOf($n, $c) -ge 0 } | Select-Object -First 1 }; \
            if (!$app) { exit 1 }; \
            $app.AppID";
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let mut command = Command::new(Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
        command
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            .env("ANYKEY_APP", name)
            .creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let id = run(&mut command, active)?;
        match id.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}') {
            "" => Err("no such app".into()),
            id => Ok(id.into()),
        }
    }
}

/// For development and tests only.
#[cfg(target_os = "linux")]
mod platform {
    use super::*;

    pub fn url(url: &str, active: &dyn Fn() -> bool) -> Result<()> {
        run(Command::new("xdg-open").arg(url), active).map(drop)
    }

    pub fn app(name: &str, _: &dyn Fn() -> bool) -> Result<()> {
        let mut child = Command::new(name)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        thread::spawn(move || child.wait());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_and_apps() {
        for url in ["https://youtube.com", "HTTP://example.com/a?b=c"] {
            assert_eq!(is_url(url), Ok(true));
        }
        for app in ["Not Defteri", "chrome", r"C:\Games\game.exe", "/Applications/Notes.app"] {
            assert_eq!(is_url(app), Ok(false));
        }
        for bad in ["", "-n", "file:///etc", "ms-settings:", "javascript:alert(1)", "https://a b", "a\nb"] {
            assert!(is_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn unknown_app_fails() {
        assert!(open("no such app anykey", &|| true).is_err());
    }

    #[test]
    #[cfg(any(windows, target_os = "macos"))]
    #[ignore = "opens a real app"]
    fn opens_an_app() {
        open(if cfg!(windows) { "notepad" } else { "TextEdit" }, &|| true).unwrap();
        // Depends on the search index and Start menu of the machine, so only for the log.
        #[cfg(windows)]
        println!("Start menu: {:?}", platform::start_menu("Windows PowerShell", &|| true));
        #[cfg(target_os = "macos")]
        println!("Spotlight: {:?}", platform::by_display_name("TextEdit", &|| true));
    }
}
