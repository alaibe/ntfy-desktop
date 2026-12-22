//! Servers and their sign-ins.

use ntfy_core::client;
use ntfy_core::config::Auth;
use rune::TextEdit;
use uuid::Uuid;

use super::{Page, ServerForm, Ui};
use crate::services::write_secret;

impl Ui {
    pub fn show_server(&mut self, id: Uuid) {
        let Some(server) = self.config.server(id) else { return };
        self.server_form = ServerForm {
            auth: server.auth,
            username: TextEdit::new(server.username.clone()),
            secret: TextEdit::new(self.secrets.get(&id).cloned().unwrap_or_default()),
            result: None,
        };
        self.page = Page::Server(id);
    }

    /// Saves the sign-in, reconnects with it and checks that the server takes it.
    pub fn save_server(&mut self) {
        let Page::Server(id) = self.page else { return };
        let form = &mut self.server_form;
        let auth = form.auth;
        let username = form.username.text.trim().to_owned();
        let secret = if auth == Auth::None {
            String::new()
        } else {
            form.secret.text.trim().to_owned()
        };
        if auth != Auth::None && secret.is_empty() || auth == Auth::Basic && username.is_empty() {
            form.result = Some(Err("Fill in every field".into()));
            return;
        }
        form.result = Some(Ok("Checking…".into()));
        self.config.set_sign_in(id, auth, &username);
        self.secrets.insert(id, secret.clone());
        self.config_changed();
        self.sync_connections();
        let Some(server) = self.config.server(id) else {
            // Without a topic or a sign-in it is gone.
            return self.remove_server(id);
        };
        let (base, login) = (server.base_url.clone(), self.login(server));
        let Some(services) = &self.services else { return };
        let http = services.http.clone();
        let work = async move {
            let saved = tokio::task::spawn_blocking(move || write_secret(id, &secret)).await;
            if let Err(err) = saved.map_err(|e| e.to_string()).flatten() {
                return Err(format!("Works until you quit, because it can't be saved: {err}"));
            }
            client::test_connection(&http, &base, login.as_ref())
                .await
                .map_err(|err| err.to_string())
        };
        services.run(work, move |s, result| {
            if s.page == Page::Server(id) {
                s.server_form.result = Some(result.map(|()| "Connected and saved".into()));
            }
        });
    }

    pub fn remove_server(&mut self, id: Uuid) {
        let topics = self.config.topics_of(id).map(|t| t.id).collect::<Vec<_>>();
        self.config.remove_server(id);
        self.secrets.remove(&id);
        self.show_settings();
        if let Some(services) = &self.services {
            services.run_blocking(
                move || write_secret(id, ""),
                |s, result| {
                    if let Err(err) = result {
                        s.show_flash(format!("The saved sign-in couldn't be removed: {err}"));
                    }
                },
            );
        }
        self.forget(&topics);
    }
}
