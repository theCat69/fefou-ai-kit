# Checking indicators by hand

Use this when the script cannot measure a candidate: no network for Python, a repo outside GitHub,
an ecosystem deps.dev does not cover. Note the source and the date of each value. The API URLs
below answer in JSON without authentication.

## Code repository

| Indicator | GitHub | GitLab (and GitLab instances such as Heptapod) |
|---|---|---|
| Archived, fork, stars, license | `https://api.github.com/repos/OWNER/REPO`: `archived`, `fork`, `stargazers_count`, `license.spdx_id` | `https://gitlab.com/api/v4/projects/OWNER%2FREPO`: `star_count`, `last_activity_at` (the `archived` field may be missing without authentication: check the project page) |
| Last commit on the default branch | `https://api.github.com/repos/OWNER/REPO/commits?per_page=30`: first commit whose author does not end in `[bot]` | the project's "Commits" page |
| Last release | `https://api.github.com/repos/OWNER/REPO/releases/latest` (404 if the project publishes no GitHub release: then see the registry) | the "Releases" or "Tags" page |
| Project health | OpenSSF Scorecard score: `https://api.securityscorecards.dev/projects/github.com/OWNER/REPO` | not available |

**GitHub API quota exhausted** (60 requests per hour per IP address; remaining quota and reset
time, without using any quota: `https://api.github.com/rate_limit`):

- stars, license and open issues through deps.dev, which does not depend on that quota:
  `https://api.deps.dev/v3/projects/github.com%2FOWNER%2FREPO` (`starsCount`, `license`,
  `openIssuesCount`, `scorecard`);
- archiving (the "archived" banner), commits and releases on the web pages
  `https://github.com/OWNER/REPO`, `https://github.com/OWNER/REPO/commits` and
  `https://github.com/OWNER/REPO/releases`.

**Mercurial repo** (Heptapod): the default branch may be frozen, with development on release
branches (`branch/3.x`). Check the last commit of those branches.

## Package registries

| Ecosystem | Version and date | Downloads |
|---|---|---|
| All those in deps.dev (npm, PyPI, Maven, Go, Cargo, NuGet, RubyGems) | `https://api.deps.dev/v3/systems/SYSTEM/packages/NAME`: `isDefault` version, `publishedAt`, `isDeprecated`; readable page `https://deps.dev/SYSTEM/NAME` | not provided |
| npm | same | `https://api.npmjs.org/downloads/point/last-month/NAME` |
| PyPI | `https://pypi.org/pypi/NAME/json`: `info.version`, date of `urls[].upload_time`, `info.project_urls`, `vulnerabilities` | `https://pypistats.org/api/packages/NAME/recent` |
| Maven Central | `https://search.maven.org/solrsearch/select?q=g:GROUP+AND+a:ARTIFACT&wt=json`: `latestVersion`, `timestamp` | not published |

Compatibility: `https://registry.npmjs.org/NAME/latest` (`engines`, `peerDependencies`);
`https://pypi.org/pypi/NAME/json` (`info.requires_python`).

For a name with special characters (npm `@scope/name`, Maven `group:artifact`), encode it in the
URL: `%40scope%2Fname`, `group%3Aartifact`.

## Vulnerabilities

Query OSV for a given version (POST request):

```bash
curl -s -X POST https://api.osv.dev/v1/query \
  -d '{"package":{"name":"com.fasterxml.jackson.core:jackson-databind","ecosystem":"Maven"},"version":"2.9.8"}'
```

The `vulns` field lists the advisories; an answer of `{}` means no known advisory. For Maven, the
name is `group:artifact`.

## No network access at all

Estimate nothing: present the candidates as "not verified", give the user the
`scripts/project_health.py` command to run on their side, and make no firm recommendation.
