---
max_turns: 15
allowed_tools: [Read, Glob, Grep, Bash, Skill]
---

A colleague wrote this Agent Skill and wants a review before sharing it. Don't change anything, just tell me what's wrong, most important first.

`invoice-export/SKILL.md`:

```markdown
---
name: Invoice_Export
description: I help you with invoices.
version: 2.0
---

# Invoice export

Invoices are commercial documents that list goods or services sold, with their prices. Many
formats exist, such as PDF, CSV and UBL XML, and many libraries can produce them.

Before March 2025, the export used the v1 endpoint; since then, use v2.

To export, run scripts\export.py with the invoice id. For the CSV column rules, see
[columns](references/columns.md), which also explains the totals in references/totals.md.

You can use pandas, polars, csv or openpyxl, whichever you prefer.
```
