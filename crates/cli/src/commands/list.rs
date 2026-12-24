use anyhow::{Result, bail};
use serde::Serialize;

use crate::{
    projects,
    scope::{Kind, Scope},
    source::Catalog,
    status::{self, Row, Status},
    ui::{self, BOLD, CYAN, DIM, GREEN, RED, YELLOW},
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

impl<'a> JsonRow<'a> {
    fn new(row: &'a Row) -> Self {
        Self {
            name: &row.name,
            source: row.source(),
            installed: row.installed_label(),
            available: row.available_label(),
            status: row.status().label(),
            modified: row.modified,
            pinned: row.installed.as_ref().is_some_and(|i| i.pinned),
        }
    }
}

/// One line of `fak list all --json`: the same, plus where the skill is.
#[derive(Serialize)]
struct LocatedJsonRow<'a> {
    scope: &'static str,
    /// Root folder of the project; `null` in the user scope.
    root: Option<String>,
    #[serde(flatten)]
    row: JsonRow<'a>,
}

pub fn run(scope: &Scope, catalog: &Catalog, json: bool) -> Result<()> {
    let skills = catalog.skills();
    let rows = status::collect(scope, &skills)?;

    if json {
        let out: Vec<_> = rows.iter().map(JsonRow::new).collect();
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }

    print_table(&rows);
    anstream::println!(
        "\n{}",
        ui::paint(DIM, format!("{scope} · {}", commits(catalog)))
    );
    Ok(())
}

/// `fak list all`: the user scope, then every known project; only the projects when `scope`
/// is a project. Projects show only what they have installed: repeating the whole catalog
/// for each one would bury it.
pub fn run_all(scope: &Scope, catalog: &Catalog, json: bool) -> Result<()> {
    let skills = catalog.skills();
    let mut listed = Vec::new();
    let mut skipped = 0;
    for scope in projects::everywhere(scope)? {
        let mut rows = match status::collect(&scope, &skills) {
            Ok(rows) => rows,
            Err(e) => {
                ui::warn(&format!("skipping {}: {e:#}", scope.place()));
                skipped += 1;
                continue;
            }
        };
        if scope.kind == Kind::Project {
            rows.retain(|row| row.installed.is_some());
        }
        listed.push((scope, rows));
    }

    if json {
        let out: Vec<_> = listed
            .iter()
            .flat_map(|(scope, rows)| rows.iter().map(move |row| located(scope, row)))
            .collect();
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        for (scope, rows) in &listed {
            anstream::println!("{}", ui::paint(CYAN, scope.place()));
            print_table(rows);
            println!();
        }
        if skipped == 0 && !listed.iter().any(|(s, _)| s.kind == Kind::Project) {
            println!("No known project. Run `fak list --project` in a project to add it.\n");
        }
        anstream::println!("{}", ui::paint(DIM, commits(catalog)));
    }
    // The list is incomplete: a script must be able to tell.
    if skipped > 0 {
        bail!("{skipped} folder(s) skipped, see the warnings above");
    }
    Ok(())
}

fn located<'a>(scope: &Scope, row: &'a Row) -> LocatedJsonRow<'a> {
    let (kind, root) = match scope.kind {
        Kind::User => ("user", None),
        Kind::Project => ("project", Some(scope.root().display().to_string())),
    };
    LocatedJsonRow {
        scope: kind,
        root,
        row: JsonRow::new(row),
    }
}

/// The commit each source is at: `fak at 1234567, matt at 89abcde`.
fn commits(catalog: &Catalog) -> String {
    let commits: Vec<String> = catalog
        .sources
        .iter()
        .map(|s| format!("{} at {}", s.prefix(), &s.commit[..7]))
        .collect();
    commits.join(", ")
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
