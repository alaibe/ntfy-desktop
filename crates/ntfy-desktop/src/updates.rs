//! Updates from the GitHub releases: a check a minute after launch and then every day, a download in the background,
//! and a restart when the user asks. A deb or rpm opens the new package's download instead.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use rune::{AppHandle, QuitReason, Tx};
use rune_update::apply::{ApplyHostConfig, run_if_asked_with};
use rune_update::config::UpdaterConfig;
use rune_update::engine::UpdateEngine;
use rune_update::feed::StaticJsonFeed;
#[cfg(not(windows))]
use rune_update::hooks::DefaultHooks;
#[cfg(target_os = "linux")]
use rune_update::linux::{LinuxPlatform, LinuxUpdateConfig};
pub use rune_update::machine::View;
use rune_update::platform::Platform;
use rune_update::service::{QuitDecision, QuitRequester, UpdaterService};
use rune_update::store::FileUpdateStore;
use rune_update::transport::UreqTransport;
use rune_update::trust::{MacTeamPolicy, SignatureMode, TrustPolicy};
#[cfg(windows)]
use rune_update::win_install::ProductSpec;
#[cfg(windows)]
use rune_update::windows::{WindowsOptions, WindowsPlatform};

use crate::state::Ui;
use crate::{APP_ID, APP_NAME};

const FEED: &str = "https://github.com/alaibe/ntfy-desktop/releases/latest/download/latest.json";
/// The public half of the key that signs releases. While it is empty the app never checks.
const KEY: &str = include_str!("../update-key.pub");
const SLUG: &str = "ntfy-desktop";
/// As `latest.json` names them.
const ARTIFACT: &str = "desktop";
const CHANNEL: &str = "stable";
const APPLE_TEAM: &str = "8N3Z3WWTK7";

pub struct Updates(UpdaterService);

/// Where updates come from and the key they must be signed with. Debug builds check only a feed they are given.
fn source() -> Option<(String, [u8; 32])> {
    let (feed, key) = if cfg!(debug_assertions) {
        let var = |name| std::env::var(name).ok();
        (var("NTFY_DESKTOP_UPDATE_FEED")?, var("NTFY_DESKTOP_UPDATE_KEY")?)
    } else if !crate::is_released() {
        return None;
    } else {
        (FEED.to_owned(), KEY.to_owned())
    };
    let key = base64::engine::general_purpose::STANDARD.decode(key.trim()).ok()?;
    Some((feed, key.try_into().ok()?))
}

impl Updates {
    /// None in a build that doesn't update itself.
    pub fn start(handle: &AppHandle<Ui>, data_dir: &Path) -> Option<Self> {
        let (feed, key) = source()?;
        let mut config = base_config();
        config.initial_delay = Duration::from_secs(if cfg!(debug_assertions) { 1 } else { 60 });
        config.check_interval = Duration::from_hours(24);
        // Otherwise it runs the new app once beforehand with `--stage-warm`, which would open a second copy.
        config.prewarm = false;
        config.updates_dir = Some(data_dir.join("updates"));
        config.trust = TrustPolicy {
            ed25519_public_keys: vec![key],
            signature_mode: SignatureMode::Required,
            enforce_monotonic_sequence: true,
            mac_team: MacTeamPolicy::TeamId(APPLE_TEAM.to_owned()),
            ..TrustPolicy::default()
        };
        let for_platform = config.clone();
        let store_path = data_dir.join("updates/store.json");
        let poll = handle.clone();
        Some(Self(UpdaterService::start(
            &config,
            Box::new(move || platform(&for_platform, &feed, store_path)),
            None,
            None,
            Some(quit_requester(handle.clone())),
            Some(Arc::new(move || poll.update(|s: &mut Ui, tx| s.poll_updates(tx)))),
        )))
    }

    pub fn check(&mut self) {
        let ticket = self.0.check();
        // The state says how it went; nobody waits for the answer.
        self.0.forget(ticket);
    }

    /// Restarts into the downloaded version, or opens its download page when the app can't replace itself.
    pub fn install(&mut self) {
        self.0.install();
    }

    /// Takes in what the updater did, and quits when the new version waits for this one to end.
    pub fn poll(&mut self, tx: &mut Tx) -> View {
        self.0.poll();
        if self.0.take_handoff_quit() {
            tx.quit();
        }
        self.0.snapshot().state.clone()
    }
}

fn base_config() -> UpdaterConfig {
    let mut config = UpdaterConfig::new(APP_NAME, env!("CARGO_PKG_VERSION"));
    config.app_slug = SLUG.to_owned();
    config.bundle_id = APP_ID.to_owned();
    config
}

fn quit_requester(handle: AppHandle<Ui>) -> QuitRequester {
    Arc::new(move |_, reply| {
        let reply = Mutex::new(Some(reply));
        let poll = handle.clone();
        handle.request_quit_then(QuitReason::Update, move |approved| {
            let reply = reply.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(reply) = reply {
                reply(if approved {
                    QuitDecision::Approved
                } else {
                    QuitDecision::Cancelled
                });
            }
            poll.update(|s: &mut Ui, tx| s.poll_updates(tx));
        });
    })
}

/// The updater runs the new version this way to put it in place of the old one, and Windows' setup and uninstaller are
/// the app too. Neither returns.
pub fn apply_if_asked() {
    let host = ApplyHostConfig::new(|| Some(crate::data_dir()));
    #[cfg(target_os = "linux")]
    let host = host.with_linux(|| linux_config(&base_config()));
    #[cfg(windows)]
    let host = host.with_windows(|| rune_update::windows::supervisor::SupervisorConfig {
        product: Some(product()),
        ..Default::default()
    });
    run_if_asked_with(host);
}

fn engine(config: &UpdaterConfig, feed: &str, store: PathBuf) -> Arc<UpdateEngine> {
    let feed = StaticJsonFeed::new(feed).with_expected_identity(SLUG, ARTIFACT, CHANNEL);
    Arc::new(UpdateEngine::new(
        config.clone(),
        Arc::new(feed),
        Arc::new(UreqTransport::new()),
        Arc::new(FileUpdateStore::new(store)),
    ))
}

#[cfg(target_os = "macos")]
fn platform(config: &UpdaterConfig, feed: &str, store: PathBuf) -> Option<Arc<dyn Platform>> {
    use rune_update::macos::{MacPlatform, MacUpdateConfig};

    let mac = MacUpdateConfig {
        // Releases are signed by the team above, but not always notarized (see release.yml).
        require_gatekeeper: Some(false),
        ..MacUpdateConfig::default()
    };
    let exe = std::env::current_exe().ok()?;
    let engine = engine(config, feed, store);
    let platform = MacPlatform::with_engine(&exe, config.clone(), mac, engine, Arc::new(DefaultHooks))?;
    Some(Arc::new(platform))
}

#[cfg(target_os = "linux")]
fn linux_config(config: &UpdaterConfig) -> LinuxUpdateConfig {
    LinuxUpdateConfig::from_updater(config).with_url_scheme("ntfy")
}

#[cfg(target_os = "linux")]
fn platform(config: &UpdaterConfig, feed: &str, store: PathBuf) -> Option<Arc<dyn Platform>> {
    let exe = std::env::current_exe().ok()?;
    let engine = engine(config, feed, store);
    let platform = LinuxPlatform::with_engine(&exe, linux_config(config), engine, Arc::new(DefaultHooks))?;
    Some(Arc::new(platform))
}

/// What setup installs; it takes the name, version and link scheme from `rune bundle`.
#[cfg(windows)]
fn product() -> ProductSpec {
    ProductSpec::new(APP_NAME, APP_ID, "ntfy-desktop.exe", env!("CARGO_PKG_VERSION"))
        .with_app_artifact(SLUG, ARTIFACT)
        .with_scheme("ntfy")
        .with_publisher("Anthony Laibe")
        .with_homepage("https://ntfy-desktop.laibe.cc")
}

#[cfg(windows)]
fn platform(config: &UpdaterConfig, feed: &str, store: PathBuf) -> Option<Arc<dyn Platform>> {
    let exe = std::env::current_exe().ok()?;
    let options = WindowsOptions {
        product: Some(product()),
        ..WindowsOptions::default()
    };
    let platform = WindowsPlatform::with_engine(&exe, engine(config, feed, store), None, options)?;
    Some(platform)
}
