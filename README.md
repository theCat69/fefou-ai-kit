# fefou-ai-kit

My personal Claude Code skills, and `fak`, a small native CLI to install and keep them up to date.

## Using `fak`

```sh
fak list                         # installed + available skills, with status
fak info <skill>                 # description, status, full CHANGELOG
fak install conventional-commits # into ~/.claude/skills
fak install --project <skill>    # into <git root>/.claude/skills
fak outdated                     # what changed since your installed version
fak update                       # pick what to update in a menu
fak update --all --yes           # update everything except pinned skills
fak pin <skill>                  # keep a skill out of `update --all`
fak rollback <skill>             # back to the version before the last update (again: undo)
fak uninstall <skill>
fak self-update
```

> Work in progress: commands are being implemented milestone by milestone (see [PLAN.md](PLAN.md)).

## Configuration

| Variable | Default | What |
|---|---|---|
| `CLAUDE_CONFIG_DIR` | `~/.claude` | User scope folder (Claude Code reads it too) |
| `FAK_REPO` | `https://github.com/theCat69/fefou-ai-kit.git` | Where skills come from (any URL or path `git clone` accepts) |
| `FAK_CACHE_DIR` | `~/.cache/fefou-ai-kit` | Local clone of the skills repo |

The repo is fetched at most every 15 minutes; pass `--refresh` to fetch now.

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
