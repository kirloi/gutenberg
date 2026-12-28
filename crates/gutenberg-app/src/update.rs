//! Newer versions. When the app opens it asks GitHub for the last release. Where the Windows installer put the app,
//! the new one is fetched too and goes in when the window is closed, so nothing that is open is ever taken away.
//! Everywhere else (the zip, a Mac, Linux) it says there is one, and where.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const HOME: &str = "https://github.com/kirloi/gutenberg/releases/";
const LAST: &str = "https://api.github.com/repos/kirloi/gutenberg/releases/latest";
pub const PAGE: &str = "https://github.com/kirloi/gutenberg/releases/latest";
const NOW: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, Default, PartialEq)]
pub enum News {
    #[default] Unasked,
    Looking,
    Latest,
    Getting(String),
    /// Here, and put in when the window is closed.
    Ready(String, PathBuf),
    /// There is one, to be fetched by hand.
    Out(String),
    Failed(String),
}

#[derive(Default)]
pub struct Updates {
    news: Arc<Mutex<News>>,
    pub again: bool,
    /// Told that this one can wait. The next one is said again.
    pub later: Option<String>,
    /// Asked to update, with work that may not be saved.
    pub asking: bool,
    looked: Option<Instant>,
}

impl Updates {
    pub fn news(&self) -> News { self.news.lock().map(|n| n.clone()).unwrap_or_default() }
    #[cfg(test)]
    pub fn say(&self, n: News) { *self.news.lock().unwrap() = n; }
    pub fn waiting(&self) -> bool { matches!(self.news(), News::Ready(..) | News::Out(_)) }

    /// A window can stay open for days, so it looks again after some hours. Only if it looked before.
    pub fn due(&self) -> bool { !self.waiting() && self.looked.is_some_and(|t| t.elapsed() > Duration::from_secs(4 * 3600)) }

    pub fn look(&mut self, ctx: &egui::Context) {
        self.looked = Some(Instant::now());
        if let Ok(mut n) = self.news.lock() { if matches!(*n, News::Looking | News::Getting(_)) { return; } *n = News::Looking; }
        let (news, ctx) = (self.news.clone(), ctx.clone());
        std::thread::spawn(move || {
            let say = |n: News| { if let Ok(mut to) = news.lock() { *to = n; } ctx.request_repaint(); };
            say(look(&say).unwrap_or_else(News::Failed));
        });
    }

    /// Called as the window goes. The installer waits until the app has gone too.
    pub fn leave(&self, wanted: bool) {
        let News::Ready(_, file) = self.news() else { return };
        if !wanted && !self.again { return; }
        if let Ok(app) = std::env::current_exe() { let _ = install(&file, &app, std::process::id(), "msiexec.exe", self.again).spawn(); }
    }
}

fn look(say: &dyn Fn(News)) -> Result<News, String> {
    let told = fetch(&["--max-time", "20", LAST])?;
    let told: Value = serde_json::from_slice(&told).map_err(|_| "GitHub’s answer couldn’t be read.".to_string())?;
    let Some((version, file)) = newer(&told, NOW) else { return Ok(News::Latest) };
    let Some((url, size)) = file.filter(|_| installed()) else { return Ok(News::Out(version)) };
    let folder = std::env::temp_dir().join("Gutenberg updates");
    let to = folder.join(format!("Gutenberg-{version}-windows.msi"));
    let whole = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.len() == size);
    if !whole(&to) {
        say(News::Getting(version.clone()));
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        // Under another name until it is whole: a second window may be fetching it too.
        let part = folder.join(format!("{}.part", std::process::id()));
        fetch(&["--max-time", "900", "--output", &part.to_string_lossy(), &url])?;
        if !whole(&part) { return Err("The new version didn’t arrive whole.".into()); }
        std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
    }
    Ok(News::Ready(version, to))
}

/// The version of a release when it is newer than this one, and the address and the size of its installer.
fn newer(told: &Value, now: &str) -> Option<(String, Option<(String, u64)>)> {
    let number = |v: &str| { let n: Vec<u64> = v.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?; (n.len() == 3).then_some(n) };
    let version = told["tag_name"].as_str()?.strip_prefix('v')?;
    if number(version)? <= number(now)? { return None; }
    let name = format!("Gutenberg-{version}-windows.msi");
    let file = told["assets"].as_array().into_iter().flatten().find(|a| a["name"] == name.as_str()).and_then(|a| {
        Some((a["browser_download_url"].as_str().filter(|u| u.starts_with(HOME))?.to_string(), a["size"].as_u64()?))
    });
    Some((version.into(), file))
}

/// Whether the Windows installer put this app where it is. Only then may the installer change it.
fn installed() -> bool {
    let home = std::env::var_os("LOCALAPPDATA").map(|d| Path::new(&d).join("Programs").join("Gutenberg").join("gutenberg.exe"));
    let same = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
    cfg!(windows) && matches!((home, std::env::current_exe()), (Some(h), Ok(e)) if same(&h, &e))
}

/// By the curl that Windows, macOS and nearly every Linux have, so the app needs no network code of its own.
fn fetch(args: &[&str]) -> Result<Vec<u8>, String> {
    let curl = if cfg!(windows) { std::env::var_os("SystemRoot").map(|r| Path::new(&r).join("System32").join("curl.exe")).unwrap_or("curl.exe".into()) } else { "curl".into() };
    let out = quietly(Command::new(curl).args(["--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "10", "--user-agent", "Gutenberg"]).args(args)).output();
    match out {
        Ok(o) if o.status.success() => Ok(o.stdout),
        Ok(_) => Err("GitHub couldn’t be reached. Check the connection and look again.".into()),
        Err(_) => Err("This computer has no curl, which fetches it. Get it from the releases page.".into()),
    }
}

/// Opens a page in the browser.
pub fn show(page: &str) {
    let with = if cfg!(windows) { "explorer.exe" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let _ = Command::new(with).arg(page).spawn();
}

/// Without a black window that comes and goes.
fn quietly(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c
}

/// Waits until the app is gone, installs, and opens it again if asked. Paths go in beside the script and not in it,
/// so nothing in them is ever read as a command.
fn install(file: &Path, app: &Path, id: u32, with: &str, again: bool) -> Command {
    const SCRIPT: &str = "Wait-Process -Id $env:GUTENBERG_ID -ErrorAction SilentlyContinue; \
        Start-Process $env:GUTENBERG_WITH -ArgumentList '/i', ('\"' + $env:GUTENBERG_FILE + '\"'), '/qn', '/norestart' -Wait; \
        if ($env:GUTENBERG_AGAIN -eq '1') { Start-Process $env:GUTENBERG_APP }";
    let mut c = Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env("GUTENBERG_ID", id.to_string()).env("GUTENBERG_WITH", with).env("GUTENBERG_FILE", file).env("GUTENBERG_APP", app).env("GUTENBERG_AGAIN", if again { "1" } else { "0" });
    quietly(&mut c);
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_newer_one_from_its_own_page_is_taken() {
        let told = |tag: &str, url: &str| json!({ "tag_name": tag, "assets": [{ "name": "Gutenberg-0.18.0-windows.zip", "browser_download_url": "x", "size": 1 }, { "name": "Gutenberg-0.18.0-windows.msi", "browser_download_url": url, "size": 7 }] });
        let url = format!("{HOME}download/v0.18.0/Gutenberg-0.18.0-windows.msi");
        assert_eq!(newer(&told("v0.18.0", &url), "0.17.0"), Some(("0.18.0".into(), Some((url.clone(), 7)))));
        assert_eq!(newer(&told("v0.18.0", &url), "0.9.9").map(|n| n.0), Some("0.18.0".into()));
        for now in ["0.18.0", "0.18.1", "1.0.0"] { assert_eq!(newer(&told("v0.18.0", &url), now), None); }
        assert_eq!(newer(&told("v0.18.0", "https://example.com/a.msi"), "0.17.0"), Some(("0.18.0".into(), None)));
        for tag in ["0.18.0", "vnext", "v1", ""] { assert_eq!(newer(&told(tag, &url), "0.17.0"), None); }
        assert_eq!(newer(&json!({ "message": "rate limit" }), "0.17.0"), None);
    }

    /// With a program that writes down what it was asked in place of the installer.
    #[test]
    #[cfg(windows)]
    fn the_installer_waits_for_the_app_and_gets_the_file() {
        let folder = std::env::temp_dir().join(format!("Gutenberg test {}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (with, wrote) = (folder.join("installer.cmd"), folder.join("asked.txt"));
        std::fs::write(&with, "@echo %* > \"%~dp0asked.txt\"\r\n").unwrap();
        let mut app = quietly(Command::new("ping.exe").args(["-n", "4", "127.0.0.1"])).stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut c = install(&folder.join("it's $new.msi"), Path::new("none.exe"), app.id(), &with.to_string_lossy(), false).spawn().unwrap();
        while app.try_wait().unwrap().is_none() { assert!(!wrote.exists(), "it didn't wait"); std::thread::sleep(std::time::Duration::from_millis(50)); }
        assert!(c.wait().unwrap().success());
        let asked = std::fs::read_to_string(&wrote).unwrap();
        assert!(asked.contains("/i \"") && asked.contains("it's $new.msi\" /qn /norestart"), "{asked}");
    }

    #[test]
    #[ignore = "asks GitHub"]
    fn github_answers() {
        let told: Value = serde_json::from_slice(&fetch(&["--max-time", "20", LAST]).unwrap()).unwrap();
        let (version, file) = newer(&told, "0.0.1").unwrap();
        println!("{version} {file:?}");
        assert!(file.unwrap().1 > 1_000_000);
    }
}
