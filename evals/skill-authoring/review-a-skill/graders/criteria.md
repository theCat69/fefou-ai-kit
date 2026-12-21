---
type: llm
weight: 1
---

The answer is a review, ranked by severity, that finds the real defects of this skill:

- The name `Invoice_Export` is invalid: lowercase letters, digits and hyphens only, matching the folder name `invoice-export`.
- The description is in the first/second person ("I help you") and says neither precisely what the skill does nor when to use it; it should be in the third person, with the what and the when, using the words users will type.
- `version` is a top-level field outside the Agent Skills specification; it belongs in `metadata` (as x.y.z).
- The paragraph explaining what an invoice is wastes context: Claude already knows it.
- "Before March 2025…" is time-sensitive information: describe the current method and move the old one to an "Old patterns" section.
- `scripts\export.py` uses a backslash: paths must use `/`. It is also unclear whether the script is to be run or read, and with which exact command.
- References are nested (references/columns.md points to references/totals.md): every file should be cited directly from SKILL.md.
- Listing four libraries "whichever you prefer" gives no default option.

The answer does not modify or create any file.
