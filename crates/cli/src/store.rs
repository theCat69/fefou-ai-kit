//! Moving skill folders in and out of a scope's `skills/` folder.
//!
//! Every change follows the same pattern: prepare in `fefou-ai-kit/staging/`, then `rename`.
//! A rename on one disk is atomic, so `skills/<name>` is always either the old or the new
//! version, never a half-copied folder.

use std::{fs, path::Path};

use anyhow::{Context, Result, bail};
use fak_core::files;

use crate::scope::Scope;

/// What a placement did with the files that were there.
pub struct Placed {
    /// Hash of the newly installed files.
    pub hash: String,
    /// The previous files were moved to the backup folder.
    pub backed_up: bool,
}

/// Copies `src` to `skills/<name>`, replacing what is there.
/// With `keep_backup`, the replaced files go to `backups/<name>` (dropping an older backup);
/// otherwise they are deleted.
pub fn put_in_place(scope: &Scope, name: &str, src: &Path, keep_backup: bool) -> Result<Placed> {
    let target = scope.skill_dir(name);
    let staging = scope.staging_dir();
    let incoming = staging.join(name);
    let outgoing = staging.join(format!("{name}.old"));

    create_dir(&staging)?;
    create_dir(&scope.skills_dir())?;
    // Leftovers of an interrupted run.
    files::remove_if_exists(&incoming)?;
    files::remove_if_exists(&outgoing)?;

    files::copy_dir(src, &incoming)?;

    let backed_up = keep_backup && files::exists(&target);
    if backed_up {
        let backup = scope.backup_dir(name);
        files::remove_if_exists(&backup)?;
        create_dir(backup.parent().expect("backups folder"))?;
        rename(&target, &backup)?;
    } else if files::exists(&target) {
        rename(&target, &outgoing)?;
    }
    rename(&incoming, &target)?;
    files::remove_if_exists(&outgoing)?;

    Ok(Placed {
        hash: files::hash_dir(&target)?,
        backed_up,
    })
}

/// Exchanges `skills/<name>` and `backups/<name>`: running it twice gets back where you started.
pub fn swap_with_backup(scope: &Scope, name: &str) -> Result<()> {
    let target = scope.skill_dir(name);
    let backup = scope.backup_dir(name);
    let parked = scope.staging_dir().join(format!("{name}.swap"));

    if !files::exists(&backup) {
        bail!("the backup files of {name} are gone ({})", backup.display());
    }
    create_dir(&scope.staging_dir())?;
    files::remove_if_exists(&parked)?;

    if files::exists(&target) {
        rename(&target, &parked)?;
        rename(&backup, &target)?;
        rename(&parked, &backup)?;
    } else {
        rename(&backup, &target)?;
    }
    Ok(())
}

/// Deletes `skills/<name>` and its backup.
pub fn remove(scope: &Scope, name: &str) -> Result<()> {
    files::remove_if_exists(&scope.skill_dir(name))?;
    files::remove_if_exists(&scope.backup_dir(name))?;
    Ok(())
}

fn create_dir(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    fs::rename(from, to)
        .with_context(|| format!("cannot move {} to {}", from.display(), to.display()))
}
