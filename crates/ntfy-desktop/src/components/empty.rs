use rune::{Align, Color, El, col, el, row, text};

use crate::theme::{self, Look};

/// The empty state: the icon's lit point, a boot line, a sentence and at most one action.
pub fn empty(boot: &str, sentence: &str, action: Option<El>, l: &Look) -> El {
    let boot = row()
        .items_center()
        .child(text("> ").font(theme::BOOT).color(l.t.accent))
        .child(text(boot.to_owned()).font(theme::BOOT).color(l.t.fg))
        .child(el().ml(4.0).size(11.0, 20.0).fill(l.t.accent));
    let lit = el().size(24.0, 24.0).radius(12.0).fill(Color::srgb(0xdfffe4));
    let mut body = col()
        .items_center()
        .gap(16.0)
        .max_w(300.0)
        .child(lit.shadow(0.0, 20.0, l.t.accent))
        .child(boot)
        .child(
            text(sentence.to_owned())
                .font(theme::ROW)
                .color(l.t.muted)
                .align(Align::Center)
                .wrap(),
        );
    if let Some(action) = action {
        body = body.child(action);
    }
    col().key("empty").w_full().grow(1.0).center().child(body)
}
