//! Writing the settings and history to disk.

use std::time::Duration;

use super::Ui;
use crate::services::Services;

impl Ui {
    pub(super) fn config_changed(&mut self) {
        self.config_unsaved = true;
        self.save_now();
        self.refresh_tray();
    }

    pub(super) fn history_changed(&mut self) {
        self.save_soon(false);
        self.refresh_tray();
    }

    /// Makes one write of a burst of messages or keystrokes.
    pub(super) fn save_soon(&mut self, config: bool) {
        let waiting = self.config_unsaved || self.history_unsaved;
        self.config_unsaved |= config;
        self.history_unsaved |= !config;
        if let Some(services) = self.services.as_ref().filter(|_| !waiting) {
            services.after(Duration::from_secs(1), Self::save_now);
        }
    }

    pub fn save_now(&mut self) {
        let config = std::mem::take(&mut self.config_unsaved);
        let history = std::mem::take(&mut self.history_unsaved);
        let Some(Services { storage, .. }) = &self.services else {
            return;
        };
        let saved = if config {
            storage.save_config(&self.config)
        } else {
            Ok(())
        };
        let saved = saved.and(if history {
            storage.save_history(&self.history)
        } else {
            Ok(())
        });
        if let Err(err) = saved {
            self.show_flash(format!("Can't save: {err}"));
        }
    }
}
