# fefou-ai-kit

My personal Claude Code skills, and `fak`, a small native CLI to install and keep them up to date.

## Install

Linux and macOS:

```sh
curl -fsSL https://raw.githubusercontent.com/theCat69/fefou-ai-kit/main/install.sh | sh
```

This puts `fak` in `~/.local/bin` (or `$FAK_INSTALL_DIR`). Windows: download `fak-x86_64-pc-windows-msvc.exe` from the [releases](https://github.com/theCat69/fefou-ai-kit/releases).
From source: `cargo install --path crates/cli`.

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
fak self-update                  # latest release, checksum verified (--check: only look)
```

> Work in progress: commands are being implemented milestone by milestone (see [PLAN.md](PLAN.md)).

## Configuration

| Variable | Default | What |
|---|---|---|
| `CLAUDE_CONFIG_DIR` | `~/.claude` | User scope folder (Claude Code reads it too) |
| `FAK_REPO` | `https://github.com/theCat69/fefou-ai-kit.git` | Where skills come from (any URL or path `git clone` accepts) |
| `FAK_CACHE_DIR` | `~/.cache/fefou-ai-kit` | Local clone of the skills repo |
| `FAK_NO_UPDATE_CHECK` | unset | Set to disable the daily "new fak available" hint |
| `GITHUB_TOKEN` | unset | Optional, for GitHub's API rate limit during `self-update` |

The repo is fetched at most every 15 minutes; pass `--refresh` to fetch now.

## Repo layout

| Path | What |
|---|---|
| `skills/<name>/` | A skill: `SKILL.md` (version in `metadata.version`) + `CHANGELOG.md` |
| `evals/<name>/` | `claude plugin eval` scenarios for that skill (never installed) |
| `crates/cli` | The `fak` binary |
| `crates/core` | Shared logic: skills, CHANGELOG, install state |
| `crates/xtask` | Dev-only tool: `cargo xtask validate \| spector \| eval \| new \| bump` |

## Writing skills

```sh
cargo xtask new my-skill            # skills/my-skill/ + evals/my-skill/basic/, full of TODOs
cargo xtask validate                # frontmatter, CHANGELOG, TODOs, version bumps vs origin/main
cargo xtask bump my-skill minor     # new version + CHANGELOG entry to fill in
cargo xtask spector                 # NVIDIA SkillSpector static security scan (needs `skillspector`)
cargo xtask eval my-skill           # `claude plugin eval`: every case with and without the skill
cargo xtask eval my-skill -- --runs 1 --no-publish   # extra args go to `claude plugin eval`
```

Rules `validate` enforces (CI runs it on every push, along with SkillSpector):
- the newest `CHANGELOG.md` entry matches `metadata.version`;
- a skill whose files changed since `origin/main` has a higher version than there;
- no `TODO:` placeholder is left in `SKILL.md` or `CHANGELOG.md`.

Eval cases follow the `claude plugin eval` format: `evals/<skill>/<case>/prompt.md` plus `graders/*.md`.
`xtask eval` assembles a throwaway plugin in `target/xtask-eval/<skill>/`, so evals are never installed with the skill.
Results land in `evals/<skill>/results/` (git-ignored).

Install SkillSpector with `uv tool install --python 3.13 git+https://github.com/NVIDIA/SkillSpector.git`.

## Development

```sh
cargo run -- list        # run fak
cargo xtask --help       # dev tooling
cargo test --workspace
cargo clippy --workspace --all-targets
```

### Releasing fak

1. Bump `version` in the root `Cargo.toml` (`[workspace.package]`) and commit.
2. `git tag vX.Y.Z && git push origin vX.Y.Z`

The Release workflow checks the tag matches the version, builds Linux (static musl, x86_64 and arm64), macOS (arm64 and x86_64) and Windows binaries with their SHA-256, and publishes the GitHub release.
To test the pipeline without publishing, run the workflow by hand from the Actions tab.

Skills are versioned separately: their version lives in their own `SKILL.md`.

Tip: `cargo install bacon` and run `bacon` to re-check on every save.
