//! Everything the UI state reaches outside itself: disk, network, credentials, notifications and the tray.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ntfy_core::connection::{Connections, Events, IDLE_TIMEOUT, Status, stream_client};
use ntfy_core::message::Message;
use ntfy_core::storage::Storage;
use rune::credentials::Credentials;
use rune::{AppHandle, Tray};
use tokio::runtime::Runtime;
use uuid::Uuid;

use crate::error_reports::ErrorReports;
use crate::state::Ui;
use crate::updates::Updates;
use crate::usage::Usage;
use crate::{APP_ID, PANEL, tray};

/// How often the app looks for what the command line asks of it.
pub const REQUESTS_EVERY: Duration = Duration::from_secs(2);

pub type TraySlot = Arc<Mutex<Option<Tray>>>;

pub struct Services {
    pub handle: AppHandle<Ui>,
    pub storage: Storage,
    pub connections: Connections,
    pub http: reqwest::Client,
    pub updates: Option<Updates>,
    pub usage: Option<Usage>,
    pub error_reports: Option<Arc<ErrorReports>>,
    tray: TraySlot,
    tray_says: Cell<Option<tray::Summary>>,
    runtime: Runtime,
}

struct Sink(AppHandle<Ui>);

impl Events for Sink {
    fn status(&self, server_id: Uuid, status: Status) {
        self.0.update(move |s: &mut Ui, _| s.status_changed(server_id, status));
    }

    fn message(&self, server_id: Uuid, message: Message) {
        self.0.update(move |s: &mut Ui, _| s.receive(server_id, message));
    }
}

impl Services {
    pub fn new(
        handle: AppHandle<Ui>,
        storage: Storage,
        tray: TraySlot,
        updates: Option<Updates>,
        usage: Option<Usage>,
        error_reports: Option<Arc<ErrorReports>>,
    ) -> Self {
        let mut builder = tokio::runtime::Builder::new_multi_thread();
        let runtime = builder
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("the async runtime starts");
        let events = Arc::new(Sink(handle.clone()));
        let connections = Connections::new(runtime.handle().clone(), stream_client(IDLE_TIMEOUT), events);
        Self {
            handle,
            storage,
            connections,
            http: reqwest::Client::new(),
            updates,
            usage,
            error_reports,
            tray,
            tray_says: Cell::new(None),
            runtime,
        }
    }

    /// Installs the tray icon. Runs on the main thread, as macOS needs.
    pub fn install_tray(&self) {
        match tray::install(self.handle.clone()) {
            Ok(tray) => *self.tray.lock().unwrap_or_else(|e| e.into_inner()) = Some(tray),
            Err(err) => {
                eprintln!("ntfy-desktop: tray unavailable: {err}");
                self.handle.open();
            }
        }
    }

    /// Whether a tray icon is there to open the panel from.
    pub fn has_tray(&self) -> bool {
        let tray = self.tray.lock().unwrap_or_else(|e| e.into_inner());
        tray.as_ref().is_some_and(|t| t.host_shown() != Some(false))
    }

    /// Where the tray icon is, on systems that say.
    pub fn tray_rect(&self) -> Option<[i32; 4]> {
        self.tray.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.rect()
    }

    /// Opens the panel at the tray icon. `token` lets a Wayland compositor give it focus.
    pub fn open(&self, token: Option<&str>) {
        if let Some(icon) = self.tray_rect() {
            let screens = rune::displays();
            let screens = screens
                .iter()
                .map(|d| (d.position, d.size, d.scale))
                .collect::<Vec<_>>();
            if let Some(position) = panel_position(icon, &screens) {
                self.handle.set_position(position);
            }
        }
        match token {
            Some(token) => self.handle.activate(token),
            None => self.handle.open(),
        }
    }

    pub fn update_tray(&self, summary: tray::Summary) {
        if let Some(tray) = self.tray.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            tray::update(tray, self.tray_says.replace(Some(summary.clone())).as_ref(), &summary);
        }
    }

    /// Counts a page of the panel, unless that is off.
    pub fn count(&self, screen: (&'static str, &'static str)) {
        // In points, as the other apps count it.
        let display = rune::displays().first().map_or((0, 0), |d| {
            let points = |n: u32| (f64::from(n) / d.scale).round() as u32;
            (points(d.size.0), points(d.size.1))
        });
        if let Some(request) = self.usage.as_ref().and_then(|u| u.count(&self.http, screen, display)) {
            // `send` starts the timeout, which needs the runtime around it.
            self.runtime.spawn(async { request.send().await });
        }
    }

    /// Runs `work` off the UI thread, then `done` with its result on it.
    pub fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = T> + Send + 'static,
        done: impl FnOnce(&mut Ui, T) + Send + 'static,
    ) {
        let handle = self.handle.clone();
        self.runtime.spawn(async move {
            let result = work.await;
            handle.update(move |s: &mut Ui, _| done(s, result));
        });
    }

    /// The same for blocking work, such as the credential store.
    pub fn run_blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Ui, T) + Send + 'static,
    ) {
        let handle = self.handle.clone();
        self.runtime.spawn_blocking(move || {
            let result = work();
            handle.update(move |s: &mut Ui, _| done(s, result));
        });
    }

    /// Hands the state what the command line asks for, now and from then on.
    pub fn watch_requests(&self) {
        let (handle, storage) = (self.handle.clone(), self.storage.clone());
        self.runtime.spawn(async move {
            loop {
                let requests = storage.load_requests();
                if !requests.is_empty() {
                    handle.update(move |s: &mut Ui, _| s.subscribe_requested(requests));
                }
                tokio::time::sleep(REQUESTS_EVERY).await;
            }
        });
    }

    pub fn after(&self, delay: Duration, done: impl FnOnce(&mut Ui) + Send + 'static) {
        // Inside the task: a timer can only be made on the runtime.
        self.run(async move { tokio::time::sleep(delay).await }, move |s, ()| done(s));
    }
}

/// A display's position, size and scale.
type Screen = ((i32, i32), (u32, u32), f64);

/// The panel's top-left corner: centred on the tray icon, on the side with room, inside the icon's display.
/// None when the icon is on no display, as when a full menu bar hides it: the panel then opens where the system puts it.
/// Everything is in physical pixels.
fn panel_position([x, y, w, h]: [i32; 4], screens: &[Screen]) -> Option<(i32, i32)> {
    let (cx, cy) = (x + w / 2, y + h / 2);
    let holds = |((left, top), (width, height), _): &&Screen| {
        (*left..left + *width as i32).contains(&cx) && (*top..top + *height as i32).contains(&cy)
    };
    let ((left, top), (width, height), scale) = screens.iter().find(holds)?;
    let px = |points: f64| (points * scale).round() as i32;
    let (panel_w, panel_h, gap) = (px(PANEL.0.into()), px(PANEL.1.into()), px(8.0));
    let furthest = left + *width as i32 - panel_w - gap;
    let panel_x = (cx - panel_w / 2).min(furthest).max(left + gap);
    let below = cy < top + *height as i32 / 2;
    Some((panel_x, if below { y + h + gap / 2 } else { y - panel_h - gap }))
}

fn credential_name(server_id: Uuid) -> String {
    format!("{APP_ID}.server.{server_id}")
}

/// Reads the servers' passwords and tokens. Blocks.
pub fn read_secrets(servers: &[Uuid]) -> (HashMap<Uuid, String>, Option<String>) {
    let store = Credentials::system();
    let mut secrets = HashMap::new();
    let mut error = None;
    for id in servers {
        match store.read(&credential_name(*id)) {
            Ok(Some(found)) => {
                secrets.insert(*id, String::from_utf8_lossy(found.secret()).into_owned());
            }
            Ok(None) => {}
            Err(err) => error = Some(format!("Can't read saved sign-ins: {err}")),
        }
    }
    (secrets, error)
}

/// Saves a server's secret, or removes it when empty. Blocks.
pub fn write_secret(server_id: Uuid, secret: &str) -> Result<(), String> {
    let (store, name) = (Credentials::system(), credential_name(server_id));
    let result = match secret {
        "" => store.delete(&name).map(drop),
        secret => store.write(&name, "ntfy", secret.as_bytes()),
    };
    result.map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_opens_beside_the_tray_icon() {
        let screens = [((0, 0), (3000, 2000), 2.0), ((3000, 0), (1920, 1080), 1.0)];
        // Centred under a menu-bar icon.
        assert_eq!(panel_position([1000, 0, 60, 48], &screens), Some((650, 56)));
        // Kept inside the right edge.
        assert_eq!(panel_position([2940, 0, 60, 48], &screens), Some((3000 - 760 - 16, 56)));
        // Above a taskbar, on the second display at its own scale.
        assert_eq!(
            panel_position([4000, 1040, 24, 40], &screens),
            Some((3822, 1040 - 560 - 8))
        );
        // On no display, as an icon not placed yet: never there.
        assert_eq!(panel_position([4, 2880, 60, 48], &screens[..1]), None);
    }
}
