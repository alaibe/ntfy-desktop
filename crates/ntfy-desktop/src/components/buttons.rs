//! Buttons that send a command.

use rune::{El, Icon};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant};

use crate::commands::{Command, send};
use crate::theme::Look;

pub fn button(key: &str, label: &str, variant: ButtonVariant, command: Command, l: &Look) -> El {
    Button::new(label)
        .variant(variant)
        .on_press(send(command))
        .build(&l.k)
        .key(key.to_owned())
}

pub fn icon_button(key: &str, icon: &'static Icon, help: &str, command: Command, l: &Look) -> El {
    IconButton::new(icon)
        .variant(IconButtonVariant::GhostMuted)
        .help(help)
        .on_press(send(command))
        .build(&l.k)
        .key(key.to_owned())
}
