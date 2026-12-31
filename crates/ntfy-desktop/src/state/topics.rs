//! Topics: subscribing, muting and leaving.

use std::path::PathBuf;

use ntfy_core::config::{DEFAULT_SERVER, FOREVER, Topic};
use ntfy_core::storage::SubscribeRequest;
use ntfy_core::{api, now};
use rune::TextEdit;
use uuid::Uuid;

use super::{HOUR, Page, TopicForm, Ui};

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

impl Ui {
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

    /// Subscribes to what the command line asked for, without leaving the page the user is on.
    pub fn subscribe_requested(&mut self, requests: Vec<(PathBuf, SubscribeRequest)>) {
        for (file, request) in requests {
            match self.config.subscribe(&request.server, &request.topic, now()) {
                Ok(_) => self.config_changed(),
                Err(err) => self.show_flash(format!("Not subscribed: {err}")),
            }
            // Last: its absence tells the command line the topic is saved.
            let _ = std::fs::remove_file(file);
        }
        self.sync_connections();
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

    pub fn toggle_mute(&mut self, id: Uuid) {
        self.edit_topic(id, |t| t.muted_until = (!t.is_muted(now())).then_some(FOREVER));
    }

    pub fn unsubscribe(&mut self, id: Uuid) {
        self.config.unsubscribe(id);
        self.forget(&[id]);
        self.show_feed(None);
    }

    /// Cleans up after removed topics.
    pub(super) fn forget(&mut self, topics: &[Uuid]) {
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
}
