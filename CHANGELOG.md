# Changelog

All notable changes to `fak` are documented here. Each skill has its own `CHANGELOG.md` in its folder.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [SemVer](https://semver.org/).
When a version is released, its entry becomes the GitHub release notes.

## [Unreleased]

### Added
- `fak list`, `fak info`, `fak install` and `fak uninstall`, for your user folder or, with `--project`, for the current project.
- `fak outdated`: the CHANGELOG entries since your installed version of each skill.
- `fak update`: pick skills in a menu, name them, or update them all with `--all`. Skills you edited are never replaced without asking.
- `fak pin` and `fak unpin`, to keep a skill out of `fak update --all`.
- `fak rollback`: go back to the version an update replaced, and forward again.
- `fak self-update`, with SHA-256 verification, and a once-a-day hint when a new `fak` is available.
- `--json` output for `fak list` and `fak outdated`.
- `install.sh` for Linux and macOS.
