use anyhow::Result;
use serde::Serialize;

use crate::{
    scope::Scope,
    source::Catalog,
    status::{self, Row, Status},
    ui::{self, BOLD, DIM, GREEN, RED, YELLOW},
};

/// One line of `fak list --json`. Versions are `metadata.version`, or a skill's short git
/// revision when it has none.
#[derive(Serialize)]
struct JsonRow<'a> {
    name: &'a str,
    source: Option<&'a str>,
    installed: Option<String>,
    available: Option<String>,
    status: &'static str,
    modified: bool,
    pinned: bool,
}

pub fn run(scope: &Scope, catalog: &Catalog, json: bool) -> Result<()> {
    let skills = catalog.skills();
    let rows = status::collect(scope, &skills)?;

    if json {
        let out: Vec<_> = rows
            .iter()
            .map(|row| JsonRow {
                name: &row.name,
                source: row.source(),
                installed: row.installed_label(),
                available: row.available_label(),
                status: row.status().label(),
                modified: row.modified,
                pinned: row.installed.as_ref().is_some_and(|i| i.pinned),
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }

    print_table(&rows);
    let commits: Vec<String> = catalog
        .sources
        .iter()
        .map(|s| format!("{} at {}", s.prefix(), &s.commit[..7]))
        .collect();
    anstream::println!(
        "\n{}",
        ui::paint(DIM, format!("{scope} · {}", commits.join(", ")))
    );
    Ok(())
}

fn print_table(rows: &[Row]) {
    let or_dash = |label: Option<String>| label.unwrap_or_else(|| "-".to_owned());
    let lines: Vec<[String; 5]> = rows
        .iter()
        .map(|row| {
            [
                row.name.clone(),
                row.source().unwrap_or("-").to_owned(),
                or_dash(row.installed_label()),
                or_dash(row.available_label()),
                status_text(row),
            ]
        })
        .collect();

    let header = ["SKILL", "SOURCE", "INSTALLED", "AVAILABLE", "STATUS"];
    // Widest cell of each column, header included. The last column is not padded.
    let widths: [usize; 4] = std::array::from_fn(|col| {
        lines
            .iter()
            .map(|l| l[col].len())
            .fold(header[col].len(), usize::max)
    });

    anstream::println!(
        "{}  {}  {}  {}  {}",
        ui::cell(BOLD, header[0], widths[0]),
        ui::cell(BOLD, header[1], widths[1]),
        ui::cell(BOLD, header[2], widths[2]),
        ui::cell(BOLD, header[3], widths[3]),
        ui::paint(BOLD, header[4]),
    );
    for (row, line) in rows.iter().zip(&lines) {
        let style = match (row.status(), row.modified) {
            (Status::Missing | Status::NotInRepo, _) | (_, true) => RED,
            (Status::Outdated, _) => YELLOW,
            (Status::UpToDate, _) => GREEN,
            (Status::NotInstalled, _) => DIM,
        };
        anstream::println!(
            "{}  {}  {}  {}  {}",
            ui::cell(BOLD, &line[0], widths[0]),
            ui::cell(DIM, &line[1], widths[1]),
            ui::cell(Default::default(), &line[2], widths[2]),
            ui::cell(Default::default(), &line[3], widths[3]),
            ui::paint(style, &line[4]),
        );
    }
}

fn status_text(row: &Row) -> String {
    let mut text = row.status().label().to_owned();
    if row.modified {
        text.push_str(", modified locally");
    }
    if row.installed.as_ref().is_some_and(|i| i.pinned) {
        text.push_str(", pinned");
    }
    if let Some(key) = row.key.as_ref().filter(|_| row.renamed()) {
        text.push_str(&format!(", installed as {key}"));
    }
    text
}
