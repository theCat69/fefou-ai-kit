---
max_turns: 6
allowed_tools: [Read, Glob, Grep, Skill]
---

I ran `/code-review` on my branch: it reviewed the commits `3f2a91c..8b7d4e0` (nothing was uncommitted). I fixed its two findings in two commits. The first one is already done (`fix(cache): evict expired entries before insert`). Here is the staged diff of the second and last one:

```diff
--- a/src/cache/store.rs
+++ b/src/cache/store.rs
@@ -40,7 +40,7 @@ impl Store {
     pub fn get(&self, key: &str) -> Option<&Entry> {
-        self.entries.get(key)
+        self.entries.get(key).filter(|e| !e.is_expired())
     }
```

Write the commit message for this last commit. Reply with the commit message only.
