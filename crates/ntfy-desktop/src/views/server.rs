use ntfy_core::config::{Auth, Server};
use rune::{El, Tx, row};
use rune_kit::{ButtonVariant, SegmentedControl};

use crate::commands::Command;
use crate::components::{button, input, note, outcome, page, section};
use crate::state::Ui;
use crate::theme::Look;

const AUTHS: [Auth; 3] = [Auth::None, Auth::Basic, Auth::Token];

pub fn server(s: &Ui, server: &Server, l: &Look) -> El {
    let (id, form) = (server.id, &s.server_form);
    let auth = SegmentedControl::new(
        &["None", "Password", "Token"],
        AUTHS.iter().position(|a| *a == form.auth),
    )
    .key("auth")
    .label("Sign-in")
    .fit()
    .on_pick(|s: &mut Ui, n, tx: &mut Tx| s.run(Command::SetAuth(AUTHS[n]), tx))
    .build(&l.k);
    let mut sections = vec![section("Sign-in", auth, l)];
    if form.auth == Auth::Basic {
        let username = input(
            "Username",
            &form.username,
            "Username",
            |s| &mut s.server_form.username,
            Command::SaveServer,
        );
        sections.push(section("Username", username.build(&l.code).key("username"), l));
    }
    if form.auth != Auth::None {
        let label = if form.auth == Auth::Basic {
            "Password"
        } else {
            "Access token"
        };
        let secret = input(
            label,
            &form.secret,
            label,
            |s| &mut s.server_form.secret,
            Command::SaveServer,
        );
        sections.push(section(label, secret.secure().build(&l.code).key("secret"), l));
        sections.push(note("Kept in the system's credential store.", l).wrap().w_full());
    }
    if let Some(result) = &form.result {
        sections.push(outcome(result, l));
    }
    let has_topics = s.config.topics_of(id).next().is_some();
    let remove = if has_topics { "Remove with its topics" } else { "Remove" };
    let buttons = row()
        .w_full()
        .gap(8.0)
        .justify_between()
        .child(button(
            "remove",
            remove,
            ButtonVariant::Danger,
            Command::RemoveServer(id),
            l,
        ))
        .child(button("save", "Save", ButtonVariant::Submit, Command::SaveServer, l));
    sections.push(buttons);
    page(server.name(), &server.base_url, sections, l)
}
