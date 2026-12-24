# Architecture

How fefou-ai-kit is built, and why. Read this before changing how `fak` fetches, stores, updates or replaces anything.

## Overview

```
         GitHub: theCat69/fefou-ai-kit
        ┌───────────────────────────────────────────┐
        │ main branch            releases (v*)      │
        │  skills/<name>/         fak-<target>      │
        │  sources.json           fak-<target>.sha256│
        │  evals/<name>/                            │
        └──────┬────────────────────────┬───────────┘
   git clone/fetch │                        │ HTTPS (GitHub API + download)
               ▼                        ▼
 ~/.cache/fefou-ai-kit/repo        fak self-update
 ~/.cache/fefou-ai-kit/sources/<prefix>/repo   ← other repos listed in sources.json
               │
               │ fak install / update / rollback / uninstall
               ▼
 <scope>/.claude/
   ├── skills/<prefix>-<name>/     ← only real skills, read by Claude Code
   ├── fefou-ai-kit.json           ← state: what fak installed, versions, hashes
   └── fefou-ai-kit/
       ├── staging/                ← copies being prepared
       └── backups/<name>/         ← the version the last update replaced
```

Two things travel separately:

- **Skills** are read straight from the `main` branch. Merging a skill change publishes it; there is no skill release step. The same goes for `sources.json`, the list of other repos.
- **`fak` itself** is released as binaries when a `vX.Y.Z` tag is pushed.

## Crates

| Crate | Depends on | Role |
|---|---|---|
| `fak-core` (`crates/core`) | serde, semver, sha2 | Everything both tools need: parsing `SKILL.md` frontmatter and `CHANGELOG.md`, the source list, the state file, the project index, copying and hashing folders. No terminal output, no network, no `git`. |
| `fak` (`crates/cli`) | core, clap, ureq, dialoguer | The shipped binary. `source.rs` (sources and their git caches), `scope.rs` (where to install), `projects.rs` (known projects), `status.rs` (sources vs installed), `review.rs` (files an update changes), `store.rs` (all file moves), `release.rs` (GitHub releases), one file per command in `commands/`. |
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
`git` runs with `core.autocrlf=false` and `core.eol=lf`, so a skill has the same files and hash on every system, and with `GIT_TERMINAL_PROMPT=0` so it can never hang on a password prompt.

### Skill versions live in the frontmatter

For this repo's skills, `metadata.version` in `SKILL.md`, because:

- the version travels with the skill folder;
- `metadata` is the [Agent Skills](https://agentskills.io) place for extra keys, so Claude Code ignores it.

Git tags per skill were rejected: they get out of sync with the files and need a release step per skill.
`CHANGELOG.md` must have a matching top entry; `cargo xtask validate` enforces it, and that a changed skill gets a higher version than on `origin/main`.

### Other sources

`sources.json`, at the root of this repo, lists other git repos to install skills from. A user file in the same format (`~/.config/fefou-ai-kit/sources.json`) replaces, adds or disables sources by prefix.

- **The list lives in the repo, not in the binary,** so changing the favorite sources needs no `fak` release, like a skill change. Since a bad push would reach every user, `fak` ignores a broken repo list with a warning, and `cargo xtask validate` and `cargo test` check it before it is pushed. Unknown keys are refused, so a typo like `includes` can't silently let every skill through.
- **Each source has its own shallow clone,** fetched like this repo's. One unreachable source is skipped with a warning; this repo is required, because it holds the list.
- **Skills are searched at any depth** under the source's `path` (mattpocock/skills groups them in category folders). Filters apply to folder names before anything is loaded, so a broken skill that is filtered out can't hide the others; a broken skill that isn't is skipped with a warning. Symlinked folders are skipped, never followed.

#### Prefixes

Every skill is installed as `<prefix>-<name>`, this repo's too (`fak-…`), so two repos can never install the same folder name.

- **A hyphen, not `:`.** Agent Skills names allow only lowercase letters, digits and single hyphens (`_` and `--` are out too), and `:` is invalid in Windows folder names. Real `prefix:skill` names exist only for Claude Code plugins, a different install model.
- **Prefixes are chosen, not derived** from the owner and repo names: those are long, and truncating them could make two sources collide. They are 1 to 20 characters, unique, and `fak` is reserved.
- **No repeated prefix:** a skill already named `<prefix>-…` keeps its name (`flawless-ui-ux`).
- **The installed `SKILL.md` gets the prefixed `name:`,** since the name must match the folder. `store.rs` rewrites that one line in the staged copy, and the recorded hash covers the rewritten file, so local-edit detection is unchanged. Other mentions of the name are left alone: rewriting free text is too fragile. A skill that calls a sibling skill by name may therefore not find it.
- Users may type the plain name when only one source has it.

#### Telling that a skill changed

Other repos rarely have `metadata.version`, never a CHANGELOG per skill, and a release covers the whole repo, so neither can say whether one skill changed. Two questions are kept apart:

- **Which commit to follow** (`track`): the default branch (`tree`), or the highest semver tag (`tag`). The tag is found with `git ls-remote`, not a host's release API: it works on any host, with private repos and the user's credentials, and without rate limits.
- **Whether the skill changed:** the git tree hash of its folder (`git ls-tree`, one call per source). It changes only when a file of that skill does, costs nothing, and needs nothing from the repo's authors. This repo keeps comparing `metadata.version` (`track: frontmatter`), which also selects the CHANGELOG entries to show.

#### Trust

This repo's skills are reviewed, and scanned by SkillSpector in CI, before they reach `main`. Other repos' skills are not, and an update could add a script nobody read. So for them:

- `install`, `info` and `list` show the source;
- `outdated` and `update` list the files added, changed and removed, point out scripts (by extension, or by executable bit on Unix), and show the commits in between with a GitHub compare link when there is no CHANGELOG;
- `update` already needs a confirmation or `--yes`; when a script changes, the default answer is no.

The installed folder is compared with the new version (with the rewritten `name:` applied), not with the previous upstream copy, which a shallow clone no longer has.

### The state file

One JSON file per scope, `<scope>/.claude/fefou-ai-kit.json`.
Skills are keyed by installed (prefixed) folder name. For each one it records its source and name there, the version if any, the folder's git tree hash (`revision`), the source commit, a hash of the installed files, the install time, the pin, and the backed-up previous version.

- **The hash** (SHA-256 over sorted relative paths and contents, with lengths) detects local edits, independently of timestamps and OS. Both `update` and `uninstall` refuse to overwrite edits without confirmation or `--force`.
- **`schema`** allows evolving the format. Schema 2 added sources; a schema 1 file is migrated on load (its skills come from this repo and keep their unprefixed key until their next update renames folder, backup and key). New optional fields use `#[serde(default)]`; an incompatible change bumps `SCHEMA`. An older `fak` that meets a newer schema refuses and suggests `fak self-update`, rather than rewriting the file and losing data.
- **Atomic saves:** write `fefou-ai-kit.json.tmp`, then rename it over the file.
- It is **saved after each skill**, so the file always matches what is on disk even if a later skill fails.
- It is a `BTreeMap`, so the file stays sorted and diffs stay small (project state files may be committed).

Folders in `skills/` that are not in the state file belong to the user and are never touched without `--force`.

### The project index

`fak list all` and `fak update all` need to know which projects have skills. `projects.json`, in the data folder (`~/.local/share/fefou-ai-kit` on Linux), lists their root folders and nothing else.

- **Only paths, no versions.** Each project's state file stays the single source of truth. It may be committed, so a `git pull` can change it without `fak` running: copied versions would go stale.
- **JSON, not SQLite.** A sorted list of paths needs no queries, and SQLite is a large C build.
- **The data folder, not the cache,** which users may delete at any time. On Windows both are in `%LOCALAPPDATA%\fefou-ai-kit`, in separate `data` and `cache` folders.
- **Changed under a lock** (`projects.json.lock`), so commands running at the same time in several projects don't undo each other. The lock is held only for the change.
- **Updated in one place,** `projects::track`, called by `main` after every `--project` command, even a failed one. It compares the index with the project's state file, so it repairs itself: a project missing from the index comes back with the next such command.
- **Never blocking:** failing to update the index is a warning. Only `list all` and `update all` need it to be readable.
- `list all` and `update all` drop a project when its state is empty or its folder was deleted. They keep one they can't read, or that may only be out of reach: no state file in an existing folder (another git branch), or the folder around it missing or empty (a drive that is not mounted).
- **Each folder once:** scopes are compared by their real path. `~/.claude` may be a symlink into a project, and updating it twice would replace the backup with the new version.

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

- **Raw binaries, not archives:** `self-update` needs no unpacking code (no tar/zip dependencies), and the installers stay short.
- **The C runtime is linked in on Windows** (`crt-static`, in `.cargo/config.toml`), so `fak.exe` starts without the Visual C++ redistributable.
- **Static musl builds on Linux** run on any distribution. A `cargo install` build (glibc) updates itself to the musl one.
- **Hand-written workflow rather than `cargo-dist`:** about 100 lines that can be read and changed, with no extra tool to learn.
- The workflow checks that the tag matches the version in `Cargo.toml` and that `CHANGELOG.md` has an entry for it. That entry becomes the release notes.

The asset names are a contract between `release.yml`, `crates/cli/src/release.rs` (`asset_name`), `install.sh` and `install.ps1`.

`fak self-update`:

1. asks the GitHub API for the latest release;
2. downloads the binary for the target recorded by `build.rs`, and its checksum;
3. checks the SHA-256: on mismatch nothing changes;
4. replaces the running binary with `self-replace`, which handles Windows, where a running `.exe` can't be overwritten.

The once-a-day "new fak available" hint caches the latest version in the cache folder.
It only runs when stderr is a terminal and gives up after 1.5 s, so scripts and offline use are not slowed down.

### Dev tooling: xtask

Skill checks are written in Rust as a workspace member, using the standard [xtask](https://github.com/matklad/cargo-xtask) pattern. That way they reuse `core`'s parsers, so `validate` and `fak` can never disagree on what a valid skill is.

- **`validate`** walks the skill folders itself, rather than with `discover`, so one broken skill doesn't hide the others' problems. It also checks `sources.json`. Version bumps are checked with `git diff` and `git ls-files --others` against `origin/main`.
- **`spector`** runs NVIDIA's SkillSpector with `--no-llm`: deterministic, and no credentials needed in CI.
- **`eval`** wraps `claude plugin eval`. That command evaluates a plugin and expects its cases inside it, in `evals/`. Our eval cases live in `evals/<skill>/`, outside the skill, so `fak` never installs them. `eval` therefore assembles a throwaway plugin in `target/xtask-eval/<skill>/`. `claude plugin eval` runs each case with and without the plugin and reports the difference.

### Testing

- `core` has unit tests next to the code.
- `crates/cli/tests/cli.rs` runs the real `fak` binary end to end against a throwaway git repo. Every path is redirected with environment variables (`FAK_REPO`, `FAK_CACHE_DIR`, `FAK_CONFIG_DIR`, `FAK_DATA_DIR`, `CLAUDE_CONFIG_DIR`), which are also user features. Other sources are more throwaway repos, listed in the test repo's `sources.json` with `file://` URLs.
- `crates/cli/tests/self_update.rs` serves a fake GitHub API from a local HTTP server (`FAK_GITHUB_API`) and lets a copy of `fak` really replace itself.
- A test checks that every skill in the repo is valid, so a plain `cargo test` catches a forgotten CHANGELOG entry.
- The interactive menus are the one part not covered automatically, because they need a terminal.
