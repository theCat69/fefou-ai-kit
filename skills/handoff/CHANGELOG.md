# Changelog

All notable changes to this skill are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [SemVer](https://semver.org/).

## [0.2.0] - 2026-12-22

### Changed
- Claude no longer starts this skill by itself: type `/fak-handoff` to run it. Its description no longer takes context in your sessions.

## [0.1.0] - 2026-12-22

### Added
- First version: writes a `HANDOFF.md` at the root of the current folder with the project context, the current work, where it stands, decisions, dead ends and next steps. Unverified claims are marked, secrets are left out, and a handoff about other open work is never overwritten.
