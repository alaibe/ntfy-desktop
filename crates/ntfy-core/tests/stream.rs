//! The connection against a stub server that speaks just enough HTTP.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use ntfy_core::client::{self, Login, Outgoing};
use ntfy_core::connection::{Connections, Events, Status, Subscription, stream_client};
use ntfy_core::message::{Action, Message};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::time::timeout;
use uuid::Uuid;

#[derive(Debug, PartialEq)]
enum Event {
    Status(Status),
    Message(String),
}

struct Sink(UnboundedSender<Event>);

impl Events for Sink {
    fn status(&self, _: Uuid, status: Status) {
        let _ = self.0.send(Event::Status(status));
    }
    fn message(&self, _: Uuid, message: Message) {
        let _ = self.0.send(Event::Message(message.id));
    }
}

const OK: &str = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n";

fn line(id: &str, time: i64) -> String {
    format!("{{\"id\":\"{id}\",\"time\":{time},\"event\":\"message\",\"topic\":\"t\",\"message\":\"é\"}}\n")
}

/// Accepts one request and returns it with its socket.
async fn accept(listener: &TcpListener) -> (String, TcpStream) {
    let (mut socket, _) = timeout(Duration::from_secs(10), listener.accept())
        .await
        .expect("a connection")
        .unwrap();
    let mut request = Vec::new();
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        let mut buf = [0; 1024];
        let n = socket.read(&mut buf).await.unwrap();
        assert!(n > 0, "request ended early");
        request.extend_from_slice(&buf[..n]);
    }
    (String::from_utf8(request).unwrap(), socket)
}

async fn next(events: &mut UnboundedReceiver<Event>) -> Event {
    timeout(Duration::from_secs(10), events.recv())
        .await
        .expect("an event")
        .unwrap()
}

async fn start(
    idle: Duration,
) -> (
    TcpListener,
    Connections,
    UnboundedReceiver<Event>,
    HashMap<Uuid, Subscription>,
) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (tx, rx) = unbounded_channel();
    let runtime = tokio::runtime::Handle::current();
    let connections = Connections::new(runtime, stream_client(idle), Arc::new(Sink(tx)));
    let subscription = Subscription {
        base_url: format!("http://{}", listener.local_addr().unwrap()),
        topics: vec!["t".into(), "u".into()],
        login: Some(Login::Token("tk".into())),
    };
    (
        listener,
        connections,
        rx,
        HashMap::from([(Uuid::new_v4(), subscription)]),
    )
}

#[tokio::test]
async fn streams_split_lines_then_resumes_from_the_newest_message() {
    let (listener, mut connections, mut events, desired) = start(Duration::from_secs(5)).await;
    connections.update(desired, |_| None);
    let (request, mut socket) = accept(&listener).await;
    assert!(request.starts_with("GET /t,u/json HTTP/1.1"), "{request}");
    assert!(request.to_lowercase().contains("authorization: bearer tk"), "{request}");
    socket.write_all(OK.as_bytes()).await.unwrap();
    // Cut inside the two-byte é: a line must be whole before it is decoded.
    let lines = format!(
        "{{\"id\":\"o\",\"time\":1,\"event\":\"open\",\"topic\":\"t\"}}\n{}{}",
        line("a", 70),
        line("b", 60)
    );
    let cut = lines.find('é').unwrap() + 1;
    socket.write_all(&lines.as_bytes()[..cut]).await.unwrap();
    socket.flush().await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    socket.write_all(&lines.as_bytes()[cut..]).await.unwrap();
    for want in [
        Event::Status(Status::Connecting),
        Event::Status(Status::Connected),
        Event::Message("a".into()),
        Event::Message("b".into()),
    ] {
        assert_eq!(next(&mut events).await, want);
    }
    drop(socket);
    let (request, _socket) = accept(&listener).await;
    assert!(request.starts_with("GET /t,u/json?since=70 "), "{request}");
}

#[tokio::test]
async fn a_silent_connection_times_out_and_reconnects() {
    let (listener, mut connections, mut events, desired) = start(Duration::from_millis(300)).await;
    connections.update(desired, |_| Some(5));
    let (request, mut socket) = accept(&listener).await;
    assert!(request.contains("since=5"));
    socket.write_all(OK.as_bytes()).await.unwrap();
    assert_eq!(next(&mut events).await, Event::Status(Status::Connecting));
    assert_eq!(next(&mut events).await, Event::Status(Status::Connected));
    assert_eq!(
        next(&mut events).await,
        Event::Status(Status::Failed("Timed out".into()))
    );
    accept(&listener).await;
}

#[tokio::test]
async fn an_error_answer_is_reported() {
    let (listener, mut connections, mut events, desired) = start(Duration::from_secs(5)).await;
    connections.update(desired, |_| None);
    let (_, mut socket) = accept(&listener).await;
    let body = r#"{"code":50701,"error":"out of space"}"#;
    let head = format!(
        "HTTP/1.1 507 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    socket.write_all(format!("{head}{body}").as_bytes()).await.unwrap();
    assert_eq!(next(&mut events).await, Event::Status(Status::Connecting));
    assert_eq!(
        next(&mut events).await,
        Event::Status(Status::Failed("out of space (507)".into()))
    );
}

#[tokio::test]
async fn unchanged_subscriptions_keep_their_connection() {
    let (listener, mut connections, mut events, desired) = start(Duration::from_secs(5)).await;
    connections.update(desired.clone(), |_| None);
    let (_, mut socket) = accept(&listener).await;
    socket.write_all(OK.as_bytes()).await.unwrap();
    assert_eq!(next(&mut events).await, Event::Status(Status::Connecting));
    assert_eq!(next(&mut events).await, Event::Status(Status::Connected));
    connections.update(desired, |_| None);
    socket.write_all(line("a", 9).as_bytes()).await.unwrap();
    assert_eq!(next(&mut events).await, Event::Message("a".into()));
    // Reconnecting on purpose, as after sleep, resumes too.
    connections.reconnect_all(|_| Some(9));
    let (request, mut socket) = accept(&listener).await;
    assert!(request.contains("since=9"), "{request}");
    connections.update(HashMap::new(), |_| None);
    let closed = timeout(Duration::from_secs(5), socket.read(&mut [0; 8]))
        .await
        .expect("the socket closes");
    assert!(matches!(closed, Ok(0) | Err(_)));
}

#[tokio::test]
async fn publishes_with_credentials_but_actions_go_without() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let http = reqwest::Client::new();
    let login = Login::Basic {
        username: "phil".into(),
        password: "mypass".into(),
    };
    let action = Action {
        action: "http".into(),
        url: Some(format!("{base}/hook")),
        method: Some("put".into()),
        headers: [("X-A".to_owned(), "1".to_owned())].into(),
        ..Action::default()
    };
    let server = async {
        let mut requests = Vec::new();
        for _ in 0..2 {
            let (request, mut socket) = accept(&listener).await;
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
            requests.push(request.to_lowercase());
        }
        requests
    };
    let calls = async {
        let message = Outgoing {
            text: "hi".into(),
            title: Some("Déployé ✅".into()),
            priority: Some(4),
            tags: Some("tada,ci".into()),
            click: Some("https://ci.example.com/7".into()),
        };
        client::publish(&http, &base, "t", message, Some(&login)).await.unwrap();
        let broken = Outgoing {
            title: Some("two\nlines".into()),
            ..Outgoing::default()
        };
        let refused = client::publish(&http, &base, "t", broken, None).await;
        assert_eq!(refused, Err(client::Error::InvalidHeader));
        client::perform(&http, &action).await.unwrap();
    };
    let (requests, ()) = tokio::join!(server, calls);
    assert!(
        requests[0].starts_with("post /t ") && requests[0].contains("authorization: basic cghpbdptexbhc3m="),
        "{}",
        requests[0]
    );
    for header in [
        "x-title: déployé ✅",
        "x-priority: 4",
        "x-tags: tada,ci",
        "x-click: https://ci.example.com/7",
    ] {
        assert!(requests[0].contains(header), "{}", requests[0]);
    }
    assert!(
        requests[1].starts_with("put /hook ") && requests[1].contains("x-a: 1"),
        "{}",
        requests[1]
    );
    assert!(!requests[1].contains("authorization"), "{}", requests[1]);
}
