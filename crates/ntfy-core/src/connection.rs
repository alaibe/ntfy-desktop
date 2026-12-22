//! One streaming connection per server, covering all of its topics, reconnecting when anything goes wrong.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::api;
use crate::client::{Error, Login, authorized, check};
use crate::message::Message;

/// ntfy sends a keepalive every 45 s, so 90 s of silence means a dead connection.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(90);

/// A line longer than this isn't ntfy's (messages are 4 KB by default); stop reading rather than fill memory.
const MAX_LINE: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Connected,
    Failed(String),
}

#[derive(Clone, PartialEq, Eq)]
pub struct Subscription {
    pub base_url: String,
    pub topics: Vec<String>,
    pub login: Option<Login>,
}

pub trait Events: Send + Sync + 'static {
    fn status(&self, server_id: Uuid, status: Status);
    fn message(&self, server_id: Uuid, message: Message);
}

struct Running {
    subscription: Subscription,
    task: JoinHandle<()>,
}

pub struct Connections {
    runtime: Handle,
    client: Client,
    events: Arc<dyn Events>,
    running: HashMap<Uuid, Running>,
}

/// The HTTP client for streams: no overall deadline, only the idle one.
pub fn stream_client(idle: Duration) -> Client {
    let builder = Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(idle);
    builder.build().expect("the TLS backend loads")
}

impl Connections {
    pub fn new(runtime: Handle, client: Client, events: Arc<dyn Events>) -> Self {
        Self {
            runtime,
            client,
            events,
            running: HashMap::new(),
        }
    }

    /// Starts, restarts or stops connections so they match `desired`. `since` is where a new one resumes from; none
    /// means only new messages.
    pub fn update(&mut self, desired: HashMap<Uuid, Subscription>, since: impl Fn(Uuid) -> Option<i64>) {
        self.running.retain(|id, running| {
            let keep = desired.get(id) == Some(&running.subscription);
            if !keep {
                running.task.abort();
            }
            keep
        });
        for (id, subscription) in desired {
            if !self.running.contains_key(&id) {
                self.start(id, subscription, since(id));
            }
        }
    }

    /// Reconnects at once, after sleep, instead of waiting for the idle timeout to notice the dead sockets.
    pub fn reconnect_all(&mut self, since: impl Fn(Uuid) -> Option<i64>) {
        for (id, running) in std::mem::take(&mut self.running) {
            running.task.abort();
            self.start(id, running.subscription, since(id));
        }
    }

    fn start(&mut self, id: Uuid, subscription: Subscription, since: Option<i64>) {
        let events = Arc::clone(&self.events);
        let work = run(self.client.clone(), id, subscription.clone(), since, events);
        let task = self.runtime.spawn(work);
        self.running.insert(id, Running { subscription, task });
    }
}

impl Drop for Connections {
    fn drop(&mut self) {
        for running in self.running.values() {
            running.task.abort();
        }
    }
}

/// 1 s after the server closed a stream cleanly, else 2, 4, 8... up to 60 s.
fn retry_delay(failures: u32) -> Duration {
    Duration::from_secs(if failures == 0 {
        1
    } else {
        2u64.saturating_pow(failures).min(60)
    })
}

/// `since` is the newest message time seen, which a reconnect resumes from.
async fn run(client: Client, id: Uuid, sub: Subscription, mut since: Option<i64>, events: Arc<dyn Events>) {
    events.status(id, Status::Connecting);
    let mut failures = 0;
    loop {
        if let Err(err) = stream(&client, id, &sub, &mut since, &mut failures, &*events).await {
            failures += 1;
            events.status(id, Status::Failed(err.to_string()));
        }
        tokio::time::sleep(retry_delay(failures)).await;
    }
}

/// Reads one connection until it ends. Once connected, `failures` starts over.
async fn stream(
    client: &Client,
    id: Uuid,
    sub: &Subscription,
    since: &mut Option<i64>,
    failures: &mut u32,
    events: &dyn Events,
) -> Result<(), Error> {
    let url = api::stream_url(&sub.base_url, &sub.topics, *since);
    let mut response = check(authorized(client.get(url), sub.login.as_ref()).send().await?).await?;
    *failures = 0;
    events.status(id, Status::Connected);
    let mut buffer = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        buffer.extend_from_slice(&chunk);
        while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buffer.drain(..=end).collect();
            if let Some(message) = Message::parse(&line) {
                *since = (*since).max(Some(message.time));
                events.message(id, message);
            }
        }
        if buffer.len() > MAX_LINE {
            return Err(Error::Network("This doesn't look like an ntfy server".into()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff() {
        let delays: Vec<u64> = (0..8).map(|n| retry_delay(n).as_secs()).collect();
        assert_eq!(delays, [1, 2, 4, 8, 16, 32, 60, 60]);
        assert_eq!(retry_delay(u32::MAX).as_secs(), 60);
    }
}
