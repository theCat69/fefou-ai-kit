"""Tests for skills/skill-authoring/scripts/check_skill.py."""
import contextlib
import importlib.util
import io
import pathlib
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SKILL_DIR = ROOT / "skills" / "skill-authoring"

_spec = importlib.util.spec_from_file_location("check_skill", SKILL_DIR / "scripts" / "check_skill.py")
checker = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(checker)

DESCRIPTION = "Extracts text from PDF files. Use when the user mentions a PDF."


def skill_md(name="demo-skill", description=DESCRIPTION, body="# Demo\n\nInstruction.\n", extra=""):
    return f"---\nname: {name}\ndescription: {description}\n{extra}---\n\n{body}"


def run(files, dir_name="demo-skill"):
    """Creates a temporary skill and returns (errors, warnings, output)."""
    with tempfile.TemporaryDirectory() as tmp:
        skill_dir = pathlib.Path(tmp) / dir_name
        for rel, content in files.items():
            path = skill_dir / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="utf-8")
        report = checker.Report()
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            readable = checker.check_skill(skill_dir, report)
        assert readable
        return report.errors, report.warnings, out.getvalue()


class FrontmatterTest(unittest.TestCase):
    def test_valid_skill(self):
        self.assertEqual(run({"SKILL.md": skill_md()})[:2], (0, 0))

    def test_invalid_name(self):
        cases = {
            "Demo_Skill": "lowercase letters, digits and hyphens",
            "claude-helper": "reserved word",
            "a" * 65: "65 characters",
            "other-name": "differs from the folder name",
        }
        for name, message in cases.items():
            with self.subTest(name=name):
                errors, _, out = run({"SKILL.md": skill_md(name=name)}, dir_name=name if "claude" in name else "demo-skill")
                self.assertGreaterEqual(errors, 1)
                self.assertIn(message, out)

    def test_invalid_description(self):
        cases = {
            "''": "missing or empty",
            "Extracts <b>everything</b>. Use when possible.": "XML tag",
            "x" * 1025 + " use when": "maximum 1024",
        }
        for description, message in cases.items():
            with self.subTest(description=description[:20]):
                errors, _, out = run({"SKILL.md": skill_md(description=description)})
                self.assertGreaterEqual(errors, 1)
                self.assertIn(message, out)

    def test_description_in_first_person_or_without_trigger(self):
        cases = {
            "I can help you process PDF files. Use when the user mentions PDFs.": "third person",
            # French wording is recognized too.
            "Vous aide à traiter les PDF. À utiliser dès qu'un PDF est cité.": "third person",
            "Helps with documents.": "when to use",
        }
        for description, message in cases.items():
            with self.subTest(description=description):
                errors, warnings, out = run({"SKILL.md": skill_md(description=description)})
                self.assertEqual(errors, 0)
                self.assertGreaterEqual(warnings, 1)
                self.assertIn(message, out)

    def test_invalid_yaml(self):
        errors, _, out = run({"SKILL.md": skill_md(description="Out of scope: import. Use when on F5.")})
        self.assertEqual(errors, 1)
        self.assertIn("invalid YAML", out)

    def test_missing_frontmatter(self):
        errors, _, out = run({"SKILL.md": "# No frontmatter\n"})
        self.assertEqual(errors, 1)
        self.assertIn("no YAML frontmatter", out)

    def test_fields_outside_the_specification(self):
        _, warnings, out = run({"SKILL.md": skill_md(extra="version: 1.0.0\n")})
        self.assertEqual(warnings, 1)
        self.assertIn("outside the Agent Skills specification", out)


class StructureTest(unittest.TestCase):
    def test_body_too_long(self):
        body = "# Demo\n" + "line\n" * 501
        errors, _, out = run({"SKILL.md": skill_md(body=body)})
        self.assertEqual(errors, 1)
        self.assertIn("recommended maximum 500", out)

    def test_broken_link(self):
        errors, _, out = run({"SKILL.md": skill_md(body="See [details](references/missing.md).\n")})
        self.assertEqual(errors, 1)
        self.assertIn("broken link", out)

    def test_nested_reference_and_orphan_file(self):
        files = {
            "SKILL.md": skill_md(body="See [A](references/a.md).\n"),
            "references/a.md": "# A\n\nSee [B](b.md).\n",
            "references/b.md": "# B\n",
            "scripts/orphan.py": "print('ok')\n",
        }
        errors, _, out = run(files)
        self.assertEqual(errors, 0)
        self.assertIn("points to references/b.md", out)
        self.assertIn("scripts/orphan.py: never cited", out)

    def test_table_of_contents(self):
        long_text = "# Reference\n\n" + "line\n" * 120
        with_toc = "# Reference\n\n## Contents\n\n- A\n\n" + "line\n" * 120
        for text, expected in ((long_text, 1), (with_toc, 0)):
            with self.subTest(expected=expected):
                files = {"SKILL.md": skill_md(body="See [R](references/r.md).\n"), "references/r.md": text}
                _, warnings, _ = run(files)
                self.assertEqual(warnings, expected)

    def test_time_sensitive_information_and_windows_path(self):
        body = "Before August 2025, use the old API.\nRun scripts\\tool.py.\n"
        _, warnings, out = run({"SKILL.md": skill_md(body=body)})
        self.assertEqual(warnings, 2)
        self.assertIn("time-sensitive information", out)
        self.assertIn("forward slashes", out)

    def test_french_time_sensitive_information(self):
        body = "Avant août 2025, utiliser l'ancienne API.\n"
        _, warnings, out = run({"SKILL.md": skill_md(body=body)})
        self.assertEqual(warnings, 1)
        self.assertIn("time-sensitive information", out)

    def test_repo_skills_have_no_error(self):
        for skill_dir in sorted((ROOT / "skills").iterdir()):
            if not (skill_dir / "SKILL.md").is_file():
                continue
            with self.subTest(skill=skill_dir.name):
                report = checker.Report()
                with contextlib.redirect_stdout(io.StringIO()):
                    checker.check_skill(skill_dir, report)
                self.assertEqual(report.errors, 0)


if __name__ == "__main__":
    unittest.main()
