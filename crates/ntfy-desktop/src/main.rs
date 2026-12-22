#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod components;
mod error_reports;
mod feedback;
mod icons;
mod services;
mod state;
#[cfg(test)]
mod tests;
mod theme;
mod tray;
mod updates;
mod usage;
mod views;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ntfy_core::storage::Storage;
use rune::{App, AppSpec, PowerEvent, WindowOptions};
use rune_notify::Identity;

use error_reports::ErrorReports;
use services::Services;
use state::Ui;
use updates::Updates;
use usage::Usage;

pub const APP_ID: &str = "cc.laibe.ntfy-desktop";
pub const APP_NAME: &str = "ntfy desktop";
/// The panel's size in points.
pub const PANEL: (f32, f32) = (380.0, 560.0);

fn main() {
    // The updater asks a new version for this line before it trusts it.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("ntfy-desktop {} (stable)", env!("CARGO_PKG_VERSION"));
        return;
    }
    updates::apply_if_asked();
    let headless = rune::is_headless();
    rune::set_app_id(APP_ID);
    rune::url_schemes(["ntfy"]);
    if !headless {
        if !rune::single_instance(APP_ID) {
            return;
        }
        if let Err(err) = rune_notify::register(&Identity::new(APP_ID, APP_NAME).icon_name(APP_ID)) {
            eprintln!("ntfy-desktop: notifications unavailable: {err}");
        }
    }

    let mut app = App::new(AppSpec::<Ui> {
        on_key: Some(commands::on_key),
        scenes: state::SCENES,
        fonts: theme::FONTS,
        families: theme::FAMILIES,
        ..AppSpec::new(APP_NAME, PANEL, Ui::demo, views::view)
    })
    .window_options(
        WindowOptions::default()
            .borderless(true)
            .transparent(true)
            .resizable(false)
            // Pinned: Rune's own minimum is wider, and a window opened again would grow by a point each time.
            .min_size(PANEL)
            .max_size(PANEL)
            // It takes typing without making the app the active one, as menus do.
            .macos(|m| m.nonactivating_panel(true)),
    )
    .keep_running()
    .accessory()
    .release_gpu_when_closed();

    if headless {
        app.run();
        return;
    }

    let storage = match Storage::new(data_dir()) {
        Ok(storage) => storage,
        Err(err) => {
            eprintln!("ntfy-desktop: can't use {}: {err}", data_dir().display());
            std::process::exit(1);
        }
    };
    let usage = Usage::start(&data_dir());
    let error_reports = ErrorReports::start(&data_dir());
    let config = storage.load_config();
    let history = storage.load_history();
    // It lives in the menu bar: `start` opens the panel only when there is nothing to listen to yet.
    app = app.windowless();

    let handle = app.handle();
    let clicks = handle.clone();
    // Before `run`, so a click that launched the app isn't missed on macOS.
    rune_notify::on_click(move |click| {
        clicks.update(move |s: &mut Ui, tx| {
            s.notification_clicked(&click.id, click.action(), click.activation_token(), tx);
        });
    });

    let tray = Arc::new(Mutex::new(None));
    let updates = Updates::start(&handle, &data_dir());
    let services = Services::new(
        handle.clone(),
        storage,
        Arc::clone(&tray),
        updates,
        usage,
        error_reports,
    );
    // `on_ready` waits for a first window, which a quiet start doesn't open, so begin from the event loop instead.
    handle.update(|s: &mut Ui, _| s.start());

    app.init(move || Ui::new(config, history, Some(services)))
        .on_open_url(|s: &mut Ui, url, _| s.open_link(url))
        .on_focus(|s: &mut Ui, focused, _| s.focus_changed(focused))
        // Opened again from Finder or Spotlight while running.
        .on_reopen(|s: &mut Ui, _, _| {
            s.open_panel(None);
            true
        })
        .on_power(|s: &mut Ui, event, _| {
            if matches!(event, PowerEvent::DidWake { .. }) {
                s.reconnect();
            }
        })
        .on_quit(|s: &mut Ui, _| s.save_now())
        .run();
    drop(tray.lock().unwrap_or_else(|e| e.into_inner()).take());
}

/// Only a release on its real profile updates itself, counts its use or reports its errors.
fn is_released() -> bool {
    !cfg!(debug_assertions) && std::env::var_os("NTFY_DESKTOP_DATA").is_none()
}

/// `NTFY_DESKTOP_DATA` runs a second profile, for development.
fn data_dir() -> PathBuf {
    std::env::var_os("NTFY_DESKTOP_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let id = if cfg!(target_os = "linux") {
                "ntfy-desktop"
            } else {
                APP_ID
            };
            rune::dirs::AppDirs::new(id).map_or_else(|| PathBuf::from("."), |dirs| dirs.data().to_owned())
        })
}
