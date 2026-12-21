# ESLint rules that protect Angular modernizations

A modernization (OnPush, zoneless, signals, standalone, control flow…) only holds if linting
prevents going back: a developer, human or agent, who reintroduces the old model sees the error at
lint time, locally and in continuous integration.

## Contents

- Tooling
- Rule per modernization
- Sample configuration
- Limits

## Tooling

- `eslint` ("flat" configuration, eslint.config.js), `typescript-eslint` and `angular-eslint`.
- angular-eslint's major version = Angular's major version. Without a linter in the project:
  `ng add angular-eslint@<Angular major>` (without a number, ng add takes the latest version,
  aligned with the latest Angular). Installation only with the user's approval: it adds
  dependencies, an eslint.config.js file and a lint target in angular.json.
- Upgrading: angular-eslint follows Angular, at each jump (same major version).

## Rule per modernization

"Recommended" column: active in the `tsRecommended` or `templateRecommended` configurations (seen
with angular-eslint 22.6.0); otherwise, add it in `rules`.

| Modernization | Rule | Recommended |
|---|---|---|
| OnPush | `@angular-eslint/prefer-on-push-component-change-detection` | yes |
| Standalone | `@angular-eslint/prefer-standalone` | yes |
| inject() | `@angular-eslint/prefer-inject` | yes |
| Control flow | `@angular-eslint/template/prefer-control-flow` | yes |
| Signal inputs and queries | `@angular-eslint/prefer-signals` | no |
| outputs | `@angular-eslint/prefer-output-emitter-ref` | no |
| model() for two-way binding | `@angular-eslint/prefer-signal-model` | no |
| ngClass, ngStyle | `@angular-eslint/template/prefer-class-binding`, `template/prefer-style-binding` | no |
| Self-closing tags | `@angular-eslint/template/prefer-self-closing-tags` | no |
| Zoneless | no angular-eslint rule: ESLint's `no-restricted-imports` and `no-restricted-syntax` (below) | — |
| No experimental or developer preview API | `@angular-eslint/no-experimental`, `no-developer-preview` | no |

Before citing a rule, check that it exists in the installed version and read its page (its
behavior changes with Angular). List the rule files, without loading the packages (no running the
project's code before the plan is approved):

```bash
ls node_modules/@angular-eslint/eslint-plugin/dist/rules | grep '\.js$'
ls node_modules/@angular-eslint/eslint-plugin-template/dist/rules | grep '\.js$'
```

Rule pages: https://github.com/angular-eslint/angular-eslint/tree/main/packages/eslint-plugin/docs/rules
and https://github.com/angular-eslint/angular-eslint/tree/main/packages/eslint-plugin-template/docs/rules

**OnPush from Angular 22**: the rule reports components with `ChangeDetectionStrategy.Eager` (or
`Default`), including those ng update marked Eager. With the recommended configuration, linting
therefore fails until the OnPush modernization is done. `--fix` does not remove Eager: each
component is reviewed by hand. If the user keeps Eager for now, set the rule to `warn` with their
approval, never turn it off silently.

## Sample configuration

Example eslint.config.js (tried with ESLint 10, typescript-eslint 8 and angular-eslint 22.6.0):
keep the project's existing configuration and add only the rules of the modernizations done.

```js
// @ts-check
const eslint = require("@eslint/js");
const tseslint = require("typescript-eslint");
const angular = require("angular-eslint");

module.exports = tseslint.config(
  {
    files: ["src/**/*.ts"],
    extends: [eslint.configs.recommended, ...tseslint.configs.recommended, ...angular.configs.tsRecommended],
    processor: angular.processInlineTemplates,
    rules: {
      // Zoneless: no going back to ZoneJS.
      "no-restricted-imports": ["error", {
        paths: [
          { name: "@angular/core", importNames: ["provideZoneChangeDetection"], message: "Zoneless application: do not turn ZoneJS back on." },
          { name: "zone.js", message: "Zoneless application: ZoneJS was removed." },
          { name: "zone.js/testing", message: "Zoneless application: ZoneJS was removed." },
        ],
      }],
      // Zoneless: NgZone APIs that no longer follow rendering (angular.dev zoneless guide).
      "no-restricted-syntax": ["error", {
        selector: "MemberExpression[property.name=/^(onMicrotaskEmpty|onUnstable|onStable)$/]",
        message: "Without ZoneJS, the NgZone.onMicrotaskEmpty, onUnstable and onStable observables no longer emit: use afterNextRender or afterEveryRender.",
      }, {
        selector: "MemberExpression[property.name='isStable']",
        message: "Without ZoneJS, the NgZone.isStable boolean no longer reflects the application's stability: rethink what the test must detect (rendering done: afterNextRender; pending tasks: PendingTasks).",
      }],
      // Optional migrations done.
      "@angular-eslint/prefer-signals": "error",
      "@angular-eslint/prefer-output-emitter-ref": "error",
    },
  },
  {
    files: ["src/**/*.html"],
    // templateAccessibility: add it for a new project; during a migration, only if it is already
    // used or asked for (its findings are unrelated to the migration).
    extends: [...angular.configs.templateRecommended],
    rules: { "@angular-eslint/template/prefer-self-closing-tags": "error" },
  },
);
```

## Limits

- ESLint does not read angular.json: zone.js coming back in the `polyfills` escapes it. Point it
  out, and check it in code review.
- Builder, Vitest and Signal Forms have no rule: they belong to configuration or to the choice of
  libraries.
- A rule only protects if linting blocks: a `lint` script without `--force`, run in continuous
  integration. Propose it to the user without changing the pipeline unasked.
- `no-restricted-syntax` finds properties by name: another object with an `isStable` or `onStable`
  property is reported too; then add a justified `eslint-disable-next-line` comment.
