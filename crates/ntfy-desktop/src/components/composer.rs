use rune::{El, el, row};
use rune_kit::{Button, ButtonVariant};

use super::input;
use crate::commands::{Command, send};
use crate::state::Ui;
use crate::theme::Look;

pub fn composer(s: &Ui, l: &Look) -> El {
    let input = input(
        "Message",
        &s.draft,
        "Publish a message",
        |s| &mut s.draft,
        Command::Publish,
    );
    let input = input.build(&l.k).key("draft");
    let send = Button::new("Publish")
        .variant(ButtonVariant::Submit)
        .disabled(s.draft.text.trim().is_empty())
        .on_press(send(Command::Publish))
        .build(&l.k)
        .key("publish");
    let input = el().grow(1.0).shrink().min_w(0.0).child(input);
    row()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .items_center()
        .child(input)
        .child(send)
}
