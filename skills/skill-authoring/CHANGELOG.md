# Changelog

All notable changes to this skill are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [SemVer](https://semver.org/).

## [2.0.0] - 2026-12-22

### Changed
- The fefou-ai-kit conventions no longer forbid tool-specific frontmatter fields: Claude Code fields such as `disable-model-invocation` are allowed when a skill needs them.

## [1.0.1] - 2026-12-21

### Fixed
- The fefou-ai-kit reference gives a Node.js test command that also works on Node.js 24
  (a glob instead of a folder).

## [1.0.0] - 2026-12-21

### Added
- First version in fefou-ai-kit, in English: creation, editing and review paths following
  Anthropic's skill authoring best practices, writing patterns, a SKILL.md template, the
  conventions of this repo (structure, eval cases, versions, script tests), and
  `scripts/check_skill.py`, a static check of a skill folder (frontmatter, size, references,
  paths, time-sensitive information).
