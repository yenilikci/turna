//! Runs the program on real git repositories in a temporary folder.
#![allow(
    clippy::unwrap_used,
    reason = "a failed step in a test helper should stop the test"
)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.hooksPath="])
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

fn repo(root: &Path, name: &str, files: &[(&str, &str)]) {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    for (path, text) in files {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
}

/// ui <- form (through a catalog) <- kit, a private app, and a copy in `old`.
fn fleet() -> TempDir {
    let root = TempDir::new().unwrap();
    let at = root.path();
    repo(
        at,
        "ui",
        &[(
            "package.json",
            // The cycle through a development dependency must not stop the order.
            r#"{"name":"@a/ui","version":"0.2.0","devDependencies":{"@a/kit":"^1.0.0"}}"#,
        )],
    );
    repo(
        at,
        "form",
        &[
            (
                "package.json",
                r#"{"name":"@a/form","version":"0.1.1","peerDependencies":{"@a/ui":"catalog:"}}"#,
            ),
            ("pnpm-workspace.yaml", "catalog:\n  '@a/ui': ^0.1.0\n"),
            (
                "test/fixtures/x/package.json",
                r#"{"name":"@a/ui","version":"9.9.9"}"#,
            ),
        ],
    );
    repo(
        at,
        "group/kit",
        &[(
            "package.json",
            r#"{"name":"@a/kit","version":"1.0.0","dependencies":{"@a/form":"^0.1.0","@a/ui":"^0.2.0"}}"#,
        )],
    );
    repo(
        at,
        "app",
        &[(
            "package.json",
            r#"{"private":true,"dependencies":{"@a/form":"0.1.0"}}"#,
        )],
    );
    repo(
        at,
        "old",
        &[(
            "package.json",
            r#"{"private":true,"dependencies":{"@a/kit":"workspace:*"}}"#,
        )],
    );
    root
}

fn kervan(args: &[&str], folder: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kervan"))
        .args(args)
        .arg(folder)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// Words of each line, so that column widths do not matter.
fn lines(output: &Output) -> Vec<String> {
    text(&output.stdout)
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

#[test]
fn status_shows_git_state_and_versions_that_do_not_fit() {
    let root = fleet();
    fs::write(root.path().join("app/new.txt"), "").unwrap();
    let index = root.path().join("app/.git/index");
    let before = fs::read(&index).unwrap();

    let output = kervan(&["status"], root.path());
    let lines = lines(&output);

    assert!(output.status.success(), "{output:?}");
    assert_eq!(text(&output.stderr), "");
    assert!(lines[1].starts_with("app main 1 changed no upstream "));
    assert!(lines[2].starts_with("form main clean no upstream "));
    assert!(lines[2].ends_with(" 0.1.1"));
    assert!(lines[3].starts_with("group/kit main "));
    let problems: Vec<_> = lines[6..].iter().map(String::as_str).collect();
    assert_eq!(
        problems,
        [
            "",
            "Ask for a version that is not the one in this folder:",
            "app . @a/form 0.1.0, here 0.1.1",
            "form . @a/ui ^0.1.0, here 0.2.0",
            "",
            "Come from a local copy, not from the registry:",
            "old . @a/kit workspace:*",
        ]
    );
    assert_eq!(fs::read(&index).unwrap(), before, "status only reads");
}

#[test]
fn pending_leaves_out_what_is_clean_and_in_sync() {
    let root = TempDir::new().unwrap();
    let at = root.path();
    let remotes = TempDir::new().unwrap();
    for name in ["changed", "done", "local", "unpushed"] {
        repo(at, name, &[]);
        if name != "local" {
            let remote = remotes.path().join(name);
            let remote = remote.to_str().unwrap();
            git(at, &["init", "-q", "--bare", remote]);
            git(&at.join(name), &["remote", "add", "origin", remote]);
            git(&at.join(name), &["push", "-q", "-u", "origin", "main"]);
        }
    }
    fs::write(at.join("changed/new.txt"), "").unwrap();
    git(
        &at.join("unpushed"),
        &["commit", "-q", "--allow-empty", "-m", "second"],
    );

    let shown = lines(&kervan(&["status", "--pending"], at));
    assert_eq!(shown.len(), 4, "{shown:?}");
    assert!(shown[1].starts_with("changed main 1 changed in sync "));
    assert!(shown[2].starts_with("local main clean no upstream "));
    assert!(shown[3].starts_with("unpushed main clean 1 to push "));

    let done = kervan(&["status", "--pending"], &at.join("done"));
    assert_eq!(lines(&done), ["Every repository is clean and in sync."]);
}

#[test]
fn impact_orders_the_packages_that_a_change_reaches() {
    let root = fleet();
    let output = kervan(&["impact", "ui"], root.path());
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        lines(&output),
        [
            "@a/ui 0.2.0 is in ui",
            "",
            "Depend on it, in release order. One step can go out together:",
            "1. @a/form 0.1.1 form",
            "2. @a/kit 1.0.0 group/kit",
            "",
            "Only use it, so there is nothing to release:",
            "app .",
            "old .",
        ]
    );
}

#[test]
fn packages_that_depend_on_each_other_are_listed_without_an_order() {
    let root = TempDir::new().unwrap();
    for (name, dep) in [("a", "b"), ("b", "a"), ("core", "none")] {
        let manifest = format!(
            r#"{{"name":"{name}","version":"1.0.0","dependencies":{{"{dep}":"1.0.0","core":"1.0.0"}}}}"#
        );
        repo(root.path(), name, &[("package.json", &manifest)]);
    }
    let output = text(&kervan(&["impact", "core"], root.path()).stdout);
    assert!(output.contains("on each other"), "{output}");
    assert!(output.contains("a 1.0.0") && output.contains("b 1.0.0"));
}

#[test]
fn a_package_in_two_repositories_is_a_warning_if_something_uses_it() {
    let root = fleet();
    let ui = r#"{"name":"@a/ui","version":"0.3.0"}"#;
    let unused = r#"{"name":"unused","version":"1.0.0"}"#;
    repo(
        root.path(),
        "ui-copy",
        &[("package.json", ui), ("x/package.json", unused)],
    );
    repo(root.path(), "z", &[("package.json", unused)]);
    let output = kervan(&["status"], root.path());
    assert_eq!(
        text(&output.stderr),
        "warning: @a/ui is in several places, using the first: ui, ui-copy\n"
    );
}

#[test]
fn a_manifest_that_is_not_json_is_a_warning() {
    let root = TempDir::new().unwrap();
    repo(root.path(), "x", &[("package.json", "{")]);
    let output = kervan(&["status"], root.path());
    assert!(output.status.success());
    assert!(text(&output.stderr).contains("skipped x/package.json"));
    assert!(text(&output.stdout).contains("x "));
}

#[test]
fn a_broken_repository_is_shown_and_fails_the_run() {
    let root = fleet();
    fs::create_dir_all(root.path().join("broken/.git")).unwrap();
    let output = kervan(&["status"], root.path());
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("broken"));
    assert!(text(&output.stdout).contains("form"), "the rest is shown");
}

#[test]
fn errors_say_what_is_wrong() {
    let root = TempDir::new().unwrap();
    let empty = kervan(&["status"], root.path());
    assert_eq!(empty.status.code(), Some(1));
    assert!(text(&empty.stderr).contains("no git repository in"));

    repo(root.path(), "x", &[]);
    let unknown = kervan(&["impact", "nope"], root.path());
    assert_eq!(unknown.status.code(), Some(1));
    assert!(text(&unknown.stderr).contains("a package named nope"));
}
