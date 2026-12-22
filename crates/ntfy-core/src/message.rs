use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::emoji;

/// One line of ntfy's JSON stream. See <https://docs.ntfy.sh/subscribe/api/#json-message-format>.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Message {
    pub id: String,
    pub time: i64,
    pub event: String,
    pub topic: String,
    pub message: Option<String>,
    pub title: Option<String>,
    pub tags: Vec<String>,
    pub priority: Option<u8>,
    pub click: Option<String>,
    pub actions: Vec<Action>,
    pub attachment: Option<Attachment>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Action {
    /// `view`, `http` or `broadcast` (Android only, ignored here).
    pub action: String,
    pub label: String,
    pub url: Option<String>,
    pub method: Option<String>,
    pub headers: BTreeMap<String, String>,
    pub body: Option<String>,
    pub clear: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Attachment {
    pub name: String,
    pub url: String,
}

impl Message {
    /// Parses a stream line, keeping only `message` events (not `open` or `keepalive`).
    pub fn parse(line: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(line)
            .ok()
            .filter(|m| m.event == "message" && !m.id.is_empty())
    }

    pub fn priority(&self) -> u8 {
        self.priority.unwrap_or(3)
    }

    /// High priority or a failure tag.
    pub fn is_alert(&self) -> bool {
        self.priority() >= 4 || self.tags.iter().any(|t| emoji::is_alert_tag(t))
    }

    /// The title with its emoji tags in front, or `fallback` when the message has none.
    pub fn display_title(&self, fallback: &str) -> String {
        let title = self.title.as_deref().filter(|t| !t.is_empty()).unwrap_or(fallback);
        let emojis: String = self.tags.iter().filter_map(|t| emoji::from_tag(t)).collect();
        if emojis.is_empty() {
            title.to_owned()
        } else {
            format!("{emojis} {title}")
        }
    }

    /// Tags that aren't emoji.
    pub fn plain_tags(&self) -> impl Iterator<Item = &str> {
        self.tags
            .iter()
            .map(String::as_str)
            .filter(|t| emoji::from_tag(t).is_none())
    }

    pub fn supported_actions(&self) -> impl Iterator<Item = &Action> {
        self.actions.iter().filter(|a| a.action == "view" || a.action == "http")
    }

    /// What clicking the message opens: its click URL, else its attachment.
    pub fn open_url(&self) -> Option<&str> {
        self.click
            .as_deref()
            .or(self.attachment.as_ref().map(|a| a.url.as_str()))
            .filter(|u| !u.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_messages_and_skips_other_events() {
        let line =
            br#"{"id":"a","time":5,"event":"message","topic":"t","message":"hi","tags":["x","api"],"unknown":1}"#;
        let m = Message::parse(line).unwrap();
        assert_eq!((m.priority(), m.is_alert()), (3, true));
        assert_eq!(m.display_title("Deploys"), "❌ Deploys");
        assert_eq!(m.plain_tags().collect::<Vec<_>>(), ["api"]);
        assert_eq!(
            Message::parse(br#"{"id":"b","time":5,"event":"keepalive","topic":"t"}"#),
            None
        );
        assert_eq!(Message::parse(b"not json"), None);
    }

    #[test]
    fn click_wins_over_attachment_and_broadcast_actions_are_dropped() {
        let line = br#"{"id":"a","time":5,"event":"message","topic":"t","click":"https://c","attachment":{"name":"f","url":"https://f"},
            "actions":[{"action":"broadcast","label":"b"},{"action":"http","label":"h","url":"https://h"}]}"#;
        let mut m = Message::parse(line).unwrap();
        assert_eq!(m.open_url(), Some("https://c"));
        m.click = None;
        assert_eq!(m.open_url(), Some("https://f"));
        assert_eq!(
            m.supported_actions().map(|a| a.label.as_str()).collect::<Vec<_>>(),
            ["h"]
        );
    }
}
