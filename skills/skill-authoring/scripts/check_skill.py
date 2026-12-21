#!/usr/bin/env python3
"""Static check of a skill (a folder containing SKILL.md).

Checks the rules of Anthropic's "Skill authoring best practices" guide that can be checked
mechanically (see references/best-practices.md); judges neither the relevance nor the
behavior of the skill. Recognizes English and French wording.

Usage: check_skill.py <skill-folder>
Exit code: 0 if no ERROR, 1 otherwise, 2 if the skill is unreadable.
"""
import pathlib
import re
import sys

# Limits set by Anthropic's documentation for the frontmatter.
NAME_MAX = 64
DESCRIPTION_MAX = 1024
RESERVED_WORDS = ("anthropic", "claude")
# Beyond this, Anthropic recommends splitting SKILL.md into reference files.
BODY_MAX_LINES = 500
# A longer reference file needs a table of contents (Anthropic's guide).
TOC_MIN_LINES = 100
# Claude sometimes previews a file with `head`: the table of contents must be in the first
# lines to be seen.
TOC_SEARCH_LINES = 30

# Fields of the open Agent Skills specification (https://agentskills.io/specification).
SPEC_FIELDS = {"name", "description", "license", "compatibility", "metadata", "allowed-tools"}
# Files of the folder that are not meant for Claude.
IGNORED_FILES = {"SKILL.md", "CHANGELOG.md"}
IGNORED_DIRS = {"__pycache__", "node_modules"}

NAME_PATTERN = re.compile(r"^[a-z0-9-]+$")
XML_TAG = re.compile(r"</?[A-Za-z][^<>]*>")
FRONTMATTER = re.compile(r"\A---\r?\n(.*?)\r?\n---[ \t]*(?:\r?\n|\Z)(.*)\Z", re.DOTALL)
SEMVER = re.compile(r"^\d+\.\d+\.\d+$")
# First or second person point of view (English is case-sensitive for "I").
PERSON_EN_STRICT = re.compile(r"\b(I|I'm|I'll)\b|\b([Yy]ou|[Yy]our|[Mm]e|[Mm]y)\b")
PERSON_FR = re.compile(r"\b(je|j'|j’|vous|votre|vos|tu|ton|ta|tes|nous|notre)\b", re.IGNORECASE)
# Hints that a description says when to use the skill.
TRIGGER = re.compile(
    r"use (it |this )?(when|for|whenever)|when (the user|working|you)|à utiliser|à charger|"
    r"utiliser (dès|quand|lorsque|pour)|lorsqu|quand |dès qu",
    re.IGNORECASE,
)
MONTHS = (
    r"january|february|march|april|may|june|july|august|september|october|november|december|"
    r"janvier|février|mars|avril|mai|juin|juillet|août|septembre|octobre|novembre|décembre"
)
TIME_SENSITIVE = re.compile(
    r"\b(before|after|until|avant|après|jusqu['’](au|en)|à partir d['’]?u?)\s+(le\s+|l['’])?"
    r"(((\d{1,2}(er)?\s+)?(" + MONTHS + r")\s+(19|20)\d{2})|(19|20)\d{2}(-\d{2}){0,2})\b",
    re.IGNORECASE,
)
BACKSLASH_PATH = re.compile(r"(?<![\w\\])(scripts|references|assets)\\[\w.-]+")
MD_LINK = re.compile(r"\[[^\]]*\]\(([^)\s]+)\)")
SKILL_PATH = re.compile(r"(?<![\w/.-])((?:scripts|references|assets)/[\w./-]*[\w-])")
TOC_HEADING = re.compile(
    r"^#+\s*(contents|table of contents|sommaire|table des matières|contenu)\b", re.IGNORECASE
)


class Report:
    def __init__(self):
        self.errors = 0
        self.warnings = 0

    def error(self, where, msg):
        self.errors += 1
        print(f"ERROR {where}: {msg}")

    def warn(self, where, msg):
        self.warnings += 1
        print(f"WARN  {where}: {msg}")


def parse_skill_md(text):
    """Returns (raw frontmatter, body), or None if there is no frontmatter."""
    match = FRONTMATTER.match(text.lstrip("\ufeff"))
    if not match:
        return None
    return match.group(1), match.group(2)


def check_name(name, dir_name, report):
    where = "frontmatter.name"
    if not isinstance(name, str) or not name.strip():
        report.error(where, "required field missing or empty")
        return
    if len(name) > NAME_MAX:
        report.error(where, f"{len(name)} characters (maximum {NAME_MAX})")
    if not NAME_PATTERN.match(name):
        report.error(where, f"'{name}': lowercase letters, digits and hyphens only")
    elif name.startswith("-") or name.endswith("-") or "--" in name:
        report.warn(where, f"'{name}': leading, trailing or double hyphen (refused by the Agent Skills specification)")
    for word in RESERVED_WORDS:
        if word in name:
            report.error(where, f"'{name}' contains the reserved word '{word}'")
    if dir_name is not None and name != dir_name:
        report.error(where, f"'{name}' differs from the folder name '{dir_name}'")


def check_description(description, report):
    where = "frontmatter.description"
    if not isinstance(description, str) or not description.strip():
        report.error(where, "required field missing or empty")
        return
    if len(description) > DESCRIPTION_MAX:
        report.error(where, f"{len(description)} characters (maximum {DESCRIPTION_MAX})")
    if XML_TAG.search(description):
        report.error(where, "contains an XML tag")
    person = PERSON_EN_STRICT.search(description) or PERSON_FR.search(description)
    if person:
        report.warn(where, f"\"{person.group(0)}\": write in the third person, "
                           "the description is injected into the system prompt")
    if not TRIGGER.search(description):
        report.warn(where, "does not say when to use the skill (e.g. \"Use when…\")")


def check_frontmatter(meta, dir_name, report):
    if not isinstance(meta, dict):
        report.error("frontmatter", "must be a YAML mapping")
        return
    check_name(meta.get("name"), dir_name, report)
    check_description(meta.get("description"), report)
    extra = sorted(str(key) for key in meta if key not in SPEC_FIELDS)
    if extra:
        report.warn("frontmatter", f"fields outside the Agent Skills specification: {', '.join(extra)} "
                                   "(tool-specific: keep them for skills meant for that tool)")
    metadata = meta.get("metadata")
    if metadata is not None:
        if not isinstance(metadata, dict):
            report.warn("frontmatter.metadata", "should be a mapping of strings")
        elif "version" in metadata and not SEMVER.match(str(metadata["version"])):
            report.warn("frontmatter.metadata.version", f"'{metadata['version']}' is not in x.y.z format")


def skill_files(skill_dir):
    """The skill's files meant for Claude, as relative POSIX paths."""
    files = []
    for path in sorted(skill_dir.rglob("*")):
        rel = path.relative_to(skill_dir)
        if not path.is_file() or any(part in IGNORED_DIRS or part.startswith(".") for part in rel.parts):
            continue
        if rel.as_posix() in IGNORED_FILES or path.suffix == ".pyc":
            continue
        files.append(rel.as_posix())
    return files


def is_instruction_md(rel):
    """Markdown Claude reads as instructions (assets are output templates)."""
    return rel.endswith(".md") and not rel.startswith("assets/")


def mentions(text, rel):
    return rel in text or re.search(r"(?<![\w/.-])" + re.escape(rel.rsplit("/", 1)[-1]) + r"\b", text)


def check_links(where, text, base, skill_dir, report):
    for target in MD_LINK.findall(text):
        if re.match(r"^[a-z][a-z0-9+.-]*:", target, re.IGNORECASE) or target.startswith("#"):
            continue
        path = target.split("#", 1)[0]
        if path and not (skill_dir / base / path).exists():
            report.error(where, f"broken link: {target}")


def check_text(where, text, report):
    for match in TIME_SENSITIVE.finditer(text):
        report.warn(where, f"time-sensitive information \"{match.group(0)}\": move it to an \"Old patterns\" section")
    for match in BACKSLASH_PATH.finditer(text):
        report.warn(where, f"path \"{match.group(0)}\": use forward slashes (/)")


def check_body(body, files, skill_dir, report):
    where = "SKILL.md"
    lines = body.splitlines()
    if not body.strip():
        report.error(where, "empty body")
    if len(lines) > BODY_MAX_LINES:
        report.error(where, f"body of {len(lines)} lines (recommended maximum {BODY_MAX_LINES}): "
                            "move the details to reference files")
    check_links(where, body, ".", skill_dir, report)
    check_text(where, body, report)
    for rel in sorted(set(SKILL_PATH.findall(body))):
        if not (skill_dir / rel).exists() and not any(f.startswith(rel.rstrip("/") + "/") for f in files):
            report.warn(where, f"\"{rel}\" is cited but not in the skill (unless it means a file of the user's project)")


def check_reference_files(body, files, skill_dir, report):
    texts = {}
    for rel in files:
        if rel.endswith((".md", ".txt", ".py", ".sh", ".js", ".ts", ".json", ".yaml", ".yml")):
            try:
                texts[rel] = (skill_dir / rel).read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError) as exc:
                report.warn(rel, f"not readable as UTF-8 ({exc.__class__.__name__})")
    instruction_md = [rel for rel in files if is_instruction_md(rel)]
    for rel in instruction_md:
        text = texts.get(rel, "")
        base = pathlib.PurePosixPath(rel).parent.as_posix()
        check_links(rel, text, base, skill_dir, report)
        check_text(rel, text, report)
        lines = text.splitlines()
        if len(lines) > TOC_MIN_LINES and not any(TOC_HEADING.match(line) for line in lines[:TOC_SEARCH_LINES]):
            report.warn(rel, f"{len(lines)} lines without a table of contents in the first {TOC_SEARCH_LINES} lines")
        for other in instruction_md:
            if other != rel and mentions(text, other):
                report.warn(rel, f"points to {other}: keep references one level deep, "
                                 "cite each file from SKILL.md")
    for rel in files:
        cited = mentions(body, rel) or any(mentions(texts[md], rel) for md in instruction_md if md != rel and md in texts)
        if not cited:
            report.warn(rel, "never cited from SKILL.md or a reference file: Claude will not find it")


def check_skill(skill_dir, report):
    """Checks the folder; returns False if the skill is unreadable."""
    skill_md = skill_dir / "SKILL.md"
    try:
        text = skill_md.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        print(f"Cannot read {skill_md}: {exc}")
        return False
    parsed = parse_skill_md(text)
    if parsed is None:
        report.error("SKILL.md", "no YAML frontmatter (the file must start with ---)")
        return True
    raw, body = parsed
    try:
        import yaml
    except ImportError:
        print('PyYAML is required (pip install "pyyaml>=6")')
        return False
    try:
        meta = yaml.safe_load(raw)
    except yaml.YAMLError as exc:
        report.error("frontmatter", f"invalid YAML (a \": \" in an unquoted value?): {exc}")
        meta = None
    if meta is not None:
        check_frontmatter(meta, skill_dir.resolve().name, report)
    files = skill_files(skill_dir)
    check_body(body, files, skill_dir, report)
    check_reference_files(body, files, skill_dir, report)
    return True


def main(argv):
    if hasattr(sys.stdout, "reconfigure"):
        # Do not fail on a character the console (e.g. Windows) cannot display.
        sys.stdout.reconfigure(errors="replace")
    if len(argv) != 2:
        print("Usage: check_skill.py <skill-folder>")
        return 2
    skill_dir = pathlib.Path(argv[1])
    if not skill_dir.is_dir():
        print(f"Folder not found: {skill_dir}")
        return 2
    report = Report()
    if not check_skill(skill_dir, report):
        return 2
    print(f"{report.errors} error(s), {report.warnings} warning(s)")
    return 1 if report.errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
