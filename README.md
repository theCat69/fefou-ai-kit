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
- Windows, in PowerShell:
  ```powershell
  irm https://raw.githubusercontent.com/theCat69/fefou-ai-kit/main/install.ps1 | iex
  ```
  This installs `fak` to `%LOCALAPPDATA%\Programs\fak` (or `$env:FAK_INSTALL_DIR`) after checking its SHA-256, and adds that folder to your user `PATH`. Set `$env:FAK_NO_MODIFY_PATH = 1` first to leave your `PATH` alone.

Afterwards, `fak self-update` keeps `fak` itself up to date.

`fak` needs `git` on your `PATH`.

## Quick start

```sh
fak list                          # what is available, what is installed
fak install conventional-commits  # install a skill for all your projects
fak outdated                      # later: what changed upstream
fak update                        # pick what to update
```

Skills land in `~/.claude/skills/`, where Claude Code finds them, under their source's prefix: `conventional-commits` is installed as `fak-conventional-commits` (see [Sources and prefixes](#sources-and-prefixes)). If a session that was already running doesn't see a new skill, start a new one.

## Commands

| Command | What it does |
|---|---|
| `fak list` | All skills, available and installed, with their source and status. |
| `fak list all` | The same, then the skills installed in each of your projects, under the project's root folder. With `--project`, only the projects (see [All your projects](#all-your-projects)). |
| `fak info <skill>` | Description, source, install status and full CHANGELOG. Versions an update would bring are marked `new`. |
| `fak install <skill>...` | Installs skills. Refuses to replace a folder `fak` did not install (`--force` to override). |
| `fak uninstall <skill>...` | Removes skills. Refuses if you edited them (`--force` to override). Never touches folders `fak` did not install. |
| `fak outdated` | Outdated skills, each with the CHANGELOG entries since your installed version. For skills from other repos, the files that change. |
| `fak update` | Shows the changes, then a menu to pick skills to update. |
| `fak update <skill>...` | Updates those skills (even pinned ones), after one confirmation. |
| `fak update --all` | Updates every outdated skill except pinned ones, after one confirmation. |
| `fak update all` | The same menu, for your user folder and every project at once. With `--project`, only the projects. `--yes` updates everything except pinned skills and those you edited (see [All your projects](#all-your-projects)). |
| `fak pin <skill>` / `fak unpin <skill>` | Keeps a skill out of `update --all`, or lets it back in. |
| `fak rollback <skill>` | Swaps a skill with the version its last update replaced. Run it again to undo. |
| `fak self-update` | Replaces `fak` with the latest release, after checking its SHA-256. `--check` only reports. |

Options:

| Option | Applies to | Effect |
|---|---|---|
| `-p`, `--project` | all skill commands | Works on the current project instead of your user folder (see [Scopes](#scopes)). |
| `--json` | `list`, `outdated` | Machine-readable output on stdout. |
| `-r`, `--refresh` | commands that read the sources | Fetches the skill sources now instead of using copies up to 15 minutes old. |
| `-y`, `--yes` | `update` | Never asks. Without skill names, means `--all`. Skills you edited are skipped. |
| `-f`, `--force` | `install`, `uninstall`, `update` | Replaces or removes even when `fak` would normally refuse. |

Commands take a skill's installed name (`fak-conventional-commits`, `matt-grilling`) or, when only one source has it, its plain name (`grilling`).

Progress messages and warnings go to stderr, so stdout stays clean for `--json`.

## How it works

### Where skills come from

`fak` keeps a shallow clone of this repository in its cache folder (`~/.cache/fefou-ai-kit/repo` on Linux) and reads the skills from its `skills/` folder.
Other repositories listed as sources get their own clone, in `sources/<prefix>/repo`.
The clones are refreshed at most every 15 minutes (`--refresh` forces it).
If a refresh fails, for example offline, `fak` warns and uses the copy it has. A source that has never been downloaded and can't be reached is skipped with a warning.

### Sources and prefixes

Besides this repository, `fak` installs skills from the repositories listed in [`sources.json`](sources.json):

| Source | Repository | Follows | Skills |
|---|---|---|---|
| `fak` | this one | `main`, by `metadata.version` | all |
| `matt` | [mattpocock/skills](https://github.com/mattpocock/skills) | `main` | `grilling` |
| `flawless` | [smokeeaasd/flawless-ui-ux](https://github.com/smokeeaasd/flawless-ui-ux) | latest release tag | all (`flawless-ui-ux`) |

Each skill is installed under its source's prefix, so two repositories can't install skills with the same name: `grilling` becomes `matt-grilling`. A skill whose name already starts with the prefix keeps it: `flawless-ui-ux` stays `flawless-ui-ux`. `fak` sets the `name:` in the installed `SKILL.md` to match, because a skill's name must match its folder. The prefix uses a hyphen: skill names may only contain lowercase letters, digits and hyphens.

A skill that tells Claude to use another skill by name (`grill-me` calls `grilling`) is not rewritten, so it may not find that skill under its prefixed name.

Each source has:

| Key | Default | Meaning |
|---|---|---|
| `prefix` | required | 1 to 20 lowercase letters, digits and hyphens. `fak` is reserved for this repository. |
| `url` | required | Anything `git clone` accepts. In your own `sources.json`, a relative path is relative to that file's folder. |
| `track` | `tree` | `tree`: the default branch. `tag`: the highest version tag (`v1.2.3` or `1.2.3`, pre-releases skipped). `frontmatter`: the default branch, compared by `metadata.version`. |
| `path` | `skills` | The folder searched for skills, at any depth. |
| `include` | all skills | Only these skills, by their name in the repository. |
| `exclude` | none | All skills but these. Use `include` or `exclude`, not both. |

With `tree` and `tag`, a skill is outdated when its folder changed: `fak` compares the git tree hash of the folder, so changes elsewhere in the repository don't count. Skills without `metadata.version` show the short hash instead of a version.

To change the list for yourself, write a `sources.json` in the same format in `~/.config/fefou-ai-kit/` (Linux; `$FAK_CONFIG_DIR` if set). A source there with the prefix of a listed one replaces it; `"disabled": true` hides it; any other prefix adds a source:

```json
{
  "sources": [
    { "prefix": "matt", "url": "https://github.com/mattpocock/skills", "include": ["grilling", "tdd"] },
    { "prefix": "flawless", "url": "https://github.com/smokeeaasd/flawless-ui-ux", "disabled": true }
  ]
}
```

**Skills from other repositories are not reviewed here.** Read a skill before installing it, especially its scripts: a skill can tell Claude to run them.

### Scopes

| Scope | Skills go to | State file |
|---|---|---|
| user (default) | `~/.claude/skills/<skill>/` | `~/.claude/fefou-ai-kit.json` |
| project (`--project`) | `<project>/.claude/skills/<skill>/` | `<project>/.claude/fefou-ai-kit.json` |

The project is the nearest folder above the current one that contains `.git`, or the current folder if there is none.
The user folder follows `CLAUDE_CONFIG_DIR` if it is set, like Claude Code does.

### All your projects

`fak list all` and `fak update all` find your projects in `~/.local/share/fefou-ai-kit/projects.json` (Linux) or `%LOCALAPPDATA%\fefou-ai-kit\data\projects.json` (Windows), a list of project root folders. The versions are read from each project's own state file.

- Any skill command with `--project` adds the current project to the list if `fak` installed skills in it. For a project set up with an older `fak`, or cloned with its skills, run `fak list --project` there once.
- A project leaves the list when its last skill is uninstalled, or when `fak list all` finds its folder deleted. If you moved it, run `fak list --project` in the new place.
- A project that may only be out of reach, on a drive that is not mounted or in a git branch without `.claude`, is skipped with a warning and stays in the list. If it is gone for good, remove its line from `projects.json`.
- `fak list all` and `fak update all` go on with the other folders when one can't be read or updated, then exit with an error.

### The state file

`fefou-ai-kit.json` records what `fak` installed in a scope. Example:

```json
{
  "schema": 2,
  "skills": {
    "fak-conventional-commits": {
      "source": "fak",
      "skill": "conventional-commits",
      "version": "0.2.0",
      "revision": "5b1f9c2…",
      "commit": "04f540a…",
      "hash": "sha256:435dce73…",
      "installed_at": "2026-12-20T06:59:52Z",
      "pinned": false,
      "previous": { "version": "0.1.0", "revision": "…", "commit": "b664d4e…", "hash": "sha256:…", "installed_at": "…" }
    }
  }
}
```

- `source` and `skill` are the source's prefix and the skill's name in it. `version` is absent for skills without `metadata.version`.
- `revision` is the git tree hash of the skill folder in its source, and `commit` the source's commit, when it was installed.
- `hash` is a SHA-256 of the installed files. When the files no longer match it, the skill shows as **modified locally**.
- `previous` describes the version kept for `fak rollback`. Its files are in `.claude/fefou-ai-kit/backups/<skill>/`.

`fak` keeps its backups and temporary copies in `.claude/fefou-ai-kit/`, never inside `skills/`: Claude Code would load them as duplicate skills.

A state file written by an older `fak` (schema 1) is read as is. Its skills keep their unprefixed folder until their next `fak update`, which moves them to their prefixed name; `fak list` shows them as `outdated, installed as <old name>`.

### Statuses

| Status | Meaning |
|---|---|
| not installed | Offered by a source, not installed in this scope. |
| up to date | Installed version is the latest. |
| outdated | A newer version is available, or the skill still has its name from before prefixes: see `fak outdated`. |
| missing | Recorded as installed, but its folder was deleted. `fak install <skill>` puts it back. |
| not in repo | Installed, but its source no longer offers it (or the source is no longer listed). |

`modified locally` and `pinned` can be added to any installed status.

### Updates and your edits

`fak update` replaces a skill folder only after:

1. showing the CHANGELOG entries you don't have yet. For a skill from another repository, it also lists the files added, changed and removed, points out scripts, and, without CHANGELOG entries, shows the commits in between with a GitHub compare link;
2. your confirmation (or `--yes`). When a script changes, the default answer is no;
3. for a skill you edited, a second confirmation. With `--yes`, or without a terminal, edited skills are skipped unless you pass `--force`.

The replaced files, edits included, are kept as the backup, so `fak rollback <skill>` brings them back.

### JSON output

`fak list --json` prints one object per skill:

```json
[{ "name": "fak-conventional-commits", "source": "fak", "installed": "0.1.0", "available": "0.2.0",
   "status": "outdated", "modified": false, "pinned": false }]
```

`installed` and `available` are the version, or the short revision of a skill without one, and `null` when they don't apply.
`fak list all --json` adds two fields to each object: `scope` (`user` or `project`) and `root`, the project's root folder (`null` in the user scope).
`fak outdated --json` prints one object per outdated skill, with `name`, `source`, `installed`, `available`, `pinned`, `modified` and `changes`: the CHANGELOG entries (`version`, `date`, `body`) newer than the installed version, newest first.
For a skill from another repository it adds `files` (`added`, `changed`, `removed`, `scripts`), and `compare_url` when the source is on GitHub and there are no CHANGELOG entries. `installed_as` gives the current name of a skill the update will rename.

## Skills in this repo

| Skill | What it does |
|---|---|
| [`angular-migration`](skills/angular-migration/SKILL.md) | Migrates an Angular application one major version at a time, from the official update guide and migration references, after you approve a plan. Its script needs Node.js 18 or later. |
| [`conventional-commits`](skills/conventional-commits/SKILL.md) | Writes git commit messages following the Conventional Commits spec. |
| [`handoff`](skills/handoff/SKILL.md) | Writes a `HANDOFF.md` at the root of the current folder, so a new agent can pick up the work: project context, current work, where it stands, next steps. Runs only when you type `/fak-handoff`. |
| [`pr-review-feedback`](skills/pr-review-feedback/SKILL.md) | Addresses the review feedback on your GitHub pull request: triages the threads, fixes in themed commits after you approve a plan, replies and resolves. Needs the gh CLI or the GitHub MCP server. Runs only when you type `/fak-pr-review-feedback`. |
| [`skill-authoring`](skills/skill-authoring/SKILL.md) | Creates, edits or reviews a skill following Anthropic's best practices, with a static checker. The checker needs Python 3 and PyYAML. |
| [`tool-and-libraries-search`](skills/tool-and-libraries-search/SKILL.md) | Assesses libraries and tools before recommending them, with measured maintenance, adoption, license and security indicators. Its script needs Python 3. |

## Skill format

This is the format of this repository's skills. Skills from other sources only need a `SKILL.md` with `name` and `description`.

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
- `disable-model-invocation: true` (optional): Claude never loads the skill by itself, only you can run it, with `/fak-<name>`. Its description then takes no context.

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
| `FAK_REPO` | `https://github.com/theCat69/fefou-ai-kit.git` | Where `fak` skills, and the list of other sources, come from: any URL or path `git clone` accepts. |
| `FAK_CACHE_DIR` | `~/.cache/fefou-ai-kit` (Linux), `%LOCALAPPDATA%\fefou-ai-kit\cache` (Windows) | Clones of the skill sources, and the daily release check. |
| `FAK_CONFIG_DIR` | `~/.config/fefou-ai-kit` (Linux) | Your own `sources.json`. |
| `FAK_DATA_DIR` | `~/.local/share/fefou-ai-kit` (Linux), `%LOCALAPPDATA%\fefou-ai-kit\data` (Windows) | The list of your projects, for `fak list all` and `fak update all`. |
| `FAK_NO_UPDATE_CHECK` | unset | Set to turn off the once-a-day "new fak available" hint. |
| `GITHUB_TOKEN` | unset | Optional. Raises GitHub's API rate limit for `self-update`. |
| `NO_COLOR` | unset | Set to turn off colors. |

## Repository layout

| Path | What |
|---|---|
| `skills/<name>/` | The skills `fak` installs. |
| `sources.json` | The other repositories `fak` installs skills from. |
| `evals/<name>/` | Quality evaluation cases for each skill. Never installed. |
| `tests/skills/` | Tests for the scripts some skills include. Never installed. |
| `crates/cli/` | The `fak` binary. |
| `crates/core/` | Shared library: skill and CHANGELOG parsing, state file, file copy and hashing. |
| `crates/xtask/` | Dev-only tool for skill authors (`cargo xtask …`). Never released. |
| `.github/workflows/` | CI (`ci.yml`) and releases (`release.yml`). |
| `install.sh`, `install.ps1` | Installers for Linux and macOS, and for Windows. |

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
