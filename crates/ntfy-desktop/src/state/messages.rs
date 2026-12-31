//! Messages: received, notified, read, acted on and published.

use ntfy_core::client::{self, Outgoing};
use ntfy_core::config::Topic;
use ntfy_core::delivery::{self, Decision};
use ntfy_core::history::Item;
use ntfy_core::message::{Action, Message};
use ntfy_core::now;
use rune::{OpenUrlError, TextEdit, Tx};
use rune_notify::{Notification, Urgency};
use uuid::Uuid;

use super::{Page, Ui};

impl Ui {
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

    pub(super) fn open_external(&mut self, url: &str, tx: &mut Tx) {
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
            self.messages_handled(&[key]);
        }
    }

    pub fn mark_all_read(&mut self, topic: Option<Uuid>) {
        let keys = self.history.mark_all_read(topic);
        self.messages_handled(&keys);
    }

    pub fn delete_message(&mut self, key: &str) {
        self.history.delete(key);
        self.messages_handled(&[key]);
    }

    pub fn delete_all(&mut self, topic: Option<Uuid>) {
        let keys = self.history.delete_all(topic);
        self.messages_handled(&keys);
    }

    /// After messages were read or deleted: takes their notifications away and saves.
    fn messages_handled(&mut self, keys: &[impl AsRef<str>]) {
        if self.services.is_some() {
            rune_notify::remove(&keys.iter().map(AsRef::as_ref).collect::<Vec<_>>());
        }
        self.history_changed();
    }

    /// Publishes the draft.
    pub fn publish(&mut self) {
        let text = self.draft.text.trim().to_owned();
        let Some(topic) = self.feed_topic() else { return };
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
        let sent = Outgoing {
            text: text.clone(),
            ..Outgoing::default()
        };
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
