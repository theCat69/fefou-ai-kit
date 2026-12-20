//! End-to-end tests: run the real `fak` binary against a throwaway git repo of skills.
//! Nothing touches your real `~/.claude` or cache: everything lives in a temp folder.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command as StdCommand,
};

use assert_cmd::Command;
use serde_json::Value;
use tempfile::TempDir;

struct Env {
    tmp: TempDir,
}

impl Env {
    /// A skills repo with `alpha` 1.0.0 and `beta` 0.1.0 (which has a script).
    fn new() -> Self {
        let env = Self {
            tmp: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(env.project().join(".git")).unwrap();
        env.write_skill("alpha", "1.0.0", &[("1.0.0", "First version.")]);
        env.write_skill("beta", "0.1.0", &[("0.1.0", "First version.")]);
        let script = env.upstream().join("skills/beta/scripts/run.sh");
        fs::create_dir_all(script.parent().unwrap()).unwrap();
        fs::write(script, "echo beta\n").unwrap();

        env.git(&["init", "--quiet", "-b", "main"]);
        env.commit("initial");
        env
    }

    fn upstream(&self) -> PathBuf {
        self.tmp.path().join("upstream")
    }
    fn claude(&self) -> PathBuf {
        self.tmp.path().join("home/.claude")
    }
    fn project(&self) -> PathBuf {
        self.tmp.path().join("project")
    }

    /// `fak` with every path redirected into the temp folder, run from the project.
    fn fak(&self) -> Command {
        let mut cmd = Command::cargo_bin("fak").unwrap();
        cmd.current_dir(self.project())
            .env("FAK_REPO", format!("file://{}", self.upstream().display()))
            .env("FAK_CACHE_DIR", self.tmp.path().join("cache"))
            .env("CLAUDE_CONFIG_DIR", self.claude())
            .env("NO_COLOR", "1");
        cmd
    }

    fn stdout(&self, args: &[&str]) -> String {
        let out = self.fak().args(args).assert().success();
        String::from_utf8(out.get_output().stdout.clone()).unwrap()
    }

    fn stderr_of_failure(&self, args: &[&str]) -> String {
        let out = self.fak().args(args).assert().failure();
        String::from_utf8(out.get_output().stderr.clone()).unwrap()
    }

    fn write_skill(&self, name: &str, version: &str, entries: &[(&str, &str)]) {
        let dir = self.upstream().join("skills").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            format!(
                "---\nname: {name}\ndescription: The {name} skill.\nmetadata:\n  version: {version}\n---\n\n# {name}\n"
            ),
        )
        .unwrap();
        let mut changelog = String::from("# Changelog\n");
        for (version, text) in entries {
            changelog.push_str(&format!("\n## [{version}] - 2026-12-20\n- {text}\n"));
        }
        fs::write(dir.join("CHANGELOG.md"), changelog).unwrap();
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "-m",
            message,
        ]);
    }

    fn git(&self, args: &[&str]) {
        fs::create_dir_all(self.upstream()).unwrap();
        let status = StdCommand::new("git")
            .args(args)
            .current_dir(self.upstream())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    }

    fn state(&self, claude_dir: &Path) -> Value {
        let json = fs::read_to_string(claude_dir.join("fefou-ai-kit.json")).unwrap();
        serde_json::from_str(&json).unwrap()
    }
}

#[test]
fn list_shows_available_skills() {
    let env = Env::new();
    let out = env.stdout(&["list"]);
    assert!(out.contains("alpha"), "{out}");
    assert!(out.contains("beta"), "{out}");
    assert!(out.contains("not installed"), "{out}");
}

#[test]
fn install_copies_files_and_records_state() {
    let env = Env::new();
    let out = env.stdout(&["install", "alpha", "beta"]);
    assert!(out.contains("installed alpha 1.0.0"), "{out}");

    let skills = env.claude().join("skills");
    assert!(skills.join("alpha/SKILL.md").is_file());
    assert!(skills.join("beta/scripts/run.sh").is_file());
    assert!(!skills.join(".fak-new-alpha").exists());

    let state = env.state(&env.claude());
    assert_eq!(state["skills"]["alpha"]["version"], "1.0.0");
    assert!(
        state["skills"]["beta"]["hash"]
            .as_str()
            .unwrap()
            .starts_with("sha256:")
    );

    let out = env.stdout(&["list"]);
    assert_eq!(out.matches("up to date").count(), 2, "{out}");

    // Installing again is a no-op.
    let out = env.stdout(&["install", "alpha"]);
    assert!(out.contains("already installed"), "{out}");
}

#[test]
fn unknown_skill_installs_nothing() {
    let env = Env::new();
    let err = env.stderr_of_failure(&["install", "alpha", "nope"]);
    assert!(err.contains("unknown skill `nope`"), "{err}");
    assert!(!env.claude().join("skills/alpha").exists());
}

#[test]
fn new_version_upstream_shows_as_outdated() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);

    env.write_skill(
        "alpha",
        "1.1.0",
        &[("1.1.0", "Better."), ("1.0.0", "First version.")],
    );
    env.commit("alpha 1.1.0");

    // The cache is fresh, so without --refresh fak doesn't see the new commit yet.
    assert!(env.stdout(&["list"]).contains("up to date"));

    let out = env.stdout(&["--refresh", "list"]);
    assert!(out.contains("outdated"), "{out}");

    let info = env.stdout(&["info", "alpha"]);
    assert!(info.contains("1.1.0 2026-12-20  new"), "{info}");
    assert!(info.contains("- Better."), "{info}");

    let out = env.stdout(&["install", "alpha"]);
    assert!(out.contains("run `fak update alpha`"), "{out}");
}

#[test]
fn local_edits_are_detected_and_protect_uninstall() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    fs::write(env.claude().join("skills/alpha/SKILL.md"), "my edits").unwrap();

    assert!(env.stdout(&["list"]).contains("modified locally"));

    let err = env.stderr_of_failure(&["uninstall", "alpha"]);
    assert!(err.contains("modified locally"), "{err}");
    assert!(env.claude().join("skills/alpha").exists());

    env.stdout(&["uninstall", "--force", "alpha"]);
    assert!(!env.claude().join("skills/alpha").exists());
    assert_eq!(env.state(&env.claude())["skills"], serde_json::json!({}));
}

#[test]
fn folders_not_installed_by_fak_are_left_alone() {
    let env = Env::new();
    let mine = env.claude().join("skills/alpha");
    fs::create_dir_all(&mine).unwrap();
    fs::write(mine.join("SKILL.md"), "hand-made").unwrap();

    let err = env.stderr_of_failure(&["install", "alpha"]);
    assert!(err.contains("not installed by fak"), "{err}");
    let err = env.stderr_of_failure(&["uninstall", "alpha"]);
    assert!(err.contains("not installed by fak"), "{err}");
    assert_eq!(
        fs::read_to_string(mine.join("SKILL.md")).unwrap(),
        "hand-made"
    );

    env.stdout(&["install", "--force", "alpha"]);
    assert_ne!(
        fs::read_to_string(mine.join("SKILL.md")).unwrap(),
        "hand-made"
    );
}

#[test]
fn project_scope_installs_at_the_git_root() {
    let env = Env::new();
    let sub = env.project().join("src/deep");
    fs::create_dir_all(&sub).unwrap();

    env.fak()
        .current_dir(&sub)
        .args(["install", "--project", "beta"])
        .assert()
        .success();

    let project_claude = env.project().join(".claude");
    assert!(project_claude.join("skills/beta/SKILL.md").is_file());
    assert_eq!(
        env.state(&project_claude)["skills"]["beta"]["version"],
        "0.1.0"
    );
    assert!(!env.claude().join("skills/beta").exists());
}

#[test]
fn list_json_is_machine_readable() {
    let env = Env::new();
    env.stdout(&["install", "beta"]);

    let rows: Value = serde_json::from_str(&env.stdout(&["list", "--json"])).unwrap();
    assert_eq!(
        rows,
        serde_json::json!([
            { "name": "alpha", "installed": null, "available": "1.0.0",
              "status": "not installed", "modified": false, "pinned": false },
            { "name": "beta", "installed": "0.1.0", "available": "0.1.0",
              "status": "up to date", "modified": false, "pinned": false },
        ])
    );
}

// ---- M3: outdated, update, pin, rollback ----

impl Env {
    /// Publishes alpha 1.1.0 upstream; callers pass `--refresh` to see it.
    fn release_alpha_1_1(&self) {
        self.write_skill(
            "alpha",
            "1.1.0",
            &[("1.1.0", "Better."), ("1.0.0", "First version.")],
        );
        self.commit("alpha 1.1.0");
    }

    fn installed_version(&self, name: &str) -> Value {
        self.state(&self.claude())["skills"][name]["version"].clone()
    }

    fn skill_md(&self, name: &str) -> String {
        fs::read_to_string(self.claude().join("skills").join(name).join("SKILL.md")).unwrap()
    }
}

#[test]
fn outdated_lists_changes_since_installed_version() {
    let env = Env::new();
    env.stdout(&["install", "alpha", "beta"]);
    assert!(env.stdout(&["outdated"]).contains("up to date"));

    env.release_alpha_1_1();
    let out = env.stdout(&["--refresh", "outdated"]);
    assert!(out.contains("alpha 1.0.0 → 1.1.0"), "{out}");
    assert!(out.contains("- Better."), "{out}");
    assert!(!out.contains("First version"), "{out}");
    assert!(!out.contains("beta"), "{out}");

    let json: Value = serde_json::from_str(&env.stdout(&["outdated", "--json"])).unwrap();
    assert_eq!(json[0]["name"], "alpha");
    assert_eq!(json[0]["changes"][0]["version"], "1.1.0");
    assert_eq!(json[0]["changes"].as_array().unwrap().len(), 1);
}

#[test]
fn update_without_terminal_needs_a_choice() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    env.release_alpha_1_1();

    let err = env.stderr_of_failure(&["--refresh", "update"]);
    assert!(err.contains("fak update --all"), "{err}");
    let err = env.stderr_of_failure(&["update", "alpha"]);
    assert!(err.contains("--yes"), "{err}");
    assert_eq!(env.installed_version("alpha"), "1.0.0");
}

#[test]
fn update_replaces_files_and_keeps_a_backup() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    env.release_alpha_1_1();

    let out = env.stdout(&["--refresh", "update", "--yes"]);
    assert!(out.contains("updated alpha 1.0.0 → 1.1.0"), "{out}");
    assert!(env.skill_md("alpha").contains("version: 1.1.0"));

    let state = env.state(&env.claude());
    assert_eq!(state["skills"]["alpha"]["version"], "1.1.0");
    assert_eq!(state["skills"]["alpha"]["previous"]["version"], "1.0.0");

    // The backup lives outside skills/, where Claude Code won't load it.
    let backup = env.claude().join("fefou-ai-kit/backups/alpha/SKILL.md");
    assert!(
        fs::read_to_string(backup)
            .unwrap()
            .contains("version: 1.0.0")
    );
    let in_skills: Vec<_> = fs::read_dir(env.claude().join("skills"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(in_skills, ["alpha"]);

    assert!(env.stdout(&["list"]).contains("up to date"));
}

#[test]
fn pinned_skills_are_skipped_by_update_all_but_not_by_name() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    env.stdout(&["pin", "alpha"]);
    env.release_alpha_1_1();

    let out = env.stdout(&["--refresh", "update", "--all", "--yes"]);
    assert!(out.contains("skipping alpha: pinned"), "{out}");
    assert_eq!(env.installed_version("alpha"), "1.0.0");
    assert!(env.stdout(&["list"]).contains("outdated, pinned"));

    env.stdout(&["update", "alpha", "--yes"]);
    assert_eq!(env.installed_version("alpha"), "1.1.0");
    assert_eq!(env.state(&env.claude())["skills"]["alpha"]["pinned"], true);

    env.stdout(&["unpin", "alpha"]);
    assert_eq!(env.state(&env.claude())["skills"]["alpha"]["pinned"], false);
}

#[test]
fn modified_skills_are_skipped_unless_forced() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    let path = env.claude().join("skills/alpha/SKILL.md");
    fs::write(&path, "my edits").unwrap();
    env.release_alpha_1_1();

    let out = env
        .fak()
        .args(["--refresh", "update", "--yes"])
        .assert()
        .success();
    let err = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(err.contains("skipped alpha: modified locally"), "{err}");
    assert_eq!(env.skill_md("alpha"), "my edits");

    env.stdout(&["update", "--yes", "--force"]);
    assert_eq!(env.installed_version("alpha"), "1.1.0");

    // The edits were not lost: rollback brings them back, still flagged as modified.
    env.stdout(&["rollback", "alpha"]);
    assert_eq!(env.skill_md("alpha"), "my edits");
    assert!(env.stdout(&["list"]).contains("modified locally"));
}

#[test]
fn rollback_swaps_and_can_be_undone() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    let err = env.stderr_of_failure(&["rollback", "alpha"]);
    assert!(err.contains("no earlier version"), "{err}");

    env.release_alpha_1_1();
    env.stdout(&["--refresh", "update", "alpha", "--yes"]);

    let out = env.stdout(&["rollback", "alpha"]);
    assert!(out.contains("rolled back alpha 1.1.0 → 1.0.0"), "{out}");
    assert!(out.contains("fak pin alpha"), "{out}");
    assert!(env.skill_md("alpha").contains("version: 1.0.0"));
    assert_eq!(env.installed_version("alpha"), "1.0.0");
    assert!(env.stdout(&["list"]).contains("outdated"));

    env.stdout(&["rollback", "alpha"]);
    assert!(env.skill_md("alpha").contains("version: 1.1.0"));
    assert_eq!(env.installed_version("alpha"), "1.1.0");
}

#[test]
fn uninstall_also_removes_the_backup() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    env.release_alpha_1_1();
    env.stdout(&["--refresh", "update", "--yes"]);

    env.stdout(&["uninstall", "alpha"]);
    assert!(!env.claude().join("fefou-ai-kit/backups/alpha").exists());
}

#[test]
fn naming_a_skill_twice_keeps_the_right_backup() {
    let env = Env::new();
    env.stdout(&["install", "alpha", "alpha"]);
    fs::write(env.claude().join("skills/alpha/SKILL.md"), "my edits").unwrap();
    env.release_alpha_1_1();

    let out = env.stdout(&["--refresh", "update", "alpha", "alpha", "--yes", "--force"]);
    assert_eq!(out.matches("updated alpha").count(), 1, "{out}");

    env.stdout(&["rollback", "alpha"]);
    assert_eq!(env.skill_md("alpha"), "my edits");
}

#[cfg(unix)]
#[test]
fn a_symlink_in_one_installed_skill_does_not_break_the_others() {
    let env = Env::new();
    env.stdout(&["install", "alpha", "beta"]);
    let link = env.claude().join("skills/alpha/notes");
    std::os::unix::fs::symlink(env.tmp.path(), link).unwrap();

    let out = env.fak().arg("list").assert().success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(stderr.contains("is a symlink"), "{stderr}");
    assert!(stdout.contains("modified locally"), "{stdout}");
    assert!(stdout.contains("beta"), "{stdout}");

    let err = env.stderr_of_failure(&["uninstall", "alpha"]);
    assert!(err.contains("use --force"), "{err}");
    env.stdout(&["uninstall", "alpha", "--force"]);
    assert!(env.tmp.path().exists(), "the link target must survive");
}

#[test]
fn a_relative_repo_path_is_resolved_from_the_working_folder() {
    let env = Env::new();
    let run = || {
        let out = env
            .fak()
            .env("FAK_REPO", "../upstream")
            .arg("list")
            .assert()
            .success();
        let o = out.get_output();
        let (stdout, stderr) = (o.stdout.clone(), o.stderr.clone());
        (
            String::from_utf8(stdout).unwrap(),
            String::from_utf8(stderr).unwrap(),
        )
    };

    let (out, err) = run();
    assert!(out.contains("alpha"), "{out}");
    assert!(err.contains("Downloading"), "{err}");
    // The same repo is recognized next time: no new download.
    let (_, err) = run();
    assert!(!err.contains("Downloading"), "{err}");
}
