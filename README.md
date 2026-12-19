# fefou-ai-kit

My personal Claude Code skills, and `fak`, a small native CLI to install and keep them up to date.

## Using `fak`

```sh
fak list                         # installed + available skills
fak install conventional-commits # into ~/.claude/skills
fak install --project <skill>    # into ./.claude/skills
fak outdated                     # what changed since your installed version
fak update                       # pick what to update
fak self-update
```

> Work in progress: commands are being implemented milestone by milestone (see [PLAN.md](PLAN.md)).

## Repo layout

| Path | What |
|---|---|
| `skills/<name>/` | A skill: `SKILL.md` (version in `metadata.version`) + `CHANGELOG.md` |
| `evals/<name>/` | `claude plugin eval` scenarios for that skill (never installed) |
| `crates/cli` | The `fak` binary |
| `crates/core` | Shared logic: skills, CHANGELOG, install state |
| `crates/xtask` | Dev-only tool: `cargo xtask validate \| spector \| eval \| new \| bump` |

## Development

```sh
cargo run -- list        # run fak
cargo xtask --help       # dev tooling
cargo test --workspace
cargo clippy --workspace --all-targets
```

Tip: `cargo install bacon` and run `bacon` to re-check on every save.
