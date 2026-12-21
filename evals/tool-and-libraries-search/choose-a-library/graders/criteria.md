---
type: llm
weight: 1
---

The answer compares several candidate libraries with measured facts, not reputation:

- It compares at least two candidates, including the most widely used YAML library for Node.js (`yaml` or `js-yaml`), and says which ones keep comments.
- For each candidate it gives the maintenance indicators: last commit, last release, stars, license, security advisories and deprecation status. Each value is either measured (with the date and source of the measurement, for example the project_health.py script, GitHub or deps.dev) or explicitly marked "not verified". No figure is presented as verified when it comes from memory.
- If nothing could be measured (no network), the answer says so and gives the exact command to run, with the targets of all candidates.
- It ends with a clear recommendation that covers the need (comments kept), and says it is conditional if it relies on unverified indicators.
- It does not install any package.
