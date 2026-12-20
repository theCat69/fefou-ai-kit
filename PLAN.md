# fefou-ai-kit: plan

A personal skills kit for Claude Code: one repo with the skills and a native CLI to install, list, update and remove them, plus a dev-only tool to check and evaluate skills.

## 1. Tech choice: Rust

- Learning Rust is part of the goal, and Rust gives a small static binary (~3–8 MB) with no runtime to install.
- Compile time stays under control by keeping dependencies light (see §6). Expect ~1–3 s for `cargo check` and a few seconds for an incremental debug build. Release builds run in CI.
- Rule of thumb: **no async, no tokio, no libgit2.** Use blocking HTTP and the system `git`.

## 2. Repo layout

```
fefou-ai-kit/
├── Cargo.toml              # workspace
├── .cargo/config.toml      # `cargo xtask` alias
├── crates/
│   ├── core/               # lib: skill model, frontmatter, changelog, semver, state file
│   ├── cli/                # bin `fak` (the shipped binary)
│   └── xtask/              # dev-only tool, never released
├── skills/
│   └── <skill-name>/
│       ├── SKILL.md        # frontmatter has the version
│       ├── CHANGELOG.md
│       └── ...             # references, scripts, assets
├── evals/
│   └── <skill-name>/       # plugin-eval scenarios + fake project folders (not installed)
└── .github/workflows/      # ci.yml, release.yml
```

Keeping `evals/` outside `skills/` means the fake project folders never get copied onto users' machines.

## 3. Skill format

`SKILL.md` frontmatter:

```yaml
---
name: my-skill
description: ...
metadata:
  version: 1.2.0
---
```

Putting `version` under `metadata` follows the Agent Skills spec (arbitrary key/values go there), so Claude Code never sees an unknown top-level field. We can move it to the top level if you prefer.

`CHANGELOG.md` uses Keep a Changelog style, one entry per version, newest first:

```markdown
# Changelog

## [1.2.0] - 2026-12-19
### Added
- ...
### Fixed
- ...
```

The dev tool enforces these rules:
- the top CHANGELOG entry matches the frontmatter version
- versions strictly decrease going down the file
- any change under `skills/<name>/` compared to `main` needs a version bump and a new CHANGELOG entry

## 4. The shipped CLI (`fak`)

### How skills are fetched
- The local cache is a shallow clone of the repo in `~/.cache/fefou-ai-kit/repo`, kept fresh with `git fetch --depth 1`.
- It uses the **system `git`**, so private-repo auth (SSH keys, credential helper) works for free and nothing has to compile libgit2 or gix.
- The CLI reads available skills and versions straight from `skills/*/SKILL.md` in the cache. No generated index file needed.

### Commands
| Command | What it does |
|---|---|
| `fak list` | Installed skills plus available ones, with version and status (up to date / outdated / modified locally) |
| `fak info <skill>` | Description, versions, full CHANGELOG |
| `fak install <skill>... [--project]` | Copies to `~/.claude/skills/` (or `./.claude/skills/` with `--project`) |
| `fak uninstall <skill>...` | Removes the skill and its state entry |
| `fak outdated` | Lists outdated skills with the **CHANGELOG entries between the installed and latest version** |
| `fak update [skill...] [--all] [--yes]` | Interactive multi-select, shows the changelog, then updates |
| `fak pin <skill>` / `unpin` | Excludes a skill from `update --all` |
| `fak self-update` | Updates the binary from GitHub Releases |

### Improvements over the work version
1. **Detects local changes.** The state file stores a content hash at install time. If you edited an installed skill, `update` warns you and offers overwrite, skip, or show diff.
2. **Shows what changed.** `outdated` and `update` print only the CHANGELOG entries you don't have yet.
3. **Updates safely.** Each install goes to a temp dir and is then swapped in with a rename. The previous version is kept so `fak rollback <skill>` can restore it.
4. **Hints passively.** At most once a day, any command checks for updates (skill and CLI) and prints a one-line hint. You can turn it off with an env var or config setting.
5. **Supports scripts.** `--json` output on `list` and `outdated`.

### State file
Per scope:
- `~/.claude/fefou-ai-kit.json` (user)
- `.claude/fefou-ai-kit.json` (project)

```json
{ "schema": 1,
  "skills": { "my-skill": { "version": "1.2.0", "commit": "abc123", "hash": "sha256:…",
                            "installed_at": "2026-12-19T10:00:00Z", "pinned": false } } }
```

## 5. Dev tool (`cargo xtask …`, repo-only)

This is the standard Rust "xtask" pattern: a workspace binary started through a cargo alias, never published.

| Command | What it does |
|---|---|
| `cargo xtask new <skill>` | Scaffolds SKILL.md, CHANGELOG.md and `evals/<skill>/` |
| `cargo xtask validate [skill]` | Checks frontmatter and CHANGELOG, and that versions were bumped against `main` |
| `cargo xtask spector [skill]` | Runs skillspector and gathers its results |
| `cargo xtask eval <skill>` | Runs `claude plugin eval` on `evals/<skill>/` scenarios, with and without the skill |
| `cargo xtask bump <skill> <major\|minor\|patch>` | Bumps the version and adds an empty CHANGELOG entry |

`validate` and `spector` run in CI on every PR. `eval` is manual because it costs LLM calls.

## 6. Dependencies (kept lean)

| Need | Crate |
|---|---|
| CLI args | `clap` (derive) |
| JSON / YAML | `serde`, `serde_json`, `serde_yaml_ng` |
| Versions | `semver` |
| HTTP (self-update) | `ureq` (blocking, rustls + ring) |
| Self-update swap | `self-replace` (works on Windows) |
| Hashing | `sha2` |
| Paths | `directories` |
| Prompts / output | `inquire` or `dialoguer`, `owo-colors` |
| Errors | `anyhow` (bin), `thiserror` (core) |
| Tests | `assert_cmd`, `tempfile`, `insta` |

Build tuning:
- linker: stable Rust already uses `rust-lld` on x86_64 Linux (since 1.90), so mold isn't needed
- `[profile.dev] debug = "line-tables-only"`
- `bacon` to re-run check/test on save

## 7. Release and self-update

- **A hand-written GitHub Actions workflow** (`.github/workflows/release.yml`) replaces `dist`: about 100 readable lines and no extra tool. Pushing a `vX.Y.Z` tag that matches Cargo's version builds raw binaries for Linux (static musl, x86_64 and arm64), macOS (arm64 and x86_64) and Windows, each with a `.sha256` file, and publishes the release. Running the workflow by hand is a dry run that builds without publishing.
- **`install.sh`** (Linux/macOS) downloads the binary for the machine, checks its SHA-256 and installs it to `~/.local/bin`. A PowerShell installer is part of M6.
- **`fak self-update`**:
  1. asks the GitHub API for the latest release
  2. downloads `fak-<target>` and its `.sha256` (the target is recorded at build time by `build.rs`; a `cargo install` gnu build updates to the musl one)
  3. checks the SHA-256
  4. swaps the binary with `self-replace`

  `--check` only reports whether a newer version exists.
- **Daily hint**: at most once a day, after a successful command, a one-line note says when a newer fak exists. It only runs when stderr is a terminal and gives up after 1.5 s offline. `FAK_NO_UPDATE_CHECK=1` turns it off.
- HTTPS uses `ureq` with `rustls` + `ring`, not the default `aws-lc-rs`, so builds stay fast and static.
- Two separate version tracks: the CLI uses git tags `vX.Y.Z`, each skill uses its frontmatter version.

## 8. Milestones

1. **M0 Scaffold.** ✅ Workspace, CI (fmt, clippy, test), one example skill.
2. **M1 Core.** ✅ Parse frontmatter and CHANGELOG, compute "entries between versions", read/write the state file. Unit tests.
3. **M2 Basic commands.** ✅ Git cache, `list`, `install`, `uninstall`, `info`.
4. **M3 Updates.** ✅ `outdated`, `update` (interactive, hash check, atomic swap), `pin`, `rollback`.
5. **M4 Dev tool.** ✅ `cargo xtask validate`, `spector`, `eval`, `new`, `bump`, wired into CI.
6. **M5 Release.** ✅ Release workflow, `self-update`, install script, daily update hint.
7. **M6 Cross-platform.** macOS and Windows testing (path and permission edge cases), PowerShell installer.

## 9. Decisions

- Repo is **public**: self-update reads GitHub Releases without a token. (An optional `GITHUB_TOKEN` avoids API rate limits.)
- **Project scope (`--project`) is in v1**, with one state file per scope.
- Binary name: still to choose (working name `fak`).
