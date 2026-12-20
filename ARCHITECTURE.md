# Architecture

How fefou-ai-kit is built, and why. Read this before changing how `fak` fetches, stores, updates or replaces anything.

## Overview

```
         GitHub: theCat69/fefou-ai-kit
        ┌───────────────────────────────────────────┐
        │ main branch            releases (v*)      │
        │  skills/<name>/         fak-<target>      │
        │  evals/<name>/          fak-<target>.sha256│
        └──────┬────────────────────────┬───────────┘
   git clone/fetch │                        │ HTTPS (GitHub API + download)
               ▼                        ▼
 ~/.cache/fefou-ai-kit/repo        fak self-update
               │
               │ fak install / update / rollback / uninstall
               ▼
 <scope>/.claude/
   ├── skills/<name>/              ← only real skills, read by Claude Code
   ├── fefou-ai-kit.json           ← state: what fak installed, versions, hashes
   └── fefou-ai-kit/
       ├── staging/                ← copies being prepared
       └── backups/<name>/         ← the version the last update replaced
```

Two things travel separately:

- **Skills** are read straight from the `main` branch. Merging a skill change publishes it; there is no skill release step.
- **`fak` itself** is released as binaries when a `vX.Y.Z` tag is pushed.

## Crates

| Crate | Depends on | Role |
|---|---|---|
| `fak-core` (`crates/core`) | serde, semver, sha2 | Everything both tools need: parsing `SKILL.md` frontmatter and `CHANGELOG.md`, the state file, copying and hashing folders. No terminal output, no network, no `git`. |
| `fak` (`crates/cli`) | core, clap, ureq, dialoguer | The shipped binary. `repo.rs` (git cache), `scope.rs` (where to install), `status.rs` (repo vs installed), `store.rs` (all file moves), `release.rs` (GitHub releases), one file per command in `commands/`. |
| `xtask` (`crates/xtask`) | core, clap | Dev-only tool for skill authors, run through the `cargo xtask` alias. Never released. |

`core` returns typed errors (`thiserror`) carrying the file path; the binaries add context with `anyhow`.

## Decisions

### Rust, with a lean dependency set

A native binary means nothing to install besides itself: no Node version manager, no Python. Rust was also chosen as a learning goal.

Rust's weak spot is compile time, which mostly comes from heavy dependencies. So:

- **No async runtime.** Everything is blocking: a CLI does one thing at a time anyway.
- **No git library.** libgit2 is a C build; gix is large.
- **TLS through `rustls` + `ring`.** The default `aws-lc-rs` builds a big C library and complicates static Linux builds. `rustls` deprecated `ring` in 0.23.48 because it lacks post-quantum key exchange. That is accepted: classic TLS is fine for downloading a checksum-verified binary, and switching is a one-line change in `release.rs` plus the feature list in `Cargo.toml`.
- **Colors from `anstream`/`anstyle`**, which `clap` already depends on.

An incremental rebuild takes well under a second.

### The system `git`, through a shallow clone

`fak` runs the `git` command instead of linking a git library:

- no extra compile time;
- private forks work with the user's existing SSH keys and credential helpers;
- the behavior is the familiar one.

The clone is shallow (`--depth 1`): only the latest skills matter.
It is fetched at most every 15 minutes, using the modification time of a `last-fetch` file, so `fak list` stays instant.
A failed fetch falls back to the cached copy with a warning, so `fak` works offline.
`git` runs with `GIT_TERMINAL_PROMPT=0` so it can never hang on a password prompt.

### Skill versions live in the frontmatter

`metadata.version` in `SKILL.md`, because:

- the version travels with the skill folder;
- `metadata` is the [Agent Skills](https://agentskills.io) place for extra keys, so Claude Code ignores it.

Git tags per skill were rejected: they get out of sync with the files and need a release step per skill.
`CHANGELOG.md` must have a matching top entry; `cargo xtask validate` enforces it, and that a changed skill gets a higher version than on `origin/main`.

### The state file

One JSON file per scope, `<scope>/.claude/fefou-ai-kit.json`.
For each installed skill it records the version, the repo commit, a hash of the installed files, the install time, the pin, and the backed-up previous version.

- **The hash** (SHA-256 over sorted relative paths and contents, with lengths) detects local edits, independently of timestamps and OS. Both `update` and `uninstall` refuse to overwrite edits without confirmation or `--force`.
- **`schema`** allows evolving the format. New optional fields use `#[serde(default)]`; an incompatible change bumps `SCHEMA`. An older `fak` that meets a newer schema refuses and suggests `fak self-update`, rather than rewriting the file and losing data.
- **Atomic saves:** write `fefou-ai-kit.json.tmp`, then rename it over the file.
- It is **saved after each skill**, so the file always matches what is on disk even if a later skill fails.
- It is a `BTreeMap`, so the file stays sorted and diffs stay small (project state files may be committed).

Folders in `skills/` that are not in the state file belong to the user and are never touched without `--force`.

### File moves: stage, then rename

`store.rs` is the only code that changes installed skill folders. Every change:

1. copies the new files into `.claude/fefou-ai-kit/staging/<name>`;
2. moves the current folder aside, to the backup or to a staging folder to delete;
3. renames the staged copy to `skills/<name>`.

A rename within a disk is atomic, so `skills/<name>` is always a complete old or new version, never half-copied.
Staging lives inside `.claude/` precisely so it is on the same disk as `skills/`.

**Nothing but real skills is ever in `skills/`.** Claude Code loads every folder there, so a backup or staging copy inside it would show up as a duplicate skill.
That is why the work folder is `.claude/fefou-ai-kit/`, next to it.

Skills may not contain symlinks: copying could follow a link out of the skill, and a hash would mean different things on different machines.

### Backups and rollback

Every update keeps exactly one backup: the files it replaced, local edits included, plus their record (`previous`) in the state file.
`fak rollback` **swaps** the current folder and the backup instead of restoring and deleting.

- Nothing is ever lost: rolling back twice returns to where you started.
- Local edits survive, and still show as "modified locally", because the backup keeps the original install hash.

### Releases: raw binaries and a hand-written workflow

`.github/workflows/release.yml` builds, for each platform, a raw binary `fak-<target>[.exe]` and `fak-<target>[.exe].sha256`.

- **Raw binaries, not archives:** `self-update` needs no unpacking code (no tar/zip dependencies), and `install.sh` stays a few lines.
- **Static musl builds on Linux** run on any distribution. A `cargo install` build (glibc) updates itself to the musl one.
- **Hand-written workflow rather than `cargo-dist`:** about 100 lines that can be read and changed, with no extra tool to learn.
- The workflow checks that the tag matches the version in `Cargo.toml` and that `CHANGELOG.md` has an entry for it. That entry becomes the release notes.

The asset names are a contract between `release.yml`, `crates/cli/src/release.rs` (`asset_name`) and `install.sh`.

`fak self-update`:

1. asks the GitHub API for the latest release;
2. downloads the binary for the target recorded by `build.rs`, and its checksum;
3. checks the SHA-256: on mismatch nothing changes;
4. replaces the running binary with `self-replace`, which handles Windows, where a running `.exe` can't be overwritten.

The once-a-day "new fak available" hint caches the latest version in the cache folder.
It only runs when stderr is a terminal and gives up after 1.5 s, so scripts and offline use are not slowed down.

### Dev tooling: xtask

Skill checks are written in Rust as a workspace member, using the standard [xtask](https://github.com/matklad/cargo-xtask) pattern. That way they reuse `core`'s parsers, so `validate` and `fak` can never disagree on what a valid skill is.

- **`validate`** walks the skill folders itself, rather than with `discover`, so one broken skill doesn't hide the others' problems. Version bumps are checked with `git diff` and `git ls-files --others` against `origin/main`.
- **`spector`** runs NVIDIA's SkillSpector with `--no-llm`: deterministic, and no credentials needed in CI.
- **`eval`** wraps `claude plugin eval`. That command evaluates a plugin and expects its cases inside it, in `evals/`. Our eval cases live in `evals/<skill>/`, outside the skill, so `fak` never installs them. `eval` therefore assembles a throwaway plugin in `target/xtask-eval/<skill>/`. `claude plugin eval` runs each case with and without the plugin and reports the difference.

### Testing

- `core` has unit tests next to the code.
- `crates/cli/tests/cli.rs` runs the real `fak` binary end to end against a throwaway git repo. Every path is redirected with environment variables (`FAK_REPO`, `FAK_CACHE_DIR`, `CLAUDE_CONFIG_DIR`), which are also user features.
- `crates/cli/tests/self_update.rs` serves a fake GitHub API from a local HTTP server (`FAK_GITHUB_API`) and lets a copy of `fak` really replace itself.
- A test checks that every skill in the repo is valid, so a plain `cargo test` catches a forgotten CHANGELOG entry.
- The interactive menus are the one part not covered automatically, because they need a terminal.
