use ntfy_core::config::Topic;
use ntfy_core::connection::Status;
use ntfy_core::now;
use rune::{El, col, row, text};
use rune_kit::ButtonVariant;

use crate::commands::Command;
use crate::components::{
    button, composer, dot, empty, header, icon_button, icon_toggle, lit, message, rule, scroller, status_tag,
    topic_chips,
};
use crate::icons;
use crate::state::Ui;
use crate::theme::{self, Look};

pub fn feed(s: &Ui, l: &Look) -> El {
    let topic = s.filter.and_then(|id| s.config.topic(id));
    if s.config.topics.is_empty() {
        return col()
            .child(header(None, "ntfy", None, actions(s, l), l))
            .child(rule(l))
            .child(empty(
                "no topics yet",
                "Subscribe to a topic on ntfy.sh or your own server. Its messages land here.",
                Some(button(
                    "welcome-add",
                    "Add topic…",
                    ButtonVariant::Submit,
                    Command::NewTopic,
                    l,
                )),
                l,
            ));
    }
    let title = topic.map_or("ntfy", Topic::title);
    let mut page = col().child(header(None, title, Some(connection(s, l)), actions(s, l), l));
    if s.config.topics.len() > 1 {
        page = page.child(topic_chips(s, l));
    }
    page = page.child(rule(l));

    let matching = || s.history.items().iter().filter(|i| i.is_in(s.filter));
    if matching().next().is_none() {
        page = page.child(empty("all quiet", "New messages land here.", None, l));
    } else {
        let mut list = scroller("messages").children(matching().take(s.shown).map(|item| {
            let topic = s.config.topic(item.topic_id).map_or("", Topic::title);
            message(item, topic, s.filter.is_none(), l)
        }));
        if matching().nth(s.shown).is_some() {
            let older = button("older", "Show older", ButtonVariant::Neutral, Command::ShowOlder, l);
            list = list.child(row().w_full().py(12.0).justify_center().child(older));
        }
        page = page.child(list);
    }
    if s.feed_topic().is_some() {
        page = page.child(rule(l)).child(composer(s, l));
    }
    page
}

/// The header's buttons.
fn actions(s: &Ui, l: &Look) -> Vec<El> {
    let mut actions = Vec::new();
    if s.history.unread(s.filter) > 0 {
        let read = Command::MarkAllRead(s.filter);
        actions.push(icon_button("mark-read", &icons::CHECK_CHECK, "Mark all read", read, l));
    }
    if s.history.items().iter().any(|i| i.is_in(s.filter)) {
        let delete = Command::DeleteAll(s.filter);
        actions.push(icon_button(
            "delete-all",
            &icons::TRASH,
            "Delete all messages",
            delete,
            l,
        ));
    }
    if let Some(topic) = s.feed_topic() {
        let muted = topic.is_muted(now());
        let help = if muted { "Unmute topic" } else { "Mute topic" };
        let mute = Command::ToggleMute(topic.id);
        actions.push(icon_toggle("mute", &icons::VOLUME_X, help, muted, mute, l));
    }
    if !s.config.topics.is_empty() {
        let snoozed = s.is_snoozed();
        let help = if snoozed { "Resume" } else { "Snooze 1 h" };
        let snooze = Command::ToggleSnooze;
        actions.push(icon_toggle("snooze", &icons::BELL_OFF, help, snoozed, snooze, l));
    }
    actions.push(icon_button(
        "add-topic",
        &icons::PLUS,
        "Add topic",
        Command::NewTopic,
        l,
    ));
    let settings = Command::ShowSettings;
    actions.push(icon_button("settings", &icons::SLIDERS, "Settings", settings, l));
    actions
}

/// The connections the feed depends on, worst first.
fn connection(s: &Ui, l: &Look) -> El {
    let shown = s.config.servers.iter().filter(|server| {
        let mut topics = s.config.topics_of(server.id);
        topics.any(|t| s.filter.is_none_or(|id| id == t.id))
    });
    let mut state = row().key("connection").gap(8.0).items_center();
    let mut label = "Live".to_owned();
    let mut lead = lit(l);
    for server in shown {
        match s.status.get(&server.id) {
            Some(Status::Connected) => {}
            Some(Status::Failed(why)) => {
                (lead, label) = (status_tag("err", l.t.danger), format!("{}: {why}", server.name()));
                break;
            }
            Some(Status::Connecting) | None => (lead, label) = (dot(l.t.subtle), "Connecting".to_owned()),
        }
    }
    if s.feed_topic().is_some_and(|t| t.is_muted(now())) {
        label.push_str(" · muted");
    }
    if s.is_snoozed() {
        label.push_str(" · snoozed");
    }
    state = state.child(lead);
    state.child(
        text(label)
            .font(theme::META)
            .color(l.t.muted)
            .truncate()
            .shrink()
            .min_w(0.0),
    )
}
