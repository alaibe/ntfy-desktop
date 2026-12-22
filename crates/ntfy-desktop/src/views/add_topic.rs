use ntfy_core::config::DEFAULT_SERVER;
use rune::{El, col, row};
use rune_kit::ButtonVariant;

use crate::commands::Command;
use crate::components::{button, input, note, outcome, page, section};
use crate::state::Ui;
use crate::theme::Look;

pub fn add_topic(s: &Ui, l: &Look) -> El {
    let form = &s.topic_form;
    let name = input(
        "Topic",
        &form.name,
        "my-alerts",
        |s| &mut s.topic_form.name,
        Command::Subscribe,
    );
    let server = input(
        "Server",
        &form.server,
        DEFAULT_SERVER,
        |s| &mut s.topic_form.server,
        Command::Subscribe,
    );
    let mut name = col().w_full().gap(8.0).child(name.build(&l.code).key("topic-name"));
    if let Some(error) = &form.error {
        name = name.child(outcome(&Err(error.clone()), l));
    }
    let hint = "Anyone who knows a name on ntfy.sh can read and send, so pick one that's hard to guess.";
    let name = name.child(note(hint, l).wrap().w_full());
    let hint = "If it needs a sign-in, add it in Settings afterwards.";
    let server = server.build(&l.code).key("topic-server");
    let server = col()
        .w_full()
        .gap(8.0)
        .child(server)
        .child(note(hint, l).wrap().w_full());
    let random = button("random", "Random name", ButtonVariant::Neutral, Command::RandomName, l);
    let subscribe = button("subscribe", "Subscribe", ButtonVariant::Submit, Command::Subscribe, l);
    let sections = vec![
        section("Topic", name, l),
        section("Server", server, l),
        row().w_full().gap(8.0).justify_end().child(random).child(subscribe),
    ];
    page("Add topic", "Subscribe to its messages", sections, l)
}
