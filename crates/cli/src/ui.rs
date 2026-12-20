//! Terminal output helpers.
//!
//! `anstream::println!` / `eprintln!` drop the color codes when the output is not a terminal
//! or when `NO_COLOR` is set, so the styles below are always safe to use.

use std::io::IsTerminal;

use anstyle::{AnsiColor, Style};
use fak_core::changelog::Entry;

pub const BOLD: Style = Style::new().bold();
pub const DIM: Style = Style::new().dimmed();
pub const GREEN: Style = AnsiColor::Green.on_default();
pub const YELLOW: Style = AnsiColor::Yellow.on_default();
pub const RED: Style = AnsiColor::Red.on_default();
pub const CYAN: Style = AnsiColor::Cyan.on_default();

/// `text` wrapped in `style`, padded to `width` (padding counted on the visible text).
pub fn cell(style: Style, text: &str, width: usize) -> String {
    format!("{style}{text:<width$}{style:#}")
}

pub fn paint(style: Style, text: impl std::fmt::Display) -> String {
    format!("{style}{text}{style:#}")
}

/// A step in progress, on stderr so `--json` output stays clean.
pub fn progress(message: &str) {
    anstream::eprintln!("{}", paint(DIM, message));
}

pub fn warn(message: &str) {
    anstream::eprintln!("{} {message}", paint(YELLOW.bold(), "warning:"));
}

/// Current time as RFC 3339, e.g. `2026-12-20T10:00:00Z`.
pub fn now() -> String {
    humantime::format_rfc3339_seconds(std::time::SystemTime::now()).to_string()
}

/// Whether we can ask questions: both the keyboard and the prompt output are a terminal.
pub fn interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// Prints CHANGELOG entries, newest first, each body indented under its heading.
pub fn print_entries<'a>(entries: impl IntoIterator<Item = &'a Entry>, indent: &str) {
    for entry in entries {
        anstream::println!(
            "{indent}{} {}",
            paint(GREEN.bold(), &entry.version),
            paint(DIM, &entry.date)
        );
        for line in entry.body.lines() {
            println!("{indent}  {line}");
        }
    }
}
