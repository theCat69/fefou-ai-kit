//! `cargo xtask bump <skill> <level>`: new version in SKILL.md + a CHANGELOG entry to fill in.

use std::fs;

use anyhow::{Context, Result, bail, ensure};
use fak_core::{
    Version,
    changelog::Changelog,
    skill::{CHANGELOG_FILE, MANIFEST_FILE, Manifest},
};

use crate::{
    Level,
    util::{select, today},
};

pub fn run(name: &str, level: Level) -> Result<()> {
    let skill = select(Some(name))?.remove(0);
    let old = skill.require_version()?.clone();
    let new = next(&old, level);

    let manifest_path = skill.dir.join(MANIFEST_FILE);
    let manifest = replace_version(&fs::read_to_string(&manifest_path)?, &old, &new)?;
    ensure!(
        Manifest::parse(&manifest)?.version.as_ref() == Some(&new),
        "could not update the version in {MANIFEST_FILE}"
    );

    let changelog_path = skill.dir.join(CHANGELOG_FILE);
    let changelog = add_entry(&fs::read_to_string(&changelog_path)?, &new, &today());
    Changelog::parse(&changelog).context("the new CHANGELOG would be invalid")?;

    // Both checked before writing either.
    fs::write(&manifest_path, manifest)?;
    fs::write(&changelog_path, changelog)?;
    println!("{name} {old} → {new}");
    println!("Now describe the change in skills/{name}/{CHANGELOG_FILE} (replace the TODO).");
    Ok(())
}

fn next(v: &Version, level: Level) -> Version {
    match level {
        Level::Major => Version::new(v.major + 1, 0, 0),
        Level::Minor => Version::new(v.major, v.minor + 1, 0),
        Level::Patch => Version::new(v.major, v.minor, v.patch + 1),
    }
}

/// Rewrites the `version: <old>` line of the frontmatter, keeping indentation and line ending.
/// Works on the text (not by re-serializing the YAML) so comments and key order survive.
fn replace_version(text: &str, old: &Version, new: &Version) -> Result<String> {
    let mut out = String::with_capacity(text.len());
    let mut fences = 0; // `---` lines seen: 1 means inside the frontmatter
    let mut replaced = false;

    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\r', '\n']);
        if content.trim_end() == "---" {
            fences += 1;
        } else if fences == 1 && !replaced {
            let trimmed = content.trim_start();
            if let Some(value) = trimmed.strip_prefix("version:")
                && value.trim().trim_matches(['"', '\'']) == old.to_string()
            {
                let indent = &content[..content.len() - trimmed.len()];
                let eol = &line[content.len()..];
                out.push_str(&format!("{indent}version: {new}{eol}"));
                replaced = true;
                continue;
            }
        }
        out.push_str(line);
    }

    if !replaced {
        bail!("no `version: {old}` line found in the frontmatter");
    }
    Ok(out)
}

/// Inserts a new entry above the newest one.
fn add_entry(text: &str, version: &Version, date: &str) -> String {
    let entry =
        format!("## [{version}] - {date}\n\n### Changed\n- TODO: describe what changed\n\n");
    match text.find("\n## ") {
        Some(pos) => format!("{}{entry}{}", &text[..=pos], &text[pos + 1..]),
        None => format!("{}\n\n{entry}", text.trim_end()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn next_versions() {
        assert_eq!(next(&v("1.2.3"), Level::Patch), v("1.2.4"));
        assert_eq!(next(&v("1.2.3"), Level::Minor), v("1.3.0"));
        assert_eq!(next(&v("1.2.3"), Level::Major), v("2.0.0"));
    }

    #[test]
    fn replaces_only_the_frontmatter_version() {
        let text =
            "---\nname: a\nmetadata:\n  version: 1.0.0 \r\n---\n\nversion: 1.0.0 in the body\n";
        let out = replace_version(text, &v("1.0.0"), &v("1.0.1")).unwrap();
        assert_eq!(
            out,
            "---\nname: a\nmetadata:\n  version: 1.0.1\r\n---\n\nversion: 1.0.0 in the body\n"
        );
        assert!(replace_version(text, &v("9.9.9"), &v("10.0.0")).is_err());
    }

    #[test]
    fn adds_entry_above_the_newest() {
        let text = "# Changelog\n\nIntro.\n\n## [1.0.0] - 2026-01-01\n- First.\n";
        let out = add_entry(text, &v("1.1.0"), "2026-12-20");
        let log = Changelog::parse(&out).unwrap();
        assert_eq!(log.latest().version, v("1.1.0"));
        assert_eq!(log.entries().len(), 2);
        assert!(out.starts_with("# Changelog\n\nIntro.\n\n## [1.1.0] - 2026-12-20\n"));
    }
}
