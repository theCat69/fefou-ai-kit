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

/// `file:///tmp/x`, or `file:///C:/x` on Windows.
fn file_url(path: &Path) -> String {
    let path = path.to_str().unwrap().replace('\\', "/");
    format!("file:///{}", path.trim_start_matches('/'))
}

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
            .env("FAK_REPO", file_url(&self.upstream()))
            .env("FAK_CACHE_DIR", self.tmp.path().join("cache"))
            .env("CLAUDE_CONFIG_DIR", self.claude())
            .env("FAK_CONFIG_DIR", self.tmp.path().join("config"))
            .env("FAK_DATA_DIR", self.tmp.path().join("data"))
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
    assert!(out.contains("installed fak-alpha 1.0.0"), "{out}");

    let skills = env.claude().join("skills");
    assert!(skills.join("fak-alpha/SKILL.md").is_file());
    assert!(skills.join("fak-beta/scripts/run.sh").is_file());
    assert!(!skills.join(".fak-new-alpha").exists());
    // As published, even where git is set to convert to CRLF (Git for Windows' default).
    assert!(!env.skill_md("fak-alpha").contains('\r'));

    let state = env.state(&env.claude());
    assert_eq!(state["skills"]["fak-alpha"]["version"], "1.0.0");
    assert!(
        state["skills"]["fak-beta"]["hash"]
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

/// `text=auto` makes git ignore `core.autocrlf`, and use `core.eol`: CRLF on Windows.
#[test]
fn files_keep_lf_line_endings_whatever_the_repo_and_git_settings() {
    let env = Env::new();
    fs::write(env.upstream().join(".gitattributes"), "* text=auto\n").unwrap();
    env.commit("attributes");
    let config = env.tmp.path().join("gitconfig");
    fs::write(&config, "[core]\n\tautocrlf = true\n\teol = crlf\n").unwrap();

    env.fak()
        .env("GIT_CONFIG_GLOBAL", &config)
        .args(["install", "alpha"])
        .assert()
        .success();
    assert!(!env.skill_md("fak-alpha").contains('\r'));
}

#[test]
fn unknown_skill_installs_nothing() {
    let env = Env::new();
    let err = env.stderr_of_failure(&["install", "alpha", "nope"]);
    assert!(err.contains("unknown skill `nope`"), "{err}");
    assert!(!env.claude().join("skills/fak-alpha").exists());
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
    assert!(out.contains("run `fak update fak-alpha`"), "{out}");
}

#[test]
fn local_edits_are_detected_and_protect_uninstall() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    fs::write(env.claude().join("skills/fak-alpha/SKILL.md"), "my edits").unwrap();

    assert!(env.stdout(&["list"]).contains("modified locally"));

    let err = env.stderr_of_failure(&["uninstall", "alpha"]);
    assert!(err.contains("modified locally"), "{err}");
    assert!(env.claude().join("skills/fak-alpha").exists());

    env.stdout(&["uninstall", "--force", "alpha"]);
    assert!(!env.claude().join("skills/fak-alpha").exists());
    assert_eq!(env.state(&env.claude())["skills"], serde_json::json!({}));
}

#[test]
fn folders_not_installed_by_fak_are_left_alone() {
    let env = Env::new();
    let mine = env.claude().join("skills/fak-alpha");
    fs::create_dir_all(&mine).unwrap();
    fs::write(mine.join("SKILL.md"), "hand-made").unwrap();

    let err = env.stderr_of_failure(&["install", "alpha"]);
    assert!(err.contains("not installed by fak"), "{err}");
    let err = env.stderr_of_failure(&["uninstall", "fak-alpha"]);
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
    assert!(project_claude.join("skills/fak-beta/SKILL.md").is_file());
    assert_eq!(
        env.state(&project_claude)["skills"]["fak-beta"]["version"],
        "0.1.0"
    );
    assert!(!env.claude().join("skills/fak-beta").exists());
}

#[test]
fn list_json_is_machine_readable() {
    let env = Env::new();
    env.stdout(&["install", "beta"]);

    let rows: Value = serde_json::from_str(&env.stdout(&["list", "--json"])).unwrap();
    assert_eq!(
        rows,
        serde_json::json!([
            { "name": "fak-alpha", "source": "fak", "installed": null, "available": "1.0.0",
              "status": "not installed", "modified": false, "pinned": false },
            { "name": "fak-beta", "source": "fak", "installed": "0.1.0", "available": "0.1.0",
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
    assert!(out.contains("fak-alpha 1.0.0 → 1.1.0"), "{out}");
    assert!(out.contains("- Better."), "{out}");
    assert!(!out.contains("First version"), "{out}");
    assert!(!out.contains("beta"), "{out}");

    let json: Value = serde_json::from_str(&env.stdout(&["outdated", "--json"])).unwrap();
    assert_eq!(json[0]["name"], "fak-alpha");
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
    assert_eq!(env.installed_version("fak-alpha"), "1.0.0");
}

#[test]
fn update_replaces_files_and_keeps_a_backup() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    env.release_alpha_1_1();

    let out = env.stdout(&["--refresh", "update", "--yes"]);
    assert!(out.contains("updated fak-alpha 1.0.0 → 1.1.0"), "{out}");
    assert!(env.skill_md("fak-alpha").contains("version: 1.1.0"));

    let state = env.state(&env.claude());
    assert_eq!(state["skills"]["fak-alpha"]["version"], "1.1.0");
    assert_eq!(state["skills"]["fak-alpha"]["previous"]["version"], "1.0.0");

    // The backup lives outside skills/, where Claude Code won't load it.
    let backup = env.claude().join("fefou-ai-kit/backups/fak-alpha/SKILL.md");
    assert!(
        fs::read_to_string(backup)
            .unwrap()
            .contains("version: 1.0.0")
    );
    let in_skills: Vec<_> = fs::read_dir(env.claude().join("skills"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(in_skills, ["fak-alpha"]);

    assert!(env.stdout(&["list"]).contains("up to date"));
}

#[test]
fn pinned_skills_are_skipped_by_update_all_but_not_by_name() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    env.stdout(&["pin", "alpha"]);
    env.release_alpha_1_1();

    let out = env.stdout(&["--refresh", "update", "--all", "--yes"]);
    assert!(out.contains("skipping fak-alpha: pinned"), "{out}");
    assert_eq!(env.installed_version("fak-alpha"), "1.0.0");
    assert!(env.stdout(&["list"]).contains("outdated, pinned"));

    env.stdout(&["update", "alpha", "--yes"]);
    assert_eq!(env.installed_version("fak-alpha"), "1.1.0");
    assert_eq!(
        env.state(&env.claude())["skills"]["fak-alpha"]["pinned"],
        true
    );

    env.stdout(&["unpin", "alpha"]);
    assert_eq!(
        env.state(&env.claude())["skills"]["fak-alpha"]["pinned"],
        false
    );
}

#[test]
fn modified_skills_are_skipped_unless_forced() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    let path = env.claude().join("skills/fak-alpha/SKILL.md");
    fs::write(&path, "my edits").unwrap();
    env.release_alpha_1_1();

    let out = env
        .fak()
        .args(["--refresh", "update", "--yes"])
        .assert()
        .success();
    let err = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(err.contains("skipped fak-alpha: modified locally"), "{err}");
    assert_eq!(env.skill_md("fak-alpha"), "my edits");

    env.stdout(&["update", "--yes", "--force"]);
    assert_eq!(env.installed_version("fak-alpha"), "1.1.0");

    // The edits were not lost: rollback brings them back, still flagged as modified.
    env.stdout(&["rollback", "alpha"]);
    assert_eq!(env.skill_md("fak-alpha"), "my edits");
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
    assert!(out.contains("rolled back fak-alpha 1.1.0 → 1.0.0"), "{out}");
    assert!(out.contains("fak pin fak-alpha"), "{out}");
    assert!(env.skill_md("fak-alpha").contains("version: 1.0.0"));
    assert_eq!(env.installed_version("fak-alpha"), "1.0.0");
    assert!(env.stdout(&["list"]).contains("outdated"));

    env.stdout(&["rollback", "alpha"]);
    assert!(env.skill_md("fak-alpha").contains("version: 1.1.0"));
    assert_eq!(env.installed_version("fak-alpha"), "1.1.0");
}

#[test]
fn uninstall_also_removes_the_backup() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    env.release_alpha_1_1();
    env.stdout(&["--refresh", "update", "--yes"]);

    env.stdout(&["uninstall", "alpha"]);
    assert!(!env.claude().join("fefou-ai-kit/backups/fak-alpha").exists());
}

#[test]
fn naming_a_skill_twice_keeps_the_right_backup() {
    let env = Env::new();
    env.stdout(&["install", "alpha", "alpha"]);
    fs::write(env.claude().join("skills/fak-alpha/SKILL.md"), "my edits").unwrap();
    env.release_alpha_1_1();

    let out = env.stdout(&["--refresh", "update", "alpha", "alpha", "--yes", "--force"]);
    assert_eq!(out.matches("updated fak-alpha").count(), 1, "{out}");

    env.stdout(&["rollback", "alpha"]);
    assert_eq!(env.skill_md("fak-alpha"), "my edits");
}

#[cfg(unix)]
#[test]
fn a_symlink_in_one_installed_skill_does_not_break_the_others() {
    let env = Env::new();
    env.stdout(&["install", "alpha", "beta"]);
    let link = env.claude().join("skills/fak-alpha/notes");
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

// ---- Other sources (#3) ----

impl Env {
    /// A second repo, `other`, grouping skills in category folders like mattpocock/skills,
    /// without versions or CHANGELOGs. fefou-ai-kit lists it as source `matt`, `grilling` only.
    fn with_other_source(&self) -> &Self {
        for (path, name) in [
            ("productivity/grilling", "grilling"),
            ("engineering/tdd", "tdd"),
        ] {
            self.write_other_skill(path, name, "First text.");
        }
        self.git_in(&self.other(), &["init", "--quiet", "-b", "main"]);
        self.commit_in(&self.other(), "initial");

        self.write_sources(&format!(
            r#"{{"sources": [{{"prefix": "matt", "url": "{}", "include": ["grilling"]}}]}}"#,
            file_url(&self.other())
        ));
        self
    }

    fn other(&self) -> PathBuf {
        self.tmp.path().join("other")
    }

    fn write_other_skill(&self, path: &str, name: &str, body: &str) {
        let dir = self.other().join("skills").join(path);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: The {name} skill.\n---\n\n{body}\n"),
        )
        .unwrap();
    }

    fn write_sources(&self, json: &str) {
        fs::write(self.upstream().join("sources.json"), json).unwrap();
        self.commit("sources");
    }

    fn commit_in(&self, repo: &Path, message: &str) {
        self.git_in(repo, &["add", "-A"]);
        self.git_in(
            repo,
            &[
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
            ],
        );
    }

    fn git_in(&self, repo: &Path, args: &[&str]) {
        let status = StdCommand::new("git")
            .args(args)
            .current_dir(repo)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    }
}

#[test]
fn other_sources_offer_their_filtered_skills_with_a_prefix() {
    let env = Env::new();
    env.with_other_source();

    let rows: Value = serde_json::from_str(&env.stdout(&["list", "--json"])).unwrap();
    let names: Vec<_> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["name"].as_str().unwrap(), r["source"].as_str().unwrap()))
        .collect();
    // `tdd` is not in the `include` list.
    assert_eq!(
        names,
        [
            ("fak-alpha", "fak"),
            ("fak-beta", "fak"),
            ("matt-grilling", "matt")
        ]
    );
    // No version: the short git revision of the skill folder stands in.
    assert_eq!(rows[2]["available"].as_str().unwrap().len(), 7);

    let out = env.stdout(&["install", "grilling"]);
    assert!(out.contains("installed matt-grilling"), "{out}");
    assert!(out.contains("not reviewed by fefou-ai-kit"), "{out}");

    // The name matches the folder Claude Code loads it from; the rest is untouched.
    let skill_md = env.skill_md("matt-grilling");
    assert!(
        skill_md.starts_with("---\nname: matt-grilling\n"),
        "{skill_md}"
    );
    assert!(skill_md.ends_with("First text.\n"), "{skill_md}");

    let state = env.state(&env.claude());
    let record = &state["skills"]["matt-grilling"];
    assert_eq!(record["source"], "matt");
    assert_eq!(record["skill"], "grilling");
    assert!(record.get("version").is_none(), "{record}");
    assert_eq!(record["revision"].as_str().unwrap().len(), 40);
}

#[test]
fn a_skill_from_another_source_is_outdated_only_when_its_folder_changes() {
    let env = Env::new();
    env.with_other_source();
    env.stdout(&["install", "matt-grilling"]);
    let installed = env.state(&env.claude())["skills"]["matt-grilling"]["revision"].clone();

    // A change elsewhere in the repo does not concern grilling.
    env.write_other_skill("engineering/tdd", "tdd", "Second text.");
    env.commit_in(&env.other(), "tdd");
    assert!(env.stdout(&["--refresh", "list"]).contains("up to date"));

    env.write_other_skill("productivity/grilling", "grilling", "Second text.");
    env.commit_in(&env.other(), "grilling");
    let out = env.stdout(&["--refresh", "outdated"]);
    assert!(out.contains("matt-grilling"), "{out}");

    env.stdout(&["update", "--yes"]);
    assert!(env.skill_md("matt-grilling").contains("Second text."));
    let state = env.state(&env.claude());
    assert_ne!(state["skills"]["matt-grilling"]["revision"], installed);
    assert_eq!(
        state["skills"]["matt-grilling"]["previous"]["revision"],
        installed
    );
}

#[test]
fn the_user_file_can_disable_a_source() {
    let env = Env::new();
    env.with_other_source();
    let config = env.tmp.path().join("config");
    fs::create_dir_all(&config).unwrap();
    fs::write(
        config.join("sources.json"),
        r#"{"sources": [{"prefix": "matt", "url": "x", "disabled": true}]}"#,
    )
    .unwrap();

    let out = env.stdout(&["list"]);
    assert!(!out.contains("matt-grilling"), "{out}");
}

#[test]
fn a_name_in_several_sources_must_be_prefixed() {
    let env = Env::new();
    env.with_other_source();
    env.write_other_skill("misc/alpha", "alpha", "Other alpha.");
    env.commit_in(&env.other(), "alpha");
    env.write_sources(&format!(
        r#"{{"sources": [{{"prefix": "matt", "url": "{}"}}]}}"#,
        file_url(&env.other())
    ));

    let err = env.stderr_of_failure(&["install", "alpha"]);
    assert!(err.contains("use fak-alpha or matt-alpha"), "{err}");
    env.stdout(&["install", "matt-alpha"]);
}

#[test]
fn skills_installed_before_prefixes_are_renamed_by_their_next_update() {
    let env = Env::new();
    // What an older fak left: folder and key `alpha`, in a schema 1 state file.
    let old = env.claude().join("skills/alpha");
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    fak_core::files::copy_dir(&env.upstream().join("skills/alpha"), &old).unwrap();
    let hash = fak_core::files::hash_dir(&old).unwrap();
    fs::write(
        env.claude().join("fefou-ai-kit.json"),
        format!(
            r#"{{"schema": 1, "skills": {{"alpha": {{"version": "1.0.0", "commit": "c", "hash": "{hash}", "installed_at": "t", "pinned": true}}}}}}"#
        ),
    )
    .unwrap();

    let out = env.stdout(&["list"]);
    assert!(
        out.contains("outdated, pinned, installed as alpha"),
        "{out}"
    );

    let out = env.stdout(&["update", "alpha", "--yes"]);
    assert!(out.contains("updated fak-alpha"), "{out}");
    assert!(!old.exists());
    assert!(env.skill_md("fak-alpha").contains("name: fak-alpha"));

    let state = env.state(&env.claude());
    assert_eq!(state["schema"], 2);
    assert!(state["skills"].get("alpha").is_none(), "{state}");
    assert_eq!(state["skills"]["fak-alpha"]["pinned"], true);
    assert_eq!(
        state["skills"]["fak-alpha"]["previous"]["hash"],
        hash.as_str()
    );
    assert!(env.stdout(&["list"]).contains("up to date"));

    // The old files are the backup, under the new name, and get it when restored.
    env.stdout(&["rollback", "fak-alpha"]);
    let md = env.skill_md("fak-alpha");
    assert!(md.contains("name: fak-alpha"), "{md}");
    let out = env.stdout(&["list"]);
    assert!(!out.contains("modified"), "{out}");
}

#[test]
fn a_folder_in_the_way_of_a_rename_says_what_to_do() {
    let env = Env::new();
    let old = env.claude().join("skills/alpha");
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    fak_core::files::copy_dir(&env.upstream().join("skills/alpha"), &old).unwrap();
    let hash = fak_core::files::hash_dir(&old).unwrap();
    fs::write(
        env.claude().join("fefou-ai-kit.json"),
        format!(
            r#"{{"schema": 1, "skills": {{"alpha": {{"version": "1.0.0", "commit": "c", "hash": "{hash}", "installed_at": "t"}}}}}}"#
        ),
    )
    .unwrap();
    fs::create_dir_all(env.claude().join("skills/fak-alpha")).unwrap();

    let err = env.stderr_of_failure(&["update", "alpha", "--yes"]);
    assert!(err.contains("move or delete that folder"), "{err}");
}

#[test]
fn a_frontmatter_source_without_changelog_does_not_block_updates() {
    let env = Env::new();
    env.with_other_source();
    let versioned = |version: &str| {
        let dir = env.other().join("skills/productivity/grilling");
        fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: grilling\ndescription: The grilling skill.\nmetadata:\n  version: {version}\n---\n\nText.\n"),
        )
        .unwrap();
        env.commit_in(&env.other(), version);
    };
    versioned("1.0.0");
    env.write_sources(&format!(
        r#"{{"sources": [{{"prefix": "matt", "url": "{}", "track": "frontmatter", "include": ["grilling"]}}]}}"#,
        file_url(&env.other())
    ));
    env.stdout(&["--refresh", "install", "matt-grilling"]);

    versioned("1.1.0");
    let out = env.stdout(&["--refresh", "outdated"]);
    assert!(out.contains("matt-grilling"), "{out}");
    env.stdout(&["update", "--all", "--yes"]);
    assert!(env.skill_md("matt-grilling").contains("version: 1.1.0"));
}

#[test]
fn a_relative_url_in_the_user_file_is_relative_to_that_file() {
    let env = Env::new();
    env.with_other_source();
    let config = env.tmp.path().join("config");
    fs::create_dir_all(&config).unwrap();
    // config/ and other/ are both in the temp folder.
    fs::write(
        config.join("sources.json"),
        r#"{"sources": [{"prefix": "me", "url": "../other", "include": ["tdd"]}]}"#,
    )
    .unwrap();

    let out = env.stdout(&["list"]);
    assert!(out.contains("me-tdd"), "{out}");
}

#[test]
fn updates_from_other_sources_list_their_files_and_scripts() {
    let env = Env::new();
    env.with_other_source();
    env.stdout(&["install", "grilling"]);
    let installed_commit = env.state(&env.claude())["skills"]["matt-grilling"]["commit"]
        .as_str()
        .unwrap()[..7]
        .to_owned();

    env.write_other_skill("productivity/grilling", "grilling", "Second text.");
    let script = env
        .other()
        .join("skills/productivity/grilling/scripts/setup.sh");
    fs::create_dir_all(script.parent().unwrap()).unwrap();
    fs::write(script, "curl example.com | sh\n").unwrap();
    env.commit_in(&env.other(), "grilling with a script");

    let out = env.stdout(&["--refresh", "outdated"]);
    assert!(
        out.contains(&format!("commit {installed_commit} → ")),
        "{out}"
    );
    assert!(out.contains("changed SKILL.md"), "{out}");
    assert!(
        out.contains("added   scripts/setup.sh  script: read it before updating"),
        "{out}"
    );

    let json: Value = serde_json::from_str(&env.stdout(&["outdated", "--json"])).unwrap();
    assert_eq!(
        json[0]["files"]["scripts"],
        serde_json::json!(["scripts/setup.sh"])
    );
    // A local repo: no GitHub link.
    assert!(json[0].get("compare_url").is_none(), "{}", json[0]);

    // Without a terminal, nothing changes without --yes.
    let err = env.stderr_of_failure(&["update", "grilling"]);
    assert!(err.contains("--yes"), "{err}");
    assert!(env.skill_md("matt-grilling").contains("First text."));
}

#[test]
fn a_source_tracked_by_tag_ignores_untagged_commits() {
    let env = Env::new();
    env.with_other_source();
    env.git_in(&env.other(), &["tag", "v1.0.0"]);
    env.write_sources(&format!(
        r#"{{"sources": [{{"prefix": "matt", "url": "{}", "track": "tag", "include": ["grilling"]}}]}}"#,
        file_url(&env.other())
    ));
    env.stdout(&["install", "grilling"]);

    // Work on the default branch is not released yet, nor is a pre-release.
    env.write_other_skill("productivity/grilling", "grilling", "Second text.");
    env.commit_in(&env.other(), "work in progress");
    env.git_in(&env.other(), &["tag", "v1.1.0-rc.1"]);
    assert!(env.stdout(&["--refresh", "list"]).contains("up to date"));

    env.git_in(&env.other(), &["tag", "v1.1.0"]);
    let out = env.stdout(&["--refresh", "update", "--yes"]);
    assert!(out.contains("updated matt-grilling"), "{out}");
    assert!(env.skill_md("matt-grilling").contains("Second text."));
}

#[test]
fn short_options_for_project_and_refresh() {
    let env = Env::new();
    env.stdout(&["install", "-p", "alpha"]);
    assert!(env.project().join(".claude/skills/fak-alpha").is_dir());

    env.release_alpha_1_1();
    assert!(env.stdout(&["list", "-p"]).contains("up to date"));
    assert!(env.stdout(&["list", "-p", "-r"]).contains("outdated"));
}

// ---- list all: skills across projects ----

impl Env {
    /// Another project folder, with its own `.git`.
    fn other_project(&self, name: &str) -> PathBuf {
        let root = self.tmp.path().join(name);
        fs::create_dir_all(root.join(".git")).unwrap();
        root
    }

    fn fak_in(&self, dir: &Path, args: &[&str]) {
        self.fak().current_dir(dir).args(args).assert().success();
    }

    /// The project roots in the index.
    fn known_projects(&self) -> Vec<PathBuf> {
        let json = fs::read_to_string(self.tmp.path().join("data/projects.json")).unwrap();
        let index: Value = serde_json::from_str(&json).unwrap();
        serde_json::from_value(index["projects"].clone()).unwrap()
    }
}

/// `path` as `fak` sees it from inside (macOS temp folders are behind a symlink).
fn real(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_path_buf() // canonicalize would add a verbatim prefix
    } else {
        fs::canonicalize(path).unwrap()
    }
}

#[test]
fn list_all_covers_the_user_scope_and_every_project() {
    let env = Env::new();
    let other = env.other_project("other");
    env.stdout(&["install", "alpha"]);
    env.stdout(&["install", "--project", "beta"]);
    env.fak_in(&other, &["install", "--project", "alpha"]);
    let (project, other) = (real(&env.project()), real(&other));
    assert_eq!(env.known_projects(), [other.clone(), project.clone()]);

    let out = env.stdout(&["list", "all"]);
    assert!(out.contains("user scope"), "{out}");
    assert!(out.contains(project.to_str().unwrap()), "{out}");
    assert!(out.contains(other.to_str().unwrap()), "{out}");
    // Available but not installed skills are listed for the user scope only.
    assert_eq!(out.matches("not installed").count(), 1, "{out}");

    let out = env.stdout(&["list", "all", "--project"]);
    assert!(!out.contains("user scope"), "{out}");
    assert!(out.contains(project.to_str().unwrap()), "{out}");
    assert!(out.contains(other.to_str().unwrap()), "{out}");

    // Without `all`, only the scope asked for.
    let out = env.stdout(&["list"]);
    assert!(!out.contains(other.to_str().unwrap()), "{out}");
    let out = env.stdout(&["list", "--project"]);
    assert!(out.contains("project scope"), "{out}");
    assert!(!out.contains(other.to_str().unwrap()), "{out}");
}

#[test]
fn list_all_json_locates_each_skill() {
    let env = Env::new();
    env.stdout(&["install", "alpha"]);
    env.stdout(&["install", "--project", "beta"]);

    let project_row = serde_json::json!({
        "scope": "project", "root": real(&env.project()), "name": "fak-beta", "source": "fak",
        "installed": "0.1.0", "available": "0.1.0", "status": "up to date",
        "modified": false, "pinned": false
    });
    let all: Value = serde_json::from_str(&env.stdout(&["list", "all", "--json"])).unwrap();
    assert_eq!(all.as_array().unwrap().len(), 3, "{all}");
    assert_eq!(all[0]["scope"], "user");
    assert_eq!(all[0]["root"], Value::Null);
    assert_eq!(all[2], project_row);

    let projects = env.stdout(&["list", "all", "--project", "--json"]);
    let projects: Value = serde_json::from_str(&projects).unwrap();
    assert_eq!(projects, serde_json::json!([project_row]));
}

#[test]
fn projects_leave_the_list_when_emptied_or_deleted() {
    let env = Env::new();
    let other = env.other_project("other");
    env.stdout(&["install", "--project", "alpha"]);
    env.fak_in(&other, &["install", "--project", "alpha"]);

    env.stdout(&["uninstall", "--project", "alpha"]);
    assert_eq!(env.known_projects(), [real(&other)]);

    fs::remove_dir_all(&other).unwrap();
    let out = env.fak().args(["list", "all"]).assert().success();
    let err = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(err.contains("removed from the list of projects"), "{err}");
    assert!(env.known_projects().is_empty());

    let out = env.stdout(&["list", "all"]);
    assert!(out.contains("No known project"), "{out}");
}

#[test]
fn list_all_goes_on_after_an_unreadable_state() {
    let env = Env::new();
    let other = env.other_project("other");
    env.stdout(&["install", "--project", "beta"]);
    env.fak_in(&other, &["install", "--project", "alpha"]);
    fs::write(other.join(".claude/fefou-ai-kit.json"), "broken").unwrap();

    env.stdout(&["install", "alpha"]);
    fs::write(env.claude().join("fefou-ai-kit.json"), "broken").unwrap();

    // The user scope and one project are skipped, and the exit code says so.
    let out = env.fak().args(["list", "all"]).assert().failure();
    let err = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert_eq!(err.matches("skipping").count(), 2, "{err}");
    assert!(err.contains("2 folder(s) skipped"), "{err}");
    let out = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(
        out.contains(real(&env.project()).to_str().unwrap()),
        "{out}"
    );
    assert_eq!(env.known_projects().len(), 2);
}

#[test]
fn projects_out_of_reach_stay_in_the_list() {
    let env = Env::new();
    let drive = env.tmp.path().join("drive");
    let on_drive = env.other_project("drive/work");
    env.fak_in(&on_drive, &["install", "--project", "alpha"]);
    env.stdout(&["install", "--project", "alpha"]);
    let known = env.known_projects();
    assert_eq!(known.len(), 2);

    // A git branch without `.claude`, and a drive that is not mounted.
    let (claude, away) = (env.project().join(".claude"), env.tmp.path().join("away"));
    fs::rename(&claude, env.project().join("aside")).unwrap();
    fs::rename(&drive, &away).unwrap();
    // The mount point is either missing or empty.
    for empty_mount_point in [false, true] {
        if empty_mount_point {
            fs::create_dir(&drive).unwrap();
        }
        let out = env.fak().args(["list", "all"]).assert().success();
        let err = String::from_utf8(out.get_output().stderr.clone()).unwrap();
        assert_eq!(err.matches("skipping").count(), 2, "{err}");
        assert_eq!(env.known_projects(), known);
    }
    env.stdout(&["list", "--project"]);
    assert_eq!(env.known_projects(), known);
}

#[test]
fn projects_from_before_the_index_are_found_by_any_project_command() {
    let env = Env::new();
    env.stdout(&["install", "--project", "alpha"]);
    let index = env.tmp.path().join("data/projects.json");

    for args in [&["list", "--project"][..], &["list", "all", "--project"]] {
        fs::remove_file(&index).unwrap();
        assert!(env.stdout(args).contains("fak-alpha"));
        assert_eq!(env.known_projects(), [real(&env.project())]);
    }
}

#[test]
fn a_broken_index_does_not_fail_an_install() {
    let env = Env::new();
    let index = env.tmp.path().join("data/projects.json");
    fs::create_dir_all(index.parent().unwrap()).unwrap();
    fs::write(&index, "broken").unwrap();

    let out = env
        .fak()
        .args(["install", "--project", "alpha"])
        .assert()
        .success();
    let err = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(err.contains("cannot update the list of projects"), "{err}");
    let err = env.stderr_of_failure(&["list", "all"]);
    assert!(err.contains("invalid list of projects"), "{err}");
}

// ---- update all ----

#[test]
fn update_all_covers_the_user_scope_and_every_project() {
    let env = Env::new();
    let other = env.other_project("other");
    env.stdout(&["install", "alpha"]);
    env.stdout(&["install", "--project", "alpha", "beta"]);
    env.fak_in(&other, &["install", "--project", "alpha"]);
    env.fak_in(&other, &["pin", "--project", "alpha"]);
    env.release_alpha_1_1();

    let version = |claude: &Path| env.state(claude)["skills"]["fak-alpha"]["version"].clone();
    let project_claude = env.project().join(".claude");

    // Without a terminal, it needs --yes, and changes nothing without it.
    let err = env.stderr_of_failure(&["--refresh", "update", "all"]);
    assert!(err.contains("add --yes"), "{err}");
    assert_eq!(version(&project_claude), "1.0.0");

    let out = env.stdout(&["update", "all", "--yes"]);
    assert_eq!(out.matches("updated fak-alpha").count(), 2, "{out}");
    // The same update in two places: its CHANGELOG is shown once.
    assert_eq!(out.matches("- Better.").count(), 1, "{out}");
    let skipped = format!("skipping fak-alpha in {}: pinned", real(&other).display());
    assert!(out.contains(&skipped), "{out}");
    assert_eq!(version(&env.claude()), "1.1.0");
    assert_eq!(version(&project_claude), "1.1.0");
    assert_eq!(version(&other.join(".claude")), "1.0.0");
}

#[test]
fn update_all_with_project_leaves_the_user_scope_alone() {
    let env = Env::new();
    let other = env.other_project("other");
    env.stdout(&["install", "alpha"]);
    env.fak_in(&other, &["install", "--project", "alpha"]);
    env.release_alpha_1_1();

    let out = env.stdout(&["-r", "update", "all", "-p", "--yes"]);
    assert_eq!(out.matches("updated fak-alpha").count(), 1, "{out}");
    assert_eq!(env.installed_version("fak-alpha"), "1.0.0");

    let out = env.stdout(&["update", "all", "-p"]);
    assert!(
        out.contains("Nothing to update in any known project"),
        "{out}"
    );
}

#[test]
fn update_all_keeps_local_edits_and_goes_on_after_a_failure() {
    let env = Env::new();
    let (edited, broken) = (env.other_project("a-edited"), env.other_project("b-broken"));
    for dir in [&edited, &broken, &env.project()] {
        env.fak_in(dir, &["install", "--project", "alpha"]);
    }
    let skill = edited.join(".claude/skills/fak-alpha/SKILL.md");
    fs::write(&skill, "my edits").unwrap();
    // A file where fak needs its staging folder.
    let staging = broken.join(".claude/fefou-ai-kit/staging");
    fs::remove_dir_all(&staging).unwrap();
    fs::write(&staging, "").unwrap();
    env.release_alpha_1_1();

    let err = env.stderr_of_failure(&["--refresh", "update", "all", "--yes"]);
    assert!(err.contains("skipped fak-alpha in"), "{err}");
    assert!(err.contains("cannot update fak-alpha in"), "{err}");
    assert!(err.contains("1 update(s) failed"), "{err}");
    assert_eq!(fs::read_to_string(&skill).unwrap(), "my edits");

    // The last project is updated all the same, and the broken one keeps its skill.
    let version =
        |root: &Path| env.state(&root.join(".claude"))["skills"]["fak-alpha"]["version"].clone();
    assert_eq!(version(&env.project()), "1.1.0");
    assert_eq!(version(&broken), "1.0.0");
    assert!(broken.join(".claude/skills/fak-alpha/SKILL.md").is_file());
}

#[test]
fn update_all_reports_unreadable_states_and_goes_on() {
    let env = Env::new();
    let broken = env.other_project("a-broken");
    env.stdout(&["install", "alpha"]);
    env.stdout(&["install", "--project", "alpha"]);
    env.fak_in(&broken, &["install", "--project", "alpha"]);
    for claude in [env.claude(), broken.join(".claude")] {
        fs::write(claude.join("fefou-ai-kit.json"), "<<<<<<< HEAD").unwrap();
    }
    env.release_alpha_1_1();

    // The second time nothing is left to update, but two folders still can't be checked.
    for refresh in [&["--refresh"][..], &[]] {
        let args = [refresh, &["update", "all", "--yes"]].concat();
        let err = env.stderr_of_failure(&args);
        assert_eq!(err.matches("skipping").count(), 2, "{err}");
        assert!(err.contains("2 update(s) failed"), "{err}");
        let state = env.state(&env.project().join(".claude"));
        assert_eq!(state["skills"]["fak-alpha"]["version"], "1.1.0");
    }
}

/// Updating a folder twice would replace the backup of the user's edits.
#[cfg(unix)]
#[test]
fn update_all_updates_a_folder_with_two_paths_once() {
    let env = Env::new();
    let dotfiles = env.other_project("dotfiles");
    fs::create_dir_all(env.claude().parent().unwrap()).unwrap();
    // Known as a project first, and only then the user folder.
    env.fak_in(&dotfiles, &["install", "--project", "alpha"]);
    std::os::unix::fs::symlink(dotfiles.join(".claude"), env.claude()).unwrap();
    assert_eq!(env.known_projects().len(), 1);

    let skill = dotfiles.join(".claude/skills/fak-alpha/SKILL.md");
    fs::write(&skill, "my edits").unwrap();
    env.release_alpha_1_1();
    let out = env.stdout(&["--refresh", "update", "all", "--yes", "--force"]);
    assert_eq!(out.matches("updated fak-alpha").count(), 1, "{out}");
    env.stdout(&["rollback", "alpha"]);
    assert_eq!(fs::read_to_string(&skill).unwrap(), "my edits");

    // Nor is the user folder added to the list of projects.
    fs::remove_file(env.tmp.path().join("data/projects.json")).unwrap();
    env.fak_in(&dotfiles, &["list", "--project"]);
    assert!(!env.tmp.path().join("data/projects.json").exists());
}

#[test]
fn update_all_takes_no_skill_names() {
    let env = Env::new();
    let err = env.stderr_of_failure(&["update", "all", "alpha", "--yes"]);
    assert!(err.contains("don't name skills with it"), "{err}");
}
