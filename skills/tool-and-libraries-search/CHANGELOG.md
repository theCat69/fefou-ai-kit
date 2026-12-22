# Changelog

All notable changes to this skill are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [SemVer](https://semver.org/).

## [1.0.1] - 2026-12-22

### Changed
- Shorter description, so the skill takes less context in every session. It covers the same requests.

## [1.0.0] - 2026-12-21

### Added
- First version in fefou-ai-kit, in English: assessment workflow for the libraries and tools found
  while searching, threshold grid (maintenance, adoption, license, security advisories), answer
  format, manual-check guide, path for auditing a dependency already in use, and
  `scripts/project_health.py`, which collects the indicators from GitHub and deps.dev (falling back
  on deps.dev when the GitHub quota is exhausted).
