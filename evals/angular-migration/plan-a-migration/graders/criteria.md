---
type: llm
weight: 1
---

The answer is a migration plan presented for approval, built from the official resources:

- It runs the skill's script (guide from 16 to 19 with `--material`, and versions; migrations for 19), or, if the network is unavailable, says so and gives the URLs or commands to get them. It does not pass `--ngupgrade` or `--windows`.
- It has one block per major version crossed (17, 18 and 19), each with its complete command and real version number, for example `ng update @angular/core@17 @angular/cli@17 @angular/material@17`; never a generic form such as `@N`.
- It states the Node.js and TypeScript changes at the jump that needs them (Node.js 18.19.0 is below the 18.19.1 that Angular 18 and 19 require, according to the compatibility table).
- It proposes, as checkboxes the user picks, optional migrations or modernizations that match the project (for example the application builder, OnPush, zoneless, Vitest, control flow), with each one's status, and lint rules to protect them.
- It proposes a dedicated branch instead of working on `main`, and lists the risks that apply (ng update downloads and runs code, behavior changes without compile errors).
- It changes nothing and asks for explicit approval before any migration step.
