//! Copying and hashing skill folders.
//!
//! Skills only hold regular files and folders: symlinks are refused, so a copy never
//! follows a link outside the skill and a hash means the same thing on every machine.

use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

use crate::{Error, Result, error::IoContext};

/// Copies `src` into `dst` (created if needed), recursively. File permissions are kept,
/// so scripts stay executable.
pub fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).at(dst)?;
    for entry in fs::read_dir(src).at(src)? {
        let entry = entry.at(src)?;
        let (from, to) = (entry.path(), dst.join(entry.file_name()));
        // `file_type()` does not follow symlinks, unlike `Path::is_dir()`.
        let kind = entry.file_type().at(&from)?;
        if kind.is_dir() {
            copy_dir(&from, &to)?;
        } else if kind.is_file() {
            fs::copy(&from, &to).at(&from)?;
        } else {
            return Err(Error::Symlink { path: from });
        }
    }
    Ok(())
}

/// A stable hash of a folder's files: `sha256:<hex>`.
///
/// Covers each file's path (relative, `/`-separated) and content, in sorted order,
/// so it does not depend on the OS or on file timestamps. Empty folders are ignored.
pub fn hash_dir(dir: &Path) -> Result<String> {
    let mut files = Vec::new();
    collect_files(dir, dir, &mut files)?;
    files.sort();

    let mut hasher = Sha256::new();
    for (relative, path) in files {
        let content = fs::read(&path).at(&path)?;
        // Lengths make the stream unambiguous: ("ab","c") and ("a","bc") hash differently.
        hasher.update((relative.len() as u64).to_le_bytes());
        hasher.update(relative.as_bytes());
        hasher.update((content.len() as u64).to_le_bytes());
        hasher.update(&content);
    }

    Ok(format!("sha256:{}", hex(&hasher.finalize())))
}

/// Each file's path (relative, `/`-separated) and the SHA-256 of its content, to tell which
/// files an update adds, changes or removes.
pub fn file_hashes(dir: &Path) -> Result<BTreeMap<String, String>> {
    let mut files = Vec::new();
    collect_files(dir, dir, &mut files)?;
    files
        .into_iter()
        .map(|(relative, path)| Ok((relative, sha256_hex(&fs::read(&path).at(&path)?))))
        .collect()
}

/// SHA-256 of some bytes as lowercase hex, the format `sha256sum` prints.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
    for entry in fs::read_dir(dir).at(dir)? {
        let entry = entry.at(dir)?;
        let path = entry.path();
        let kind = entry.file_type().at(&path)?;
        if kind.is_dir() {
            collect_files(root, &path, out)?;
        } else if kind.is_file() {
            let relative = path
                .strip_prefix(root)
                .expect("walked from root")
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            out.push((relative, path));
        } else {
            return Err(Error::Symlink { path });
        }
    }
    Ok(())
}

/// Writes a file atomically, creating its folder if needed: to a temp file next to it, then
/// renamed over it, so a crash never leaves it half-written.
pub fn write_atomic(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).at(parent)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, content).at(&tmp)?;
    fs::rename(&tmp, path).at(path)
}

/// Removes a file, folder or symlink if it exists.
pub fn remove_if_exists(path: &Path) -> Result<()> {
    // `symlink_metadata` looks at the link itself: a dangling symlink still "exists".
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).at(path),
    };
    if meta.is_dir() {
        fs::remove_dir_all(path).at(path)
    } else {
        fs::remove_file(path).at(path)
    }
}

/// Whether something (file, folder or symlink, even dangling) is at `path`.
pub fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(root: &Path) {
        fs::create_dir_all(root.join("scripts")).unwrap();
        fs::write(root.join("SKILL.md"), "skill").unwrap();
        fs::write(root.join("scripts/run.sh"), "echo hi").unwrap();
    }

    #[test]
    fn file_hashes_lists_relative_paths() {
        let tmp = tempfile::tempdir().unwrap();
        sample(tmp.path());
        let hashes = file_hashes(tmp.path()).unwrap();
        let paths: Vec<_> = hashes.keys().map(String::as_str).collect();
        assert_eq!(paths, ["SKILL.md", "scripts/run.sh"]);
        assert_eq!(hashes["SKILL.md"], sha256_hex(b"skill"));
    }

    #[test]
    fn copy_keeps_content_and_hash() {
        let tmp = tempfile::tempdir().unwrap();
        let (src, dst) = (tmp.path().join("src"), tmp.path().join("dst"));
        sample(&src);

        copy_dir(&src, &dst).unwrap();

        assert_eq!(
            fs::read_to_string(dst.join("scripts/run.sh")).unwrap(),
            "echo hi"
        );
        assert_eq!(hash_dir(&src).unwrap(), hash_dir(&dst).unwrap());
    }

    #[test]
    fn sha256_hex_matches_sha256sum() {
        // `printf abc | sha256sum`
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn hash_changes_with_content_and_names() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        sample(dir);
        let original = hash_dir(dir).unwrap();
        assert!(original.starts_with("sha256:") && original.len() == 7 + 64);

        fs::write(dir.join("SKILL.md"), "edited").unwrap();
        let edited = hash_dir(dir).unwrap();
        assert_ne!(edited, original);

        fs::rename(dir.join("SKILL.md"), dir.join("OTHER.md")).unwrap();
        assert_ne!(hash_dir(dir).unwrap(), edited);
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlinks() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        sample(&src);
        std::os::unix::fs::symlink("/etc/passwd", src.join("link")).unwrap();

        assert!(matches!(hash_dir(&src), Err(Error::Symlink { .. })));
        assert!(matches!(
            copy_dir(&src, &tmp.path().join("dst")),
            Err(Error::Symlink { .. })
        ));
    }

    #[test]
    fn remove_if_exists_handles_missing_files_and_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("skill");
        sample(&dir);

        remove_if_exists(&dir).unwrap();
        assert!(!exists(&dir));
        remove_if_exists(&dir).unwrap(); // already gone: fine
    }
}
