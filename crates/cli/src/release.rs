//! fak's own releases on GitHub: what the latest version is, and downloading its binary.
//!
//! Each release has, per platform, a raw binary `fak-<target>[.exe]` and its checksum
//! `fak-<target>[.exe].sha256` (built by `.github/workflows/release.yml`).

use std::{env, fs, io::IsTerminal, path::Path, time::Duration};

use anyhow::{Context, Result, bail};
use fak_core::Version;
use serde::Deserialize;

use crate::{
    source,
    ui::{self, DIM},
};

const GITHUB_REPO: &str = "theCat69/fefou-ai-kit";
const GITHUB_API: &str = "https://api.github.com";
/// The version of this binary.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// The platform this binary was built for, recorded by `build.rs`.
const BUILD_TARGET: &str = env!("FAK_TARGET");

/// How often the passive "new version available" check runs.
const HINT_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

pub struct Release {
    pub version: Version,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

impl Release {
    /// Asks the GitHub API for the latest release.
    pub fn latest(timeout: Duration) -> Result<Self> {
        let api = env::var("FAK_GITHUB_API").unwrap_or_else(|_| GITHUB_API.into());
        let url = format!("{api}/repos/{GITHUB_REPO}/releases/latest");

        let mut request = agent(timeout)
            .get(&url)
            .header("Accept", "application/vnd.github+json");
        // Optional: raises GitHub's limit of 60 unauthenticated API calls per hour.
        // Only GitHub gets the token, never a host `FAK_GITHUB_API` points to.
        if api == GITHUB_API
            && let Ok(token) = env::var("GITHUB_TOKEN")
        {
            request = request.header("Authorization", format!("Bearer {token}"));
        }

        let release: ApiRelease = match request.call() {
            Ok(mut response) => response.body_mut().read_json()?,
            Err(ureq::Error::StatusCode(404)) => bail!("no release of fak is published yet"),
            Err(e) => return Err(e).context("cannot reach GitHub"),
        };

        let tag = release.tag_name.trim_start_matches('v');
        let version = Version::parse(tag)
            .with_context(|| format!("unexpected release tag {:?}", release.tag_name))?;
        Ok(Self {
            version,
            assets: release.assets,
        })
    }

    pub fn asset_url(&self, name: &str) -> Result<&str> {
        self.assets
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.browser_download_url.as_str())
            .with_context(|| format!("release {} has no `{name}` file", self.version))
    }
}

/// The release file for this platform, e.g. `fak-x86_64-unknown-linux-musl`.
/// Linux releases are static musl builds, which also replace a `cargo install` (gnu) build.
pub fn asset_name() -> String {
    let target = BUILD_TARGET.replace("-linux-gnu", "-linux-musl");
    let ext = if cfg!(windows) { ".exe" } else { "" };
    format!("fak-{target}{ext}")
}

pub fn current_version() -> Version {
    Version::parse(CURRENT).expect("Cargo versions are semver")
}

pub fn download(url: &str, timeout: Duration) -> Result<Vec<u8>> {
    let mut response = agent(timeout)
        .get(url)
        .call()
        .with_context(|| format!("cannot download {url}"))?;
    Ok(response
        .body_mut()
        .with_config()
        .limit(200 * 1024 * 1024) // ureq's default cap (10 MB) is a bit tight for a binary
        .read_to_vec()?)
}

fn agent(timeout: Duration) -> ureq::Agent {
    // ureq is built without a default TLS backend: use ring. Fails harmlessly if already set.
    // rustls deprecated ring (0.23.48) because it lacks post-quantum key exchange, nudging
    // towards aws-lc-rs, a large C library that slows builds and complicates static Linux
    // binaries. Classic TLS is fine for fetching a checksummed binary from GitHub; switching
    // later is a one-line change here plus the `rustls` features in Cargo.toml.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .user_agent(format!("fak/{CURRENT}"))
        .build()
        .into()
}

/// Once a day at most, tells the user a newer fak exists. Never fails, never slows down
/// scripts: only runs when stderr is a terminal, and gives up quickly when offline.
/// Disable with `FAK_NO_UPDATE_CHECK=1`.
pub fn hint_if_outdated() {
    if env::var_os("FAK_NO_UPDATE_CHECK").is_some() || !std::io::stderr().is_terminal() {
        return;
    }
    let Ok(cache) = source::cache_dir() else {
        return;
    };
    let latest = latest_cached(&cache.join("latest-release"));
    if let Some(latest) = latest.filter(|v| *v > current_version()) {
        anstream::eprintln!(
            "{}",
            ui::paint(
                DIM,
                format!("fak {latest} is available (you have {CURRENT}): run `fak self-update`")
            )
        );
    }
}

/// The latest version, from a cache file refreshed at most every [`HINT_EVERY`].
fn latest_cached(file: &Path) -> Option<Version> {
    let fresh = fs::metadata(file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < HINT_EVERY);
    if !fresh {
        // Written even when the check fails (empty file), so an offline machine
        // doesn't retry on every command.
        let found = Release::latest(Duration::from_millis(1500))
            .ok()
            .map(|r| r.version);
        remember(file, found.as_ref());
        return found;
    }
    Version::parse(fs::read_to_string(file).ok()?.trim()).ok()
}

/// Records the latest known version for the daily hint (also called by `self-update`).
pub fn remember_latest(version: &Version) {
    if let Ok(cache) = source::cache_dir() {
        remember(&cache.join("latest-release"), Some(version));
    }
}

fn remember(file: &Path, version: Option<&Version>) {
    if let Some(parent) = file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(file, version.map(Version::to_string).unwrap_or_default());
}
