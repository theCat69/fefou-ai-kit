//! `CHANGELOG.md` in Keep a Changelog style: one `## [x.y.z] - YYYY-MM-DD` heading per version,
//! newest first. Text before the first heading (title, intro) is ignored.

use std::{fs, path::Path};

use semver::Version;

use crate::{Error, Result, error::IoContext};

/// One version's section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub version: Version,
    /// `YYYY-MM-DD`, as written.
    pub date: String,
    /// The Markdown under the heading, without surrounding blank lines.
    pub body: String,
}

/// A parsed changelog. Always has at least one entry, sorted newest first.
#[derive(Debug, Clone)]
pub struct Changelog {
    entries: Vec<Entry>,
}

#[derive(Debug, thiserror::Error)]
pub enum ChangelogError {
    #[error("line {line}: expected `## [x.y.z] - YYYY-MM-DD`, found {found:?}")]
    BadHeading { line: usize, found: String },
    #[error("line {line}: invalid version {value:?}: {source}")]
    BadVersion {
        line: usize,
        value: String,
        #[source]
        source: semver::Error,
    },
    #[error("line {line}: invalid date {value:?}, expected YYYY-MM-DD")]
    BadDate { line: usize, value: String },
    #[error(
        "line {line}: version {version} must be lower than the entry above it ({previous}); newest goes first"
    )]
    OutOfOrder {
        line: usize,
        version: Version,
        previous: Version,
    },
    #[error("no `## [x.y.z] - YYYY-MM-DD` entry found")]
    Empty,
}

impl Changelog {
    pub fn load(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path).at(path)?;
        Self::parse(&content).map_err(|source| Error::Changelog {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
    }

    pub fn parse(content: &str) -> Result<Self, ChangelogError> {
        let mut entries: Vec<Entry> = Vec::new();
        let mut body: Vec<&str> = Vec::new();
        let mut in_code_block = false;

        for (index, line) in content.lines().enumerate() {
            let line_no = index + 1;
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                in_code_block = !in_code_block;
            }

            // A `## ` line inside a code block is example text, not a heading.
            if !in_code_block && let Some(rest) = line.strip_prefix("## ") {
                close_entry(&mut entries, &mut body);
                let (version, date) = parse_heading(rest, line_no)?;
                if let Some(previous) = entries.last()
                    && version >= previous.version
                {
                    return Err(ChangelogError::OutOfOrder {
                        line: line_no,
                        version,
                        previous: previous.version.clone(),
                    });
                }
                entries.push(Entry {
                    version,
                    date,
                    body: String::new(),
                });
            } else if !entries.is_empty() {
                body.push(line);
            }
        }
        close_entry(&mut entries, &mut body);

        if entries.is_empty() {
            return Err(ChangelogError::Empty);
        }
        Ok(Self { entries })
    }

    /// All entries, newest first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The newest entry.
    pub fn latest(&self) -> &Entry {
        &self.entries[0] // never empty: `parse` rejects that
    }

    pub fn get(&self, version: &Version) -> Option<&Entry> {
        self.entries.iter().find(|e| &e.version == version)
    }

    /// Entries strictly newer than `installed`, newest first: what an update would bring.
    pub fn newer_than(&self, installed: &Version) -> &[Entry] {
        let count = self
            .entries
            .iter()
            .take_while(|e| &e.version > installed)
            .count();
        &self.entries[..count]
    }
}

/// Moves the collected body lines into the last entry.
fn close_entry(entries: &mut [Entry], body: &mut Vec<&str>) {
    if let Some(entry) = entries.last_mut() {
        entry.body = body.join("\n").trim().to_owned();
    }
    body.clear();
}

/// Parses what follows `## `: `[1.2.0] - 2026-12-20`.
fn parse_heading(rest: &str, line: usize) -> Result<(Version, String), ChangelogError> {
    let bad_heading = || ChangelogError::BadHeading {
        line,
        found: format!("## {rest}"),
    };

    let (inside, after) = rest
        .trim()
        .strip_prefix('[')
        .and_then(|r| r.split_once(']'))
        .ok_or_else(bad_heading)?;

    let version = Version::parse(inside.trim()).map_err(|source| ChangelogError::BadVersion {
        line,
        value: inside.to_owned(),
        source,
    })?;

    let date = after
        .trim()
        .strip_prefix('-')
        .ok_or_else(bad_heading)?
        .trim();
    if !is_iso_date(date) {
        return Err(ChangelogError::BadDate {
            line,
            value: date.to_owned(),
        });
    }

    Ok((version, date.to_owned()))
}

/// Shape check only (`dddd-dd-dd`); fak just displays the date.
fn is_iso_date(s: &str) -> bool {
    s.len() == 10
        && s.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Changelog

Intro text, ignored.

## [1.2.0] - 2026-12-20

### Added
- New thing.

```md
## not a heading
```

## [1.1.0] - 2026-11-02
### Fixed
- A bug.

## [1.0.0] - 2026-10-01
- First version.
";

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn parses_entries_newest_first() {
        let log = Changelog::parse(SAMPLE).unwrap();
        let versions: Vec<_> = log
            .entries()
            .iter()
            .map(|e| e.version.to_string())
            .collect();
        assert_eq!(versions, ["1.2.0", "1.1.0", "1.0.0"]);
        assert_eq!(log.latest().date, "2026-12-20");
        assert_eq!(log.get(&v("1.0.0")).unwrap().body, "- First version.");
    }

    #[test]
    fn keeps_code_blocks_in_body() {
        let log = Changelog::parse(SAMPLE).unwrap();
        assert_eq!(
            log.latest().body,
            "### Added\n- New thing.\n\n```md\n## not a heading\n```"
        );
    }

    #[test]
    fn newer_than_returns_what_an_update_brings() {
        let log = Changelog::parse(SAMPLE).unwrap();
        let versions = |installed: &str| -> Vec<String> {
            log.newer_than(&v(installed))
                .iter()
                .map(|e| e.version.to_string())
                .collect()
        };
        assert_eq!(versions("1.0.0"), ["1.2.0", "1.1.0"]);
        assert_eq!(versions("1.1.5"), ["1.2.0"]); // version not in the log
        assert!(versions("1.2.0").is_empty());
        assert!(versions("2.0.0").is_empty());
    }

    #[test]
    fn rejects_out_of_order_and_duplicates() {
        for content in [
            "## [1.0.0] - 2026-01-01\n## [1.1.0] - 2026-02-01\n",
            "## [1.0.0] - 2026-01-01\n## [1.0.0] - 2026-02-01\n",
        ] {
            assert!(matches!(
                Changelog::parse(content),
                Err(ChangelogError::OutOfOrder { line: 2, .. })
            ));
        }
    }

    #[test]
    fn rejects_bad_headings() {
        let err = |content: &str| Changelog::parse(content).unwrap_err();

        assert!(matches!(
            err("## 1.0.0 - 2026-01-01"),
            ChangelogError::BadHeading { line: 1, .. }
        ));
        assert!(matches!(
            err("## [1.0.0]"),
            ChangelogError::BadHeading { .. }
        ));
        assert!(matches!(
            err("## [Unreleased]"),
            ChangelogError::BadVersion { .. }
        ));
        assert!(matches!(
            err("## [1.0.0] - 20-01-2026"),
            ChangelogError::BadDate { .. }
        ));
        assert!(matches!(err("# Changelog\n"), ChangelogError::Empty));
    }

    #[test]
    fn accepts_crlf() {
        let log = Changelog::parse(&SAMPLE.replace('\n', "\r\n")).unwrap();
        assert_eq!(log.entries().len(), 3);
        assert!(!log.latest().body.contains('\r'));
    }
}
