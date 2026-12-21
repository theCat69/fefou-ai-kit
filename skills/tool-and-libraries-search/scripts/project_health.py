#!/usr/bin/env python3
"""Collects health indicators of open source projects (GitHub and deps.dev).

For each target: status (archived, deprecated, fork), stars, date of the last commit on the
default branch, the registry's default version and its date, license, known security
advisories on that version, OpenSSF Scorecard score. Each indicator gets a level
(OK, WARNING, ALERT, UNKNOWN, INFO) from the thresholds below; the final judgement is the
agent's (see SKILL.md).

Usage: project_health.py [--json] TARGET [TARGET ...]
TARGET: github:owner/repo, https://github.com/owner/repo, npm:name, pypi:name,
        maven:group:artifact, go:module, cargo:name, nuget:name, rubygems:name
Network: anonymous GET requests to api.github.com and api.deps.dev only, with no token and no
local data sent. GitHub API limit without a token: 60 requests per hour per IP address, 3 per
repo; the remaining quota is read at startup (reading it is free).
Exit code: 1 at least one ALERT, else 2 invalid target or unavailable data, else 0.
"""
import argparse
import datetime as dt
import json
import re
import sys
import urllib.error
import urllib.parse
import urllib.request

GITHUB_API = "https://api.github.com"
DEPSDEV_API = "https://api.deps.dev/v3"
TIMEOUT_SECONDS = 15

# Default thresholds (see SKILL.md, "Evaluation grid").
# No commit for 6 months: maintenance needs checking; for 1 year: the project is considered
# unmaintained, unless justified.
COMMIT_WARNING_DAYS = 183
COMMIT_ALERT_DAYS = 365
# A release at least once a year. With recent commits, an old release is only a WARNING
# (a stable project).
RELEASE_ALERT_DAYS = 365
# Commits examined to find the last commit by a human (dependency update bots give a false
# impression of activity).
COMMITS_SAMPLE = 30
GITHUB_REQUESTS_PER_REPO = 3
# Adoption: under 100 stars, adoption is too low to be a signal; from 1,000, the project is
# widely used.
STARS_ALERT = 100
STARS_OK = 1000
# Permissive licenses: fine as they are. Any other license must be reviewed by the user.
PERMISSIVE_LICENSES = {
    "MIT", "MIT-0", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "0BSD", "EPL-2.0",
    "Unlicense", "Zlib", "PSF-2.0", "Python-2.0",
}

SYSTEMS = {"npm", "pypi", "maven", "go", "cargo", "nuget", "rubygems"}
GITHUB_REPO = re.compile(r"^[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})/[A-Za-z0-9._-]{1,100}$")
GITHUB_URL = re.compile(
    r"github\.com[/:]([A-Za-z0-9-]+)/([A-Za-z0-9._-]+?)(?:\.git)?(?:[/#?]|$)", re.IGNORECASE
)
PACKAGE_NAME = re.compile(r"^[A-Za-z0-9@._~/:+-]{1,214}$")

# Ordered from least to most severe: the overall verdict is the most severe level.
LEVELS = ("INFO", "OK", "UNKNOWN", "WARNING", "ALERT")


class FetchError(Exception):
    """Unexpected API answer (limit reached, network, format)."""


def fetch_json(url):
    """GET JSON; returns None if the resource does not exist (404)."""
    if not url.startswith((GITHUB_API + "/", DEPSDEV_API + "/")):
        raise ValueError(f"URL outside the allowed APIs: {url}")
    headers = {"Accept": "application/json", "User-Agent": "fefou-ai-kit-project-health"}
    request = urllib.request.Request(url, headers=headers)
    try:
        # https scheme and host fixed by the check above (no file:, no arbitrary host).
        with urllib.request.urlopen(request, timeout=TIMEOUT_SECONDS) as response:  # nosec B310
            return json.load(response)
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        if error.code in (403, 429) and url.startswith(GITHUB_API):
            raise FetchError("GitHub API limit reached (60 requests per hour): "
                             "try again later or check the repo's web page") from error
        raise FetchError(f"HTTP {error.code} on {url}") from error
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError) as error:
        raise FetchError(f"{url}: {error}") from error


def parse_target(arg):
    """Returns (system, name); system is 'github' for a repo."""
    system, sep, name = arg.partition(":")
    system = system.lower()
    if system not in SYSTEMS and system != "github":
        match = GITHUB_URL.search(arg) if "github.com" in arg.lower() else None
        if match:
            return "github", f"{match.group(1)}/{match.group(2)}"
    if not sep or not name:
        raise ValueError(f"{arg}: expected system:name (e.g. npm:react)")
    if system == "github":
        if not GITHUB_REPO.match(name):
            raise ValueError(f"{arg}: expected a GitHub repo as owner/repo")
        return system, name
    if system not in SYSTEMS:
        known = ", ".join(["github", *sorted(SYSTEMS)])
        raise ValueError(f"{arg}: unknown system ({known})")
    if not PACKAGE_NAME.match(name) or (system == "maven" and name.count(":") != 1):
        raise ValueError(f"{arg}: invalid package name (Maven: group:artifact)")
    return system, name


def github_from_url(url):
    match = GITHUB_URL.search(url or "")
    return f"{match.group(1)}/{match.group(2)}" if match else None


def parse_date(value):
    if not value:
        return None
    return dt.datetime.fromisoformat(value.replace("Z", "+00:00"))


def quote(value):
    return urllib.parse.quote(value, safe="")


def collect_package(system, name, fetch):
    package = fetch(f"{DEPSDEV_API}/systems/{system}/packages/{quote(name)}")
    if package is None:
        raise FetchError(f"package {system}:{name} not found on deps.dev (check the exact name)")
    versions = package.get("versions", [])
    default = next((v for v in versions if v.get("isDefault")), versions[-1] if versions else None)
    if default is None:
        raise FetchError(f"no published version for {system}:{name}")
    version = default["versionKey"]["version"]
    detail = fetch(
        f"{DEPSDEV_API}/systems/{system}/packages/{quote(name)}/versions/{quote(version)}"
    ) or {}
    source = next((l["url"] for l in detail.get("links", []) if l.get("label") == "SOURCE_REPO"), None)
    return {
        "version": version,
        "published": default.get("publishedAt"),
        "deprecated": default.get("isDeprecated", False),
        "deprecated_reason": default.get("deprecatedReason", ""),
        "licenses": detail.get("licenses", []),
        "advisories": [a["id"] for a in detail.get("advisoryKeys", [])],
        "source_repo": source,
    }


def collect_github(repo, fetch):
    data = fetch(f"{GITHUB_API}/repos/{repo}")
    if data is None:
        raise FetchError(f"GitHub repo {repo} not found")
    full_name = data["full_name"]
    commits = fetch(
        f"{GITHUB_API}/repos/{full_name}/commits"
        f"?sha={quote(data['default_branch'])}&per_page={COMMITS_SAMPLE}"
    ) or []
    human = next((c for c in commits if not is_bot(c)), None)
    release = fetch(f"{GITHUB_API}/repos/{full_name}/releases/latest")
    project = fetch(f"{DEPSDEV_API}/projects/{quote('github.com/' + full_name)}") or {}
    scorecard = project.get("scorecard") or {}
    return {
        "full_name": full_name,
        "partial": False,
        "archived": data.get("archived", False),
        "fork_of": (data.get("parent") or {}).get("full_name") if data.get("fork") else None,
        "stars": data.get("stargazers_count"),
        "last_commit": human["commit"]["committer"]["date"] if human else None,
        "bot_only": bool(commits) and human is None,
        "release": release.get("tag_name") if release else None,
        "release_date": release.get("published_at") if release else None,
        "license": (data.get("license") or {}).get("spdx_id"),
        "scorecard": scorecard.get("overallScore"),
        "scorecard_date": (scorecard.get("date") or "")[:10] or None,
    }


def collect_depsdev_project(repo, fetch):
    """Fallback without GitHub quota: stars, license and Scorecard as deps.dev sees them."""
    project = fetch(f"{DEPSDEV_API}/projects/{quote('github.com/' + repo)}")
    if not project:
        return None
    scorecard = project.get("scorecard") or {}
    return {
        "full_name": repo, "partial": True, "archived": None, "fork_of": None,
        "stars": project.get("starsCount"), "last_commit": None, "bot_only": False,
        "release": None, "release_date": None,
        "license": project.get("license") if project.get("license") != "non-standard" else None,
        "scorecard": scorecard.get("overallScore"),
        "scorecard_date": (scorecard.get("date") or "")[:10] or None,
    }


def is_bot(commit):
    login = (commit.get("author") or {}).get("login") or ""
    name = commit["commit"]["author"].get("name") or ""
    return login.endswith("[bot]") or name.endswith("[bot]")


def collect(target, fetch=fetch_json):
    system, name = parse_target(target)
    result = {"target": target, "package": None, "github": None, "errors": []}
    repo = name if system == "github" else None
    if system != "github":
        result["package"] = collect_package(system, name, fetch)
        repo = github_from_url(result["package"]["source_repo"])
        if repo is None and system == "go":
            repo = github_from_url(name)
        if repo is None:
            result["errors"].append("no source repo, or not on GitHub: check by hand")
    if repo:
        try:
            result["github"] = collect_github(repo, fetch)
        except FetchError as error:
            result["errors"].append(str(error))
            try:
                result["github"] = collect_depsdev_project(repo, fetch)
            except FetchError:
                pass
    return result


def age_days(value, today):
    date = parse_date(value)
    return None if date is None else (today - date).days


def license_level(licenses):
    if not licenses or set(licenses) <= {"NOASSERTION", "non-standard"}:
        return "WARNING", "license missing or unrecognized: check the LICENSE file"
    if all(l in PERMISSIVE_LICENSES for l in licenses):
        return "OK", ""
    return "WARNING", "non-permissive or unusual license: needs approval"


def release_level(release_days, commit_days, commits_measured=True):
    if release_days is None or release_days <= RELEASE_ALERT_DAYS:
        return "OK", ""
    if not commits_measured:
        return "WARNING", "no release for over 12 months; commits not measured, check them"
    if commit_days is not None and commit_days <= COMMIT_WARNING_DAYS:
        return "WARNING", "no release for over 12 months despite recent commits"
    return "ALERT", "no release for over 12 months"


def assess(result, today):
    """Returns the list of indicators (criterion, value, level, comment)."""
    rows = []
    package, github = result["package"], result["github"]
    commit_days = age_days(github["last_commit"], today) if github else None
    commits_measured = bool(github) and not github["partial"]
    if package:
        if package["deprecated"]:
            rows.append(("Package", "deprecated", "ALERT", package["deprecated_reason"][:120]))
        else:
            rows.append(("Package", "not deprecated", "OK", ""))
        days = age_days(package["published"], today)
        level, comment = release_level(days, commit_days, commits_measured)
        rows.append(("Default version", f"{package['version']} of {(package['published'] or '?')[:10]} ({days} d)",
                     level, comment))
        count = len(package["advisories"])
        rows.append(("Advisories", f"{count} on {package['version']}", "ALERT" if count else "OK",
                     ", ".join(package["advisories"][:5])))
    if github:
        rows.append(("Repo", github["full_name"], "INFO",
                     "partial measurement via deps.dev (GitHub API unavailable)" if github["partial"] else ""))
        if github["archived"] is None:
            rows.append(("Archived", "not measured", "UNKNOWN", "see the banner on the repo page"))
        elif github["archived"]:
            rows.append(("Archived", "yes", "ALERT", "read-only repo, no longer maintained"))
        if github["fork_of"]:
            rows.append(("Fork", f"of {github['fork_of']}", "WARNING", "assess the upstream repo too"))
        stars = github["stars"] or 0
        level = "OK" if stars >= STARS_OK else "WARNING" if stars >= STARS_ALERT else "ALERT"
        rows.append(("Stars", str(stars), level, "low adoption" if level == "ALERT" else ""))
        days = commit_days
        if github["bot_only"]:
            rows.append(("Last commit", "bots only", "WARNING",
                         f"the last {COMMITS_SAMPLE} commits come from bots"))
        elif days is None:
            rows.append(("Last commit", "not measured", "UNKNOWN", ""))
        else:
            level = ("ALERT" if days > COMMIT_ALERT_DAYS
                     else "WARNING" if days > COMMIT_WARNING_DAYS else "OK")
            rows.append(("Last commit", f"{github['last_commit'][:10]} ({days} d)", level,
                         "" if level == "OK" else "maintenance needs justifying"))
        if not package:
            rows.append(("Advisories", "not measured", "INFO",
                         "github: target; use the registry target (npm:, pypi:, go:…) if there is one"))
            if github["partial"]:
                rows.append(("GitHub release", "not measured", "UNKNOWN", ""))
            elif github["release_date"]:
                days = age_days(github["release_date"], today)
                level, comment = release_level(days, commit_days)
                rows.append(("GitHub release", f"{github['release']} of {github['release_date'][:10]} ({days} d)",
                             level, comment))
            else:
                rows.append(("GitHub release", "none", "WARNING", "check the tags or the registry"))
        if github["scorecard"] is not None:
            rows.append(("OpenSSF Scorecard", f"{github['scorecard']}/10 ({github['scorecard_date']})", "INFO", ""))
    licenses = package["licenses"] if package and package["licenses"] else (
        [github["license"]] if github and github["license"] else [])
    if licenses or not result["errors"]:
        level, comment = license_level(licenses)
        rows.append(("License", ", ".join(licenses) or "none", level, comment))
    else:
        rows.append(("License", "not measured", "UNKNOWN", ""))
    for error in result["errors"]:
        rows.append(("Missing data", error, "UNKNOWN", ""))
    return rows


def overall(rows):
    return max((row[2] for row in rows), key=LEVELS.index, default="UNKNOWN")


def verdict_text(rows):
    verdict = overall(rows)
    if verdict == "UNKNOWN":
        measured = [r for r in rows if r[2] != "UNKNOWN"]
        if not measured:
            return "UNKNOWN (no indicator measured)"
        return f"UNKNOWN (measured indicators: {overall(measured)})"
    return verdict


def github_quota_warning(fetch, repo_count):
    """Warns when the remaining GitHub quota does not cover the repos to measure."""
    try:
        data = fetch(f"{GITHUB_API}/rate_limit") or {}
    except FetchError:
        return None
    core = (data.get("resources") or {}).get("core") or {}
    remaining, reset = core.get("remaining"), core.get("reset")
    if remaining is None or remaining >= repo_count * GITHUB_REQUESTS_PER_REPO:
        return None
    when = dt.datetime.fromtimestamp(reset, dt.timezone.utc).strftime("%H:%M UTC") if reset else "?"
    return (f"GitHub quota left: {remaining} requests (reset around {when}) for "
            f"{repo_count} repo(s) at {GITHUB_REQUESTS_PER_REPO} requests each: GitHub indicators incomplete")


def main(argv=None, fetch=fetch_json, today=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    parser = argparse.ArgumentParser(description="Health indicators of open source projects.")
    parser.add_argument("--json", action="store_true", help="JSON output")
    parser.add_argument("targets", nargs="+", metavar="TARGET")
    args = parser.parse_args(argv)
    today = today or dt.datetime.now(dt.timezone.utc)
    warning = github_quota_warning(fetch, len(args.targets))
    if warning:
        print(f"WARNING: {warning}", file=sys.stderr)
    alert, missing, output = False, False, []
    for target in args.targets:
        try:
            result = collect(target, fetch)
        except (ValueError, FetchError) as error:
            output.append({"target": target, "error": str(error)})
            missing = True
            continue
        rows = assess(result, today)
        missing = missing or bool(result["errors"])
        alert = alert or any(row[2] == "ALERT" for row in rows)
        output.append({"target": target, "verdict": verdict_text(rows),
                       "rows": [dict(zip(("criterion", "value", "level", "comment"), r)) for r in rows]})
    exit_code = 1 if alert else 2 if missing else 0
    checked = today.date().isoformat()
    if args.json:
        print(json.dumps({"checked_on": checked, "results": output}, ensure_ascii=False, indent=2))
        return exit_code
    for item in output:
        print(f"== {item['target']} (checked on {checked})")
        if "error" in item:
            print(f"  ERROR: {item['error']}")
            continue
        for row in item["rows"]:
            comment = f"  {row['comment']}" if row["comment"] else ""
            print(f"  {row['criterion']:<20} {row['value']:<34} {row['level']:<9}{comment}")
        print(f"  Verdict: {item['verdict']}\n")
    return exit_code


if __name__ == "__main__":
    sys.exit(main())
