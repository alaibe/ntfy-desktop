//! The connections to the servers, kept in step with the settings.

use std::collections::HashMap;

use ntfy_core::client::Login;
use ntfy_core::config::{Auth, Server};
use ntfy_core::connection::{Status, Subscription};
use uuid::Uuid;

use super::Ui;

impl Ui {
    pub(super) fn login(&self, server: &Server) -> Option<Login> {
        Login::new(server.auth, &server.username, self.secrets.get(&server.id)?)
    }

    /// Whether a server's sign-in is still being read. The credential store can wait on a prompt.
    pub(super) fn awaits_secret(&self, server: &Server) -> bool {
        server.auth != Auth::None && !self.secrets.contains_key(&server.id)
    }

    pub fn sync_connections(&mut self) {
        let mut desired: HashMap<Uuid, Subscription> = HashMap::new();
        for server in self.config.servers.iter().filter(|s| !self.awaits_secret(s)) {
            let topics: Vec<String> = self.config.topics_of(server.id).map(|t| t.name.clone()).collect();
            if !topics.is_empty() {
                desired.insert(
                    server.id,
                    Subscription {
                        base_url: server.base_url.clone(),
                        topics,
                        login: self.login(server),
                    },
                );
            }
        }
        self.status.retain(|id, _| desired.contains_key(id));
        if let Some(services) = &mut self.services {
            services
                .connections
                .update(desired, |id| self.history.resume_time(&self.config, id));
        }
    }

    pub fn reconnect(&mut self) {
        if let Some(services) = &mut self.services {
            services
                .connections
                .reconnect_all(|id| self.history.resume_time(&self.config, id));
        }
    }

    pub fn status_changed(&mut self, server_id: Uuid, status: Status) {
        // A stopped connection's last event can still arrive.
        if self.config.topics_of(server_id).next().is_some() {
            self.status.insert(server_id, status);
        }
    }
}
