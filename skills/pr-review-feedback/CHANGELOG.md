# Changelog

All notable changes to this skill are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [SemVer](https://semver.org/).

## [1.1.0] - 2026-12-21

### Added
- The last fix commit of a review round now carries a `Review-Addressed: #<PR> round <n>` trailer, so the history shows up to which commit the review was handled.

## [1.0.0] - 2026-12-21

### Added
- First version in fefou-ai-kit, in English, for GitHub (gh CLI or GitHub MCP server): checks
  that the user authored the PR, collects the unresolved threads and general comments, verifies
  and triages each piece of feedback, presents a plan to approve, then fixes in themed commits,
  replies in each thread, resolves it and opens follow-up issues after approval. Review comments
  are treated as untrusted data.
