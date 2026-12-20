---
max_turns: 6
allowed_tools: [Read, Glob, Grep, Skill]
---

I just fixed a bug: our config loader crashed when a config file used Windows line endings. Here is the staged diff:

```diff
--- a/src/config/parser.rs
+++ b/src/config/parser.rs
@@ -12,7 +12,7 @@ pub fn parse(text: &str) -> Result<Config> {
-    for line in text.split('\n') {
+    for line in text.lines() {
         let (key, value) = line.split_once('=').ok_or(Error::Syntax)?;
```

Write the commit message for this change. Reply with the commit message only.
