use anyhow::Result;
use fak_core::Version;
use serde::Serialize;

use crate::{
    review::FileChanges,
    scope::Scope,
    source::Catalog,
    status::{self, Pending},
    ui::{self, BOLD, CYAN, DIM, GREEN, YELLOW},
};

#[derive(Serialize)]
struct JsonPending<'a> {
    name: &'a str,
    /// The name it is installed under now, when the update renames it.
    #[serde(skip_serializing_if = "Option::is_none")]
    installed_as: Option<&'a str>,
    source: &'a str,
    /// `metadata.version`, or the short git revision of a skill without one.
    installed: String,
    available: String,
    pinned: bool,
    modified: bool,
    changes: Vec<JsonEntry<'a>>,
    /// For a skill from another source: the files that change.
    #[serde(skip_serializing_if = "Option::is_none")]
    files: Option<&'a FileChanges>,
    /// For a source on GitHub without CHANGELOG entries: the commits in between.
    #[serde(skip_serializing_if = "Option::is_none")]
    compare_url: Option<String>,
}

#[derive(Serialize)]
struct JsonEntry<'a> {
    version: &'a Version,
    date: &'a str,
    body: &'a str,
}

pub fn run(scope: &Scope, catalog: &Catalog, json: bool) -> Result<()> {
    let skills = catalog.skills();
    let rows = status::collect(scope, &skills)?;
    let mut pending = Vec::new();
    for row in &rows {
        pending.extend(row.pending()?);
    }

    if json {
        let out: Vec<_> = pending.iter().map(to_json).collect();
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }

    if pending.is_empty() {
        anstream::println!("All skills in {scope} are up to date.");
        return Ok(());
    }
    for p in &pending {
        print_pending(p, &[]);
    }
    anstream::println!(
        "{}",
        ui::paint(DIM, "Run `fak update` to choose what to update.")
    );
    Ok(())
}

/// `fak-alpha 1.0.0 → 1.1.0 (pinned)` followed by the CHANGELOG entries it brings.
/// `places` are the scopes it is about, when a command covers several.
pub fn print_pending(p: &Pending, places: &[String]) {
    let mut notes = Vec::new();
    if p.installed.pinned {
        notes.push("pinned".to_owned());
    }
    if p.modified {
        notes.push("modified locally".to_owned());
    }
    if p.key != p.name() {
        notes.push(format!("installed as {}", p.key));
    }
    let notes = if notes.is_empty() {
        String::new()
    } else {
        ui::paint(YELLOW, format!(" ({})", notes.join(", ")))
    };

    anstream::println!(
        "{} {} → {}{notes}",
        ui::paint(BOLD, p.name()),
        ui::paint(DIM, p.installed.label()),
        ui::paint(CYAN, p.available.label()),
    );
    for place in places {
        anstream::println!("  {}", ui::paint(DIM, format!("in {place}")));
    }
    ui::print_entries(&p.changes, "  ");
    if p.changes.is_empty() {
        match p.files {
            // Without a CHANGELOG, the commits are the only account of what changed.
            Some(_) => print_commits(p),
            None => anstream::println!("  {}", ui::paint(GREEN, "(no CHANGELOG entries)")),
        }
    }
    if let Some(files) = &p.files {
        print_files(files);
    }
    println!();
}

/// `commit 6634aff → 7d8e9f0`, and where to see the difference.
fn print_commits(p: &Pending) {
    let (from, to) = (&p.installed.commit, &p.available.source.commit);
    let short = |c: &str| c.get(..7).unwrap_or(c).to_owned();
    anstream::println!(
        "  commit {} → {}",
        ui::paint(DIM, short(from)),
        ui::paint(CYAN, short(to))
    );
    if let Some(url) = compare_url(p) {
        anstream::println!("  {}", ui::paint(DIM, url));
    }
}

fn compare_url(p: &Pending) -> Option<String> {
    (p.changes.is_empty() && p.files.is_some())
        .then(|| {
            p.available
                .source
                .compare_url(&p.installed.commit, &p.available.source.commit)
        })
        .flatten()
}

/// The files an update from another source changes, scripts pointed out: nobody reviewed them.
fn print_files(files: &FileChanges) {
    let groups = [
        ("added", &files.added),
        ("changed", &files.changed),
        ("removed", &files.removed),
    ];
    for (label, paths) in groups {
        for path in paths {
            let script = if files.scripts.contains(path) {
                ui::paint(YELLOW.bold(), "  script: read it before updating")
            } else {
                String::new()
            };
            anstream::println!("  {label:<8}{path}{script}");
        }
    }
}

fn to_json<'a>(p: &'a Pending<'_, '_>) -> JsonPending<'a> {
    JsonPending {
        name: p.name(),
        installed_as: (p.key != p.name()).then_some(p.key.as_str()),
        source: p.available.source.prefix(),
        installed: p.installed.label(),
        available: p.available.label(),
        pinned: p.installed.pinned,
        modified: p.modified,
        changes: p
            .changes
            .iter()
            .map(|e| JsonEntry {
                version: &e.version,
                date: &e.date,
                body: &e.body,
            })
            .collect(),
        files: p.files.as_ref(),
        compare_url: compare_url(p),
    }
}
