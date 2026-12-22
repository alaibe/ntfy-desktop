//! Made-up states, for headless renders and the tests.

use std::collections::HashMap;

use ntfy_core::config::{Auth, Config, DEFAULT_SERVER, FOREVER};
use ntfy_core::connection::Status;
use ntfy_core::history::{History, Item};
use ntfy_core::message::{Action, Message};
use ntfy_core::now;

use super::Ui;

type Scene = (&'static str, fn(&mut Ui));

/// Named states for headless renders: `ntfy-desktop --snap feed.png --scene feed`.
pub const SCENES: &[Scene] = &[
    ("feed", |_| {}),
    ("topic-feed", |s| s.show_feed(Some(s.config.topics[0].id))),
    ("empty", |s| *s = Ui::new(Config::default(), History::default(), None)),
    ("add-topic", Ui::new_topic),
    ("topic", |s| s.show_topic(s.config.topics[0].id)),
    ("settings", Ui::show_settings),
    // With no topics, the page's last sections fit.
    ("settings-end", |s| {
        *s = Ui::new(Config::default(), History::default(), None);
        (s.usage, s.error_reports) = (Some(true), Some(true));
        s.show_settings();
    }),
    ("server", |s| s.show_server(s.config.servers[0].id)),
];

impl Ui {
    /// Made-up servers, topics and messages.
    pub fn demo() -> Self {
        let mut config = Config::default();
        for (server, name, title) in [
            ("https://ntfy.example.com", "deploys", "Deploys"),
            ("https://ntfy.example.com", "uptime", "Uptime"),
            (DEFAULT_SERVER, "home-4f9a1c", "Home"),
        ] {
            let id = config.subscribe(server, name, 0).expect("a valid topic");
            config.topic_mut(id).expect("just added").display_name = title.into();
        }
        let [own, public] = [0, 1].map(|n: usize| config.servers[n].id);
        config.servers[0].auth = Auth::Token;
        config.topics[1].muted_until = Some(FOREVER);
        let action = |label: &str| Action {
            action: "view".into(),
            label: label.into(),
            url: Some("https://example.com".into()),
            ..Action::default()
        };
        let mut history = History::default();
        let mut add = |server, topic: &str, age: i64, title: &str, text: &str, tags: &[&str], priority, actions| {
            let message = Message {
                id: format!("demo{age}"),
                time: now() - age,
                event: "message".into(),
                topic: topic.into(),
                title: Some(title.into()),
                message: Some(text.into()),
                tags: tags.iter().map(|t| (*t).to_owned()).collect(),
                priority: Some(priority),
                actions,
                ..Message::default()
            };
            history.receive(&config, server, message);
        };
        let failed = "Migration 2026_12_20_add_index timed out after 300 s. The release was rolled back and the previous version is serving traffic.";
        add(
            own,
            "deploys",
            70,
            "Deploy failed: api",
            failed,
            &["x", "api"],
            4,
            vec![action("Open logs"), action("Retry")],
        );
        add(
            public,
            "home-4f9a1c",
            400,
            "Someone's at the door",
            "Motion at the porch camera.",
            &["door"],
            3,
            vec![],
        );
        add(
            own,
            "uptime",
            1400,
            "status.example.com is back",
            "It was down for 2 min.",
            &["white_check_mark"],
            3,
            vec![],
        );
        add(
            own,
            "deploys",
            9000,
            "Deployed web",
            "v2.14.0 is live.",
            &["rocket", "web"],
            3,
            vec![],
        );
        add(
            own,
            "uptime",
            90000,
            "Weekly report",
            "99.98% over seven days.",
            &["bar_chart"],
            2,
            vec![],
        );
        for key in history.items().iter().skip(2).map(Item::key).collect::<Vec<_>>() {
            history.mark_read(&key);
        }
        let mut ui = Self::new(config, history, None);
        (ui.usage, ui.error_reports) = (Some(true), Some(true));
        ui.status = HashMap::from([(public, Status::Connected), (own, Status::Connected)]);
        ui
    }
}
