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
    icon_toggle(key, icon, help, false, command, l)
}

/// An icon button for something that stays on, in the accent while it is.
pub fn icon_toggle(key: &str, icon: &'static Icon, help: &str, on: bool, command: Command, l: &Look) -> El {
    let color = if on { l.t.accent } else { l.t.muted };
    IconButton::new(icon)
        .variant(IconButtonVariant::GhostMuted)
        .skin_with(move |skin| skin.icon(color))
        .help(help)
        .on_press(send(command))
        .build(&l.k)
        .key(key.to_owned())
}
