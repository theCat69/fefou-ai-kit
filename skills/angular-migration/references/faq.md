# FAQ: common errors of an Angular migration

Symptoms met when running the angular_migration_guidelines.mjs script or ng update, with their
likely cause. The sections cited are those of SKILL.md.

| Symptom | Likely cause | Fix |
|---|---|---|
| The script exits with code 2 (download impossible) | Network or proxy | Proxy: set HTTPS_PROXY; the script uses it if Node.js knows the --use-env-proxy option (otherwise a "WARNING" message); failing that, section 3, "Without network" |
| The script exits with code 1, "unknown field" | The official guide's format changed | Tell the user; update the script; meanwhile, use the guide on the site |
| "target version N missing from the data" | Version not released yet, or a ref too old | Check the released version; `--ref main` |
| ng update: "Repository is not clean" | Uncommitted changes | ng update changes files: review the diff of the previous step, commit it, run again, then review the new changes |
| npm ERESOLVE during ng update | Incompatible third-party library | Section 6, third-party libraries |
| "The Angular CLI requires a minimum Node.js version" | Node.js too old for the target version | Change Node.js (section 6, point 2) |
| "no stable N.x.x branch" | Version N not released yet | Check the released version with the user |
| "migration … missing in Angular N" | Migration added after the target version or removed, or an unknown name | Do not run it; name and command in the list of the `migrations` command |
