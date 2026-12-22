use rune::{AppHandle, Tray, TrayError, TrayEvent, TrayIcon, TrayItem, TraySpec};

use crate::commands::Command;
use crate::state::Ui;
use crate::updates::View;
use crate::{APP_ID, APP_NAME};

pub fn install(handle: AppHandle<Ui>) -> Result<Tray, TrayError> {
    let spec = TraySpec::new(APP_ID, APP_NAME, icon(Badge::Idle))
        .tooltip(APP_NAME)
        .menu(menu(&Summary::default()));
    Tray::new(spec, move |event| {
        let commands = match event {
            TrayEvent::Activate { token } => vec![Command::TogglePanel(token)],
            TrayEvent::Menu(id) => picked(id.as_str()),
            _ => return,
        };
        handle.update(move |s: &mut Ui, tx| {
            for command in commands {
                s.run(command, tx);
            }
        });
    })
}

/// What a menu item does.
fn picked(id: &str) -> Vec<Command> {
    match id {
        "open" => vec![Command::OpenPanel],
        "read" => vec![Command::MarkAllRead(None)],
        "snooze" => vec![Command::ToggleSnooze],
        // Settings show how the check went.
        "check" => vec![Command::OpenPanel, Command::ShowSettings, Command::CheckForUpdates],
        "update" => vec![Command::InstallUpdate],
        "quit" => vec![Command::Quit],
        _ => vec![],
    }
}

/// What the tray icon says.
#[derive(Clone, PartialEq)]
pub struct Summary {
    pub unread: usize,
    pub alert: bool,
    pub snoozed: bool,
    pub update: View,
}

impl Default for Summary {
    fn default() -> Self {
        Self {
            unread: 0,
            alert: false,
            snoozed: false,
            update: View::Disabled,
        }
    }
}

impl Summary {
    fn badge(&self) -> Badge {
        match self {
            Self { snoozed: true, .. } => Badge::Snoozed,
            Self { unread: 0, .. } => Badge::Idle,
            _ => Badge::Unread,
        }
    }
}

/// `before` is what it says now: the system applies every change, even one to the same value.
pub fn update(tray: &Tray, before: Option<&Summary>, now: &Summary) {
    if before == Some(now) {
        return;
    }
    let badge = now.badge();
    if before.map(Summary::badge) != Some(badge)
        && let Err(err) = tray.set_icon(icon(badge))
    {
        eprintln!("ntfy-desktop: tray icon: {err}");
    }
    let unread = now.unread;
    // The menu-bar icon has one colour, so an unread alert shows its count beside it.
    tray.set_title(if now.alert && !now.snoozed {
        unread.to_string()
    } else {
        String::new()
    });
    tray.set_tooltip(match badge {
        Badge::Idle => APP_NAME.to_owned(),
        Badge::Unread => format!("{APP_NAME}: {unread} unread"),
        Badge::Snoozed => format!("{APP_NAME}: snoozed"),
    });
    tray.set_menu(menu(now));
}

fn menu(now: &Summary) -> Vec<TrayItem> {
    let mut items = vec![
        TrayItem::action("open", "Open"),
        TrayItem::Action {
            id: "read".into(),
            label: "Mark all as read".into(),
            enabled: now.unread > 0,
        },
        TrayItem::check("snooze", "Snooze for 1 hour", now.snoozed),
        TrayItem::Separator,
    ];
    match &now.update {
        View::Starting | View::Disabled => {}
        View::Ready(version) => items.push(TrayItem::action("update", format!("Restart to update to {version}"))),
        _ => items.push(TrayItem::action("check", "Check for updates")),
    }
    items.push(TrayItem::action("quit", "Quit"));
    items
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Badge {
    Idle,
    Unread,
    Snoozed,
}

/// White on nothing; macOS and Windows take only the shape and colour it to suit the bar.
fn icon(badge: Badge) -> TrayIcon {
    let svg: &[u8] = match badge {
        Badge::Idle => include_bytes!("../../../assets/tray/idle.svg"),
        Badge::Unread => include_bytes!("../../../assets/tray/unread.svg"),
        Badge::Snoozed => include_bytes!("../../../assets/tray/snoozed.svg"),
    };
    let options = rune::SvgRasterOptions::new(36);
    let (w, h, mut pixels) = rune::svg_rgba_with_options(svg, &options).expect("the tray icons are valid SVG");
    if cfg!(target_os = "linux") {
        // Panels there are light or dark and don't say which: a green that shows on both.
        for pixel in pixels.as_chunks_mut::<4>().0 {
            for (channel, green) in pixel.iter_mut().zip([0, 160, 80]) {
                *channel = (u16::from(*channel) * green / 255) as u8;
            }
        }
    }
    TrayIcon::rgba(w, h, pixels).point_size(18.0, 18.0).template(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_menu_item_does_something() {
        for update in [View::Idle, View::Ready("9.9.9".into())] {
            let now = Summary {
                update,
                ..Summary::default()
            };
            for item in menu(&now) {
                if let TrayItem::Action { id, .. } | TrayItem::Check { id, .. } = item {
                    assert!(!picked(id.as_str()).is_empty());
                }
            }
        }
    }

    #[test]
    fn every_badge_has_an_icon() {
        for badge in [Badge::Idle, Badge::Unread, Badge::Snoozed] {
            icon(badge);
        }
    }
}
