//! Moving skill folders in and out of a scope's `skills/` folder.
//!
//! Every change follows the same pattern: prepare in `fefou-ai-kit/staging/`, then `rename`.
//! A rename on one disk is atomic, so `skills/<name>` is always either the old or the new
//! version, never a half-copied folder.

use std::{fs, path::Path};

use anyhow::{Context, Result, bail};
use fak_core::{
    files,
    skill::{self, MANIFEST_FILE},
};

use crate::scope::Scope;

/// What a placement did with the files that were there.
pub struct Placed {
    /// Hash of the newly installed files.
    pub hash: String,
    /// The previous files were moved to the backup folder.
    pub backed_up: bool,
}

/// Copies `src` to `skills/<name>`, replacing what is there, with `name` as the skill's name
/// in its `SKILL.md` (sources' skills are installed under a prefixed name).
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
    set_name(&incoming, name)?;

    let backed_up = keep_backup && files::exists(&target);
    if backed_up {
        let backup = scope.backup_dir(name);
        files::remove_if_exists(&backup)?;
        create_dir(backup.parent().expect("backups folder"))?;
        rename_path(&target, &backup)?;
    } else if files::exists(&target) {
        rename_path(&target, &outgoing)?;
    }
    rename_path(&incoming, &target)?;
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
        rename_path(&target, &parked)?;
        rename_path(&backup, &target)?;
        rename_path(&parked, &backup)?;
    } else {
        rename_path(&backup, &target)?;
    }
    Ok(())
}

/// Moves `skills/<from>` and its backup to `<to>`, for those that exist: a skill installed
/// before prefixes existed gets its prefixed name.
pub fn rename(scope: &Scope, from: &str, to: &str) -> Result<()> {
    let target = scope.skill_dir(to);
    if files::exists(&target) {
        bail!(
            "cannot rename {from} to {to}: {} already exists; move or delete that folder, then run the command again",
            target.display()
        );
    }
    let current = scope.skill_dir(from);
    if files::exists(&current) {
        rename_path(&current, &target)?;
    }
    let backup = scope.backup_dir(from);
    if files::exists(&backup) {
        files::remove_if_exists(&scope.backup_dir(to))?;
        rename_path(&backup, &scope.backup_dir(to))?;
    }
    Ok(())
}

/// Sets the `name:` in `skills/<name>/SKILL.md` to its folder name, if it differs. Backups
/// made before a skill got its prefix still have the old name: rolling back to one needs it.
/// Files the user edited may have no `name:` line or no SKILL.md: they are left as they are.
/// Returns whether the file changed.
pub fn match_name(scope: &Scope, name: &str) -> Result<bool> {
    let path = scope.skill_dir(name).join(MANIFEST_FILE);
    let Ok(content) = fs::read_to_string(&path) else {
        return Ok(false);
    };
    match skill::rewrite_name(&content, name) {
        Some(renamed) if renamed != content => {
            fs::write(&path, renamed)
                .with_context(|| format!("cannot write {}", path.display()))?;
            Ok(true)
        }
        _ => Ok(false),
    }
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

/// Sets the `name:` of the staged copy's `SKILL.md`, which must match its folder name.
fn set_name(dir: &Path, name: &str) -> Result<()> {
    let path = dir.join(MANIFEST_FILE);
    let content =
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    match skill::rewrite_name(&content, name) {
        Some(renamed) if renamed != content => {
            fs::write(&path, renamed).with_context(|| format!("cannot write {}", path.display()))
        }
        Some(_) => Ok(()),
        None => bail!("{} has no `name:` line", path.display()),
    }
}

fn rename_path(from: &Path, to: &Path) -> Result<()> {
    fs::rename(from, to)
        .with_context(|| format!("cannot move {} to {}", from.display(), to.display()))
}
