use ntfy_core::history::Item;
use ntfy_core::now;
use rune::{Color, El, col, row, text};
use rune_kit::ButtonVariant;

use super::{button, dot, icon_button, lit, note, status_tag, tag};
use crate::commands::{Command, send};
use crate::icons;
use crate::theme::{self, Look};

/// "now", "4m", "3h" or "2d".
pub fn age(seconds: i64) -> String {
    match seconds {
        ..60 => "now".into(),
        60..3600 => format!("{}m", seconds / 60),
        3600..86400 => format!("{}h", seconds / 3600),
        _ => format!("{}d", seconds / 86400),
    }
}

/// `topic` is its topic's title, shown under the message when `with_topic`.
pub fn message(item: &Item, topic: &str, with_topic: bool, l: &Look) -> El {
    let t = &l.t;
    let m = &item.message;
    let key = item.key();
    let lead = if item.read { dot(Color::TRANSPARENT) } else { lit(l) }.mt(7.0);

    let title = text(m.display_title(topic))
        .font(if item.read { theme::ROW } else { theme::ROW_UNREAD })
        .color(t.fg)
        .selectable(true)
        .wrap()
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    let when = text(age(now() - m.time)).font(theme::META).color(t.muted).mt(2.0);
    let mut body = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(4.0)
        .child(row().w_full().gap(8.0).child(title).child(when));
    if let Some(content) = m.message.as_ref().filter(|t| !t.is_empty()) {
        body = body.child(note(content.clone(), l).selectable(true).wrap().w_full());
    }

    let mut details = row().w_full().gap(4.0).mt(4.0).items_center();
    match m.priority() {
        5 => details = details.child(status_tag("urgent", t.danger)),
        4 => details = details.child(status_tag("high", t.warning)),
        _ => {}
    }
    let plain = |content: &str| tag(content, t.muted, t.hover, Color::TRANSPARENT);
    details = details.children(m.plain_tags().take(2).map(plain));
    let more = m.plain_tags().count().saturating_sub(2);
    if more > 0 {
        details = details.child(plain(&format!("+{more}")));
    }
    let mut source = if with_topic { topic.to_owned() } else { String::new() };
    if let Some(file) = &m.attachment {
        source = if source.is_empty() {
            file.name.clone()
        } else {
            format!("{source} · {}", file.name)
        };
    }
    body = body.child(
        details.child(
            text(source)
                .font(theme::META)
                .color(t.muted)
                .truncate()
                .shrink()
                .min_w(0.0),
        ),
    );

    let mut buttons = Vec::new();
    if m.open_url().is_some() {
        let open = Command::OpenMessage(key.clone());
        buttons.push(button("open", "Open link", ButtonVariant::Neutral, open, l));
    }
    for (n, action) in m.supported_actions().enumerate() {
        let run = Command::RunAction(key.clone(), action.clone());
        buttons.push(button(
            &format!("action-{n}"),
            &action.label,
            ButtonVariant::Neutral,
            run,
            l,
        ));
    }
    if !buttons.is_empty() {
        body = body.child(row().w_full().gap(8.0).mt(4.0).flex_wrap().children(buttons));
    }

    let delete = Command::DeleteMessage(key.clone());
    let remove = icon_button("delete", &icons::X, "Delete message", delete, l);
    row()
        .key(format!("message-{key}"))
        .w_full()
        .pl(12.0)
        .pr(4.0)
        .py(8.0)
        .gap(8.0)
        .hover(t.hover)
        .on_press(send(Command::MarkRead(key)))
        .child(lead)
        .child(body)
        .child(remove)
}
