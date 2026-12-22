//! Anonymous usage statistics: which page of the panel is open, counted by Umami. The ids, the file and the payload are
//! those of Kestrel, Grenier and Statim, which `usage-vectors.json` holds all four to.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::state::Page;

const ENDPOINT: &str = "https://stats.laibe.cc/api/send";
/// The app's website in Umami. While it is empty nothing is counted.
const WEBSITE: &str = "";
const HOSTNAME: &str = "ntfy-desktop-app.laibe.cc";
/// 365 days: never more than 12 months, inside the 13 months CNIL lets an audience-measurement tracker live without consent.
const ID_LIFETIME_SECONDS: u64 = 31_536_000;
const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_BROWSER: usize = 20;
const MAX_SCREEN: usize = 11;
const STORE_FILE: &str = "usage.json";
const OFF_TEXT: &str = r#"{"off":true}"#;
/// How long a page stays in front before it counts, and how long away makes it count again.
pub const SETTLE: Duration = Duration::from_secs(1);
const AWAY: Duration = Duration::from_mins(30);

/// A page's address and title: fixed words, never a topic's or a server's name.
type Screen = (&'static str, &'static str);

fn screen(page: Page) -> Screen {
    match page {
        Page::Feed => ("/feed", "Feed"),
        Page::AddTopic => ("/add-topic", "Add topic"),
        Page::Topic(_) => ("/topic", "Topic"),
        Page::Server(_) => ("/server", "Server"),
        Page::Settings => ("/settings", "Settings"),
    }
}

/// When a page is counted: once it has stayed in front for [`SETTLE`], never twice in a row, and again after [`AWAY`].
pub struct Tracker {
    shown: Screen,
    sent: Option<Screen>,
    away_since: Option<Instant>,
    turn: u64,
}

impl Tracker {
    pub fn new() -> Self {
        Self {
            shown: screen(Page::Feed),
            sent: None,
            away_since: Some(Instant::now()),
            turn: 0,
        }
    }

    /// The turn to call [`Self::settled`] with after [`SETTLE`], if the page may count.
    pub fn show(&mut self, page: Page) -> Option<u64> {
        let shown = screen(page);
        if shown == self.shown {
            return None;
        }
        self.shown = shown;
        self.next_turn()
    }

    /// The same when the panel opened or closed.
    pub fn front(&mut self, in_front: bool, now: Instant) -> Option<u64> {
        if !in_front {
            self.away_since.get_or_insert(now);
        } else {
            let since = self.away_since.take()?;
            if now.duration_since(since) >= AWAY {
                self.sent = None;
            }
        }
        self.next_turn()
    }

    fn next_turn(&mut self) -> Option<u64> {
        self.turn += 1;
        (self.away_since.is_none() && self.sent != Some(self.shown)).then_some(self.turn)
    }

    /// The page to count, unless something changed since `turn` began.
    pub fn settled(&mut self, turn: u64) -> Option<Screen> {
        if turn != self.turn {
            return None;
        }
        self.sent = Some(self.shown);
        self.sent
    }
}

/// A plain browser's, the same in every version: Umami hashes it into the session, and drops as a bot one that names
/// the app.
fn user_agent(os: &str) -> &'static str {
    match os {
        "macOS" => {
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15"
        }
        "Windows" => {
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"
        }
        _ => "Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0",
    }
}

pub const OS: &str = if cfg!(target_os = "macos") {
    "macOS"
} else if cfg!(target_os = "windows") {
    "Windows"
} else {
    "Linux"
};

/// What the file holds. Missing is on with no id yet; damaged counts as off.
#[derive(Debug, PartialEq, Eq)]
enum Stored {
    Missing,
    Off,
    Damaged,
    Id { id: String, made: u64 },
}

fn parse_store(text: Option<&str>) -> Stored {
    let Some(text) = text else { return Stored::Missing };
    let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(text) else {
        return Stored::Damaged;
    };
    if fields.get("off") == Some(&Value::Bool(true)) {
        return Stored::Off;
    }
    let id = fields.get("id").and_then(Value::as_str);
    match (id, fields.get("made").and_then(Value::as_u64)) {
        (Some(id), Some(made)) if id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) => {
            Stored::Id {
                id: id.to_owned(),
                made,
            }
        }
        _ => Stored::Damaged,
    }
}

fn id_text(id: &str, made: u64) -> String {
    format!(r#"{{"id":"{id}","made":{made}}}"#)
}

fn needs_new_id(made: u64, now: u64) -> bool {
    made > now || now - made >= ID_LIFETIME_SECONDS
}

/// The UTC month of a moment in Unix seconds, as YYYY-MM: Umami's own salt turns over at the same instant. Howard
/// Hinnant's civil_from_days.
fn month(now: u64) -> String {
    let z = (now / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}")
}

/// The id Umami counts a visitor by: it changes each month, so months of one install cannot be joined.
fn visitor_id(install: &str, now: u64) -> String {
    let hash = Sha256::digest(format!("{install}:{}", month(now)));
    hash[..16].iter().map(|byte| format!("{byte:02x}")).collect()
}

fn screen_size(width: u32, height: u32) -> Option<String> {
    let size = format!("{width}x{height}");
    (width > 0 && height > 0 && size.len() <= MAX_SCREEN).then_some(size)
}

fn payload((url, title): Screen, visitor: &str, version: &str, os: &str, size: Option<String>) -> Value {
    let browser: String = format!("{} {version}", crate::APP_NAME)
        .chars()
        .take(MAX_BROWSER)
        .collect();
    let mut payload = json!({
        "website": WEBSITE,
        "hostname": HOSTNAME,
        "url": url,
        "title": title,
        "id": visitor,
        "ip": "127.0.0.1",
        "tag": version,
        "browser": browser,
        "os": os,
        "device": "desktop",
        "language": "en-US",
    });
    if let Some(size) = size {
        payload["screen"] = Value::String(size);
    }
    json!({ "type": "event", "payload": payload })
}

pub fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Holds the install's random id, or that counting is off.
pub struct Usage {
    file: PathBuf,
}

impl Usage {
    /// None in a build that counts nothing.
    pub fn start(data_dir: &std::path::Path) -> Option<Self> {
        (crate::is_released() && !WEBSITE.is_empty()).then(|| Self::new(data_dir))
    }

    fn new(data_dir: &std::path::Path) -> Self {
        Self {
            file: data_dir.join(STORE_FILE),
        }
    }

    fn stored(&self) -> Stored {
        match std::fs::read_to_string(&self.file) {
            Ok(text) => parse_store(Some(&text)),
            Err(error) if error.kind() == ErrorKind::NotFound => Stored::Missing,
            Err(_) => Stored::Damaged,
        }
    }

    pub fn is_enabled(&self) -> bool {
        matches!(self.stored(), Stored::Missing | Stored::Id { .. })
    }

    /// Off deletes the id at once. On again, the next count makes a new one.
    pub fn set_enabled(&self, on: bool) -> std::io::Result<()> {
        match (on, self.stored()) {
            (false, _) => std::fs::write(&self.file, OFF_TEXT),
            (true, Stored::Off | Stored::Damaged) => std::fs::remove_file(&self.file),
            (true, _) => Ok(()),
        }
    }

    /// None when off, or when a new id can't be kept: sending then would count a new visitor every time.
    fn page_view(&self, screen: Screen, size: (u32, u32), now: u64) -> Option<Value> {
        let id = match self.stored() {
            Stored::Off | Stored::Damaged => return None,
            Stored::Id { id, made } if !needs_new_id(made, now) => id,
            Stored::Missing | Stored::Id { .. } => {
                let id = Uuid::new_v4().simple().to_string();
                std::fs::write(&self.file, id_text(&id, now)).ok()?;
                id
            }
        };
        let version = env!("CARGO_PKG_VERSION");
        Some(payload(
            screen,
            &visitor_id(&id, now),
            version,
            OS,
            screen_size(size.0, size.1),
        ))
    }

    /// The request that counts a page, to send and forget.
    pub fn count(&self, http: &reqwest::Client, screen: Screen, size: (u32, u32)) -> Option<reqwest::RequestBuilder> {
        let body = self.page_view(screen, size, now_seconds())?;
        Some(request(http, ENDPOINT, &body))
    }
}

fn request(http: &reqwest::Client, endpoint: &str, body: &Value) -> reqwest::RequestBuilder {
    http.post(endpoint)
        .timeout(TIMEOUT)
        .header("user-agent", user_agent(OS))
        .header("content-type", "application/json")
        .body(body.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Scratch;

    fn vectors() -> Value {
        serde_json::from_str(include_str!("usage-vectors.json")).unwrap()
    }

    fn rows(name: &str) -> Vec<Value> {
        vectors()[name].as_array().unwrap().clone()
    }

    fn number(value: &Value) -> u64 {
        value.as_u64().unwrap()
    }

    #[test]
    fn ids_and_stores_match_the_other_apps() {
        for row in rows("visitor") {
            let at = number(&row["at"]);
            assert_eq!(month(at), row["month"]);
            assert_eq!(visitor_id(row["install"].as_str().unwrap(), at), row["visitor"]);
        }
        for row in rows("lifetime") {
            let (made, now) = (number(&row["made"]), number(&row["now"]));
            assert_eq!(needs_new_id(made, now), row["replace"], "{}", row["case"]);
        }
        for row in rows("store") {
            let state = match parse_store(row["text"].as_str()) {
                Stored::Missing => "missing",
                Stored::Off => "off",
                Stored::Damaged => "damaged",
                Stored::Id { id, made } => {
                    assert_eq!((json!(id), json!(made)), (row["id"].clone(), row["made"].clone()));
                    "id"
                }
            };
            assert_eq!(state, row["state"], "{}", row["case"]);
        }
        for row in rows("screen") {
            let size = |key: &str| u32::try_from(number(&row[key])).unwrap();
            assert_eq!(
                json!(screen_size(size("width"), size("height"))),
                row["screen"],
                "{row}"
            );
        }
        let all = vectors();
        let id = &all["idText"];
        assert_eq!(id_text(id["id"].as_str().unwrap(), number(&id["made"])), id["text"]);
        assert_eq!(
            (OFF_TEXT, ENDPOINT),
            (all["offText"].as_str().unwrap(), all["endpoint"].as_str().unwrap())
        );
        assert_eq!(TIMEOUT.as_secs(), all["timeoutSeconds"]);
        for os in ["macOS", "Windows", "Linux"] {
            assert_eq!(user_agent(os), all["userAgent"][os]);
        }
    }

    #[test]
    fn the_payload_is_the_other_apps_with_this_ones_names() {
        let input = &vectors()["payload"]["input"];
        let mut expected = vectors()["payload"]["apps"]["grenier"]["expected"].clone();
        expected["payload"]["website"] = json!(WEBSITE);
        expected["payload"]["hostname"] = json!(HOSTNAME);
        expected["payload"]["browser"] = json!("ntfy desktop 1.4.2");
        let visitor = visitor_id(input["install"].as_str().unwrap(), number(&input["at"]));
        let size = screen_size(1512, 982);
        assert_eq!(
            payload(screen(Page::Settings), &visitor, "1.4.2", "macOS", size),
            expected
        );
    }

    #[test]
    fn off_deletes_the_id_and_sends_nothing() {
        let scratch = Scratch::new("usage");
        let usage = Usage::new(&scratch.0);
        let view = |now| usage.page_view(screen(Page::Feed), (1512, 982), now);
        let first = view(1_795_168_800).unwrap();
        assert_eq!(view(1_795_168_900).unwrap()["payload"]["id"], first["payload"]["id"]);
        usage.set_enabled(false).unwrap();
        assert!(!usage.is_enabled() && view(1_795_169_000).is_none());
        assert_eq!(std::fs::read_to_string(&usage.file).unwrap(), OFF_TEXT);
        usage.set_enabled(true).unwrap();
        assert!(usage.is_enabled());
        assert_ne!(view(1_795_169_100).unwrap()["payload"]["id"], first["payload"]["id"]);
    }

    #[test]
    fn a_page_counts_once_it_stays() {
        let mut t = Tracker::new();
        let start = Instant::now();
        assert_eq!(t.show(Page::Settings), None, "the panel is closed");
        t.show(Page::Feed);
        let turn = t.front(true, start).unwrap();
        let later = t.show(Page::Settings).unwrap();
        assert_eq!(t.settled(turn), None, "it was left within the second");
        assert_eq!(t.settled(later), Some(("/settings", "Settings")));
        assert_eq!(t.front(false, start), None);
        assert_eq!(
            t.front(true, start + Duration::from_secs(60)),
            None,
            "the same page again"
        );
        t.front(false, start);
        let turn = t.front(true, start + AWAY).unwrap();
        assert!(t.settled(turn).is_some());
        // Leaving closes the turn too.
        let turn = t.show(Page::Topic(Uuid::nil())).unwrap();
        t.front(false, start);
        assert_eq!(t.settled(turn), None);
    }
}
