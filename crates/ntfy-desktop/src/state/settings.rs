//! What applies to the whole app: snooze, launch at login, updates and feedback.

use ntfy_core::now;
use rune::Tx;
use rune::login_item::{LoginItemStatus, login_item_status, set_login_item};

use super::{HOUR, Page, ServerForm, Ui};
use crate::feedback::Feedback;

impl Ui {
    pub fn show_settings(&mut self) {
        self.page = Page::Settings;
        self.server_form = ServerForm::default();
        if let Some(services) = &self.services {
            services.run_blocking(login_item_status, |s, status| s.login_item = Some(status));
        }
    }

    pub fn is_snoozed(&self) -> bool {
        self.config.is_snoozed(now())
    }

    pub fn toggle_snooze(&mut self) {
        self.config.snoozed_until = (!self.is_snoozed()).then(|| now() + HOUR);
        self.config_changed();
    }

    pub fn toggle_login_item(&mut self) {
        let enable = !self.login_item.is_some_and(LoginItemStatus::is_enabled);
        if let Some(services) = &self.services {
            services.run_blocking(
                move || set_login_item(enable),
                |s, result| match result {
                    Ok(status) => s.login_item = Some(status),
                    Err(err) => s.show_flash(format!("Can't change launch at login: {err}")),
                },
            );
        }
    }

    pub fn toggle_usage(&mut self) {
        let Some(usage) = self.services.as_ref().and_then(|s| s.usage.as_ref()) else {
            return;
        };
        let result = usage.set_enabled(!usage.is_enabled());
        self.usage = Some(usage.is_enabled());
        self.choice_saved(result);
    }

    pub fn toggle_error_reports(&mut self) {
        let Some(reports) = self.services.as_ref().and_then(|s| s.error_reports.as_ref()) else {
            return;
        };
        let result = reports.set_enabled(!reports.is_enabled());
        self.error_reports = Some(reports.is_enabled());
        self.choice_saved(result);
    }

    fn choice_saved(&mut self, result: std::io::Result<()>) {
        if let Err(err) = result {
            self.show_flash(format!("Can't save: {err}"));
        }
    }

    pub fn check_for_updates(&mut self) {
        if let Some(updates) = self.services.as_mut().and_then(|s| s.updates.as_mut()) {
            updates.check();
        }
    }

    pub fn install_update(&mut self) {
        if let Some(updates) = self.services.as_mut().and_then(|s| s.updates.as_mut()) {
            updates.install();
        }
    }

    pub fn give_feedback(&mut self, kind: Feedback, tx: &mut Tx) {
        self.open_external(&kind.url(), tx);
    }

    pub fn poll_updates(&mut self, tx: &mut Tx) {
        if let Some(updates) = self.services.as_mut().and_then(|s| s.updates.as_mut()) {
            self.update = updates.poll(tx);
            self.refresh_tray();
        }
    }
}
