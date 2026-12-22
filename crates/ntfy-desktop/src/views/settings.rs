use ntfy_core::config::{Auth, Server};
use ntfy_core::now;
use rune::{El, col, el};
use rune_kit::{ButtonVariant, Switch};

use crate::commands::{Command, send};
use crate::components::{button, note, page, section, setting};
use crate::feedback::Feedback;
use crate::state::Ui;
use crate::theme::Look;
use crate::updates::View;

pub fn settings(s: &Ui, l: &Look) -> El {
    let supported = s.login_item.is_none_or(|status| status.is_supported());
    let switch = |key: &'static str, label: &'static str, on, command| {
        Switch::new(on)
            .key(key)
            .label(label)
            .hide_label()
            .on_toggle_tx(send(command))
            .build(&l.k)
    };
    let login_on = s.login_item.is_some_and(|status| status.is_enabled());
    let login = switch("login-item", "Launch at login", login_on, Command::ToggleLoginItem);
    let detail = if supported {
        "Starts in the menu bar or system tray."
    } else {
        "Install the app first."
    };
    let mut general = col()
        .w_full()
        .child(setting("Launch at login", detail.into(), login, l));
    if let Some(updates) = updates(&s.update, l) {
        general = general.child(updates);
    }
    let mut privacy = Vec::new();
    if let Some(on) = s.usage {
        let control = switch("usage", "Usage statistics", on, Command::ToggleUsage);
        let detail = "Which pages of this panel you open.";
        privacy.push(setting("Usage statistics", detail.into(), control, l));
    }
    if let Some(on) = s.error_reports {
        let control = switch("error-reports", "Error reports", on, Command::ToggleErrorReports);
        let detail = "Where in the code the app failed.";
        privacy.push(setting("Error reports", detail.into(), control, l));
    }
    let topics = s.config.topics.iter().map(|topic| {
        let id = topic.id;
        let edit = button(
            &format!("edit-{id}"),
            "Edit…",
            ButtonVariant::Neutral,
            Command::ShowTopic(id),
            l,
        );
        let server = s.config.server(topic.server_id).map_or("", Server::name);
        let muted = if topic.is_muted(now()) { " · muted" } else { "" };
        setting(topic.title(), format!("{server}{muted}"), edit, l)
    });
    let servers = s.config.servers.iter().map(|server| {
        let id = server.id;
        let edit = button(
            &format!("edit-{id}"),
            "Edit…",
            ButtonVariant::Neutral,
            Command::ShowServer(id),
            l,
        );
        setting(server.name(), sign_in(server), edit, l)
    });
    let mut sections = vec![section("General", general, l)];
    if !s.config.topics.is_empty() {
        sections.push(section("Topics", col().w_full().children(topics), l));
    }
    if !s.config.servers.is_empty() {
        sections.push(section("Servers", col().w_full().children(servers), l));
    }
    if !privacy.is_empty() {
        let hint = "Anonymous, for the app's developer: never a message, a topic, a server or anything you type.";
        let privacy = col().w_full().children(privacy).child(note(hint, l).wrap().w_full());
        sections.push(section("Privacy", privacy, l));
    }
    let feedback = [
        ("report-problem", "Report a problem", Feedback::Problem),
        ("suggest-feature", "Suggest a feature", Feedback::Feature),
    ]
    .map(|(key, title, kind)| {
        let open = button(key, "Open…", ButtonVariant::Neutral, Command::GiveFeedback(kind), l);
        setting(title, "A public issue form on GitHub.".into(), open, l)
    });
    sections.push(section("Feedback", col().w_full().children(feedback), l));
    page(
        "Settings",
        concat!("ntfy desktop ", env!("CARGO_PKG_VERSION")),
        sections,
        l,
    )
}

/// How far the updater is, with what can be done about it.
fn updates(state: &View, l: &Look) -> Option<El> {
    let detail = match state {
        View::Starting | View::Disabled => return None,
        View::Idle => "Checked every day.".to_owned(),
        View::Checking => "Checking…".to_owned(),
        View::Downloading(version) => format!("Downloading {version}…"),
        View::UpToDate => "You have the newest version.".to_owned(),
        View::Installed(version) => format!("Updated to {version}."),
        View::Ready(version) => format!("{version} is ready to install."),
        View::DownloadRequired(version) => format!("{version} is out."),
        View::Installing(version) => format!("Installing {version}…"),
        View::Error(error) => error.clone(),
    };
    let action = match state {
        View::Ready(_) => button("update", "Restart", ButtonVariant::Submit, Command::InstallUpdate, l),
        View::DownloadRequired(_) => button("update", "Download…", ButtonVariant::Neutral, Command::InstallUpdate, l),
        View::Checking | View::Downloading(_) | View::Installing(_) => el(),
        _ => button("update", "Check", ButtonVariant::Neutral, Command::CheckForUpdates, l),
    };
    Some(setting("Updates", detail, action, l))
}

fn sign_in(server: &Server) -> String {
    match server.auth {
        Auth::None => "No sign-in".to_owned(),
        Auth::Basic => format!("Signed in as {}", server.username),
        Auth::Token => "Access token".to_owned(),
    }
}
