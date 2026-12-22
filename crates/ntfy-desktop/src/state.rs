use std::collections::HashMap;
use std::time::{Duration, Instant};

use ntfy_core::api;
use ntfy_core::client::{self, Login};
use ntfy_core::config::{Auth, Config, DEFAULT_SERVER, FOREVER, Server, Topic};
use ntfy_core::connection::{Status, Subscription};
use ntfy_core::delivery::{self, Decision};
use ntfy_core::history::{History, Item};
use ntfy_core::message::{Action, Message};
use ntfy_core::now;
use rune::login_item::{LoginItemStatus, login_item_status, set_login_item};
use rune::{OpenUrlError, TextEdit, Tx};
use rune_notify::{Notification, Urgency};
use uuid::Uuid;

use crate::services::{Services, read_secrets, write_secret};
use crate::tray::Summary;
use crate::updates::View;

const HOUR: i64 = 60 * 60;
/// Messages the feed shows before "Show older".
pub const FEED_PAGE: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Feed,
    AddTopic,
    Topic(Uuid),
    /// A server's sign-in.
    Server(Uuid),
    Settings,
}

/// The "Add topic" page's fields.
#[derive(Default)]
pub struct TopicForm {
    pub server: TextEdit,
    pub name: TextEdit,
    pub error: Option<String>,
}

/// The sign-in page's fields.
#[derive(Default)]
pub struct ServerForm {
    pub auth: Auth,
    pub username: TextEdit,
    pub secret: TextEdit,
    pub result: Option<Result<String, String>>,
}

pub struct Ui {
    pub config: Config,
    pub history: History,
    pub status: HashMap<Uuid, Status>,
    pub page: Page,
    pub filter: Option<Uuid>,
    pub shown: usize,
    pub draft: TextEdit,
    pub topic_form: TopicForm,
    /// The display name of the topic on its settings page.
    pub topic_title: TextEdit,
    pub server_form: ServerForm,
    /// How far the updater is; `Disabled` in a build that doesn't update itself.
    pub update: View,
    pub login_item: Option<LoginItemStatus>,
    /// Short-lived feedback under the feed.
    pub flash: Option<String>,
    flash_count: u64,
    /// Passwords and tokens. A server with a sign-in is missing until the credential store has answered.
    secrets: HashMap<Uuid, String>,
    config_unsaved: bool,
    history_unsaved: bool,
    /// When the panel closed because something else took focus.
    focus_lost_at: Option<Instant>,
    /// None in tests and headless renders.
    services: Option<Services>,
}

impl Ui {
    pub fn new(config: Config, history: History, services: Option<Services>) -> Self {
        Self {
            config,
            history,
            status: HashMap::new(),
            page: Page::Feed,
            filter: None,
            shown: FEED_PAGE,
            draft: TextEdit::new(""),
            topic_form: TopicForm::default(),
            topic_title: TextEdit::new(""),
            server_form: ServerForm::default(),
            update: View::Disabled,
            login_item: None,
            flash: None,
            flash_count: 0,
            secrets: HashMap::new(),
            config_unsaved: false,
            history_unsaved: false,
            focus_lost_at: None,
            services,
        }
    }

    /// Runs once on the main thread when the event loop is up.
    pub fn start(&mut self) {
        let Some(services) = &self.services else { return };
        services.install_tray();
        if self.config.topics.is_empty() {
            // macOS places a new menu-bar icon a moment after it is made.
            services.after(Duration::from_millis(400), |s| s.open_panel(None));
        }
        self.refresh_tray();
        self.tick();
        self.sync_connections();
        let servers = self.config.servers.iter().filter(|s| s.auth != Auth::None);
        let servers = servers.map(|s| s.id).collect::<Vec<_>>();
        if servers.is_empty() {
            return;
        }
        if let Some(services) = &self.services {
            services.run_blocking(
                move || (read_secrets(&servers), servers),
                |s, ((mut secrets, error), servers)| {
                    for id in servers {
                        // What the user typed meanwhile is newer. One not found is empty, for the server to refuse.
                        s.secrets.entry(id).or_insert(secrets.remove(&id).unwrap_or_default());
                    }
                    if let Some(error) = error {
                        s.show_flash(error);
                    }
                    s.sync_connections();
                },
            );
        }
    }

    // The panel

    pub fn open_panel(&mut self, token: Option<&str>) {
        self.shown = FEED_PAGE;
        if let Some(services) = &self.services {
            services.open(token);
        }
    }

    /// A click on the tray icon.
    pub fn toggle_panel(&mut self, token: Option<&str>) {
        let Some(services) = &self.services else { return };
        // The click that closes the panel first takes its focus, which has just closed it.
        let just_closed = self
            .focus_lost_at
            .take()
            .is_some_and(|at| at.elapsed() < Duration::from_millis(300));
        if services.handle.is_visible() {
            services.handle.close();
        } else if !just_closed {
            self.open_panel(token);
        }
    }

    /// Closes the panel as a menu does, when something else takes focus. What was typed is kept. Without a tray icon to
    /// bring it back from, it stays.
    pub fn focus_changed(&mut self, focused: bool) {
        if let Some(services) = self.services.as_ref().filter(|s| !focused && s.has_tray()) {
            services.handle.close();
            self.focus_lost_at = Some(Instant::now());
        }
    }

    /// Keeps "5m" labels and an expired snooze up to date.
    fn tick(&mut self) {
        if self.config.snoozed_until.is_some() && !self.is_snoozed() {
            self.config.snoozed_until = None;
            self.config_changed();
        }
        if let Some(services) = &self.services {
            services.after(Duration::from_secs(30), Self::tick);
        }
    }

    // Persistence

    fn config_changed(&mut self) {
        self.config_unsaved = true;
        self.save_now();
        self.refresh_tray();
    }

    fn history_changed(&mut self) {
        self.save_soon(false);
        self.refresh_tray();
    }

    /// Makes one write of a burst of messages or keystrokes.
    fn save_soon(&mut self, config: bool) {
        let waiting = self.config_unsaved || self.history_unsaved;
        self.config_unsaved |= config;
        self.history_unsaved |= !config;
        if let Some(services) = self.services.as_ref().filter(|_| !waiting) {
            services.after(Duration::from_secs(1), Self::save_now);
        }
    }

    pub fn save_now(&mut self) {
        let config = std::mem::take(&mut self.config_unsaved);
        let history = std::mem::take(&mut self.history_unsaved);
        let Some(Services { storage, .. }) = &self.services else {
            return;
        };
        let saved = if config {
            storage.save_config(&self.config)
        } else {
            Ok(())
        };
        let saved = saved.and(if history {
            storage.save_history(&self.history)
        } else {
            Ok(())
        });
        if let Err(err) = saved {
            self.show_flash(format!("Can't save: {err}"));
        }
    }

    pub fn check_for_updates(&mut self) {
        if let Some(updates) = self.services.as_mut().and_then(|s| s.updates.as_mut()) {
            updates.check();
        }
    }

    pub fn install_update(&mut self) {
        if let Some(updates) = self.services.as_mut().and_then(|s| s.updates.as_mut()) {
            updates.install();
        }
    }

    pub fn poll_updates(&mut self, tx: &mut Tx) {
        if let Some(updates) = self.services.as_mut().and_then(|s| s.updates.as_mut()) {
            self.update = updates.poll(tx);
            self.refresh_tray();
        }
    }

    fn refresh_tray(&self) {
        if let Some(services) = &self.services {
            services.update_tray(Summary {
                unread: self.history.unread(None),
                alert: self.history.has_unread_alert(),
                snoozed: self.is_snoozed(),
                update: self.update.clone(),
            });
        }
    }

    // Connections

    fn login(&self, server: &Server) -> Option<Login> {
        Login::new(server.auth, &server.username, self.secrets.get(&server.id)?)
    }

    /// Whether a server's sign-in is still being read. The credential store can wait on a prompt.
    fn awaits_secret(&self, server: &Server) -> bool {
        server.auth != Auth::None && !self.secrets.contains_key(&server.id)
    }

    pub fn sync_connections(&mut self) {
        let mut desired: HashMap<Uuid, Subscription> = HashMap::new();
        for server in self.config.servers.iter().filter(|s| !self.awaits_secret(s)) {
            let topics: Vec<String> = self.config.topics_of(server.id).map(|t| t.name.clone()).collect();
            if !topics.is_empty() {
                desired.insert(
                    server.id,
                    Subscription {
                        base_url: server.base_url.clone(),
                        topics,
                        login: self.login(server),
                    },
                );
            }
        }
        self.status.retain(|id, _| desired.contains_key(id));
        if let Some(services) = &mut self.services {
            services
                .connections
                .update(desired, |id| self.history.resume_time(&self.config, id));
        }
    }

    pub fn reconnect(&mut self) {
        if let Some(services) = &mut self.services {
            services
                .connections
                .reconnect_all(|id| self.history.resume_time(&self.config, id));
        }
    }

    pub fn status_changed(&mut self, server_id: Uuid, status: Status) {
        // A stopped connection's last event can still arrive.
        if self.config.topics_of(server_id).next().is_some() {
            self.status.insert(server_id, status);
        }
    }

    pub fn receive(&mut self, server_id: Uuid, message: Message) {
        let Some(item) = self.history.receive(&self.config, server_id, message) else {
            return;
        };
        let now = now();
        if let Some(topic) = self.config.topic(item.topic_id)
            && let Decision::Notify { sound } = delivery::decide(&item.message, topic, self.config.is_snoozed(now), now)
            && self.services.is_some()
        {
            rune_notify::post(&notification(item, topic, sound));
        }
        self.history_changed();
    }

    // Messages

    /// A click on a notification (`action` none) or on one of its buttons (`action` its index).
    pub fn notification_clicked(&mut self, key: &str, action: Option<&str>, token: Option<&str>, tx: &mut Tx) {
        let Some(item) = self.history.get(key) else { return };
        match action {
            Some(action) => {
                let picked = action
                    .parse()
                    .ok()
                    .and_then(|n| item.message.supported_actions().nth(n))
                    .cloned();
                if let Some(picked) = picked {
                    self.run_action(key, &picked, tx);
                }
            }
            None if item.message.open_url().is_some() => self.open_message(key, tx),
            None => {
                self.page = Page::Feed;
                self.filter = Some(item.topic_id);
                self.mark_read(key);
                self.open_panel(token);
            }
        }
    }

    /// Marks a message read and opens its link, if it has one.
    pub fn open_message(&mut self, key: &str, tx: &mut Tx) {
        self.mark_read(key);
        if let Some(url) = self
            .history
            .get(key)
            .and_then(|i| i.message.open_url())
            .map(str::to_owned)
        {
            self.open_external(&url, tx);
        }
    }

    fn open_external(&mut self, url: &str, tx: &mut Tx) {
        // Messages can come from anyone: Rune opens only web and mail links.
        match tx.open_url(url) {
            Ok(()) => {}
            Err(OpenUrlError::Failed(err)) => self.show_flash(format!("Can't open {url}: {err}")),
            Err(_) => self.show_flash(format!("Not opened, because it isn't a web link: {url}")),
        }
    }

    pub fn run_action(&mut self, key: &str, action: &Action, tx: &mut Tx) {
        self.mark_read(key);
        if action.action == "view" {
            let url = action.url.clone().unwrap_or_default();
            return self.open_external(&url, tx);
        }
        let Some(services) = &self.services else { return };
        let (http, action) = (services.http.clone(), action.clone());
        let label = action.label.clone();
        services.run(
            async move { client::perform(&http, &action).await },
            move |s, result| {
                s.show_flash(match result {
                    Ok(()) => format!("{label}: done"),
                    Err(err) => format!("{label} failed: {err}"),
                });
            },
        );
    }

    pub fn mark_read(&mut self, key: &str) {
        if self.history.mark_read(key) {
            self.remove_notifications(&[key]);
            self.history_changed();
        }
    }

    pub fn mark_all_read(&mut self, topic: Option<Uuid>) {
        let keys = self.history.mark_all_read(topic);
        if !keys.is_empty() {
            self.remove_notifications(&keys.iter().map(String::as_str).collect::<Vec<_>>());
            self.history_changed();
        }
    }

    pub fn delete_message(&mut self, key: &str) {
        self.history.delete(key);
        self.remove_notifications(&[key]);
        self.history_changed();
    }

    fn remove_notifications(&self, keys: &[&str]) {
        if self.services.is_some() {
            rune_notify::remove(keys);
        }
    }

    /// The topic the composer writes to: the one the feed shows, or the only one.
    pub fn publish_topic(&self) -> Option<&Topic> {
        match (self.filter, self.config.topics.as_slice()) {
            (Some(id), _) => self.config.topic(id),
            (None, [only]) => Some(only),
            _ => None,
        }
    }

    /// Publishes the draft.
    pub fn publish(&mut self) {
        let text = self.draft.text.trim().to_owned();
        let Some(topic) = self.publish_topic() else { return };
        let Some(server) = self.config.server(topic.server_id).filter(|_| !text.is_empty()) else {
            return;
        };
        if self.awaits_secret(server) {
            return self.show_flash("Not sent: the saved sign-in is still being read".into());
        }
        let (base, name, login) = (server.base_url.clone(), topic.name.clone(), self.login(server));
        self.draft = TextEdit::new("");
        let Some(services) = &self.services else { return };
        let http = services.http.clone();
        let sent = text.clone();
        let work = async move { client::publish(&http, &base, &name, sent, login.as_ref()).await };
        services.run(work, move |s, result| {
            if let Err(err) = result {
                s.show_flash(format!("Not sent: {err}"));
                // Give the text back unless another draft has begun.
                if s.draft.text.is_empty() {
                    s.draft = TextEdit::new(text);
                }
            }
        });
    }

    pub fn show_flash(&mut self, text: String) {
        self.flash = Some(text);
        self.flash_count += 1;
        let shown = self.flash_count;
        if let Some(services) = &self.services {
            services.after(Duration::from_secs(8), move |s| {
                if s.flash_count == shown {
                    s.flash = None;
                }
            });
        }
    }

    pub fn is_snoozed(&self) -> bool {
        self.config.is_snoozed(now())
    }

    pub fn toggle_snooze(&mut self) {
        self.config.snoozed_until = (!self.is_snoozed()).then(|| now() + HOUR);
        self.config_changed();
    }

    // Topics

    pub fn show_feed(&mut self, topic: Option<Uuid>) {
        if self.filter != topic {
            self.draft = TextEdit::new("");
        }
        self.page = Page::Feed;
        self.filter = topic;
        self.shown = FEED_PAGE;
    }

    /// A link only fills the form in, so a web page can't subscribe someone on its own.
    pub fn open_link(&mut self, link: &str) {
        match api::parse_subscribe_url(link) {
            Some((server, topic)) => self.show_add_topic(&server, &topic),
            None => self.show_flash(format!("Not an ntfy topic link: {link}")),
        }
        self.open_panel(None);
    }

    pub fn new_topic(&mut self) {
        self.show_add_topic(DEFAULT_SERVER, "");
    }

    pub fn show_add_topic(&mut self, server: &str, topic: &str) {
        self.page = Page::AddTopic;
        self.topic_form = TopicForm {
            server: TextEdit::new(server),
            name: TextEdit::new(topic),
            error: None,
        };
        self.topic_form.name.focused = true;
    }

    pub fn add_topic(&mut self) {
        match self
            .config
            .subscribe(&self.topic_form.server.text, &self.topic_form.name.text, now())
        {
            Ok(id) => {
                self.config_changed();
                self.sync_connections();
                self.show_feed(Some(id));
            }
            Err(err) => self.topic_form.error = Some(err.to_owned()),
        }
    }

    pub fn show_topic(&mut self, id: Uuid) {
        let Some(topic) = self.config.topic(id) else { return };
        self.topic_title = TextEdit::new(topic.display_name.clone());
        self.page = Page::Topic(id);
    }

    pub fn rename_topic(&mut self, id: Uuid) {
        if let Some(topic) = self.config.topic_mut(id) {
            topic.display_name = self.topic_title.text.trim().to_owned();
            self.save_soon(true);
        }
    }

    pub fn edit_topic(&mut self, id: Uuid, edit: impl FnOnce(&mut Topic)) {
        if let Some(topic) = self.config.topic_mut(id) {
            edit(topic);
            self.config_changed();
        }
    }

    /// `choice` is an index into [`MUTE_CHOICES`].
    pub fn mute(&mut self, id: Uuid, choice: usize) {
        let until = match choice {
            0 => None,
            1 => Some(now() + HOUR),
            2 => Some(now() + 8 * HOUR),
            _ => Some(FOREVER),
        };
        self.edit_topic(id, |t| t.muted_until = until);
    }

    pub fn unsubscribe(&mut self, id: Uuid) {
        self.config.unsubscribe(id);
        self.forget(&[id]);
        self.show_feed(None);
    }

    /// After topics went away.
    fn forget(&mut self, topics: &[Uuid]) {
        if self.services.is_some() {
            for topic in topics {
                rune_notify::remove_group(&topic.to_string());
            }
        }
        self.history.retain_topics(&self.config);
        if self.filter.is_some_and(|id| self.config.topic(id).is_none()) {
            self.filter = None;
        }
        self.config_changed();
        self.history_changed();
        self.sync_connections();
    }

    // Settings

    pub fn show_settings(&mut self) {
        self.page = Page::Settings;
        self.server_form = ServerForm::default();
        if let Some(services) = &self.services {
            services.run_blocking(login_item_status, |s, status| s.login_item = Some(status));
        }
    }

    pub fn toggle_login_item(&mut self) {
        let enable = !self.login_item.is_some_and(LoginItemStatus::is_enabled);
        if let Some(services) = &self.services {
            services.run_blocking(
                move || set_login_item(enable),
                |s, result| match result {
                    Ok(status) => s.login_item = Some(status),
                    Err(err) => s.show_flash(format!("Can't change launch at login: {err}")),
                },
            );
        }
    }

    pub fn edit_server(&mut self, id: Uuid) {
        let Some(server) = self.config.server(id) else { return };
        self.server_form = ServerForm {
            auth: server.auth,
            username: TextEdit::new(server.username.clone()),
            secret: TextEdit::new(self.secrets.get(&id).cloned().unwrap_or_default()),
            result: None,
        };
        self.page = Page::Server(id);
    }

    /// Saves the sign-in, reconnects with it and checks that the server takes it.
    pub fn save_server(&mut self) {
        let Page::Server(id) = self.page else { return };
        let form = &mut self.server_form;
        let auth = form.auth;
        let username = form.username.text.trim().to_owned();
        let secret = if auth == Auth::None {
            String::new()
        } else {
            form.secret.text.trim().to_owned()
        };
        if auth != Auth::None && secret.is_empty() || auth == Auth::Basic && username.is_empty() {
            form.result = Some(Err("Fill in every field".into()));
            return;
        }
        form.result = Some(Ok("Checking…".into()));
        self.config.set_sign_in(id, auth, &username);
        self.secrets.insert(id, secret.clone());
        self.config_changed();
        self.sync_connections();
        let Some(server) = self.config.server(id) else {
            // Without a topic or a sign-in it is gone.
            return self.remove_server(id);
        };
        let (base, login) = (server.base_url.clone(), self.login(server));
        let Some(services) = &self.services else { return };
        let http = services.http.clone();
        let work = async move {
            let saved = tokio::task::spawn_blocking(move || write_secret(id, &secret)).await;
            if let Err(err) = saved.map_err(|e| e.to_string()).flatten() {
                return Err(format!("Works until you quit, because it can't be saved: {err}"));
            }
            client::test_connection(&http, &base, login.as_ref())
                .await
                .map_err(|err| err.to_string())
        };
        services.run(work, move |s, result| {
            if s.page == Page::Server(id) {
                s.server_form.result = Some(result.map(|()| "Connected and saved".into()));
            }
        });
    }

    pub fn remove_server(&mut self, id: Uuid) {
        let topics = self.config.topics_of(id).map(|t| t.id).collect::<Vec<_>>();
        self.config.remove_server(id);
        self.secrets.remove(&id);
        self.show_settings();
        if let Some(services) = &self.services {
            services.run_blocking(
                move || write_secret(id, ""),
                |s, result| {
                    if let Err(err) = result {
                        s.show_flash(format!("The saved sign-in couldn't be removed: {err}"));
                    }
                },
            );
        }
        self.forget(&topics);
    }
}

pub const MUTE_CHOICES: [&str; 4] = ["Off", "1 h", "8 h", "Forever"];
pub const PRIORITIES: [&str; 5] = ["All", "Low", "Mid", "High", "Max"];

/// Which of [`MUTE_CHOICES`] describes a topic now.
pub fn mute_choice(topic: &Topic, now: i64) -> usize {
    match topic.muted_until {
        Some(FOREVER) => 3,
        Some(until) if until > now + HOUR => 2,
        Some(until) if until > now => 1,
        _ => 0,
    }
}

fn notification(item: &Item, topic: &Topic, sound: bool) -> Notification {
    let message = &item.message;
    let mut body = message.message.clone().unwrap_or_default();
    // The title already is the topic's when the message has none of its own.
    if message.title.as_deref().is_some_and(|t| !t.is_empty()) {
        body = format!("{body}\n{}", topic.title());
    }
    let note = Notification::new(item.key(), message.display_title(topic.title()))
        .body(body)
        .group(topic.id.to_string())
        .sound(sound)
        .urgency(match message.priority() {
            1 | 2 => Urgency::Low,
            5 => Urgency::TimeSensitive,
            _ => Urgency::Normal,
        });
    let actions = message.supported_actions().take(3).enumerate();
    actions.fold(note, |note, (n, action)| note.action(n.to_string(), &action.label))
}

type Scene = (&'static str, fn(&mut Ui));

/// Named states for headless renders: `ntfy-desktop --snap feed.png --scene feed`.
pub const SCENES: &[Scene] = &[
    ("feed", |_| {}),
    ("topic-feed", |s| s.show_feed(Some(s.config.topics[0].id))),
    ("empty", |s| *s = Ui::new(Config::default(), History::default(), None)),
    ("add-topic", Ui::new_topic),
    ("topic", |s| s.show_topic(s.config.topics[0].id)),
    ("settings", Ui::show_settings),
    ("server", |s| s.edit_server(s.config.servers[0].id)),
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
        ui.status = HashMap::from([(public, Status::Connected), (own, Status::Connected)]);
        ui
    }
}
