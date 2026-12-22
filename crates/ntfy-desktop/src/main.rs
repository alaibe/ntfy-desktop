#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icons;
mod laibe;
mod services;
mod state;
#[cfg(test)]
mod tests;
mod tray;
mod updates;
mod view;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ntfy_core::storage::Storage;
use rune::{App, AppSpec, Key, KeyEvent, PowerEvent, Tx, WindowOptions};
use rune_notify::Identity;

use services::Services;
use state::{Page, Ui};
use updates::Updates;

pub const APP_ID: &str = "cc.laibe.ntfy-desktop";
pub const APP_NAME: &str = "ntfy desktop";
/// The panel's size in points.
pub const PANEL: (f32, f32) = (380.0, 560.0);

fn main() {
    // The updater starts the new version this way to put it in place of the old one, before anything else runs.
    rune_update::apply::run_if_asked(|| Some(data_dir()));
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
        on_key: Some(on_key),
        scenes: state::SCENES,
        fonts: laibe::FONTS,
        families: laibe::FAMILIES,
        ..AppSpec::new(APP_NAME, PANEL, Ui::demo, view::view)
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
    let services = Services::new(handle.clone(), storage, Arc::clone(&tray), updates);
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

fn on_key(s: &mut Ui, event: &KeyEvent, tx: &mut Tx) -> bool {
    match &event.key {
        Key::Command(',') => s.show_settings(),
        Key::Command('q') => tx.quit(),
        Key::Text(text) if text == "n" => s.new_topic(),
        Key::Escape if matches!(s.page, Page::Topic(_) | Page::Server(_)) => s.show_settings(),
        Key::Escape if s.page != Page::Feed => s.page = Page::Feed,
        Key::Escape => tx.close_window(),
        _ => return false,
    }
    true
}
