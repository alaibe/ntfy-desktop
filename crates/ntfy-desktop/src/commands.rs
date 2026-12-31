//! Everything the user can do, as one list: buttons, keys and the tray menu all send a `Command` to [`Ui::run`].

use ntfy_core::api;
use ntfy_core::config::Auth;
use ntfy_core::message::Action;
use rune::{Key, KeyEvent, TextEdit, Tx};
use uuid::Uuid;

use crate::feedback::Feedback;
use crate::state::{FEED_PAGE, Ui};

/// A message is named by its history key.
#[derive(Clone, Debug)]
pub enum Command {
    OpenPanel,
    /// With the token a Wayland compositor gives focus for.
    TogglePanel(Option<String>),
    Back,
    Quit,

    /// The feed, of one topic or all.
    ShowFeed(Option<Uuid>),
    ShowOlder,
    MarkRead(String),
    MarkAllRead(Option<Uuid>),
    OpenMessage(String),
    RunAction(String, Action),
    DeleteMessage(String),
    DeleteAll(Option<Uuid>),
    Publish,

    NewTopic,
    RandomName,
    Subscribe,
    ShowTopic(Uuid),
    RenameTopic(Uuid),
    SetMinPriority(Uuid, u8),
    /// An index into `MUTE_CHOICES`.
    Mute(Uuid, usize),
    ToggleMute(Uuid),
    Unsubscribe(Uuid),

    ShowServer(Uuid),
    SetAuth(Auth),
    SaveServer,
    RemoveServer(Uuid),

    ShowSettings,
    ToggleSnooze,
    ToggleLoginItem,
    ToggleUsage,
    ToggleErrorReports,
    CheckForUpdates,
    InstallUpdate,
    GiveFeedback(Feedback),
}

impl Ui {
    pub fn run(&mut self, command: Command, tx: &mut Tx) {
        match command {
            Command::OpenPanel => self.open_panel(None),
            Command::TogglePanel(token) => self.toggle_panel(token.as_deref()),
            Command::Back => self.back(tx),
            Command::Quit => {
                // `on_quit` runs only when the panel is open.
                self.save_now();
                tx.quit();
            }

            Command::ShowFeed(topic) => self.show_feed(topic),
            Command::ShowOlder => self.shown += FEED_PAGE,
            Command::MarkRead(key) => self.mark_read(&key),
            Command::MarkAllRead(topic) => self.mark_all_read(topic),
            Command::OpenMessage(key) => self.open_message(&key, tx),
            Command::RunAction(key, action) => self.run_action(&key, &action, tx),
            Command::DeleteMessage(key) => self.delete_message(&key),
            Command::DeleteAll(topic) => self.delete_all(topic),
            Command::Publish => self.publish(),

            Command::NewTopic => self.new_topic(),
            Command::RandomName => self.topic_form.name = TextEdit::new(api::random_topic_name()),
            Command::Subscribe => self.add_topic(),
            Command::ShowTopic(id) => self.show_topic(id),
            Command::RenameTopic(id) => self.rename_topic(id),
            Command::SetMinPriority(id, priority) => self.edit_topic(id, |t| t.min_priority = priority),
            Command::Mute(id, choice) => self.mute(id, choice),
            Command::ToggleMute(id) => self.toggle_mute(id),
            Command::Unsubscribe(id) => self.unsubscribe(id),

            Command::ShowServer(id) => self.show_server(id),
            Command::SetAuth(auth) => {
                self.server_form.auth = auth;
                self.server_form.result = None;
            }
            Command::SaveServer => self.save_server(),
            Command::RemoveServer(id) => self.remove_server(id),

            Command::ShowSettings => self.show_settings(),
            Command::ToggleSnooze => self.toggle_snooze(),
            Command::ToggleLoginItem => self.toggle_login_item(),
            Command::ToggleUsage => self.toggle_usage(),
            Command::ToggleErrorReports => self.toggle_error_reports(),
            Command::CheckForUpdates => self.check_for_updates(),
            Command::InstallUpdate => self.install_update(),
            Command::GiveFeedback(kind) => self.give_feedback(kind, tx),
        }
        self.page_shown();
    }
}

/// An element's handler that runs `command`.
pub fn send(command: Command) -> impl Fn(&mut Ui, &mut Tx) + 'static {
    move |s, tx| s.run(command.clone(), tx)
}

/// The keys no text field took.
pub fn on_key(s: &mut Ui, event: &KeyEvent, tx: &mut Tx) -> bool {
    let command = match &event.key {
        Key::Command(',') => Command::ShowSettings,
        Key::Command('q') => Command::Quit,
        Key::Text(text) if text == "n" => Command::NewTopic,
        Key::Escape => Command::Back,
        _ => return false,
    };
    s.run(command, tx);
    true
}
