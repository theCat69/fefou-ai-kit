# Sources

Checked on 2026-10-19. The API URLs were called to verify the fields used by the script and by the
manual-check guide.

| Source | Use |
|---|---|
| [GitHub REST API, repositories](https://docs.github.com/en/rest/repos/repos#get-a-repository) | archived, fork, stars, license, default branch |
| [GitHub REST API, commits](https://docs.github.com/en/rest/commits/commits#list-commits) and [releases](https://docs.github.com/en/rest/releases/releases#get-the-latest-release) | last commit by a human, last release |
| [GitHub REST API rate limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) | 60 requests per hour without a token |
| [deps.dev API v3](https://docs.deps.dev/api/v3/) | default version, deprecation, licenses, security advisories, source repo, Scorecard score |
| [OpenSSF Scorecard](https://scorecard.dev/) | meaning of the health score |
| [OSV API](https://google.github.io/osv.dev/api/) | vulnerabilities by version |
| [npm download counts API](https://github.com/npm/registry/blob/main/docs/download-counts.md), [PyPI JSON API](https://docs.pypi.org/api/json/), [pypistats](https://pypistats.org/api/) | downloads and versions |

Thresholds (6 and 12 months without a commit, 12 months without a release, 100 and 1,000 stars) are
this skill's own conventions, not published standards.
