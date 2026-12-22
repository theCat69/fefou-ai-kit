//! What an update from another source would change on disk, file by file.
//!
//! fefou-ai-kit's skills are reviewed before they reach `main`; other repos' skills are not.
//! A new version could add a script nobody looked at, so `outdated` and `update` list the
//! files that change and point out scripts before anything is replaced.

use std::{fs, path::Path};

use anyhow::Result;
use fak_core::{
    files,
    skill::{self, MANIFEST_FILE},
};
use serde::Serialize;

/// Files that are run rather than read, by extension.
const SCRIPT_EXTENSIONS: &[&str] = &[
    "sh", "bash", "zsh", "fish", "py", "js", "mjs", "cjs", "ts", "mts", "rb", "pl", "php", "ps1",
    "bat", "cmd", "exe",
];

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct FileChanges {
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
    /// The added or changed files that are scripts.
    pub scripts: Vec<String>,
}

/// Compares the installed folder with the new version in the source. The new `SKILL.md` is
/// compared as it will be installed, with `name` set to the installed name.
pub fn compare(installed: &Path, incoming: &Path, name: &str) -> Result<FileChanges> {
    let old = files::file_hashes(installed)?;
    let mut new = files::file_hashes(incoming)?;
    let manifest = incoming.join(MANIFEST_FILE);
    if let Some(renamed) = skill::rewrite_name(&fs::read_to_string(&manifest)?, name) {
        new.insert(
            MANIFEST_FILE.to_owned(),
            files::sha256_hex(renamed.as_bytes()),
        );
    }

    let mut changes = FileChanges::default();
    for (path, hash) in &new {
        match old.get(path) {
            None => changes.added.push(path.clone()),
            Some(old_hash) if old_hash != hash => changes.changed.push(path.clone()),
            // Same content, but it can now be run: as risky as a new script.
            Some(_)
                if is_executable(&incoming.join(path)) && !is_executable(&installed.join(path)) =>
            {
                changes.changed.push(path.clone())
            }
            Some(_) => continue,
        }
        if is_script(&incoming.join(path)) {
            changes.scripts.push(path.clone());
        }
    }
    changes.removed = old.into_keys().filter(|p| !new.contains_key(p)).collect();
    Ok(changes)
}

/// A script by its extension, or on Unix by its executable bit.
fn is_script(path: &Path) -> bool {
    let by_extension = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SCRIPT_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
    by_extension || is_executable(path)
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(_: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_added_changed_and_removed_files_and_flags_scripts() {
        let tmp = tempfile::tempdir().unwrap();
        let (old, new) = (tmp.path().join("old"), tmp.path().join("new"));
        for dir in [&old, &new] {
            fs::create_dir_all(dir.join("scripts")).unwrap();
        }
        fs::write(old.join("SKILL.md"), "---\nname: matt-x\n---\nSame.\n").unwrap();
        fs::write(new.join("SKILL.md"), "---\nname: x\n---\nSame.\n").unwrap();
        fs::write(old.join("guide.md"), "v1").unwrap();
        fs::write(new.join("guide.md"), "v2").unwrap();
        fs::write(old.join("gone.md"), "").unwrap();
        fs::write(new.join("scripts/run.SH"), "echo").unwrap();
        fs::write(new.join("notes.txt"), "").unwrap();

        let changes = compare(&old, &new, "matt-x").unwrap();
        assert_eq!(
            changes,
            FileChanges {
                added: vec!["notes.txt".into(), "scripts/run.SH".into()],
                changed: vec!["guide.md".into()],
                removed: vec!["gone.md".into()],
                scripts: vec!["scripts/run.SH".into()],
            }
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_executable_file_is_a_script() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let tool = tmp.path().join("tool");
        fs::write(&tool, "").unwrap();
        assert!(!is_script(&tool));
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(is_script(&tool));
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_becomes_executable_is_a_changed_script() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let (old, new) = (tmp.path().join("old"), tmp.path().join("new"));
        for dir in [&old, &new] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("SKILL.md"), "---\nname: matt-x\n---\n").unwrap();
            fs::write(dir.join("notes"), "#!/bin/sh\n").unwrap();
        }
        fs::set_permissions(new.join("notes"), fs::Permissions::from_mode(0o755)).unwrap();

        let changes = compare(&old, &new, "matt-x").unwrap();
        assert_eq!(changes.changed, ["notes"]);
        assert_eq!(changes.scripts, ["notes"]);
    }
}
