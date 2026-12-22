//! What the panel shows and everything that changes it, split by subject. The user's own actions arrive as commands
//! (`commands.rs`); the rest is events from the network, the system and timers.

mod connections;
mod demo;
mod messages;
mod panel;
mod saving;
mod servers;
mod settings;
mod topics;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use ntfy_core::config::{Auth, Config};
use ntfy_core::connection::Status;
use ntfy_core::history::History;
use rune::TextEdit;
use rune::login_item::LoginItemStatus;
use uuid::Uuid;

use crate::services::{Services, read_secrets};
use crate::tray::Summary;
use crate::updates::View;
use crate::usage::Tracker;

pub use demo::SCENES;
pub use topics::{MUTE_CHOICES, PRIORITIES, mute_choice};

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
    /// Whether usage statistics and error reports are on; None in a build that sends none.
    pub usage: Option<bool>,
    pub error_reports: Option<bool>,
    tracker: Tracker,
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
            usage: services.as_ref().and_then(|s| Some(s.usage.as_ref()?.is_enabled())),
            error_reports: services
                .as_ref()
                .and_then(|s| Some(s.error_reports.as_ref()?.is_enabled())),
            tracker: Tracker::new(),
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
        services.watch_requests();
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

    /// Keeps "5m" labels and an expired snooze up to date.
    pub(super) fn tick(&mut self) {
        if self.config.snoozed_until.is_some() && !self.is_snoozed() {
            self.config.snoozed_until = None;
            self.config_changed();
        }
        if let Some(services) = &self.services {
            services.after(Duration::from_secs(30), Self::tick);
        }
    }

    pub(super) fn refresh_tray(&self) {
        if let Some(services) = &self.services {
            services.update_tray(Summary {
                unread: self.history.unread(None),
                alert: self.history.has_unread_alert(),
                snoozed: self.is_snoozed(),
                update: self.update.clone(),
            });
        }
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
}
