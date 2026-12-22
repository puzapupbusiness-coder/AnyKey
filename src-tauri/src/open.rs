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

/// The app the user means: the same name, else one that begins with it or contains it.
#[allow(dead_code)]
fn best<T>(name: &str, mut apps: Vec<(String, T)>) -> Option<T> {
    // "İ" would become two characters.
    let lower = |s: &str| s.replace('İ', "i").to_lowercase();
    let name = lower(name);
    apps.sort_by_key(|(app, _)| app.chars().count());
    let find = |fits: &dyn Fn(&str) -> bool| apps.iter().position(|(app, _)| fits(&lower(app)));
    let found = find(&|app| app == name).or_else(|| {
        (name.chars().count() > 2).then(|| find(&|app| app.starts_with(&name)).or_else(|| find(&|app| app.contains(&name))))?
    })?;
    Some(apps.swap_remove(found).1)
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
    use std::sync::mpsc;
    use windows::{
        core::{w, HSTRING, PWSTR},
        Win32::{
            System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE},
            UI::{
                Shell::{
                    BHID_EnumItems, IEnumShellItems, IShellItem, SHCreateItemFromParsingName, ShellExecuteExW,
                    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, SIGDN, SIGDN_NORMALDISPLAY,
                    SIGDN_PARENTRELATIVEPARSING,
                },
                WindowsAndMessaging::SW_SHOWNORMAL,
            },
        },
    };

    pub fn url(url: &str, active: &dyn Fn() -> bool) -> Result<()> {
        shell(url, active)
    }

    pub fn app(name: &str, active: &dyn Fn() -> bool) -> Result<()> {
        // Knows paths and names such as chrome or notepad.
        shell(name, active).or_else(|_| shell(&format!(r"shell:AppsFolder\{}", start_menu(name, active)?), active))
    }

    /// Shell calls can take long, and a stop must not wait for them.
    fn aside<T: Send + 'static>(active: &dyn Fn() -> bool, work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
        let (send, receive) = mpsc::channel();
        thread::spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
            let _ = send.send(work());
            if com.is_ok() {
                unsafe { CoUninitialize() };
            }
        });
        let end = Instant::now() + TIMEOUT;
        while active() && Instant::now() < end {
            if let Ok(result) = receive.recv_timeout(Duration::from_millis(25)) {
                return result;
            }
        }
        Err("stopped".into())
    }

    fn shell(file: &str, active: &dyn Fn() -> bool) -> Result<()> {
        let file = HSTRING::from(file);
        aside(active, move || {
            let mut info = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
                lpFile: windows::core::PCWSTR(file.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            unsafe { ShellExecuteExW(&mut info) }.map_err(|e| e.to_string())
        })
    }

    /// Finds an app by its name in the Start menu, which is in the user's language.
    pub fn start_menu(name: &str, active: &dyn Fn() -> bool) -> Result<String> {
        let name = name.to_string();
        aside(active, move || {
            let apps = unsafe { apps() }.map_err(|e| e.to_string())?;
            best(&name, apps).ok_or_else(|| "no such app".into())
        })
    }

    /// Name and id of everything in the Start menu.
    unsafe fn apps() -> windows::core::Result<Vec<(String, String)>> {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut apps = vec![];
        loop {
            let mut next = [None];
            let _ = items.Next(&mut next, None);
            let [Some(item)] = next else { return Ok(apps) };
            if let (Ok(name), Ok(id)) = (label(&item, SIGDN_NORMALDISPLAY), label(&item, SIGDN_PARENTRELATIVEPARSING)) {
                apps.push((name, id));
            }
        }
    }

    unsafe fn label(item: &IShellItem, kind: SIGDN) -> windows::core::Result<String> {
        let text: PWSTR = item.GetDisplayName(kind)?;
        let copy = String::from_utf16_lossy(text.as_wide());
        CoTaskMemFree(Some(text.as_ptr() as _));
        Ok(copy)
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
    fn finds_the_app_the_user_means() {
        let find = |name| best(name, ["Not Defteri", "Notion", "Google Chrome", "İşaretler", "Notion Calendar"].map(|a| (a.into(), a)).into());
        assert_eq!(find("not defteri"), Some("Not Defteri"));
        assert_eq!(find("notion"), Some("Notion"));
        assert_eq!(find("chrome"), Some("Google Chrome"));
        assert_eq!(find("işaret"), Some("İşaretler"));
        assert_eq!(find("no"), None);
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
        #[cfg(windows)]
        platform::start_menu("powershell", &|| true).unwrap();
        // Depends on the search index of the machine, so only for the log.
        #[cfg(target_os = "macos")]
        println!("Spotlight: {:?}", platform::by_display_name("TextEdit", &|| true));
    }
}
