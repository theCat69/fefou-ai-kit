---
max_turns: 30
allowed_tools: [Read, Glob, Grep, Bash, Skill]
---

I want to move my Angular app from 16 to 19. Don't change anything yet: I only want the plan.

The project is not in this folder, so here is what you need from it. Node.js 18.19.0 is active, the working tree is clean on `main`, and I develop on Linux.

package.json:

```json
{
  "name": "shop-admin",
  "scripts": {
    "start": "ng serve",
    "build": "ng build",
    "test": "ng test --watch=false",
    "lint": "ng lint"
  },
  "dependencies": {
    "@angular/animations": "^16.2.0",
    "@angular/cdk": "^16.2.0",
    "@angular/common": "^16.2.0",
    "@angular/core": "^16.2.0",
    "@angular/forms": "^16.2.0",
    "@angular/material": "^16.2.0",
    "@angular/platform-browser": "^16.2.0",
    "@angular/router": "^16.2.0",
    "rxjs": "~7.8.0",
    "zone.js": "~0.13.0"
  },
  "devDependencies": {
    "@angular-devkit/build-angular": "^16.2.0",
    "@angular-eslint/builder": "16.3.1",
    "@angular/cli": "^16.2.0",
    "@angular/compiler-cli": "^16.2.0",
    "karma": "~6.4.0",
    "typescript": "~5.1.3"
  }
}
```

angular.json uses the `@angular-devkit/build-angular:browser` builder, zone.js is in the polyfills, the components have no `changeDetection`, and the forms are reactive forms.
