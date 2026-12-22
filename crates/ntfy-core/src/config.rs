use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api;

/// The public server, suggested for a new topic.
pub const DEFAULT_SERVER: &str = "https://ntfy.sh";

/// Everything the user configures, except secrets, which live in the system's credential store.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub servers: Vec<Server>,
    pub topics: Vec<Topic>,
    /// Until then, messages go to history without a notification.
    pub snoozed_until: Option<i64>,
    pub history_limit: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            servers: vec![],
            topics: vec![],
            snoozed_until: None,
            history_limit: 500,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Auth {
    #[default]
    None,
    Basic,
    Token,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Server {
    pub id: Uuid,
    pub base_url: String,
    #[serde(default)]
    pub auth: Auth,
    #[serde(default)]
    pub username: String,
}

impl Server {
    /// The URL without its scheme.
    pub fn name(&self) -> &str {
        self.base_url
            .split_once("://")
            .map_or(self.base_url.as_str(), |(_, rest)| rest)
    }
}

/// `muted_until` for a topic muted until the user unmutes it.
pub const FOREVER: i64 = i64::MAX;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Topic {
    pub id: Uuid,
    pub server_id: Uuid,
    pub name: String,
    #[serde(default)]
    pub display_name: String,
    /// Messages below this priority (1 to 5) go to history only.
    #[serde(default = "lowest_priority")]
    pub min_priority: u8,
    #[serde(default)]
    pub muted_until: Option<i64>,
    /// Messages published earlier are ignored, so subscribing doesn't replay the server's cache.
    #[serde(default)]
    pub subscribed_at: i64,
}

fn lowest_priority() -> u8 {
    1
}

impl Topic {
    pub fn title(&self) -> &str {
        if self.display_name.is_empty() {
            &self.name
        } else {
            &self.display_name
        }
    }

    pub fn is_muted(&self, now: i64) -> bool {
        self.muted_until.is_some_and(|until| until > now)
    }
}

impl Config {
    pub fn server(&self, id: Uuid) -> Option<&Server> {
        self.servers.iter().find(|s| s.id == id)
    }

    pub fn topics_of(&self, server_id: Uuid) -> impl Iterator<Item = &Topic> {
        self.topics.iter().filter(move |t| t.server_id == server_id)
    }

    pub fn topic(&self, id: Uuid) -> Option<&Topic> {
        self.topics.iter().find(|t| t.id == id)
    }

    pub fn topic_mut(&mut self, id: Uuid) -> Option<&mut Topic> {
        self.topics.iter_mut().find(|t| t.id == id)
    }

    /// The topic called `builds`, or `ntfy.sh/builds` when several servers have one.
    pub fn find_topic(&self, query: &str) -> Result<(&Server, &Topic), String> {
        let (server, name) = query
            .rsplit_once('/')
            .map_or((None, query), |(server, name)| (Some(server), name));
        let found = self
            .topics
            .iter()
            .filter(|t| t.name == name)
            .filter_map(|t| Some((self.server(t.server_id)?, t)))
            .filter(|(s, _)| server.is_none_or(|server| server == s.name() || server == s.base_url))
            .collect::<Vec<_>>();
        match found.as_slice() {
            [] => Err(format!("No topic called {query} in the app")),
            [only] => Ok(*only),
            several => {
                let names = several.iter().map(|(s, t)| format!("{}/{}", s.base_url, t.name));
                Err(format!(
                    "Several topics are called {query}: use {}",
                    names.collect::<Vec<_>>().join(" or ")
                ))
            }
        }
    }

    pub fn is_snoozed(&self, now: i64) -> bool {
        self.snoozed_until.is_some_and(|until| until > now)
    }

    /// Adds a server, or returns the one already there for that URL.
    pub fn add_server(&mut self, url: &str) -> Result<Uuid, &'static str> {
        let base = api::normalize_base_url(url).ok_or("Enter a server address such as ntfy.example.com")?;
        if let Some(server) = self.servers.iter().find(|s| s.base_url == base) {
            return Ok(server.id);
        }
        let id = Uuid::new_v4();
        self.servers.push(Server {
            id,
            base_url: base,
            auth: Auth::None,
            username: String::new(),
        });
        Ok(id)
    }

    pub fn remove_server(&mut self, id: Uuid) {
        self.servers.retain(|s| s.id != id);
        self.topics.retain(|t| t.server_id != id);
    }

    pub fn unsubscribe(&mut self, id: Uuid) {
        self.topics.retain(|t| t.id != id);
        self.drop_unused_servers();
    }

    pub fn set_sign_in(&mut self, server_id: Uuid, auth: Auth, username: &str) {
        if let Some(server) = self.servers.iter_mut().find(|s| s.id == server_id) {
            server.auth = auth;
            server.username = if auth == Auth::Basic { username } else { "" }.to_owned();
        }
        self.drop_unused_servers();
    }

    /// A server stays while it has a topic or a sign-in.
    fn drop_unused_servers(&mut self) {
        let topics = &self.topics;
        self.servers
            .retain(|s| s.auth != Auth::None || topics.iter().any(|t| t.server_id == s.id));
    }

    /// Subscribes to a topic, adding its server when it is new, or returns the subscription already there.
    pub fn subscribe(&mut self, url: &str, name: &str, now: i64) -> Result<Uuid, &'static str> {
        let name = name.trim();
        // Checked first, so a bad name doesn't leave a new server behind.
        if !api::is_valid_topic(name) {
            return Err("Topic names use letters, digits, - and _ (64 at most)");
        }
        let server_id = self.add_server(url)?;
        if let Some(topic) = self.topics_of(server_id).find(|t| t.name == name) {
            return Ok(topic.id);
        }
        let id = Uuid::new_v4();
        self.topics.push(Topic {
            id,
            server_id,
            name: name.to_owned(),
            display_name: String::new(),
            min_priority: 1,
            muted_until: None,
            subscribed_at: now,
        });
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscribing_twice_keeps_one_topic() {
        let mut c = Config::default();
        assert!(c.subscribe("ntfy.sh", "a b", 0).is_err() && c.subscribe("", "news", 0).is_err());
        assert!(c.servers.is_empty());
        let a = c.subscribe("ntfy.sh/", " news ", 10).unwrap();
        assert_eq!(c.subscribe(DEFAULT_SERVER, "news", 20), Ok(a));
        assert_eq!((c.servers.len(), c.topics.len(), c.topics[0].subscribed_at), (1, 1, 10));
        c.remove_server(c.servers[0].id);
        assert!(c.topics.is_empty());
    }

    #[test]
    fn a_server_stays_while_it_has_a_topic_or_a_sign_in() {
        let mut c = Config::default();
        let topics = [("ntfy.sh", "a"), ("ntfy.sh", "b"), ("ntfy.example.com", "c")]
            .map(|(url, name)| c.subscribe(url, name, 0).unwrap());
        let own = c.servers[1].id;
        c.set_sign_in(own, Auth::Token, "");
        c.unsubscribe(topics[0]);
        assert_eq!(c.servers.len(), 2);
        c.unsubscribe(topics[1]);
        c.unsubscribe(topics[2]);
        assert_eq!(c.servers.iter().map(|s| s.id).collect::<Vec<_>>(), [own]);
        c.set_sign_in(own, Auth::None, "");
        assert!(c.servers.is_empty());
    }

    #[test]
    fn a_topic_is_found_by_name_and_by_server_when_several_share_it() {
        let mut c = Config::default();
        let ids = [
            ("ntfy.sh", "builds"),
            ("http://10.0.0.5:8080/ntfy", "builds"),
            ("ntfy.sh", "news"),
        ]
        .map(|(url, name)| c.subscribe(url, name, 0).unwrap());
        let find = |query| c.find_topic(query).map(|(_, t)| t.id);
        assert_eq!(find("news"), Ok(ids[2]));
        assert_eq!(find("ntfy.sh/builds"), Ok(ids[0]));
        assert_eq!(find("10.0.0.5:8080/ntfy/builds"), Ok(ids[1]));
        assert_eq!(find("http://10.0.0.5:8080/ntfy/builds"), Ok(ids[1]));
        assert!(
            find("builds")
                .unwrap_err()
                .contains("https://ntfy.sh/builds or http://")
        );
        assert!(find("other").is_err() && find("example.com/news").is_err());
    }

    #[test]
    fn missing_fields_take_defaults() {
        let c: Config = serde_json::from_str("{}").unwrap();
        assert_eq!((c.servers.len(), c.history_limit), (0, 500));
    }
}
