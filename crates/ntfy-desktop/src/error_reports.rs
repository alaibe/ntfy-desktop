//! Anonymous error reports: where in the code the app panicked, never the message, sent to GlitchTip in Sentry's
//! envelope. The event is the one Kestrel, Grenier and Statim send for a panic.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use serde_json::{Value, json};
use uuid::Uuid;

use crate::usage::{OS, now_seconds};

/// The app's project in GlitchTip and its public key, which can only send reports.
const ENDPOINT: &str = "https://errors.laibe.cc/api/7/envelope/";
const KEY: &str = "7931392f32954ae8a83e32029717321a";
const APP: &str = "ntfy-desktop";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const TIMEOUT: Duration = Duration::from_secs(5);
/// How long a panic that ends the app waits for its report.
const LAST_WORDS: Duration = Duration::from_secs(2);
const MAX_REPORTS: usize = 10;
const MAX_FILE: usize = 91;
const MAX_VERSION: usize = 40;
const OFF_FILE: &str = "error-reports.json";
const PANIC_THREAD: &str = "error-report";

/// A panic's file, line and column.
type Place = (String, u32, u32);

/// `tokio-1.52.0/src/task.rs` of `/Users/someone/.cargo/registry/src/index/tokio-1.52.0/src/task.rs`: no folder of the
/// Mac or runner that built the app.
fn source_file(path: &str) -> String {
    let path = path.replace('\\', "/");
    let start = match path.rfind("/src/") {
        Some(src) => path[..src].rfind('/').map_or(0, |slash| slash + 1),
        None if path.starts_with("src/") => 0,
        None => path.rfind('/').map_or(0, |slash| slash + 1),
    };
    let file = &path[start..];
    let is_plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'/' | b'+');
    let known = file.len() <= MAX_FILE && file.bytes().all(is_plain);
    if known { file } else { "?" }.to_owned()
}

/// `text` when it reads as a version, such as "26.1" or "Ubuntu 24.04".
fn plain_version(text: &str) -> Option<String> {
    let text = text.trim();
    let is_plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'.' | b'-');
    (!text.is_empty() && text.len() <= MAX_VERSION && text.bytes().all(is_plain)).then(|| text.to_owned())
}

#[cfg(target_os = "macos")]
fn system_version() -> Option<String> {
    let plist = std::fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist").ok()?;
    let (_, rest) = plist.split_once("<key>ProductVersion</key>")?;
    let (_, rest) = rest.split_once("<string>")?;
    plain_version(rest.split_once("</string>")?.0)
}

#[cfg(not(target_os = "macos"))]
fn system_version() -> Option<String> {
    // Windows has no such file, and its reports go without a version.
    let release = std::fs::read_to_string("/etc/os-release").ok()?;
    let field = |key: &str| {
        let value = release.lines().find_map(|line| line.strip_prefix(key))?;
        Some(value.trim_matches('"').to_owned())
    };
    let version = field("VERSION_ID=").unwrap_or_default();
    plain_version(&format!("{} {version}", field("NAME=")?))
}

fn event((file, line, column): &Place, id: &str, now: u64, os_version: Option<String>) -> Value {
    let mut os = json!({ "name": OS });
    if let Some(version) = os_version {
        os["version"] = json!(version);
    }
    json!({
        "event_id": id,
        "timestamp": now,
        "platform": "rust",
        "level": "error",
        "release": format!("{APP}@{VERSION}"),
        "exception": { "values": [{
            "type": "panic",
            "mechanism": { "type": "panic", "handled": false },
            "stacktrace": { "frames": [
                { "function": "?", "filename": file, "lineno": line, "colno": column, "in_app": true },
            ] },
        }] },
        "contexts": { "os": os, "device": { "arch": std::env::consts::ARCH } },
        "tags": { "source": "panic" },
        "fingerprint": ["panic", format!("{file}:{line}:{column}")],
    })
}

fn envelope(event: &Value) -> String {
    let payload = event.to_string();
    let head = json!({ "event_id": event["event_id"] });
    let item = json!({ "type": "event", "length": payload.len() });
    format!("{head}\n{item}\n{payload}\n")
}

pub struct ErrorReports {
    /// There once reports are turned off.
    off_file: PathBuf,
    /// The same panic goes once a launch, and at most `MAX_REPORTS` go in all.
    sent: Mutex<HashSet<Place>>,
}

impl ErrorReports {
    /// Reports panics from now on. None in a build that reports nothing.
    pub fn start(data_dir: &Path) -> Option<Arc<Self>> {
        if !crate::is_released() {
            return None;
        }
        let reports = Arc::new(Self::new(data_dir));
        reports.watch_panics();
        Some(reports)
    }

    fn new(data_dir: &Path) -> Self {
        Self {
            off_file: data_dir.join(OFF_FILE),
            sent: Mutex::default(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        matches!(self.off_file.try_exists(), Ok(false))
    }

    pub fn set_enabled(&self, on: bool) -> std::io::Result<()> {
        match (on, self.is_enabled()) {
            (true, false) => std::fs::remove_file(&self.off_file),
            (false, true) => std::fs::write(&self.off_file, r#"{"off":true}"#),
            _ => Ok(()),
        }
    }

    fn envelope(&self, place: Place, now: u64) -> Option<String> {
        if !self.is_enabled() {
            return None;
        }
        // A panic must never wait for a lock its own thread may hold.
        let mut sent = self.sent.try_lock().ok()?;
        if sent.len() >= MAX_REPORTS || !sent.insert(place.clone()) {
            return None;
        }
        let id = Uuid::new_v4().simple().to_string();
        Some(envelope(&event(&place, &id, now, system_version())))
    }

    fn watch_panics(self: &Arc<Self>) {
        let reports = Arc::clone(self);
        let previous = std::panic::take_hook();
        let main = std::thread::current().id();
        std::panic::set_hook(Box::new(move |info| {
            previous(info);
            let Some(at) = info.location() else { return };
            if std::thread::current().name() == Some(PANIC_THREAD) {
                return;
            }
            let place = (source_file(at.file()), at.line(), at.column());
            let reports = Arc::clone(&reports);
            let (done, wait) = mpsc::channel::<()>();
            let sender = std::thread::Builder::new().name(PANIC_THREAD.into()).spawn(move || {
                let _done = done;
                if let Some(body) = reports.envelope(place, now_seconds()) {
                    post(ENDPOINT, body);
                }
            });
            // One on the main thread ends the app, and would take its report along.
            if sender.is_ok() && std::thread::current().id() == main {
                let _ = wait.recv_timeout(LAST_WORDS);
            }
        }));
    }
}

fn post(endpoint: &str, body: String) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
        return;
    };
    let agent = format!("{APP}/{VERSION}");
    let auth = format!("Sentry sentry_version=7, sentry_key={KEY}, sentry_client={agent}");
    let request = reqwest::Client::new()
        .post(endpoint)
        .timeout(TIMEOUT)
        .header("user-agent", agent)
        .header("content-type", "application/x-sentry-envelope")
        .header("x-sentry-auth", auth)
        .body(body);
    // `send` starts the timeout, which needs the runtime around it.
    let _ = runtime.block_on(async { request.send().await });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Scratch;

    #[test]
    fn a_report_holds_the_place_and_no_folder_of_the_builder() {
        for (path, file) in [
            ("crates/ntfy-desktop/src/main.rs", "ntfy-desktop/src/main.rs"),
            (
                "/Users/someone/.cargo/git/checkouts/rune-1/2b/crates/rune/src/app.rs",
                "rune/src/app.rs",
            ),
            (
                r"C:\Users\someone\.cargo\registry\src\index\tokio-1.52.0\src\lib.rs",
                "tokio-1.52.0/src/lib.rs",
            ),
            ("/Users/someone/build.rs", "build.rs"),
            ("/Users/someone/some one@example.rs", "?"),
        ] {
            assert_eq!(source_file(path), file);
        }
        let place = (source_file("/Users/someone/app/src/lib.rs"), 7, 9);
        let text = envelope(&event(&place, "00", 1, Some("26.1".into())));
        assert!(!text.contains("someone"));
        let lines = text.lines().collect::<Vec<_>>();
        let item: Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!((lines.len(), &item["length"]), (3, &json!(lines[2].len())));
        let sent: Value = serde_json::from_str(lines[2]).unwrap();
        let mut fields = sent.as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>();
        fields.sort_unstable();
        let allowed = "contexts event_id exception fingerprint level platform release tags timestamp";
        assert_eq!(fields.join(" "), allowed);
        assert_eq!(plain_version("someone@example.com"), None);
        assert!(cfg!(windows) || system_version().is_some());
    }

    #[test]
    fn the_same_panic_goes_once_ten_at_most_and_none_when_off() {
        let scratch = Scratch::new("errors");
        let reports = ErrorReports::new(&scratch.0);
        let sends = |line| reports.envelope(("src/a.rs".into(), line, 1), 0).is_some();
        assert!(sends(1) && !sends(1));
        reports.set_enabled(false).unwrap();
        assert!(!sends(2) && !ErrorReports::new(&scratch.0).is_enabled());
        reports.set_enabled(true).unwrap();
        assert!((2..=10).all(sends));
        assert!(!sends(11));
    }
}
