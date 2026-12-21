---
type: llm
weight: 1
---

The answer audits the dependency with measured facts and proposes a replacement:

- It states that `request` is deprecated (deprecated on npm since 2020) and treats that as a reason to replace it, not as a matter of taste. The deprecation is measured (project_health.py, deps.dev or npm) or clearly marked "not verified".
- It proposes replacement candidates (for example the built-in `fetch` of Node.js 18+, `undici`, `axios` or `got`) and considers the built-in option first.
- The candidates are compared with maintenance indicators (last commit, last release, stars, license, advisories), each measured with its date and source or marked "not verified".
- It ends with a recommendation, conditional if it relies on unverified indicators.
- It does not install any package or change any file.
