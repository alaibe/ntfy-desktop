use ntfy_core::config::{Server, Topic};
use ntfy_core::now;
use rune::{El, Tx, row};
use rune_kit::{ButtonVariant, SegmentedControl, TextInput};

use crate::commands::{Command, send};
use crate::components::{button, note, page, section};
use crate::state::{MUTE_CHOICES, PRIORITIES, Ui, mute_choice};
use crate::theme::Look;

pub fn topic(s: &Ui, topic: &Topic, l: &Look) -> El {
    let id = topic.id;
    let title = TextInput::new(&s.topic_title)
        .label("Display name")
        .placeholder(topic.name.clone())
        .width(None)
        .on_edit(|s: &mut Ui| &mut s.topic_title)
        .on_change(send(Command::RenameTopic(id)))
        .build(&l.k)
        .key("topic-title");
    let priority = SegmentedControl::new(&PRIORITIES, Some(usize::from(topic.min_priority.clamp(1, 5)) - 1))
        .key("min-priority")
        .label("Notify from priority")
        .fit()
        .on_pick(move |s: &mut Ui, n, tx: &mut Tx| s.run(Command::SetMinPriority(id, n as u8 + 1), tx))
        .build(&l.k);
    let mute = SegmentedControl::new(&MUTE_CHOICES, Some(mute_choice(topic, now())))
        .key("mute")
        .label("Mute")
        .fit()
        .on_pick(move |s: &mut Ui, n, tx: &mut Tx| s.run(Command::Mute(id, n), tx))
        .build(&l.k);
    let unsubscribe = button(
        "unsubscribe",
        "Unsubscribe and delete messages",
        ButtonVariant::Danger,
        Command::Unsubscribe(id),
        l,
    );
    let server = s.config.server(topic.server_id).map_or("", Server::name);
    let sections = vec![
        section("Display name", title, l),
        section("Notify from", priority, l),
        section("Mute", mute, l),
        note("Messages that don't notify still show up in the panel.", l)
            .wrap()
            .w_full(),
        row().child(unsubscribe),
    ];
    page(topic.title(), &format!("{server}/{}", topic.name), sections, l)
}
