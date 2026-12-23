//! `fak self-update` end to end, against a tiny local server pretending to be GitHub.
//! A *copy* of the fak binary updates itself, so the one cargo built stays intact.
//! The "new release" is a shell script, so these tests are Unix-only.
#![cfg(unix)]

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::PathBuf,
    process::Command as StdCommand,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use assert_cmd::Command;
use tempfile::TempDir;

/// Must match `release::asset_name()` (Linux releases are musl builds).
const ASSET: &str = concat!("fak-", env!("FAK_TARGET"));
const NEW_FAK: &str = "#!/bin/sh\necho i am the new fak\n";

/// A local server pretending to be GitHub.
struct FakeGithub {
    /// Its base URL, for `FAK_GITHUB_API`.
    api: String,
    /// Whether any request carried an `Authorization` header.
    got_token: Arc<AtomicBool>,
}

/// Serves the GitHub API's "latest release" and the release files, forever, on a free port.
fn fake_github(version: &str, checksum: String) -> FakeGithub {
    let got_token = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&got_token);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let asset = ASSET.replace("-linux-gnu", "-linux-musl");
    let release = format!(
        r#"{{"tag_name":"v{version}","assets":[
            {{"name":"{asset}","browser_download_url":"{base}/download/bin"}},
            {{"name":"{asset}.sha256","browser_download_url":"{base}/download/sum"}}]}}"#
    );

    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request_line = String::new();
            let mut reader = BufReader::new(&stream);
            reader.read_line(&mut request_line).unwrap();
            // Read the headers, up to the blank line.
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                if line.to_ascii_lowercase().starts_with("authorization:") {
                    flag.store(true, Ordering::SeqCst);
                }
                line.clear();
            }

            let path = request_line.split_whitespace().nth(1).unwrap_or("");
            let body = match path {
                p if p.ends_with("/releases/latest") => release.clone(),
                "/download/bin" => NEW_FAK.to_owned(),
                "/download/sum" => format!("{checksum}  {asset}\n"),
                _ => String::new(),
            };
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    FakeGithub {
        api: base,
        got_token,
    }
}

/// A copy of the built fak in a temp folder.
fn copy_of_fak() -> (TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let fak = tmp.path().join("fak");
    fs::copy(assert_cmd::cargo::cargo_bin("fak"), &fak).unwrap();

    // Tests run on parallel threads: a child process spawned by another test while this copy
    // was open briefly inherits its file handle, and running the copy then fails with
    // "Text file busy" (ETXTBSY). That lasts only until the child execs, so wait it out.
    for _ in 0..100 {
        match StdCommand::new(&fak).arg("--version").output() {
            Err(e) if e.raw_os_error() == Some(26) => thread::sleep(Duration::from_millis(10)),
            _ => break,
        }
    }
    (tmp, fak)
}

fn run(fak: &PathBuf, api: &str, args: &[&str]) -> assert_cmd::assert::Assert {
    Command::new(fak)
        .args(args)
        .env("FAK_GITHUB_API", api)
        .env("FAK_CACHE_DIR", fak.parent().unwrap().join("cache"))
        .env("FAK_DATA_DIR", fak.parent().unwrap().join("data"))
        .env("NO_COLOR", "1")
        .assert()
}

fn stdout(assert: &assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stdout.clone()).unwrap()
}

#[test]
fn replaces_itself_with_the_latest_release() {
    let (_tmp, fak) = copy_of_fak();
    let api = fake_github("99.0.0", fak_core::files::sha256_hex(NEW_FAK.as_bytes())).api;

    let out = run(&fak, &api, &["self-update", "--check"]).success();
    assert!(stdout(&out).contains("fak 99.0.0 is available"));

    let out = run(&fak, &api, &["self-update"]).success();
    assert!(stdout(&out).contains("updated fak"), "{}", stdout(&out));

    let new = StdCommand::new(&fak).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&new.stdout), "i am the new fak\n");
}

#[test]
fn refuses_a_binary_with_a_wrong_checksum() {
    let (_tmp, fak) = copy_of_fak();
    let api = fake_github("99.0.0", "0".repeat(64)).api;

    let out = run(&fak, &api, &["self-update"]).failure();
    let err = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(err.contains("checksum mismatch"), "{err}");

    // Still the real fak.
    run(&fak, &api, &["--version"]).success();
}

#[test]
fn does_nothing_when_up_to_date() {
    let (_tmp, fak) = copy_of_fak();
    let api = fake_github("0.0.1", String::new()).api;

    let out = run(&fak, &api, &["self-update"]).success();
    assert!(stdout(&out).contains("is up to date"));
}

#[test]
fn never_sends_the_github_token_to_another_host() {
    let (_tmp, fak) = copy_of_fak();
    let github = fake_github("0.0.1", String::new());

    Command::new(&fak)
        .args(["self-update", "--check"])
        .env("FAK_GITHUB_API", &github.api)
        .env("FAK_CACHE_DIR", fak.parent().unwrap().join("cache"))
        .env("FAK_DATA_DIR", fak.parent().unwrap().join("data"))
        .env("GITHUB_TOKEN", "secret")
        .assert()
        .success();
    assert!(!github.got_token.load(Ordering::SeqCst));
}
