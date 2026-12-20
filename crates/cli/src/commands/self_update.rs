use std::{io::Write, time::Duration};

use anyhow::{Context, Result, bail};
use fak_core::files;

use crate::{
    release::{self, Release},
    ui::{self, BOLD, CYAN, DIM, GREEN},
};

const TIMEOUT: Duration = Duration::from_secs(120);

/// Replaces the running `fak` with the latest release, after checking its SHA-256.
pub fn run(check_only: bool) -> Result<()> {
    let current = release::current_version();
    ui::progress("Checking the latest release of fak");
    let release = Release::latest(Duration::from_secs(15))?;
    release::remember_latest(&release.version);

    if release.version <= current {
        println!("fak {current} is up to date");
        return Ok(());
    }
    if check_only {
        anstream::println!(
            "fak {} is available (you have {current}): run `fak self-update`",
            ui::paint(CYAN, &release.version)
        );
        return Ok(());
    }

    let name = release::asset_name();
    let binary_url = release.asset_url(&name)?;
    let checksum_url = release.asset_url(&format!("{name}.sha256"))?;

    ui::progress(&format!("Downloading {name} {}", release.version));
    let binary = release::download(binary_url, TIMEOUT)?;
    let checksum = String::from_utf8(release::download(checksum_url, TIMEOUT)?)
        .context("the checksum file is not text")?;

    // `sha256sum` format: `<hex>  <file name>` (`*<file name>` on some systems).
    let expected = checksum.split_whitespace().next().unwrap_or_default();
    let actual = files::sha256_hex(&binary);
    if !expected.eq_ignore_ascii_case(&actual) {
        bail!(
            "checksum mismatch for {name}: expected {expected}, got {actual}; nothing was changed"
        );
    }

    // Write the new binary to a temp file, then swap it in. `self_replace` handles the
    // platform details (on Windows a running .exe cannot simply be overwritten).
    let mut new_binary = tempfile::NamedTempFile::new().context("cannot create a temp file")?;
    new_binary.write_all(&binary)?;
    new_binary.flush()?;
    make_executable(new_binary.path())?;
    self_replace::self_replace(new_binary.path()).context("cannot replace the fak binary")?;

    anstream::println!(
        "{} {} {} → {}",
        ui::paint(GREEN, "updated"),
        ui::paint(BOLD, "fak"),
        ui::paint(DIM, &current),
        ui::paint(CYAN, &release.version)
    );
    Ok(())
}

#[cfg(unix)]
fn make_executable(path: &std::path::Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(not(unix))]
fn make_executable(_path: &std::path::Path) -> Result<()> {
    Ok(())
}
