//! Dev-only tooling for fefou-ai-kit, run with `cargo xtask <command>`. Never released.

mod bump;
mod eval;
mod new;
mod spector;
mod util;
mod validate;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};

/// Dev-only tooling for fefou-ai-kit. Run with `cargo xtask <command>`.
#[derive(Parser)]
#[command(name = "cargo xtask")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Scaffold a new skill (SKILL.md, CHANGELOG.md, a first eval case).
    New { skill: String },
    /// Check skills: frontmatter, CHANGELOG, leftover TODOs, and that changed skills got a
    /// version bump (all skills if none given).
    Validate {
        skill: Option<String>,
        /// Git ref to compare with for version bumps [default: origin/main, skipped if missing].
        #[arg(long)]
        base: Option<String>,
    },
    /// Scan skills with SkillSpector, static checks only by default (all skills if none given).
    /// Extra arguments after `--` go to `skillspector scan`.
    Spector {
        skill: Option<String>,
        /// Also run SkillSpector's LLM review (configure it with SKILLSPECTOR_PROVIDER).
        #[arg(long)]
        llm: bool,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Run a skill's eval cases with `claude plugin eval`, with and without the skill.
    /// Extra arguments after `--` go to `claude plugin eval` (e.g. `-- --runs 1`).
    Eval {
        skill: String,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Bump a skill's version and add a CHANGELOG entry to fill in.
    Bump { skill: String, level: Level },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Level {
    Major,
    Minor,
    Patch,
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::New { skill } => new::run(&skill),
        Command::Validate { skill, base } => validate::run(skill.as_deref(), base.as_deref()),
        Command::Spector { skill, llm, args } => spector::run(skill.as_deref(), llm, &args),
        Command::Eval { skill, args } => eval::run(&skill, &args),
        Command::Bump { skill, level } => bump::run(&skill, level),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
