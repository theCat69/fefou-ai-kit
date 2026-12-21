use anyhow::Result;
use fak_core::Version;
use serde::Serialize;

use crate::{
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
        print_pending(p);
    }
    anstream::println!(
        "{}",
        ui::paint(DIM, "Run `fak update` to choose what to update.")
    );
    Ok(())
}

/// `fak-alpha 1.0.0 → 1.1.0 (pinned)` followed by the CHANGELOG entries it brings.
pub fn print_pending(p: &Pending) {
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
    if p.changes.is_empty() {
        anstream::println!("  {}", ui::paint(GREEN, "(no CHANGELOG entries)"));
    }
    ui::print_entries(&p.changes, "  ");
    println!();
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
    }
}
