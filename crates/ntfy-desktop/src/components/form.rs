//! Fields and how a form went.

use rune::{El, TextEdit, row, text};
use rune_kit::TextInput;

use super::status_tag;
use crate::commands::{Command, send};
use crate::state::Ui;
use crate::theme::{self, Look};

pub fn input(
    label: &str,
    edit: &TextEdit,
    placeholder: &str,
    access: impl for<'a> Fn(&'a mut Ui) -> &'a mut TextEdit + 'static,
    submit: Command,
) -> TextInput {
    TextInput::new(edit)
        .label(label)
        .placeholder(placeholder)
        .width(None)
        .on_edit(access)
        .on_submit(send(submit))
}

/// How something went, in words; a failure starts with its tag.
pub fn outcome(result: &Result<String, String>, l: &Look) -> El {
    let (line, color) = match result {
        Ok(line) => (line, l.t.muted),
        Err(line) => (line, l.t.danger),
    };
    let line = text(line.clone())
        .font(theme::TEXT)
        .color(color)
        .wrap()
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    let shown = row().key("result").w_full().gap(8.0);
    if result.is_err() {
        shown.child(status_tag("err", l.t.danger)).child(line)
    } else {
        shown.child(line)
    }
}
