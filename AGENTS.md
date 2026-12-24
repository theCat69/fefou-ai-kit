# AGENTS.md

Instructions for coding agents working in this repository. `CLAUDE.md` imports this file (`@AGENTS.md`), so Claude Code reads it too.
For what the project is and how users see it, read [README.md](README.md); for the contributor workflow, [CONTRIBUTING.md](CONTRIBUTING.md); for design decisions and their reasons, [ARCHITECTURE.md](ARCHITECTURE.md). Read ARCHITECTURE.md before changing how `fak` stores, updates or replaces files.

## What this repo is

- `skills/<name>/`: Claude Code skills. Each has `SKILL.md` (frontmatter with `metadata.version`) and `CHANGELOG.md`.
- `sources.json`: other git repos `fak` installs skills from (prefix, url, filters). See ARCHITECTURE.md, "Other sources".
- `evals/<name>/`: `claude plugin eval` cases for each skill. Never installed.
- `crates/core`: library shared by `fak` and `xtask`.
- `crates/cli`: `fak`, the CLI that installs and updates skills from this repo's `main` branch.
- `crates/xtask`: dev-only tool for skills, run as `cargo xtask <command>`.

## Commands

| Task | Command |
|---|---|
| Format | `cargo fmt --all` |
| Lint (CI fails on any warning) | `cargo clippy --workspace --all-targets -- -D warnings` |
| Test | `cargo test --workspace` |
| Run fak | `cargo run -- <args>` |
| Check skills | `cargo xtask validate` |
| Test skill scripts (Python) | `uv run --no-project --with "pyyaml>=6" python -B -m unittest discover -s tests/skills` |
| Test skill scripts (Node.js 24) | `node --test 'tests/skills/**/*.test.ts'` |
| Security-scan skills | `cargo xtask spector` (needs `skillspector`; may not be installed) |
| Bump a skill | `cargo xtask bump <skill> patch\|minor\|major` |

Run format, lint, test and `xtask validate` before considering a change done, and the skill script tests when a skill's scripts changed.

## Do not

- **Don't run `cargo xtask eval`** unless the user asks: it runs Claude and costs money.
- **Don't create tags, releases or GitHub workflow runs** unless asked: a `v*` tag publishes a release.
- **Don't run `fak` against the real `~/.claude`** to test. Set `CLAUDE_CONFIG_DIR`, `FAK_CACHE_DIR` and `FAK_DATA_DIR` to temporary folders (under `target/`).
- **Don't add a dependency** without saying so and why. In particular: no tokio or other async runtime, no libgit2 or gix, no openssl, no `aws-lc-rs`. Build time is a project goal.
- **Don't commit or push** unless asked.

## Changing a skill

1. Edit files in `skills/<name>/`.
2. `cargo xtask bump <name> <level>`: patch = same behavior with better wording; minor = new behavior, nothing removed; major = users may need to adapt.
3. Replace the `TODO:` in the new `CHANGELOG.md` entry with a user-facing description of the change.
4. `cargo xtask validate <name>`.

Edits only under `evals/` need no bump. Never edit a released CHANGELOG entry's version or date.

## Changing fak

Add a line under `## [Unreleased]` in the root `CHANGELOG.md` for every change users can notice, written for users.
It becomes the release notes.

## Code conventions

**Errors**
- `core` uses `thiserror`: one error enum per module, wrapped in `fak_core::Error` with the file path.
- Attach paths to I/O errors with the `IoContext` trait: `fs::read(&p).at(&p)?`.
- `cli` and `xtask` use `anyhow` with `.context(...)`. Error messages say what to do next when there is something to do: "use --force to replace it".

**Output**
- Print through `anstream::println!` / `eprintln!` and the helpers in `crates/cli/src/ui.rs`. They drop colors when output isn't a terminal or `NO_COLOR` is set.
- Progress and warnings go to stderr (`ui::progress`, `ui::warn`). Stdout is for results, and must stay valid JSON with `--json`.
- Ask questions (`dialoguer`) only when `ui::interactive()` is true. Otherwise fail with a message naming the flag to pass.

**Files and safety**
- All changes to installed skill folders go through `crates/cli/src/store.rs`: stage in `.claude/fefou-ai-kit/staging/`, then `fs::rename` into place.
- Nothing but real skills may ever be in `skills/`: Claude Code loads every folder there. Backups and temporary copies go in `.claude/fefou-ai-kit/`.
- Never overwrite or delete a folder `fak` didn't install, or a skill the user edited (its hash differs from the state file), without `--force` or an explicit confirmation.
- Save the state file (`State::save`, atomic) right after each skill changes on disk, so they never disagree.
- Copy and hash with `fak_core::files`; skills may not contain symlinks.

**State file format**
- `crates/core/src/state.rs`. New optional fields need `#[serde(default)]`.
- A change older `fak` versions can't read needs a `SCHEMA` bump and a migration.

**Release contract**
- The asset name `fak-<target>[.exe]` plus `.sha256` is shared by `.github/workflows/release.yml`, `crates/cli/src/release.rs`, `install.sh` and `install.ps1`. Change all four together.

**Style**
- Comments explain why, not what.
- Keep functions small and modules focused: one command per file in `crates/cli/src/commands/`.
- Prefer clear, idiomatic Rust over clever Rust, and explain non-obvious language features in a short comment.

## Tests

- Unit tests go next to the code (`#[cfg(test)] mod tests`).
- Anything a user can observe gets an end-to-end test in `crates/cli/tests/cli.rs`. Its `Env` helper builds a throwaway git repo of skills and runs the real `fak` binary with `FAK_REPO`, `FAK_CACHE_DIR`, `FAK_CONFIG_DIR`, `FAK_DATA_DIR` and `CLAUDE_CONFIG_DIR` pointing into a temp folder. `with_other_source` adds a second throwaway repo as source `matt`.
- `crates/cli/tests/self_update.rs` fakes the GitHub API with a local HTTP server (`FAK_GITHUB_API`).
- `tests/install/install.test.ps1` tests `install.ps1`, in CI on Windows only: it changes the user's `PATH`.
- CI runs the Rust tests on Linux, macOS and Windows. Build `file://` URLs in tests with `file_url`.
- Skill scripts are tested in `tests/skills/`, never inside the skill folder (`fak` installs everything there). `-B` keeps Python from writing `__pycache__` into the skill.
- Tests must not touch the network (except localhost), the real home folder, or the real `~/.claude`.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/): `type(scope): description`.

- Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`.
- Scopes: `cli`, `core`, `xtask`, or a skill name.
- One logical change per commit: split mixed changes.
