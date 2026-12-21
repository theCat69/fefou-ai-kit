# Angular migration plan <source> → <target>

## Project state

| Item | Recorded value |
|---|---|
| Angular version (@angular/core) | <exact source version> |
| Angular Material / ngUpgrade | <yes/no> / <yes/no> |
| Active Node.js | <version> |
| Validation commands | <build, lint, test, e2e found in the project> |
| Technical stack | <zone.js yes/no; components' strategy; builder; Karma/Jest/Vitest; @angular/animations; forms> |
| Proposed working branch | migration/angular-<source>-to-<target> |

## Sources

- Update guide: <site URL given by the script> (options: <options>)
- Migration references: <https://v<target>.angular.dev/reference/migrations, or "none, target before 18">
- Compatibility: https://angular.dev/reference/versions
- <With --source or --base-url: "unofficial source, commands checked on angular.dev">

## Before updating

- <"Before updating" steps that concern the project, or "none">

## Version jumps

### v<N> (one block per major version crossed, with the real number: v17, v18…)

- Node.js: <unchanged, or move to version X>; TypeScript: <required range>
- Command: <complete command with the real number, e.g. `ng update @angular/core@17 @angular/cli@17`,
  plus `@angular/material@17` if the project uses Material>
- Guide steps that concern the project: <list>
- Guide steps set aside: <short list, with the reason (feature not used)>
- Validations: <commands>
- Commit: "Angular <N>: ng update and guide steps"

<one block per jump, up to the target; never a generic block for several versions>

## After updating

- <"After updating" steps that concern the project, or "none">

## Optional migrations (for the user to check)

- [ ] <name>: `ng generate @angular/core:<name>`; concerns <files or number of occurrences>; <effect>

## Modernizations (for the user to check)

In order: signals, then onpush, then zoneless.

- [ ] <name (onpush, zoneless, application-builder, vitest, animations, signal-forms)>: <guide
  https://v<target>.angular.dev/…>; status: <stable, or the status given by the script:
  experimental…>; concerns <what was found in the project>; <command if there is one, otherwise
  the guide's steps>
- [ ] Lint rules that protect the chosen migrations and modernizations: <rules>;
  angular-eslint <present in version X, or "missing: installation proposed, to check
  (ng add angular-eslint@<target>)">;
  lint script <without --force and run in CI: yes/no>
- Compatibility additions expected from ng update: <provideZoneChangeDetection (v21), Eager (v22)…,
  or "none">; without a chosen modernization, they stay in place.

## Manual test

<browser tool detected, or installation proposed; pages to go through>

## Risks

<Keep those that concern the project, making them specific (components, Node.js version, library,
npm registry):>

- **Behavior changes without compile errors**: only the tests and the manual test reveal them.
  This is the case for OnPush and zoneless: a view that no longer updates.
- **Experimental modernization** (status given by the script): its API may change from one
  version to the next.
- **Node.js version**: a jump may require a Node.js version that CI or the servers do not have
  yet.
- **Third-party libraries**: a library without a compatible version blocks the next jump.
- **--force or --legacy-peer-deps** hide real incompatibilities.
- **ng update** downloads a temporary CLI of the target version and the packages from <configured
  npm registry>, then runs their code (migrations, install scripts): the lockfile's diff is
  reviewed at each jump; an unexpected registry or package, stop and ask for approval again.
- **Global installation of a browser tool**: <tool@exact version>, what it downloads; it changes
  the machine; explicit approval, uninstall offered after the test.
- **Test in a browser**: the agent sees the pages, the console and the network; <environment
  without production data and agreed pages>; an authenticated session: a test account.

**Approval expected**: an explicit agreement, in the language of your choice (for example "plan
approved"), with the optional migrations checked, to start the migration.
