use ntfy_core::config::Topic;
use ntfy_core::connection::Status;
use rune::{El, col, row, text};
use rune_kit::ButtonVariant;

use crate::commands::Command;
use crate::components::{
    button, composer, dot, empty, header, icon_button, lit, message, rule, scroller, status_tag, topic_chips,
};
use crate::icons;
use crate::state::Ui;
use crate::theme::{self, Look};

pub fn feed(s: &Ui, l: &Look) -> El {
    let topic = s.filter.and_then(|id| s.config.topic(id));
    let mut actions = Vec::new();
    if s.history.unread(s.filter) > 0 {
        actions.push(icon_button(
            "mark-read",
            &icons::CHECK_CHECK,
            "Mark all read",
            Command::MarkAllRead(s.filter),
            l,
        ));
    }
    if !s.config.topics.is_empty() {
        let (help, color) = if s.is_snoozed() {
            ("Resume", l.t.accent)
        } else {
            ("Snooze 1 h", l.t.muted)
        };
        let snooze = icon_button("snooze", &icons::BELL_OFF, help, Command::ToggleSnooze, l);
        actions.push(snooze.color(color));
    }
    actions.push(icon_button(
        "add-topic",
        &icons::PLUS,
        "Add topic",
        Command::NewTopic,
        l,
    ));
    actions.push(icon_button(
        "settings",
        &icons::SLIDERS,
        "Settings",
        Command::ShowSettings,
        l,
    ));

    if s.config.topics.is_empty() {
        return col()
            .child(header(None, "ntfy", None, actions, l))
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
    let mut page = col().child(header(None, title, Some(connection(s, l)), actions, l));
    if s.config.topics.len() > 1 {
        page = page.child(topic_chips(s, l));
    }
    page = page.child(rule(l));

    let matching = || {
        s.history
            .items()
            .iter()
            .filter(|i| s.filter.is_none_or(|id| id == i.topic_id))
    };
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
    if s.publish_topic().is_some() {
        page = page.child(rule(l)).child(composer(s, l));
    }
    page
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
