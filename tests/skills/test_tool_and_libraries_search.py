"""Tests for skills/tool-and-libraries-search/scripts/project_health.py (no network)."""
import contextlib
import datetime as dt
import importlib.util
import io
import json
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "skills" / "tool-and-libraries-search" / "scripts" / "project_health.py"

_spec = importlib.util.spec_from_file_location("project_health", SCRIPT)
health = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(health)

TODAY = dt.datetime(2026, 10, 19, tzinfo=dt.timezone.utc)
GH = health.GITHUB_API
DD = health.DEPSDEV_API


def days_ago(days):
    return (TODAY - dt.timedelta(days=days)).strftime("%Y-%m-%dT%H:%M:%SZ")


def commit(days, login="dev"):
    return {"author": {"login": login}, "commit": {"author": {"name": login}, "committer": {"date": days_ago(days)}}}


def github_responses(repo="acme/lib", stars=5000, commits=None, release_days=10, archived=False, fork_of=None):
    data = {"full_name": repo, "archived": archived, "fork": bool(fork_of), "stargazers_count": stars,
            "default_branch": "main", "license": {"spdx_id": "MIT"}}
    if fork_of:
        data["parent"] = {"full_name": fork_of}
    release = {"tag_name": "v1.0.0", "published_at": days_ago(release_days)} if release_days is not None else None
    return {
        f"{GH}/repos/{repo}": data,
        f"{GH}/repos/{repo}/commits?sha=main&per_page={health.COMMITS_SAMPLE}": commits or [commit(10)],
        f"{GH}/repos/{repo}/releases/latest": release,
        f"{DD}/projects/github.com%2F{repo.replace('/', '%2F')}": {"scorecard": {"overallScore": 6.1, "date": "2026-10-01T00:00:00Z"}},
    }


def package_responses(system="npm", name="lib", days=30, deprecated=False, advisories=(), source="https://github.com/acme/lib"):
    key = {"system": system.upper(), "name": name, "version": "1.2.3"}
    return {
        f"{DD}/systems/{system}/packages/{name}": {"versions": [
            {"versionKey": key, "publishedAt": days_ago(days), "isDefault": True,
             "isDeprecated": deprecated, "deprecatedReason": "use other" if deprecated else ""}]},
        f"{DD}/systems/{system}/packages/{name}/versions/1.2.3": {
            "licenses": ["MIT"], "advisoryKeys": [{"id": a} for a in advisories],
            "links": [{"label": "SOURCE_REPO", "url": source}]},
    }


def fake_fetch(responses, failing_prefix=None):
    def fetch(url):
        if failing_prefix and url.startswith(failing_prefix):
            raise health.FetchError("GitHub API limit reached")
        return responses.get(url)
    return fetch


def evaluate(target, responses, failing_prefix=None):
    result = health.collect(target, fake_fetch(responses, failing_prefix))
    rows = {row[0]: row for row in health.assess(result, TODAY)}
    return result, rows


class ParseTargetTest(unittest.TestCase):
    def test_valid_targets(self):
        cases = {
            "github:acme/lib": ("github", "acme/lib"),
            "https://github.com/acme/lib.git": ("github", "acme/lib"),
            "git+https://github.com/acme/lib/tree/main": ("github", "acme/lib"),
            "npm:@angular/core": ("npm", "@angular/core"),
            "maven:com.example:lib": ("maven", "com.example:lib"),
            "go:github.com/acme/lib": ("go", "github.com/acme/lib"),
        }
        for target, expected in cases.items():
            with self.subTest(target=target):
                self.assertEqual(health.parse_target(target), expected)

    def test_invalid_targets(self):
        for target in ("react", "foo:bar", "github:acme", "maven:no-group", "npm:a b", "npm:x;rm"):
            with self.subTest(target=target):
                with self.assertRaises(ValueError):
                    health.parse_target(target)


class AssessTest(unittest.TestCase):
    def test_healthy_project(self):
        responses = {**package_responses(), **github_responses()}
        result, rows = evaluate("npm:lib", responses)
        self.assertEqual(result["errors"], [])
        self.assertEqual(health.overall(list(rows.values())), "OK")

    def test_deprecated_package_and_advisory(self):
        responses = {**package_responses(deprecated=True, advisories=("GHSA-1",)), **github_responses()}
        _, rows = evaluate("npm:lib", responses)
        self.assertEqual(rows["Package"][2], "ALERT")
        self.assertEqual(rows["Advisories"][2], "ALERT")

    def test_last_commit_thresholds(self):
        for days, level in ((100, "OK"), (200, "WARNING"), (400, "ALERT")):
            with self.subTest(days=days):
                _, rows = evaluate("github:acme/lib", github_responses(commits=[commit(days)]))
                self.assertEqual(rows["Last commit"][2], level)

    def test_bot_commits_are_ignored(self):
        commits = [commit(1, "dependabot[bot]"), commit(2, "renovate[bot]"), commit(300)]
        _, rows = evaluate("github:acme/lib", github_responses(commits=commits))
        self.assertIn("(300 d)", rows["Last commit"][1])
        _, rows = evaluate("github:acme/lib", github_responses(commits=[commit(1, "dependabot[bot]")]))
        self.assertEqual(rows["Last commit"][2], "WARNING")

    def test_star_thresholds(self):
        for stars, level in ((5000, "OK"), (500, "WARNING"), (20, "ALERT")):
            with self.subTest(stars=stars):
                _, rows = evaluate("github:acme/lib", github_responses(stars=stars))
                self.assertEqual(rows["Stars"][2], level)

    def test_old_release_depends_on_activity(self):
        responses = {**package_responses(days=400), **github_responses(commits=[commit(30)])}
        _, rows = evaluate("npm:lib", responses)
        self.assertEqual(rows["Default version"][2], "WARNING")
        responses = {**package_responses(days=400), **github_responses(commits=[commit(300)])}
        _, rows = evaluate("npm:lib", responses)
        self.assertEqual(rows["Default version"][2], "ALERT")

    def test_archived_fork_without_release(self):
        responses = github_responses(archived=True, fork_of="origin/lib", release_days=None)
        _, rows = evaluate("github:acme/lib", responses)
        self.assertEqual(rows["Archived"][2], "ALERT")
        self.assertEqual(rows["Fork"][2], "WARNING")
        self.assertEqual(rows["GitHub release"][2], "WARNING")

    def test_repo_outside_github(self):
        responses = package_responses(source="https://foss.heptapod.net/acme/lib")
        result, rows = evaluate("npm:lib", responses)
        self.assertEqual(len(result["errors"]), 1)
        self.assertEqual(rows["Missing data"][2], "UNKNOWN")

    def test_go_module_linked_to_its_repo(self):
        responses = {**package_responses(system="go", name="github.com%2Facme%2Flib", source=None),
                     **github_responses()}
        result = health.collect("go:github.com/acme/lib", fake_fetch(responses))
        self.assertEqual(result["errors"], [])
        self.assertEqual(result["github"]["full_name"], "acme/lib")

    def test_github_quota_exhausted(self):
        responses = {**package_responses(days=400), **github_responses(stars=42)}
        result, rows = evaluate("npm:lib", responses, failing_prefix=GH)
        self.assertTrue(result["github"]["partial"])
        self.assertEqual(rows["Stars"][2], "ALERT")
        self.assertEqual(rows["Last commit"][2], "UNKNOWN")
        self.assertEqual(rows["Archived"][2], "UNKNOWN")
        self.assertEqual(rows["Default version"][2], "WARNING")
        self.assertEqual(rows["License"][2], "OK")

    def test_license_not_measured_when_repo_unreachable(self):
        result, rows = evaluate("github:acme/lib", {}, failing_prefix=GH)
        self.assertEqual(rows["License"][1:3], ("not measured", "UNKNOWN"))
        self.assertEqual(health.verdict_text(list(rows.values())), "UNKNOWN (no indicator measured)")

    def test_license(self):
        self.assertEqual(health.license_level(["Apache-2.0"])[0], "OK")
        self.assertEqual(health.license_level(["GPL-3.0-only"])[0], "WARNING")
        self.assertEqual(health.license_level([])[0], "WARNING")


class FetchTest(unittest.TestCase):
    def test_url_outside_the_apis_is_refused(self):
        for url in ("file:///etc/passwd", "https://example.invalid/x", "http://api.github.com/repos/a/b"):
            with self.subTest(url=url):
                with self.assertRaises(ValueError):
                    health.fetch_json(url)


class MainTest(unittest.TestCase):
    def run_main(self, argv, responses):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = health.main(argv, fetch=fake_fetch(responses), today=TODAY)
        return code, out.getvalue()

    def test_exit_codes(self):
        healthy = {**package_responses(), **github_responses()}
        self.assertEqual(self.run_main(["npm:lib"], healthy)[0], 0)
        deprecated = {**package_responses(deprecated=True), **github_responses()}
        self.assertEqual(self.run_main(["npm:lib"], deprecated)[0], 1)
        self.assertEqual(self.run_main(["npm:unknown"], {})[0], 2)
        self.assertEqual(self.run_main(["not-a-target"], {})[0], 2)
        # An ALERT wins over missing data.
        self.assertEqual(self.run_main(["npm:lib", "npm:unknown"], deprecated)[0], 1)

    def test_quota_warning(self):
        quota = {f"{GH}/rate_limit": {"resources": {"core": {"remaining": 2, "reset": 0}}}}
        self.assertIn("GitHub quota left: 2", health.github_quota_warning(fake_fetch(quota), 1))
        quota[f"{GH}/rate_limit"]["resources"]["core"]["remaining"] = 50
        self.assertIsNone(health.github_quota_warning(fake_fetch(quota), 1))

    def test_json_output(self):
        code, out = self.run_main(["--json", "github:acme/lib"], github_responses())
        data = json.loads(out)
        self.assertEqual(code, 0)
        self.assertEqual(data["checked_on"], "2026-10-19")
        self.assertEqual(data["results"][0]["verdict"], "OK")


if __name__ == "__main__":
    unittest.main()
