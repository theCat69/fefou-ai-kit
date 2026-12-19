use anyhow::{Result, bail};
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
    /// Scaffold a new skill (SKILL.md, CHANGELOG.md, evals folder).
    New { skill: String },
    /// Check frontmatter, CHANGELOG and version bumps (all skills if none given).
    Validate { skill: Option<String> },
    /// Run skillspector static analysis (all skills if none given).
    Spector { skill: Option<String> },
    /// Run `claude plugin eval` scenarios for a skill, with and without it.
    Eval { skill: String },
    /// Bump a skill's version and add an empty CHANGELOG entry.
    Bump { skill: String, level: Level },
}

#[derive(Clone, Copy, ValueEnum)]
enum Level {
    Major,
    Minor,
    Patch,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let name = match cli.command {
        Command::New { .. } => "new",
        Command::Validate { .. } => "validate",
        Command::Spector { .. } => "spector",
        Command::Eval { .. } => "eval",
        Command::Bump { .. } => "bump",
    };
    bail!("`cargo xtask {name}` is not implemented yet (milestone M4)")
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
