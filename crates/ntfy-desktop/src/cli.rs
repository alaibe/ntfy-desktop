//! The command line: what a terminal or a script can do, without the UI.

use std::io::{IsTerminal, Read, Write};
use std::time::{Duration, Instant};

use ntfy_core::client::{self, Login, Outgoing};
use ntfy_core::config::{Auth, Config, Server};
use ntfy_core::history::{History, Item};
use ntfy_core::storage::{Storage, SubscribeRequest};
use ntfy_core::{api, now};

use crate::components::age;
use crate::services::{REQUESTS_EVERY, read_secrets};

const USAGE: &str = "\
Usage:
  ntfy-desktop publish [options] <topic> [message]   Send a message; without one, it is read from a pipe
      --title <text>
      --priority <1-5>
      --tags <tag,tag>
      --click <url>                                  What clicking the message opens
  ntfy-desktop messages [options] [topic]            Show what arrived, newest last, without marking it read
      --limit <count>                                20 unless given
      --since <age>                                  Such as 30m, 2h or 7d
      --unread
      --json                                         One object a line
  ntfy-desktop subscribe <server/topic>              Add a topic to the app
  ntfy-desktop topics                                List the topics the app has

<topic> is a name, or server/name when several servers have it.
";

#[derive(Debug, PartialEq)]
enum Request {
    Publish { topic: String, message: Outgoing },
    Messages(Filter),
    Subscribe { topic: String },
    Topics,
    Help,
}

#[derive(Debug, PartialEq)]
struct Filter {
    topic: Option<String>,
    limit: usize,
    /// In seconds.
    since: Option<i64>,
    unread: bool,
    json: bool,
}

/// Runs the command the arguments name and returns its exit code, or None to start the app.
pub fn run() -> Option<i32> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let request = match parse(&args)? {
        Ok(request) => request,
        Err(err) => {
            eprintln!("ntfy-desktop: {err}\n\n{USAGE}");
            return Some(2);
        }
    };
    let done = match request {
        Request::Publish { topic, message } => publish(&topic, message),
        Request::Messages(filter) => messages(&filter),
        Request::Subscribe { topic } => subscribe(&topic),
        Request::Topics => load_config().map(|config| {
            if config.topics.is_empty() {
                eprintln!("ntfy-desktop: no topics yet: add one in the app");
            }
            print(&list(&config));
        }),
        Request::Help => {
            print(USAGE);
            Ok(())
        }
    };
    Some(match done {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("ntfy-desktop: {err}");
            1
        }
    })
}

/// None for the app's own arguments: links, and the flags of Rune and the updater.
fn parse(args: &[String]) -> Option<Result<Request, String>> {
    let (command, rest) = args.split_first()?;
    Some(match command.as_str() {
        "publish" => parse_publish(rest),
        "messages" => parse_messages(rest),
        "subscribe" => parse_subscribe(rest),
        "topics" if rest.is_empty() => Ok(Request::Topics),
        "topics" => Err("topics takes no arguments".into()),
        "help" | "--help" | "-h" => Ok(Request::Help),
        word if word.bytes().all(|b| b.is_ascii_lowercase()) => Err(format!("unknown command {word}")),
        _ => return None,
    })
}

/// Words and `--name value` options, in any order. None when help is asked for.
struct Parts {
    words: Vec<String>,
    options: Vec<(String, String)>,
}

fn split(args: &[String], valued: &[&str], flags: &[&str]) -> Result<Option<Parts>, String> {
    let (mut words, mut options) = (vec![], vec![]);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--" {
            words.extend(args.by_ref().cloned());
        } else if arg == "--help" || arg == "-h" {
            return Ok(None);
        } else if flags.contains(&arg.as_str()) {
            options.push((arg.clone(), String::new()));
        } else if arg.starts_with("--") {
            let (name, value) = match arg.split_once('=') {
                Some((name, value)) => (name, Some(value.to_owned())),
                None => (arg.as_str(), None),
            };
            if !valued.contains(&name) {
                return Err(format!("unknown option {arg}"));
            }
            let value = value.or_else(|| args.next().cloned());
            options.push((name.to_owned(), value.ok_or_else(|| format!("{name} needs a value"))?));
        } else {
            words.push(arg.clone());
        }
    }
    Ok(Some(Parts { words, options }))
}

fn parse_publish(args: &[String]) -> Result<Request, String> {
    let Some(Parts { mut words, options }) = split(args, &["--title", "--priority", "--tags", "--click"], &[])? else {
        return Ok(Request::Help);
    };
    let mut message = Outgoing::default();
    for (name, value) in options {
        match name.as_str() {
            "--title" => message.title = Some(value),
            "--tags" => message.tags = Some(value),
            "--click" => message.click = Some(value),
            _ => {
                let priority = value.parse().ok().filter(|p| (1..=5).contains(p));
                message.priority = Some(priority.ok_or("--priority goes from 1 to 5")?);
            }
        }
    }
    if words.is_empty() {
        return Err("publish needs a topic".into());
    }
    let topic = words.remove(0);
    message.text = words.join(" ");
    Ok(Request::Publish { topic, message })
}

fn parse_messages(args: &[String]) -> Result<Request, String> {
    let Some(Parts { mut words, options }) = split(args, &["--limit", "--since"], &["--unread", "--json"])? else {
        return Ok(Request::Help);
    };
    if words.len() > 1 {
        return Err("messages takes one topic at most".into());
    }
    let mut filter = Filter {
        topic: words.pop(),
        limit: 20,
        since: None,
        unread: false,
        json: false,
    };
    for (name, value) in options {
        match name.as_str() {
            "--limit" => {
                let limit = value.parse().ok().filter(|n| *n > 0);
                filter.limit = limit.ok_or("--limit takes a number from 1")?;
            }
            "--since" => filter.since = Some(seconds(&value).ok_or("--since takes an age such as 30m, 2h or 7d")?),
            "--unread" => filter.unread = true,
            _ => filter.json = true,
        }
    }
    Ok(Request::Messages(filter))
}

fn parse_subscribe(args: &[String]) -> Result<Request, String> {
    let Some(Parts { mut words, .. }) = split(args, &[], &[])? else {
        return Ok(Request::Help);
    };
    match (words.pop(), words.is_empty()) {
        (Some(topic), true) => Ok(Request::Subscribe { topic }),
        _ => Err("subscribe needs one topic, such as ntfy.sh/my-topic".into()),
    }
}

/// `90s`, `30m`, `2h` or `7d`.
fn seconds(age: &str) -> Option<i64> {
    let unit = match age.chars().last()? {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        'd' => 86400,
        _ => return None,
    };
    let count = age[..age.len() - 1].parse::<u32>().ok()?;
    i64::from(count).checked_mul(unit)
}

fn publish(topic: &str, mut message: Outgoing) -> Result<(), String> {
    let config = load_config()?;
    let (server, topic) = config.find_topic(topic)?;
    if message.text.is_empty() && !std::io::stdin().is_terminal() {
        let mut piped = Vec::new();
        let read = std::io::stdin().read_to_end(&mut piped);
        read.map_err(|err| format!("can't read the message: {err}"))?;
        message.text = String::from_utf8_lossy(&piped).trim_end().to_owned();
    }
    if message.text.trim().is_empty() {
        return Err("there is no message to send".into());
    }
    let login = login(server)?;
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let runtime = runtime.map_err(|err| err.to_string())?;
    let http = reqwest::Client::new();
    let work = client::publish(&http, &server.base_url, &topic.name, message, login.as_ref());
    runtime.block_on(work).map_err(|err| format!("not sent: {err}"))
}

/// The server's sign-in. One that can't be read is an error, so nothing goes out without it.
fn login(server: &Server) -> Result<Option<Login>, String> {
    if server.auth == Auth::None {
        return Ok(None);
    }
    let (secrets, error) = read_secrets(&[server.id]);
    if let Some(error) = error {
        return Err(error);
    }
    let secret = secrets.get(&server.id).map_or("", String::as_str);
    Login::new(server.auth, &server.username, secret)
        .map(Some)
        .ok_or_else(|| format!("no saved sign-in for {}: enter it again in the app", server.name()))
}

fn messages(filter: &Filter) -> Result<(), String> {
    let storage = storage()?;
    let config = storage.load_config();
    let items = select(&config, &storage.load_history(), filter, now())?
        .into_iter()
        .map(|item| describe(&config, item, filter.json))
        .collect::<String>();
    if items.is_empty() {
        eprintln!("ntfy-desktop: no messages");
    }
    print(&items);
    Ok(())
}

/// The newest messages the filter keeps, oldest first.
fn select<'a>(config: &Config, history: &'a History, filter: &Filter, now: i64) -> Result<Vec<&'a Item>, String> {
    let topic = match &filter.topic {
        Some(query) => Some(config.find_topic(query)?.1.id),
        None => None,
    };
    let items = history.items().iter().filter(|i| {
        topic.is_none_or(|id| id == i.topic_id)
            && filter.since.is_none_or(|since| i.message.time >= now - since)
            && !(filter.unread && i.read)
    });
    let mut items = items.take(filter.limit).collect::<Vec<_>>();
    items.reverse();
    Ok(items)
}

fn describe(config: &Config, item: &Item, json: bool) -> String {
    let m = &item.message;
    let server = config.server(item.server_id);
    let body = m.message.as_deref().unwrap_or_default();
    if json {
        // Without the actions, whose headers can hold a token.
        let object = serde_json::json!({
            "id": m.id,
            "time": m.time,
            "server": server.map(|s| &s.base_url),
            "topic": m.topic,
            "title": m.title,
            "message": body,
            "priority": m.priority(),
            "tags": m.tags,
            "click": m.click,
            "attachment": m.attachment,
            "read": item.read,
        });
        return format!("{object}\n");
    }
    let unread = if item.read { "" } else { "  unread" };
    let place = format!("{}/{}", server.map_or("", Server::name), m.topic);
    let mut text = format!("{}  {place}{unread}\n", age(now() - m.time));
    let title = m.display_title("");
    for line in title.lines().chain(body.lines()).filter(|l| !l.trim().is_empty()) {
        // Anyone can write these: a control character could rewrite the terminal.
        let line = line.chars().filter(|c| !c.is_control()).collect::<String>();
        text.push_str(&format!("    {}\n", line.trim_end()));
    }
    text
}

fn subscribe(topic: &str) -> Result<(), String> {
    let storage = storage()?;
    let config = storage.load_config();
    let request = address(&config, topic)?;
    let place = format!("{}/{}", request.server, request.topic);
    if config.find_topic(&place).is_ok() {
        print(&format!("Already subscribed to {place}\n"));
        return Ok(());
    }
    let file = storage.save_request(&request);
    let file = file.map_err(|err| format!("can't ask the app: {err}"))?;
    let asked = Instant::now();
    while file.exists() && asked.elapsed() < REQUESTS_EVERY * 2 {
        std::thread::sleep(Duration::from_millis(100));
    }
    print(&if file.exists() {
        format!("The app isn't running: it subscribes to {place} when it next starts\n")
    } else {
        format!("Subscribed to {place}\n")
    });
    Ok(())
}

/// Where a topic is: a bare name means the app's only server, never one the user hasn't named.
fn address(config: &Config, topic: &str) -> Result<SubscribeRequest, String> {
    let (server, name) = match (topic.rsplit_once('/'), config.servers.as_slice()) {
        (Some((server, name)), servers) => {
            // An http server the app has is found without its scheme.
            let known = servers.iter().find(|s| s.name() == server);
            (known.map_or(server, |s| s.base_url.as_str()), name)
        }
        (None, [only]) => (only.base_url.as_str(), topic),
        (None, _) => return Err(format!("name the server too, such as ntfy.sh/{topic}")),
    };
    if !api::is_valid_topic(name) {
        return Err("topic names use letters, digits, - and _ (64 at most)".into());
    }
    Ok(SubscribeRequest {
        server: api::normalize_base_url(server).ok_or_else(|| format!("{server} is not a server address"))?,
        topic: name.to_owned(),
    })
}

fn storage() -> Result<Storage, String> {
    let dir = crate::data_dir();
    Storage::new(&dir).map_err(|err| format!("can't use {}: {err}", dir.display()))
}

fn load_config() -> Result<Config, String> {
    Ok(storage()?.load_config())
}

/// One topic a line, as `publish` takes it, then a tab and the name the user gave it.
fn list(config: &Config) -> String {
    let mut lines = String::new();
    for topic in &config.topics {
        let Some(server) = config.server(topic.server_id) else {
            continue;
        };
        let short = format!("{}/{}", server.name(), topic.name);
        // The same host over http and https needs its whole address.
        match config.find_topic(&short) {
            Ok(_) => lines.push_str(&short),
            Err(_) => lines.push_str(&format!("{}/{}", server.base_url, topic.name)),
        }
        if !topic.display_name.is_empty() {
            lines.push_str(&format!("\t{}", topic.display_name));
        }
        lines.push('\n');
    }
    lines
}

fn print(text: &str) {
    // `println!` would panic when the reader has gone, as with `| head`.
    let _ = std::io::stdout().write_all(text.as_bytes());
}

#[cfg(test)]
mod tests {
    use ntfy_core::message::Message;

    use super::*;

    fn parsed(args: &[&str]) -> Option<Result<Request, String>> {
        parse(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn publish_takes_options_anywhere_and_joins_words() {
        let want = Request::Publish {
            topic: "builds".into(),
            message: Outgoing {
                text: "all green --really".into(),
                title: Some("CI".into()),
                priority: Some(4),
                tags: Some("tada,ci".into()),
                click: Some("https://ci.example.com/7".into()),
            },
        };
        let args = [
            "publish",
            "--title",
            "CI",
            "builds",
            "all",
            "--tags=tada,ci",
            "--click",
            "https://ci.example.com/7",
            "--priority",
            "4",
            "green",
            "--",
            "--really",
        ];
        assert_eq!(parsed(&args), Some(Ok(want)));
    }

    #[test]
    fn wrong_arguments_are_refused() {
        for args in [
            &["publish"][..],
            &["publish", "t", "hi", "--priority", "6"],
            &["publish", "t", "hi", "--title"],
            &["publish", "t", "hi", "--colour", "red"],
            &["messages", "a", "b"],
            &["messages", "--since", "soon"],
            &["messages", "--since", "é"],
            &["messages", "--limit", "0"],
            &["messages", "--json=no"],
            &["subscribe"],
            &["subscribe", "a", "b"],
            &["topics", "extra"],
            &["pubish", "t"],
        ] {
            assert!(matches!(parsed(args), Some(Err(_))), "{args:?}");
        }
    }

    #[test]
    fn the_apps_own_arguments_start_it() {
        for args in [&[][..], &["ntfy://ntfy.sh/news"], &["--snap", "feed.png"]] {
            assert_eq!(parsed(args), None, "{args:?}");
        }
    }

    #[test]
    fn topics_are_listed_as_publish_takes_them() {
        let mut config = Config::default();
        config.subscribe("ntfy.sh", "news", 0).unwrap();
        let id = config.subscribe("http://10.0.0.5:8080", "builds", 0).unwrap();
        config.topic_mut(id).unwrap().display_name = "Builds at home".into();
        config.subscribe("http://ntfy.sh", "news", 0).unwrap();
        let listed = list(&config);
        assert_eq!(
            listed,
            "https://ntfy.sh/news\n10.0.0.5:8080/builds\tBuilds at home\nhttp://ntfy.sh/news\n"
        );
        for line in listed.lines() {
            assert!(config.find_topic(line.split('\t').next().unwrap()).is_ok());
        }
    }

    fn received(config: &Config, topic: &str, id: &str, time: i64, text: &str) -> (uuid::Uuid, Message) {
        let message = Message {
            id: id.into(),
            time,
            topic: topic.into(),
            message: Some(text.into()),
            ..Message::default()
        };
        (config.servers[0].id, message)
    }

    #[test]
    fn messages_are_the_newest_that_match_oldest_first() {
        let mut config = Config::default();
        config.subscribe("ntfy.sh", "a", 0).unwrap();
        config.subscribe("ntfy.sh", "b", 0).unwrap();
        let mut history = History::default();
        for (topic, id, time) in [("a", "1", 100), ("b", "2", 200), ("a", "3", 300), ("a", "4", 400)] {
            let (server, message) = received(&config, topic, id, time, "");
            history.receive(&config, server, message);
        }
        let last = history.items()[0].key();
        history.mark_read(&last);
        let ids = |args: &[&str]| {
            let Some(Ok(Request::Messages(filter))) = parsed(args) else {
                panic!("{args:?}")
            };
            let items = select(&config, &history, &filter, 420).unwrap();
            items.iter().map(|i| i.message.id.clone()).collect::<Vec<_>>()
        };
        assert_eq!(ids(&["messages"]), ["1", "2", "3", "4"]);
        assert_eq!(ids(&["messages", "a", "--limit", "2"]), ["3", "4"]);
        assert_eq!(ids(&["messages", "--since=2m"]), ["3", "4"]);
        assert_eq!(ids(&["messages", "ntfy.sh/a", "--unread"]), ["1", "3"]);
    }

    #[test]
    fn a_message_cannot_drive_the_terminal() {
        let mut config = Config::default();
        config.subscribe("ntfy.sh", "a", 0).unwrap();
        let mut history = History::default();
        let (server, message) = received(&config, "a", "1", now(), "one\u{1b}[2J\ntwo");
        history.receive(&config, server, message);
        let item = &history.items()[0];
        assert_eq!(
            describe(&config, item, false),
            "now  ntfy.sh/a  unread\n    one[2J\n    two\n"
        );
        let line = describe(&config, item, true);
        assert_eq!(line.lines().count(), 1);
        assert!(!line.contains('\u{1b}'), "{line}");
    }

    #[test]
    fn a_new_topic_goes_only_to_a_server_the_user_named() {
        let mut config = Config::default();
        let place = |config: &Config, topic: &str| address(config, topic).map(|r| (r.server, r.topic));
        assert!(place(&config, "news").is_err());
        assert_eq!(
            place(&config, "ntfy.sh/news"),
            Ok(("https://ntfy.sh".into(), "news".into()))
        );
        config.subscribe("http://10.0.0.5:8080", "builds", 0).unwrap();
        let own = Ok(("http://10.0.0.5:8080".to_owned(), "news".to_owned()));
        assert_eq!(place(&config, "news"), own);
        assert_eq!(place(&config, "10.0.0.5:8080/news"), own);
        config.subscribe("ntfy.sh", "builds", 0).unwrap();
        assert!(place(&config, "news").is_err());
        assert!(place(&config, "ntfy.sh/a b").is_err() && place(&config, "https:///x").is_err());
    }
}
