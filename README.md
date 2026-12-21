# fefou-ai-kit

A collection of [Claude Code](https://docs.claude.com/en/docs/claude-code) skills, and **`fak`**, a small native CLI to install them and keep them up to date.

- **One binary, nothing else to install.** No Node, Python or Rust needed to use it; it only calls the `git` you already have.
- **Versioned skills.** Every skill carries a version and a `CHANGELOG.md`. Before updating, `fak` shows you exactly what changed since the version you have.
- **Safe updates.** Your local edits are detected and never silently overwritten, every update can be rolled back, and an interrupted install never leaves a half-copied skill behind.

> **Status: pre-release.** All commands work, but no binary has been published yet: install from source for now (see below).

## Install

**From source** (needs [Rust](https://rustup.rs)):

```sh
git clone https://github.com/theCat69/fefou-ai-kit.git
cargo install --path fefou-ai-kit/crates/cli
```

**Once a release is published:**

- Linux and macOS:
  ```sh
  curl -fsSL https://raw.githubusercontent.com/theCat69/fefou-ai-kit/main/install.sh | sh
  ```
  This installs `fak` to `~/.local/bin` (or `$FAK_INSTALL_DIR`) after checking its SHA-256.
- Windows: download `fak-x86_64-pc-windows-msvc.exe` from the [releases page](https://github.com/theCat69/fefou-ai-kit/releases) and rename it to `fak.exe`.

Afterwards, `fak self-update` keeps `fak` itself up to date.

`fak` needs `git` on your `PATH`.

## Quick start

```sh
fak list                          # what is available, what is installed
fak install conventional-commits  # install a skill for all your projects
fak outdated                      # later: what changed upstream
fak update                        # pick what to update
```

Skills land in `~/.claude/skills/`, where Claude Code finds them. If a session that was already running doesn't see a new skill, start a new one.

## Commands

| Command | What it does |
|---|---|
| `fak list` | All skills, available and installed, with their status. |
| `fak info <skill>` | Description, install status and full CHANGELOG. Versions an update would bring are marked `new`. |
| `fak install <skill>...` | Installs skills. Refuses to replace a folder `fak` did not install (`--force` to override). |
| `fak uninstall <skill>...` | Removes skills. Refuses if you edited them (`--force` to override). Never touches folders `fak` did not install. |
| `fak outdated` | Outdated skills, each with the CHANGELOG entries since your installed version. |
| `fak update` | Shows the changes, then a menu to pick skills to update. |
| `fak update <skill>...` | Updates those skills (even pinned ones), after one confirmation. |
| `fak update --all` | Updates every outdated skill except pinned ones, after one confirmation. |
| `fak pin <skill>` / `fak unpin <skill>` | Keeps a skill out of `update --all`, or lets it back in. |
| `fak rollback <skill>` | Swaps a skill with the version its last update replaced. Run it again to undo. |
| `fak self-update` | Replaces `fak` with the latest release, after checking its SHA-256. `--check` only reports. |

Options:

| Option | Applies to | Effect |
|---|---|---|
| `--project` | all skill commands | Works on the current project instead of your user folder (see [Scopes](#scopes)). |
| `--json` | `list`, `outdated` | Machine-readable output on stdout. |
| `--refresh` | commands that read the repo | Fetches the skills repo now instead of using a copy up to 15 minutes old. |
| `-y`, `--yes` | `update` | Never asks. Without skill names, means `--all`. Skills you edited are skipped. |
| `-f`, `--force` | `install`, `uninstall`, `update` | Replaces or removes even when `fak` would normally refuse. |

Progress messages and warnings go to stderr, so stdout stays clean for `--json`.

## How it works

### Where skills come from

`fak` keeps a shallow clone of this repository in its cache folder (`~/.cache/fefou-ai-kit/repo` on Linux) and reads the skills from its `skills/` folder.
The clone is refreshed at most every 15 minutes (`--refresh` forces it).
If a refresh fails, for example offline, `fak` warns and uses the copy it has.

### Scopes

| Scope | Skills go to | State file |
|---|---|---|
| user (default) | `~/.claude/skills/<skill>/` | `~/.claude/fefou-ai-kit.json` |
| project (`--project`) | `<project>/.claude/skills/<skill>/` | `<project>/.claude/fefou-ai-kit.json` |

The project is the nearest folder above the current one that contains `.git`, or the current folder if there is none.
The user folder follows `CLAUDE_CONFIG_DIR` if it is set, like Claude Code does.

### The state file

`fefou-ai-kit.json` records what `fak` installed in a scope. Example:

```json
{
  "schema": 1,
  "skills": {
    "conventional-commits": {
      "version": "0.2.0",
      "commit": "04f540a…",
      "hash": "sha256:435dce73…",
      "installed_at": "2026-12-20T06:59:52Z",
      "pinned": false,
      "previous": { "version": "0.1.0", "commit": "b664d4e…", "hash": "sha256:…", "installed_at": "…" }
    }
  }
}
```

- `hash` is a SHA-256 of the installed files. When the files no longer match it, the skill shows as **modified locally**.
- `previous` describes the version kept for `fak rollback`. Its files are in `.claude/fefou-ai-kit/backups/<skill>/`.

`fak` keeps its backups and temporary copies in `.claude/fefou-ai-kit/`, never inside `skills/`: Claude Code would load them as duplicate skills.

### Statuses

| Status | Meaning |
|---|---|
| not installed | Available in the repo, not installed in this scope. |
| up to date | Installed version is the latest. |
| outdated | A newer version is available: see `fak outdated`. |
| missing | Recorded as installed, but its folder was deleted. `fak install <skill>` puts it back. |
| not in repo | Installed, but no longer in the repo. |

`modified locally` and `pinned` can be added to any installed status.

### Updates and your edits

`fak update` replaces a skill folder only after:

1. showing the CHANGELOG entries you don't have yet;
2. your confirmation (or `--yes`);
3. for a skill you edited, a second confirmation. With `--yes`, or without a terminal, edited skills are skipped unless you pass `--force`.

The replaced files, edits included, are kept as the backup, so `fak rollback <skill>` brings them back.

### JSON output

`fak list --json` prints one object per skill:

```json
[{ "name": "conventional-commits", "installed": "0.1.0", "available": "0.2.0",
   "status": "outdated", "modified": false, "pinned": false }]
```

`installed` and `available` are `null` when they don't apply.
`fak outdated --json` prints one object per outdated skill, with `name`, `installed`, `available`, `pinned`, `modified` and `changes`: the CHANGELOG entries (`version`, `date`, `body`) newer than the installed version, newest first.

## Skills in this repo

| Skill | What it does |
|---|---|
| [`angular-migration`](skills/angular-migration/SKILL.md) | Migrates an Angular application one major version at a time, from the official update guide and migration references, after you approve a plan. Its script needs Node.js 18 or later. |
| [`conventional-commits`](skills/conventional-commits/SKILL.md) | Writes git commit messages following the Conventional Commits spec. |
| [`pr-review-feedback`](skills/pr-review-feedback/SKILL.md) | Addresses the review feedback on your GitHub pull request: triages the threads, fixes in themed commits after you approve a plan, replies and resolves. Needs the gh CLI or the GitHub MCP server. |
| [`skill-authoring`](skills/skill-authoring/SKILL.md) | Creates, edits or reviews a skill following Anthropic's best practices, with a static checker. The checker needs Python 3 and PyYAML. |
| [`tool-and-libraries-search`](skills/tool-and-libraries-search/SKILL.md) | Assesses libraries and tools before recommending them, with measured maintenance, adoption, license and security indicators. Its script needs Python 3. |

## Skill format

Each skill is a folder `skills/<name>/` holding a `SKILL.md`, a `CHANGELOG.md`, and any other files the skill needs.

`SKILL.md` starts with YAML frontmatter:

```yaml
---
name: conventional-commits          # must match the folder name
description: Write git commit messages following the Conventional Commits spec. Use when ...
metadata:
  version: 0.1.0                    # semver
---
```

- `name`: 1 to 64 lowercase letters, digits and single hyphens, not at the start or end.
- `description`: what the skill does and when to use it; at most 1024 characters. Claude reads it to decide when to load the skill.
- `metadata.version`: the skill's version. The `metadata` map is the [Agent Skills](https://agentskills.io) place for extra keys, so Claude Code ignores it.

`CHANGELOG.md` follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), newest first, one heading per version:

```markdown
## [0.2.0] - 2026-12-20

### Changed
- ...
```

The newest entry must match `metadata.version`. Skills may only contain regular files and folders: no symlinks.

## Configuration

| Variable | Default | Effect |
|---|---|---|
| `CLAUDE_CONFIG_DIR` | `~/.claude` | User scope folder (Claude Code reads it too). |
| `FAK_REPO` | `https://github.com/theCat69/fefou-ai-kit.git` | Where skills come from: any URL or path `git clone` accepts. |
| `FAK_CACHE_DIR` | `~/.cache/fefou-ai-kit` (Linux) | Clone of the skills repo, and the daily release check. |
| `FAK_NO_UPDATE_CHECK` | unset | Set to turn off the once-a-day "new fak available" hint. |
| `GITHUB_TOKEN` | unset | Optional. Raises GitHub's API rate limit for `self-update`. |
| `NO_COLOR` | unset | Set to turn off colors. |

## Repository layout

| Path | What |
|---|---|
| `skills/<name>/` | The skills `fak` installs. |
| `evals/<name>/` | Quality evaluation cases for each skill. Never installed. |
| `tests/skills/` | Tests for the scripts some skills include. Never installed. |
| `crates/cli/` | The `fak` binary. |
| `crates/core/` | Shared library: skill and CHANGELOG parsing, state file, file copy and hashing. |
| `crates/xtask/` | Dev-only tool for skill authors (`cargo xtask …`). Never released. |
| `.github/workflows/` | CI (`ci.yml`) and releases (`release.yml`). |
| `install.sh` | Installer for Linux and macOS. |

## More documentation

| Document | For |
|---|---|
| [CHANGELOG.md](CHANGELOG.md) | What changed in each `fak` release. |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Setting up the project, writing or changing a skill, working on `fak`. |
| [ARCHITECTURE.md](ARCHITECTURE.md) | How `fak` is built and why. |
| [SECURITY.md](SECURITY.md) | Reporting a vulnerability, privately. |
| [AGENTS.md](AGENTS.md) | Instructions for coding agents working in this repo. |

## License

[MIT](LICENSE)
