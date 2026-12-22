use rune::{AppHandle, Tray, TrayError, TrayEvent, TrayIcon, TrayItem, TraySpec};

use crate::state::Ui;
use crate::updates::View;
use crate::{APP_ID, APP_NAME};

pub fn install(handle: AppHandle<Ui>) -> Result<Tray, TrayError> {
    let spec = TraySpec::new(APP_ID, APP_NAME, icon(Badge::Idle))
        .tooltip(APP_NAME)
        .menu(menu(&Summary::default()));
    Tray::new(spec, move |event| match event {
        TrayEvent::Activate { token } => handle.update(move |s: &mut Ui, _| s.toggle_panel(token.as_deref())),
        TrayEvent::Menu(id) => match id.as_str() {
            "open" => handle.update(|s: &mut Ui, _| s.open_panel(None)),
            "read" => handle.update(|s: &mut Ui, _| s.mark_all_read(None)),
            "snooze" => handle.update(|s: &mut Ui, _| s.toggle_snooze()),
            "check" => handle.update(|s: &mut Ui, _| {
                s.open_panel(None);
                s.show_settings();
                s.check_for_updates();
            }),
            "update" => handle.update(|s: &mut Ui, _| s.install_update()),
            "quit" => handle.update(|s: &mut Ui, tx| {
                s.save_now();
                tx.quit();
            }),
            _ => {}
        },
        _ => {}
    })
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

/// White on nothing; macOS takes only the shape and colours it to suit the menu bar.
fn icon(badge: Badge) -> TrayIcon {
    let svg: &[u8] = match badge {
        Badge::Idle => include_bytes!("../../../assets/tray/idle.svg"),
        Badge::Unread => include_bytes!("../../../assets/tray/unread.svg"),
        Badge::Snoozed => include_bytes!("../../../assets/tray/snoozed.svg"),
    };
    let options = rune::SvgRasterOptions::new(36);
    let (w, h, pixels) = rune::svg_rgba_with_options(svg, &options).expect("the tray icons are valid SVG");
    TrayIcon::rgba(w, h, pixels).point_size(18.0, 18.0).template(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_badge_has_an_icon() {
        for badge in [Badge::Idle, Badge::Unread, Badge::Snoozed] {
            icon(badge);
        }
    }
}
