//! A page's header, sections and rows.

use rune::{El, ScrollSpec, col, row, text};

use super::{icon_button, label, note, rule};
use crate::commands::Command;
use crate::icons;
use crate::theme::{self, Look};

pub fn header(lead: Option<El>, title: &str, detail: Option<El>, actions: Vec<El>, l: &Look) -> El {
    let mut titles = col().grow(1.0).shrink().min_w(0.0).gap(2.0).child(
        text(title.to_owned())
            .key("title")
            .font(theme::TITLE)
            .color(l.t.fg)
            .truncate(),
    );
    if let Some(detail) = detail {
        titles = titles.child(detail);
    }
    let mut bar = row()
        .key("header")
        .w_full()
        .h(56.0)
        .px(12.0)
        .gap(4.0)
        .items_center()
        .window_drag();
    if let Some(lead) = lead {
        bar = bar.child(lead);
    }
    bar.child(titles).children(actions)
}

pub fn scroller(key: &str) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
}

pub fn page(title: &str, detail: &str, sections: Vec<El>, l: &Look) -> El {
    let back = icon_button("back", &icons::ARROW_LEFT, "Back", Command::Back, l);
    let detail = text(detail.to_owned()).font(theme::META).color(l.t.muted).truncate();
    col()
        .child(header(Some(back), title, Some(detail), vec![], l))
        .child(rule(l))
        .child(scroller("form").padding(16.0).gap(24.0).children(sections))
}

pub fn section(title: &str, control: El, l: &Look) -> El {
    col().w_full().gap(8.0).child(label(title, l)).child(control)
}

/// A settings row: text on the left, its control on the right, a line above.
pub fn setting(title: &str, detail: String, control: El, l: &Look) -> El {
    let texts = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(text(title.to_owned()).font(theme::ROW).color(l.t.fg).truncate())
        .child(note(detail, l).truncate());
    let line = row()
        .w_full()
        .py(12.0)
        .gap(16.0)
        .items_center()
        .child(texts)
        .child(control);
    col().w_full().child(rule(l)).child(line)
}
