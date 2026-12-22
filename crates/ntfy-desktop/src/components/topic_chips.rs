use rune::{Color, El, row, text};

use crate::commands::{Command, send};
use crate::state::Ui;
use crate::theme::{self, Look};

/// One chip per topic, to filter by.
pub fn topic_chips(s: &Ui, l: &Look) -> El {
    let chip = |key: String, name: &str, unread: usize, current: bool, topic| {
        let (color, fill) = if current {
            (l.t.accent, l.t.accent_soft)
        } else {
            (l.t.muted, Color::TRANSPARENT)
        };
        let mut chip = row()
            .key(key)
            .h(28.0)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(3.0)
            .fill(fill)
            .hover(l.t.hover)
            .role("button")
            .label(name.to_owned())
            .focusable(true)
            .on_press(send(Command::ShowFeed(topic)))
            .child(text(name.to_owned()).font(theme::CONTROL).color(color));
        if unread > 0 {
            chip = chip.child(text(unread.to_string()).font(theme::META).color(color));
        }
        chip
    };
    let each = s.config.topics.iter().map(|t| {
        chip(
            format!("topic-{}", t.id),
            t.title(),
            s.history.unread(Some(t.id)),
            s.filter == Some(t.id),
            Some(t.id),
        )
    });
    let all = chip("all".into(), "All", s.history.unread(None), s.filter.is_none(), None);
    row()
        .key("topics")
        .w_full()
        .px(8.0)
        .pb(8.0)
        .gap(4.0)
        .scroll_x()
        .scroll_x_wheel(true)
        .child(all)
        .children(each)
}
