//! Small marks and words: tags, dots, rules, labels and notes.

use rune::{Color, El, el, row, text};

use crate::theme::{self, Look};

pub fn rule(l: &Look) -> El {
    el().w_full().h(1.0).fill(l.t.line)
}

pub fn note(content: impl Into<String>, l: &Look) -> El {
    text(content.into()).font(theme::TEXT).color(l.t.muted)
}

/// A few words in uppercase mono.
pub fn label(content: &str, l: &Look) -> El {
    text(content.to_uppercase()).font(theme::LABEL).color(l.t.muted)
}

pub fn tag(content: &str, color: Color, fill: Color, edge: Color) -> El {
    row()
        .h(20.0)
        .px(4.0)
        .items_center()
        .radius(2.0)
        .fill(fill)
        .border(1.0, edge)
        .child(text(content.to_uppercase()).font(theme::TAG).color(color))
}

pub fn status_tag(content: &str, color: Color) -> El {
    tag(content, color, color.alpha(0.12), color)
}

pub fn dot(color: Color) -> El {
    el().size(6.0, 6.0).radius(3.0).fill(color)
}

/// A glowing dot, for unread messages and live connections.
pub fn lit(l: &Look) -> El {
    dot(l.t.accent).shadow(0.0, 6.0, l.t.accent)
}
