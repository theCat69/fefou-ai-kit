# Changelog

All notable changes to `fak` are documented here. Each skill has its own `CHANGELOG.md` in its folder.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [SemVer](https://semver.org/).
When a version is released, its entry becomes the GitHub release notes.

## [Unreleased]

### Added
- `fak list`, `fak info`, `fak install` and `fak uninstall`, for your user folder or, with `--project`, for the current project.
- `fak list all`: your user skills, then those installed in each of your projects, with their versions and the project's root folder. `fak list all --project` lists only the projects. For a project set up with an earlier `fak`, run `fak list --project` in it once.
- `-p` and `-r`, short for `--project` and `--refresh`.
- `fak outdated`: the CHANGELOG entries since your installed version of each skill.
- `fak update`: pick skills in a menu, name them, or update them all with `--all`. Skills you edited are never replaced without asking.
- `fak update all`: update the skills of your user folder and of all your projects in one go. `fak update all --project` updates only the projects.
- `fak pin` and `fak unpin`, to keep a skill out of `fak update --all`.
- `fak rollback`: go back to the version an update replaced, and forward again.
- `fak self-update`, with SHA-256 verification, and a once-a-day hint when a new `fak` is available.
- `--json` output for `fak list` and `fak outdated`.
- `install.sh` for Linux and macOS, and `install.ps1` for Windows.
- Skills from other git repositories, listed in `sources.json`: to start, `grilling` from mattpocock/skills and `flawless-ui-ux` from smokeeaasd/flawless-ui-ux. Your own `~/.config/fefou-ai-kit/sources.json` can add, replace or disable sources, and keep only the skills you want with `include` or `exclude`.
- Skills are installed under their source's prefix (`fak-conventional-commits`, `matt-grilling`), so two repositories never clash. Commands still accept the plain name when only one source has it. Skills installed before are renamed by their next `fak update`.
- A source can follow its default branch or its latest version tag (`"track": "tag"`). A skill from another repository is outdated only when its own folder changes.
- Before updating a skill from another repository, `fak` lists the files that change, points out scripts (including files that become executable), and shows the commits in between with a GitHub compare link.
