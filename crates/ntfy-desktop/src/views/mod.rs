//! The panel's pages, one module each.

mod add_topic;
mod feed;
mod server;
mod settings;
mod topic;

use rune::{Cx, El, row, text};

use crate::components::rule;
use crate::state::{Page, Ui};
use crate::theme::{self, Look};

pub fn view(s: &Ui, cx: &mut Cx<Ui>) -> El {
    let l = &Look::new(cx.system_dark());
    let page = match s.page {
        Page::Feed => feed::feed(s, l),
        Page::AddTopic => add_topic::add_topic(s, l),
        Page::Topic(id) => match s.config.topic(id) {
            Some(topic) => topic::topic(s, topic, l),
            None => feed::feed(s, l),
        },
        Page::Server(id) => match s.config.server(id) {
            Some(server) => server::server(s, server, l),
            None => settings::settings(s, l),
        },
        Page::Settings => settings::settings(s, l),
    };
    let page = match &s.flash {
        Some(flash) => page.child(rule(l)).child(
            row()
                .key("flash")
                .w_full()
                .px(12.0)
                .py(8.0)
                .fill(l.t.panel)
                .child(text(flash.clone()).font(theme::TEXT).color(l.t.fg).wrap().w_full()),
        ),
        None => page,
    };
    page.key("root")
        .w_full()
        .h_full()
        .fill(l.t.bg)
        .radius(6.0)
        .clip_rounded(6.0)
        .border(1.0, l.t.line_strong)
}
