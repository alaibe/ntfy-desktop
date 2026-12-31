use ntfy_core::config::{Auth, Config};
use ntfy_core::connection::Status;
use ntfy_core::history::History;
use ntfy_core::message::Message;
use ntfy_core::storage::{Storage, SubscribeRequest};
use rune::{Env, Runtime, TextEdit};

use crate::commands::Command;
use crate::state::{Page, SCENES, Ui, mute_choice};
use crate::updates::View;
use crate::views::view;

/// An empty folder of a test's own, removed when it ends.
pub struct Scratch(pub std::path::PathBuf);

impl Scratch {
    pub fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ntfy-desktop-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Harness {
    rt: Runtime<Ui>,
}

impl Harness {
    fn new(ui: Ui) -> Self {
        let mut rt = Runtime::new(ui, view, crate::PANEL, Env::new(true, 1.0));
        rt.frame(0.0);
        Self { rt }
    }

    fn click(&mut self, key: &str) {
        self.rt.click(key);
    }

    fn run(&mut self, command: Command) {
        self.rt.update(|s, tx| s.run(command, tx));
        self.rt.frame(0.5);
    }

    fn edit(&mut self, f: impl FnOnce(&mut Ui)) {
        self.rt.update(|s, _| f(s));
        self.rt.frame(0.5);
    }
}

#[test]
fn every_scene_draws() {
    for (name, scene) in SCENES {
        let mut ui = Ui::demo();
        scene(&mut ui);
        let harness = Harness::new(ui);
        assert!(harness.rt.find("header").is_some(), "{name}");
    }
}

#[test]
fn subscribing_from_an_empty_app() {
    let mut h = Harness::new(Ui::new(Config::default(), History::default(), None));
    h.click("welcome-add");
    assert_eq!(h.rt.state.page, Page::AddTopic);
    h.edit(|s| {
        s.topic_form.server = TextEdit::new("push.example.com");
        s.topic_form.name = TextEdit::new("not valid");
    });
    h.click("subscribe");
    assert!(h.rt.state.topic_form.error.is_some());
    assert_eq!(h.rt.state.config.servers.len(), 0, "a refused topic adds no server");
    h.click("random");
    h.click("subscribe");
    let s = &h.rt.state;
    assert_eq!((s.config.servers.len(), s.config.topics.len()), (1, 1));
    assert_eq!((s.page, s.filter), (Page::Feed, Some(s.config.topics[0].id)));
    assert!(h.rt.find("draft").is_some());
}

#[test]
fn reading_filtering_and_unsubscribing() {
    let mut h = Harness::new(Ui::demo());
    let (deploys, uptime) = (h.rt.state.config.topics[0].id, h.rt.state.config.topics[1].id);
    assert_eq!(h.rt.state.history.unread(None), 2);
    h.click(&format!("topic-{deploys}"));
    assert_eq!(h.rt.state.filter, Some(deploys));
    h.click("mark-read");
    assert_eq!(h.rt.state.history.unread(None), 1, "only the topic shown is marked");
    h.click("settings");
    h.click(&format!("edit-{deploys}"));
    assert_eq!(h.rt.state.page, Page::Topic(deploys));
    h.click("unsubscribe");
    let s = &h.rt.state;
    assert_eq!((s.page, s.filter), (Page::Feed, None));
    assert!(s.history.items().iter().all(|i| i.topic_id != deploys));
    assert!(s.history.items().iter().any(|i| i.topic_id == uptime));
}

#[test]
fn deleting_all_keeps_to_the_topic_shown() {
    let mut h = Harness::new(Ui::demo());
    let deploys = h.rt.state.config.topics[0].id;
    let others = h.rt.state.history.items().iter().filter(|i| i.topic_id != deploys);
    let others = others.count();
    h.click(&format!("topic-{deploys}"));
    h.click("delete-all");
    let left = h.rt.state.history.items();
    assert!(left.iter().all(|i| i.topic_id != deploys));
    assert_eq!(left.len(), others);
    assert!(h.rt.try_click("delete-all").is_err(), "nothing left to delete here");
    h.click("all");
    h.click("delete-all");
    assert!(h.rt.state.history.items().is_empty());
}

#[test]
fn messages_arrive_once_and_only_for_known_topics() {
    let mut h = Harness::new(Ui::demo());
    let server = h.rt.state.config.topics[0].server_id;
    let before = h.rt.state.history.items().len();
    let message = |topic: &str| Message {
        id: "new".into(),
        time: ntfy_core::now(),
        topic: topic.into(),
        event: "message".into(),
        ..Message::default()
    };
    h.edit(|s| {
        s.receive(server, message("deploys"));
        s.receive(server, message("deploys"));
        s.receive(server, message("elsewhere"));
    });
    assert_eq!(h.rt.state.history.items().len(), before + 1);
}

#[test]
fn a_subscribe_link_waits_for_the_user() {
    let mut h = Harness::new(Ui::demo());
    let topics = h.rt.state.config.topics.len();
    h.edit(|s| s.open_link("ntfy://ntfy.sh/news"));
    let s = &h.rt.state;
    assert_eq!((s.page, s.topic_form.name.text.as_str()), (Page::AddTopic, "news"));
    assert_eq!(s.config.topics.len(), topics);
}

#[test]
fn a_command_line_request_subscribes_in_place() {
    let scratch = Scratch::new("subscribe");
    let storage = Storage::new(&scratch.0).unwrap();
    let request = SubscribeRequest {
        server: "https://ntfy.sh".into(),
        topic: "news".into(),
    };
    storage.save_request(&request).unwrap();
    let mut h = Harness::new(Ui::demo());
    h.run(Command::ShowSettings);
    let page = h.rt.state.page;
    h.edit(|s| s.subscribe_requested(storage.load_requests()));
    let s = &h.rt.state;
    assert!(s.config.find_topic("ntfy.sh/news").is_ok());
    assert_eq!(s.page, page);
    assert!(storage.load_requests().is_empty());
}

#[test]
fn unsafe_links_are_not_opened() {
    let mut h = Harness::new(Ui::demo());
    let server = h.rt.state.config.topics[0].server_id;
    h.rt.update(|s, tx| {
        s.receive(
            server,
            Message {
                id: "evil".into(),
                time: ntfy_core::now(),
                topic: "deploys".into(),
                click: Some("file:///Applications/Calculator.app".into()),
                ..Message::default()
            },
        );
        s.run(Command::OpenMessage(format!("{server}-evil")), tx);
    });
    assert!(h.rt.state.flash.as_ref().is_some_and(|f| f.starts_with("Not opened")));
}

#[test]
fn muting_and_snoozing() {
    let mut h = Harness::new(Ui::demo());
    let id = h.rt.state.config.topics[0].id;
    let muted = |h: &Harness| mute_choice(h.rt.state.config.topic(id).unwrap(), ntfy_core::now());
    h.run(Command::ShowTopic(id));
    for choice in 0..4 {
        h.click(&format!("mute/segment{choice}"));
        assert_eq!(muted(&h), choice);
    }
    h.run(Command::ShowFeed(None));
    assert!(h.rt.find("mute").is_none(), "with several topics, one must be picked");
    h.click(&format!("topic-{id}"));
    for choice in [0, 3] {
        h.click("mute");
        assert_eq!(muted(&h), choice);
    }
    h.click("snooze");
    assert!(h.rt.state.is_snoozed());
    h.click("snooze");
    assert!(!h.rt.state.is_snoozed());
}

#[test]
fn a_sign_in_needs_every_field() {
    let mut h = Harness::new(Ui::demo());
    let id = h.rt.state.config.servers[1].id;
    h.run(Command::ShowServer(id));
    h.run(Command::SetAuth(Auth::Basic));
    h.click("save");
    assert!(matches!(h.rt.state.server_form.result, Some(Err(_))));
    assert_eq!(h.rt.state.config.servers[1].auth, Auth::None);
    h.edit(|s| {
        s.server_form.username = TextEdit::new("phil");
        s.server_form.secret = TextEdit::new("mypass");
    });
    h.click("save");
    let server = &h.rt.state.config.servers[1];
    assert_eq!((server.auth, server.username.as_str()), (Auth::Basic, "phil"));
}

#[test]
fn a_late_status_of_a_removed_server_is_ignored() {
    let mut h = Harness::new(Ui::demo());
    let id = h.rt.state.config.servers[0].id;
    h.run(Command::RemoveServer(id));
    h.edit(|s| s.status_changed(id, Status::Connected));
    assert!(!h.rt.state.status.contains_key(&id));
}

#[test]
fn the_feed_shows_topics_and_messages() {
    let h = Harness::new(Ui::demo());
    let s = &h.rt.state;
    for topic in &s.config.topics {
        assert!(h.rt.find(&format!("topic-{}", topic.id)).is_some());
    }
    assert!(h.rt.find(&format!("message-{}", s.history.items()[0].key())).is_some());
}

#[test]
fn a_single_topic_needs_no_picking() {
    let mut ui = Ui::demo();
    let only = ui.config.topics[2].id;
    assert!(ui.feed_topic().is_none(), "with several, one must be picked");
    ui.config.topics.drain(..2);
    let mut h = Harness::new(ui);
    assert_eq!(h.rt.state.feed_topic().map(|t| t.id), Some(only));
    h.edit(|s| s.draft = TextEdit::new("hello"));
    h.click("publish");
    assert!(h.rt.state.draft.text.is_empty(), "sent");
    let muted = |h: &Harness| h.rt.state.config.topics[0].is_muted(ntfy_core::now());
    assert!(!muted(&h));
    h.click("mute");
    assert!(muted(&h));
}

#[test]
fn settings_offer_updates_only_in_builds_that_update() {
    let mut h = Harness::new(Ui::demo());
    h.run(Command::ShowSettings);
    assert!(h.rt.try_click("update").is_err());
    h.edit(|s| s.update = View::Ready("9.9.9".into()));
    assert!(h.rt.try_click("update").is_ok());
}

#[test]
fn settings_offer_both_feedback_forms() {
    let mut h = Harness::new(Ui::demo());
    h.run(Command::ShowSettings);
    for key in ["report-problem", "suggest-feature"] {
        assert!(h.rt.find(key).is_some(), "{key}");
    }
}

#[test]
fn a_new_topic_is_typed_straight_away() {
    let mut h = Harness::new(Ui::demo());
    h.run(Command::NewTopic);
    h.rt.key(rune::Key::Text("a".into()).into());
    h.rt.frame(1.0);
    assert_eq!(h.rt.state.topic_form.name.text, "a");
}

#[test]
fn escape_goes_one_page_up() {
    let mut h = Harness::new(Ui::demo());
    let topic = h.rt.state.config.topics[0].id;
    h.run(Command::ShowFeed(Some(topic)));
    h.run(Command::ShowTopic(topic));
    for page in [Page::Settings, Page::Feed] {
        h.run(Command::Back);
        assert_eq!(h.rt.state.page, page);
    }
    assert_eq!(h.rt.state.filter, Some(topic), "the feed keeps its topic");
}
