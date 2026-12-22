use ntfy_core::config::DEFAULT_SERVER;
use ntfy_core::config::{Auth, Server, Topic};
use ntfy_core::connection::Status;
use ntfy_core::history::Item;
use ntfy_core::{api, now};
use rune::{Align, Color, Cx, El, Icon, ScrollSpec, TextEdit, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, SegmentedControl, Switch, TextInput};

use crate::icons;
use crate::laibe::{self, Tokens};
use crate::state::{FEED_PAGE, MUTE_CHOICES, PRIORITIES, Page, Ui, mute_choice};
use crate::updates::View;

/// The colours, and Rune's controls drawn in them.
struct Look {
    t: Tokens,
    k: Kit,
    /// The same with fields in mono, for names, addresses and keys.
    code: Kit,
}

pub fn view(s: &Ui, cx: &mut Cx<Ui>) -> El {
    let dark = cx.system_dark();
    let t = Tokens::new(dark);
    let k = t.kit(dark);
    let mut code = k.clone();
    code.ty.ui_compact = laibe::CODE;
    let l = &Look { t, k, code };
    let page = match s.page {
        Page::Feed => feed(s, l),
        Page::AddTopic => add_topic(s, l),
        Page::Topic(id) => match s.config.topic(id) {
            Some(topic) => topic_settings(s, topic, l),
            None => feed(s, l),
        },
        Page::Server(id) => match s.config.server(id) {
            Some(server) => server_settings(s, server, l),
            None => settings(s, l),
        },
        Page::Settings => settings(s, l),
    };
    let page = match &s.flash {
        Some(flash) => page.child(rule(l)).child(
            row()
                .key("flash")
                .w_full()
                .px(12.0)
                .py(8.0)
                .fill(l.t.panel)
                .child(text(flash.clone()).font(laibe::TEXT).color(l.t.fg).wrap().w_full()),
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

fn rule(l: &Look) -> El {
    el().w_full().h(1.0).fill(l.t.line)
}

fn note(content: impl Into<String>, l: &Look) -> El {
    text(content.into()).font(laibe::TEXT).color(l.t.muted)
}

/// The label role: a few words in uppercase mono.
fn label(content: &str, l: &Look) -> El {
    text(content.to_uppercase()).font(laibe::LABEL).color(l.t.muted)
}

fn tag(content: &str, color: Color, fill: Color, edge: Color) -> El {
    row()
        .h(20.0)
        .px(4.0)
        .items_center()
        .radius(2.0)
        .fill(fill)
        .border(1.0, edge)
        .child(text(content.to_uppercase()).font(laibe::TAG).color(color))
}

fn status_tag(content: &str, color: Color) -> El {
    tag(content, color, color.alpha(0.12), color)
}

fn dot(color: Color) -> El {
    el().size(6.0, 6.0).radius(3.0).fill(color)
}

/// A dot for what is alive.
fn lit(l: &Look) -> El {
    dot(l.t.accent).shadow(0.0, 6.0, l.t.accent)
}

fn button(key: &str, label: &str, variant: ButtonVariant, l: &Look, f: impl Fn(&mut Ui, &mut Tx) + 'static) -> El {
    Button::new(label)
        .variant(variant)
        .on_press(f)
        .build(&l.k)
        .key(key.to_owned())
}

fn icon_button(key: &str, icon: &'static Icon, help: &str, l: &Look, f: impl Fn(&mut Ui) + 'static) -> El {
    IconButton::new(icon)
        .variant(IconButtonVariant::GhostMuted)
        .help(help)
        .on_press(f)
        .build(&l.k)
        .key(key.to_owned())
}

fn header(lead: Option<El>, title: &str, detail: Option<El>, actions: Vec<El>, l: &Look) -> El {
    let mut titles = col().grow(1.0).shrink().min_w(0.0).gap(2.0).child(
        text(title.to_owned())
            .key("title")
            .font(laibe::TITLE)
            .color(l.t.fg)
            .truncate(),
    );
    if let Some(detail) = detail {
        titles = titles.child(detail);
    }
    let mut bar = row()
        .key("header")
        .w_full()
        .h(56.0)
        .px(12.0)
        .gap(4.0)
        .items_center()
        .window_drag();
    if let Some(lead) = lead {
        bar = bar.child(lead);
    }
    bar.child(titles).children(actions)
}

fn scroller(key: &str) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
}

// The feed

/// The connections the feed depends on, worst first.
fn connection(s: &Ui, l: &Look) -> El {
    let shown = s.config.servers.iter().filter(|server| {
        let mut topics = s.config.topics_of(server.id);
        topics.any(|t| s.filter.is_none_or(|id| id == t.id))
    });
    let mut state = row().key("connection").gap(8.0).items_center();
    let mut label = "Live".to_owned();
    let mut lead = lit(l);
    for server in shown {
        match s.status.get(&server.id) {
            Some(Status::Connected) => {}
            Some(Status::Failed(why)) => {
                (lead, label) = (status_tag("err", l.t.danger), format!("{}: {why}", server.name()));
                break;
            }
            Some(Status::Connecting) | None => (lead, label) = (dot(l.t.subtle), "Connecting".to_owned()),
        }
    }
    if s.is_snoozed() {
        label.push_str(" · snoozed");
    }
    state = state.child(lead);
    state.child(
        text(label)
            .font(laibe::META)
            .color(l.t.muted)
            .truncate()
            .shrink()
            .min_w(0.0),
    )
}

fn feed(s: &Ui, l: &Look) -> El {
    let topic = s.filter.and_then(|id| s.config.topic(id));
    let mut actions = Vec::new();
    if s.history.unread(s.filter) > 0 {
        actions.push(icon_button(
            "mark-read",
            &icons::CHECK_CHECK,
            "Mark all read",
            l,
            |s: &mut Ui| {
                s.mark_all_read(s.filter);
            },
        ));
    }
    if !s.config.topics.is_empty() {
        let (help, color) = if s.is_snoozed() {
            ("Resume", l.t.accent)
        } else {
            ("Snooze 1 h", l.t.muted)
        };
        let snooze = icon_button("snooze", &icons::BELL_OFF, help, l, Ui::toggle_snooze);
        actions.push(snooze.color(color));
    }
    actions.push(icon_button("add-topic", &icons::PLUS, "Add topic", l, Ui::new_topic));
    actions.push(icon_button(
        "settings",
        &icons::SLIDERS,
        "Settings",
        l,
        Ui::show_settings,
    ));

    if s.config.topics.is_empty() {
        return col()
            .child(header(None, "ntfy", None, actions, l))
            .child(rule(l))
            .child(empty(
                "no topics yet",
                "Subscribe to a topic on ntfy.sh or your own server. Its messages land here.",
                Some(button(
                    "welcome-add",
                    "Add topic…",
                    ButtonVariant::Submit,
                    l,
                    |s, _| s.new_topic(),
                )),
                l,
            ));
    }
    let title = topic.map_or("ntfy", Topic::title);
    let mut page = col().child(header(None, title, Some(connection(s, l)), actions, l));
    if s.config.topics.len() > 1 {
        page = page.child(topics(s, l));
    }
    page = page.child(rule(l));

    let matching = || {
        s.history
            .items()
            .iter()
            .filter(|i| s.filter.is_none_or(|id| id == i.topic_id))
    };
    if matching().next().is_none() {
        page = page.child(empty("all quiet", "New messages land here.", None, l));
    } else {
        let mut list = scroller("messages").children(matching().take(s.shown).map(|item| message(s, item, l)));
        if matching().nth(s.shown).is_some() {
            let older = button("older", "Show older", ButtonVariant::Neutral, l, |s, _| {
                s.shown += FEED_PAGE
            });
            list = list.child(row().w_full().py(12.0).justify_center().child(older));
        }
        page = page.child(list);
    }
    if s.publish_topic().is_some() {
        page = page.child(rule(l)).child(composer(s, l));
    }
    page
}

/// One chip per topic, to filter by.
fn topics(s: &Ui, l: &Look) -> El {
    let chip = |key: String, name: &str, unread: usize, current: bool, topic| {
        let (color, fill) = if current {
            (l.t.accent, l.t.accent_soft)
        } else {
            (l.t.muted, Color::TRANSPARENT)
        };
        let mut chip = row()
            .key(key)
            .h(28.0)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(3.0)
            .fill(fill)
            .hover(l.t.hover)
            .role("button")
            .label(name.to_owned())
            .focusable(true)
            .on_press(move |s: &mut Ui| s.show_feed(topic))
            .child(text(name.to_owned()).font(laibe::CONTROL).color(color));
        if unread > 0 {
            chip = chip.child(text(unread.to_string()).font(laibe::META).color(color));
        }
        chip
    };
    let each = s.config.topics.iter().map(|t| {
        chip(
            format!("topic-{}", t.id),
            t.title(),
            s.history.unread(Some(t.id)),
            s.filter == Some(t.id),
            Some(t.id),
        )
    });
    let all = chip("all".into(), "All", s.history.unread(None), s.filter.is_none(), None);
    row()
        .key("topics")
        .w_full()
        .px(8.0)
        .pb(8.0)
        .gap(4.0)
        .scroll_x()
        .scroll_x_wheel(true)
        .child(all)
        .children(each)
}

/// The empty state: the icon's lit point, a boot line, a sentence and at most one action.
fn empty(boot: &str, sentence: &str, action: Option<El>, l: &Look) -> El {
    let boot = row()
        .items_center()
        .child(text("> ").font(laibe::BOOT).color(l.t.accent))
        .child(text(boot.to_owned()).font(laibe::BOOT).color(l.t.fg))
        .child(el().ml(4.0).size(11.0, 20.0).fill(l.t.accent));
    let lit = el().size(24.0, 24.0).radius(12.0).fill(Color::srgb(0xdfffe4));
    let mut body = col()
        .items_center()
        .gap(16.0)
        .max_w(300.0)
        .child(lit.shadow(0.0, 20.0, l.t.accent))
        .child(boot)
        .child(
            text(sentence.to_owned())
                .font(laibe::ROW)
                .color(l.t.muted)
                .align(Align::Center)
                .wrap(),
        );
    if let Some(action) = action {
        body = body.child(action);
    }
    col().key("empty").w_full().grow(1.0).center().child(body)
}

/// "now", "4m", "3h" or "2d".
fn age(seconds: i64) -> String {
    match seconds {
        ..60 => "now".into(),
        60..3600 => format!("{}m", seconds / 60),
        3600..86400 => format!("{}h", seconds / 3600),
        _ => format!("{}d", seconds / 86400),
    }
}

fn message(s: &Ui, item: &Item, l: &Look) -> El {
    let t = &l.t;
    let m = &item.message;
    let key = item.key();
    let topic = s.config.topic(item.topic_id).map_or("", Topic::title);
    let lead = if item.read { dot(Color::TRANSPARENT) } else { lit(l) }.mt(7.0);

    let title = text(m.display_title(topic))
        .font(if item.read { laibe::ROW } else { laibe::ROW_UNREAD })
        .color(t.fg)
        .selectable(true)
        .wrap()
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    let when = text(age(now() - m.time)).font(laibe::META).color(t.muted).mt(2.0);
    let mut body = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(4.0)
        .child(row().w_full().gap(8.0).child(title).child(when));
    if let Some(content) = m.message.as_ref().filter(|t| !t.is_empty()) {
        body = body.child(note(content.clone(), l).selectable(true).wrap().w_full());
    }

    let mut details = row().w_full().gap(4.0).mt(4.0).items_center();
    match m.priority() {
        5 => details = details.child(status_tag("urgent", t.danger)),
        4 => details = details.child(status_tag("high", t.warning)),
        _ => {}
    }
    let plain = |content: &str| tag(content, t.muted, t.hover, Color::TRANSPARENT);
    details = details.children(m.plain_tags().take(2).map(plain));
    let more = m.plain_tags().count().saturating_sub(2);
    if more > 0 {
        details = details.child(plain(&format!("+{more}")));
    }
    let mut source = if s.filter.is_none() {
        topic.to_owned()
    } else {
        String::new()
    };
    if let Some(file) = &m.attachment {
        source = if source.is_empty() {
            file.name.clone()
        } else {
            format!("{source} · {}", file.name)
        };
    }
    body = body.child(
        details.child(
            text(source)
                .font(laibe::META)
                .color(t.muted)
                .truncate()
                .shrink()
                .min_w(0.0),
        ),
    );

    let mut buttons = Vec::new();
    if m.open_url().is_some() {
        let key = key.clone();
        buttons.push(button("open", "Open link", ButtonVariant::Neutral, l, move |s, tx| {
            s.open_message(&key, tx)
        }));
    }
    for (n, action) in m.supported_actions().enumerate() {
        let (key, action) = (key.clone(), action.clone());
        let label = action.label.clone();
        buttons.push(button(
            &format!("action-{n}"),
            &label,
            ButtonVariant::Neutral,
            l,
            move |s, tx| {
                s.run_action(&key, &action, tx);
            },
        ));
    }
    if !buttons.is_empty() {
        body = body.child(row().w_full().gap(8.0).mt(4.0).flex_wrap().children(buttons));
    }

    let (read, delete) = (key.clone(), key.clone());
    let remove = icon_button("delete", &icons::X, "Delete message", l, move |s: &mut Ui| {
        s.delete_message(&delete)
    });
    row()
        .key(format!("message-{key}"))
        .w_full()
        .pl(12.0)
        .pr(4.0)
        .py(8.0)
        .gap(8.0)
        .hover(t.hover)
        .on_press(move |s: &mut Ui| s.mark_read(&read))
        .child(lead)
        .child(body)
        .child(remove)
}

fn composer(s: &Ui, l: &Look) -> El {
    let input = input(
        "Message",
        &s.draft,
        "Publish a message",
        |s| &mut s.draft,
        |s, _| s.publish(),
    );
    let input = input.build(&l.k).key("draft");
    let send = Button::new("Publish")
        .variant(ButtonVariant::Submit)
        .disabled(s.draft.text.trim().is_empty())
        .on_press(|s: &mut Ui| s.publish())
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

// The other pages

fn page(title: &str, detail: &str, back: impl Fn(&mut Ui) + 'static, sections: Vec<El>, l: &Look) -> El {
    let back = icon_button("back", &icons::ARROW_LEFT, "Back", l, back);
    let detail = text(detail.to_owned()).font(laibe::META).color(l.t.muted).truncate();
    col()
        .child(header(Some(back), title, Some(detail), vec![], l))
        .child(rule(l))
        .child(scroller("form").padding(16.0).gap(24.0).children(sections))
}

fn section(title: &str, control: El, l: &Look) -> El {
    col().w_full().gap(8.0).child(label(title, l)).child(control)
}

fn input(
    label: &str,
    edit: &TextEdit,
    placeholder: &str,
    access: impl for<'a> Fn(&'a mut Ui) -> &'a mut TextEdit + 'static,
    submit: impl Fn(&mut Ui, &mut Tx) + 'static,
) -> TextInput {
    TextInput::new(edit)
        .label(label)
        .placeholder(placeholder)
        .width(None)
        .on_edit(access)
        .on_submit(submit)
}

/// How something went, in words; a failure starts with its tag.
fn outcome(result: &Result<String, String>, l: &Look) -> El {
    let (line, color) = match result {
        Ok(line) => (line, l.t.muted),
        Err(line) => (line, l.t.danger),
    };
    let line = text(line.clone())
        .font(laibe::TEXT)
        .color(color)
        .wrap()
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    let shown = row().key("result").w_full().gap(8.0);
    if result.is_err() {
        shown.child(status_tag("err", l.t.danger)).child(line)
    } else {
        shown.child(line)
    }
}

fn add_topic(s: &Ui, l: &Look) -> El {
    let form = &s.topic_form;
    let submit = |s: &mut Ui, _: &mut Tx| s.add_topic();
    let name = input("Topic", &form.name, "my-alerts", |s| &mut s.topic_form.name, submit);
    let server = input(
        "Server",
        &form.server,
        DEFAULT_SERVER,
        |s| &mut s.topic_form.server,
        submit,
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
    let random = button("random", "Random name", ButtonVariant::Neutral, l, |s, _| {
        s.topic_form.name = TextEdit::new(api::random_topic_name());
    });
    let subscribe = button("subscribe", "Subscribe", ButtonVariant::Submit, l, submit);
    let sections = vec![
        section("Topic", name, l),
        section("Server", server, l),
        row().w_full().gap(8.0).justify_end().child(random).child(subscribe),
    ];
    page(
        "Add topic",
        "Subscribe to its messages",
        |s| s.show_feed(None),
        sections,
        l,
    )
}

fn topic_settings(s: &Ui, topic: &Topic, l: &Look) -> El {
    let id = topic.id;
    let title = TextInput::new(&s.topic_title)
        .label("Display name")
        .placeholder(topic.name.clone())
        .width(None)
        .on_edit(|s: &mut Ui| &mut s.topic_title)
        .on_change(move |s: &mut Ui, _: &mut Tx| {
            s.rename_topic(id);
        })
        .build(&l.k)
        .key("topic-title");
    let priority = SegmentedControl::new(&PRIORITIES, Some(usize::from(topic.min_priority.clamp(1, 5)) - 1))
        .key("min-priority")
        .label("Notify from priority")
        .fit()
        .on_pick(move |s: &mut Ui, n, _: &mut Tx| s.edit_topic(id, |t| t.min_priority = n as u8 + 1))
        .build(&l.k);
    let mute = SegmentedControl::new(&MUTE_CHOICES, Some(mute_choice(topic, now())))
        .key("mute")
        .label("Mute")
        .fit()
        .on_pick(move |s: &mut Ui, n, _: &mut Tx| s.mute(id, n))
        .build(&l.k);
    let unsubscribe = button(
        "unsubscribe",
        "Unsubscribe and delete messages",
        ButtonVariant::Danger,
        l,
        move |s, _| s.unsubscribe(id),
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
    page(
        topic.title(),
        &format!("{server}/{}", topic.name),
        Ui::show_settings,
        sections,
        l,
    )
}

/// A settings row: text on the left, its control on the right, a line above.
fn setting(title: &str, detail: String, control: El, l: &Look) -> El {
    let texts = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(text(title.to_owned()).font(laibe::ROW).color(l.t.fg).truncate())
        .child(note(detail, l).truncate());
    let line = row()
        .w_full()
        .py(12.0)
        .gap(16.0)
        .items_center()
        .child(texts)
        .child(control);
    col().w_full().child(rule(l)).child(line)
}

fn settings(s: &Ui, l: &Look) -> El {
    let supported = s.login_item.is_none_or(|status| status.is_supported());
    let login = Switch::new(s.login_item.is_some_and(|status| status.is_enabled()))
        .key("login-item")
        .label("Launch at login")
        .hide_label()
        .on_toggle(|s: &mut Ui| s.toggle_login_item())
        .build(&l.k);
    let detail = if supported {
        "Starts in the menu bar."
    } else {
        "Install the app first."
    };
    let mut general = col()
        .w_full()
        .child(setting("Launch at login", detail.into(), login, l));
    if let Some(updates) = updates(&s.update, l) {
        general = general.child(updates);
    }
    let topics = s.config.topics.iter().map(|topic| {
        let id = topic.id;
        let edit = button(
            &format!("edit-{id}"),
            "Edit…",
            ButtonVariant::Neutral,
            l,
            move |s, _| s.show_topic(id),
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
            l,
            move |s, _| s.edit_server(id),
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
    page(
        "Settings",
        concat!("ntfy desktop ", env!("CARGO_PKG_VERSION")),
        |s| s.show_feed(s.filter),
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
        View::Ready(_) => button("update", "Restart", ButtonVariant::Submit, l, |s, _| s.install_update()),
        View::DownloadRequired(_) => button("update", "Download…", ButtonVariant::Neutral, l, |s, _| {
            s.install_update()
        }),
        View::Checking | View::Downloading(_) | View::Installing(_) => el(),
        _ => button("update", "Check", ButtonVariant::Neutral, l, |s, _| {
            s.check_for_updates()
        }),
    };
    Some(setting("Updates", detail, action, l))
}

const AUTHS: [Auth; 3] = [Auth::None, Auth::Basic, Auth::Token];

fn sign_in(server: &Server) -> String {
    match server.auth {
        Auth::None => "No sign-in".to_owned(),
        Auth::Basic => format!("Signed in as {}", server.username),
        Auth::Token => "Access token".to_owned(),
    }
}

fn server_settings(s: &Ui, server: &Server, l: &Look) -> El {
    let (id, form) = (server.id, &s.server_form);
    let auth = SegmentedControl::new(
        &["None", "Password", "Token"],
        AUTHS.iter().position(|a| *a == form.auth),
    )
    .key("auth")
    .label("Sign-in")
    .fit()
    .on_pick(|s: &mut Ui, n, _: &mut Tx| {
        s.server_form.auth = AUTHS[n];
        s.server_form.result = None;
    })
    .build(&l.k);
    let mut sections = vec![section("Sign-in", auth, l)];
    if form.auth == Auth::Basic {
        let username = input(
            "Username",
            &form.username,
            "Username",
            |s| &mut s.server_form.username,
            |s, _| s.save_server(),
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
            |s, _| s.save_server(),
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
        .child(button("remove", remove, ButtonVariant::Danger, l, move |s, _| {
            s.remove_server(id)
        }))
        .child(button("save", "Save", ButtonVariant::Submit, l, |s, _| s.save_server()));
    sections.push(buttons);
    page(server.name(), &server.base_url, Ui::show_settings, sections, l)
}
