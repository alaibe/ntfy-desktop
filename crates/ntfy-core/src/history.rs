use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::config::Config;
use crate::message::Message;

/// A received message plus local state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub server_id: Uuid,
    pub topic_id: Uuid,
    pub message: Message,
    pub read: bool,
}

impl Item {
    /// Message ids are only unique per server.
    pub fn key(&self) -> String {
        key(self.server_id, &self.message.id)
    }

    /// `None` is every topic.
    pub fn is_in(&self, topic_id: Option<Uuid>) -> bool {
        topic_id.is_none_or(|t| t == self.topic_id)
    }
}

fn key(server_id: Uuid, message_id: &str) -> String {
    format!("{server_id}-{message_id}")
}

/// A server's newest message time, and the ids at that second. Kept so that deleted messages don't come back.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Seen {
    time: i64,
    ids: Vec<String>,
}

/// Received messages, newest first.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(from = "Stored")]
pub struct History {
    items: Vec<Item>,
    seen: HashMap<Uuid, Seen>,
    #[serde(skip)]
    known: HashSet<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Stored {
    items: Vec<Item>,
    seen: HashMap<Uuid, Seen>,
}

impl From<Stored> for History {
    fn from(Stored { items, seen }: Stored) -> Self {
        let ids = seen
            .iter()
            .flat_map(|(server, s)| s.ids.iter().map(|id| key(*server, id)));
        let known = items.iter().map(Item::key).chain(ids).collect();
        Self { items, seen, known }
    }
}

impl History {
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn get(&self, key: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.key() == key)
    }

    /// Stores a message, unless it is a duplicate, for an unknown topic or older than the subscription.
    pub fn receive(&mut self, config: &Config, server_id: Uuid, message: Message) -> Option<&Item> {
        let topic = config.topics_of(server_id).find(|t| t.name == message.topic)?;
        if message.time < topic.subscribed_at - 1 || !self.known.insert(key(server_id, &message.id)) {
            return None;
        }
        let seen = self.seen.entry(server_id).or_default();
        if message.time > seen.time {
            *seen = Seen {
                time: message.time,
                ids: vec![message.id.clone()],
            };
        } else if message.time == seen.time {
            seen.ids.push(message.id.clone());
        }
        let index = self.items.partition_point(|i| i.message.time > message.time);
        self.items.insert(
            index,
            Item {
                server_id,
                topic_id: topic.id,
                message,
                read: false,
            },
        );
        // Keys of trimmed messages stay known, so a replay can't bring them back.
        self.items.truncate(config.history_limit.max(1));
        self.items.get(index)
    }

    /// Where a stream resumes, so nothing sent while offline is lost. The last message comes twice: `receive` drops it.
    pub fn resume_time(&self, config: &Config, server_id: Uuid) -> Option<i64> {
        let subscribed = || config.topics_of(server_id).map(|t| t.subscribed_at).min();
        self.seen.get(&server_id).map(|s| s.time).or_else(subscribed)
    }

    pub fn unread(&self, topic_id: Option<Uuid>) -> usize {
        self.items.iter().filter(|i| !i.read && i.is_in(topic_id)).count()
    }

    pub fn has_unread_alert(&self) -> bool {
        self.items.iter().any(|i| !i.read && i.message.is_alert())
    }

    /// Returns whether the message was unread.
    pub fn mark_read(&mut self, key: &str) -> bool {
        self.items
            .iter_mut()
            .find(|i| !i.read && i.key() == key)
            .map(|i| i.read = true)
            .is_some()
    }

    /// Returns the keys that were unread.
    pub fn mark_all_read(&mut self, topic_id: Option<Uuid>) -> Vec<String> {
        let unread = self.items.iter_mut().filter(|i| !i.read && i.is_in(topic_id));
        unread
            .map(|i| {
                i.read = true;
                i.key()
            })
            .collect()
    }

    pub fn delete(&mut self, key: &str) {
        self.items.retain(|i| i.key() != key);
    }

    /// Returns the keys that were unread: only those can still have a notification.
    pub fn delete_all(&mut self, topic_id: Option<Uuid>) -> Vec<String> {
        let deleted = self.items.extract_if(.., |i| i.is_in(topic_id));
        deleted.filter(|i| !i.read).map(|i| i.key()).collect()
    }

    /// Drops the messages of topics that are gone.
    pub fn retain_topics(&mut self, config: &Config) {
        self.items.retain(|i| config.topic(i.topic_id).is_some());
        self.seen.retain(|server, _| config.server(*server).is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(id: &str, time: i64) -> Message {
        Message {
            id: id.into(),
            time,
            topic: "t".into(),
            event: "message".into(),
            ..Message::default()
        }
    }

    fn setup() -> (Config, Uuid) {
        let mut c = Config::default();
        c.subscribe("ntfy.sh", "t", 100).unwrap();
        let server = c.servers[0].id;
        (c, server)
    }

    #[test]
    fn keeps_order_and_drops_duplicates_and_old_messages() {
        let (c, server) = setup();
        let mut h = History::default();
        assert_eq!(h.resume_time(&c, server), Some(100));
        assert!(h.receive(&c, server, message("b", 200)).is_some());
        assert!(h.receive(&c, server, message("a", 150)).is_some());
        assert!(h.receive(&c, server, message("b", 200)).is_none());
        assert!(h.receive(&c, server, message("old", 50)).is_none());
        assert!(h.receive(&c, Uuid::new_v4(), message("x", 300)).is_none());
        assert_eq!(
            h.items().iter().map(|i| i.message.id.as_str()).collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(h.resume_time(&c, server), Some(200));
    }

    #[test]
    fn trims_without_letting_trimmed_messages_return() {
        let (mut c, server) = setup();
        c.history_limit = 2;
        let mut h = History::default();
        for (id, t) in [("a", 101), ("b", 102), ("c", 103)] {
            assert_eq!(h.receive(&c, server, message(id, t)).unwrap().message.id, id);
        }
        assert_eq!(h.items().len(), 2);
        assert!(h.receive(&c, server, message("a", 101)).is_none());
    }

    #[test]
    fn read_state() {
        let (c, server) = setup();
        let topic = c.topics[0].id;
        let mut h = History::default();
        h.receive(
            &c,
            server,
            Message {
                priority: Some(5),
                ..message("a", 101)
            },
        );
        h.receive(&c, server, message("b", 102));
        assert!(h.has_unread_alert());
        let key = h.items()[1].key();
        assert!(h.mark_read(&key) && !h.mark_read(&key) && !h.has_unread_alert());
        assert_eq!(
            (h.unread(None), h.unread(Some(topic)), h.unread(Some(server))),
            (1, 1, 0)
        );
        assert_eq!(h.mark_all_read(Some(topic)).len(), 1);
        h.retain_topics(&Config::default());
        assert!(h.items().is_empty());
    }

    #[test]
    fn deleted_messages_stay_deleted_after_a_restart() {
        let (c, server) = setup();
        let mut h = History::default();
        h.receive(&c, server, message("a", 200));
        h.receive(&c, server, message("b", 200));
        h.receive(&c, server, message("d", 200));
        let keys = h.items().iter().map(Item::key).collect::<Vec<_>>();
        h.delete(&keys[0]);
        h.mark_read(&keys[1]);
        assert_eq!(h.delete_all(None), keys[2..], "only the unread one");
        assert!(h.items().is_empty());
        let mut h: History = serde_json::from_str(&serde_json::to_string(&h).unwrap()).unwrap();
        assert_eq!(h.resume_time(&c, server), Some(200));
        assert!(h.receive(&c, server, message("a", 200)).is_none());
        assert!(h.receive(&c, server, message("b", 200)).is_none());
        assert!(h.receive(&c, server, message("d", 200)).is_none());
        assert!(h.receive(&c, server, message("c", 200)).is_some());
    }
}
