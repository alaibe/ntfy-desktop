//! The panel: opening, closing and moving between pages.

use std::time::{Duration, Instant};

use ntfy_core::config::Topic;
use rune::{TextEdit, Tx};
use uuid::Uuid;

use super::{FEED_PAGE, Page, Ui};
use crate::usage;

impl Ui {
    pub fn open_panel(&mut self, token: Option<&str>) {
        self.shown = FEED_PAGE;
        self.page_shown();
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

    /// Closes the panel when something else takes focus, as menus do. Without a tray icon to reopen it, it stays.
    pub fn focus_changed(&mut self, focused: bool) {
        let turn = self.tracker.front(focused, Instant::now());
        self.count_when_settled(turn);
        if let Some(services) = self.services.as_ref().filter(|s| !focused && s.has_tray()) {
            services.handle.close();
            self.focus_lost_at = Some(Instant::now());
        }
    }

    pub fn show_feed(&mut self, topic: Option<Uuid>) {
        if self.filter != topic {
            self.draft = TextEdit::new("");
        }
        self.page = Page::Feed;
        self.filter = topic;
        self.shown = FEED_PAGE;
    }

    /// The topic the feed is about: the one picked, or the only one.
    pub fn feed_topic(&self) -> Option<&Topic> {
        match (self.filter, self.config.topics.as_slice()) {
            (Some(id), _) => self.config.topic(id),
            (None, [only]) => Some(only),
            _ => None,
        }
    }

    /// Counts the page now shown, for the usage statistics, once it has stayed.
    pub fn page_shown(&mut self) {
        let turn = self.tracker.show(self.page);
        self.count_when_settled(turn);
    }

    fn count_when_settled(&self, turn: Option<u64>) {
        let Some((turn, services)) = turn.zip(self.services.as_ref()) else {
            return;
        };
        services.after(usage::SETTLE, move |s| {
            if let Some(screen) = s.tracker.settled(turn)
                && let Some(services) = &s.services
            {
                services.count(screen);
            }
        });
    }

    /// One page up; from the feed, closes the panel.
    pub fn back(&mut self, tx: &mut Tx) {
        match self.page {
            Page::Topic(_) | Page::Server(_) => self.show_settings(),
            Page::AddTopic | Page::Settings => self.show_feed(self.filter),
            Page::Feed => tx.close_window(),
        }
    }
}
