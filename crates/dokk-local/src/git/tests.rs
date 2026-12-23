use super::*;
use std::path::Path;
use std::process::Command;

use crate::LocalError;

/// Git-driven fixture setup (tests only — the browser itself never shells
/// out). Real `git` guarantees on-disk layouts match what gix expects.
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Test Author",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git binary must exist on the dev machine");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Fixture: 1 commit (`a.txt`), then `a.txt` modified, `b.txt` untracked.
fn dirty_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    std::fs::write(root.join("a.txt"), b"one\n").expect("write a");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "first commit"]);
    std::fs::write(root.join("a.txt"), b"two\n").expect("modify a");
    std::fs::write(root.join("b.txt"), b"brand new\n").expect("write b");
    dir
}

#[test]
fn status_detects_modified_and_untracked() {
    let dir = dirty_repo();
    let browser = RepoBrowser::open(dir.path()).expect("open");
    let files = browser.status().expect("status");
    let find = |p: &str| files.iter().find(|f| f.path == p).map(|f| f.state);
    assert_eq!(find("a.txt"), Some(FileState::Modified));
    assert_eq!(find("b.txt"), Some(FileState::Untracked));
    // Sorted by path.
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert!(
        paths.windows(2).all(|w| w[0] <= w[1]),
        "paths sorted: {paths:?}"
    );
}

#[test]
fn status_detects_staged_addition() {
    let dir = dirty_repo();
    let root = dir.path();
    git(root, &["add", "b.txt"]);
    let browser = RepoBrowser::open(root).expect("open");
    let files = browser.status().expect("status");
    let b = files
        .iter()
        .find(|f| f.path == "b.txt")
        .expect("b.txt listed");
    // Staged new file, untouched on disk -> Added (absent from HEAD).
    assert_eq!(b.state, FileState::Added);
}

#[test]
fn log_returns_commits_newest_first() {
    let dir = dirty_repo();
    let root = dir.path();
    git(root, &["add", "a.txt"]);
    git(root, &["commit", "-q", "-m", "second commit"]);
    git(
        root,
        &["commit", "-q", "--allow-empty", "-m", "third commit"],
    );
    let browser = RepoBrowser::open(root).expect("open");
    let commits = browser.log(10).expect("log");
    assert_eq!(commits.len(), 3);
    assert_eq!(commits[0].message, "third commit");
    assert_eq!(commits[1].message, "second commit");
    assert_eq!(commits[2].message, "first commit");
    assert_eq!(commits[0].sha.len(), 40);
    assert!(commits[0].unix_seconds >= commits[1].unix_seconds);
    assert_eq!(commits[2].author, "Test Author");
    // Limit is respected.
    assert_eq!(browser.log(2).expect("log2").len(), 2);
}

#[test]
fn branches_lists_head_branch() {
    let dir = dirty_repo();
    let root = dir.path();
    git(root, &["branch", "feature/x"]);
    let browser = RepoBrowser::open(root).expect("open");
    let branches = browser.branches().expect("branches");
    let names: Vec<&str> = branches.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["feature/x", "main"]);
    let main = branches.iter().find(|b| b.name == "main").expect("main");
    assert!(main.is_head, "main must be the checked-out branch");
    assert!(
        !branches
            .iter()
            .find(|b| b.name == "feature/x")
            .unwrap()
            .is_head
    );
    assert_eq!(main.sha.len(), 40);
}

#[test]
fn diff_worktree_covers_modified_and_new_files() {
    let dir = dirty_repo();
    let browser = RepoBrowser::open(dir.path()).expect("open");
    let all = browser.diff_worktree(None).expect("diff all");
    assert!(all.contains("diff --git a/a.txt b/a.txt"), "{all}");
    assert!(all.contains("-one"), "{all}");
    assert!(all.contains("+two"), "{all}");
    assert!(all.contains("diff --git a/b.txt b/b.txt"), "{all}");
    assert!(all.contains("+++ b/b.txt"), "untracked shown as creation");
    assert!(all.contains("+brand new"), "{all}");

    let single = browser.diff_worktree(Some("a.txt")).expect("diff one");
    assert!(single.contains("a/a.txt"));
    assert!(
        !single.contains("b.txt"),
        "single-file diff excludes others"
    );

    assert!(browser.diff_worktree(Some("../escape")).is_err());
    assert!(browser.diff_worktree(Some("/etc/passwd")).is_err());
}

#[test]
fn diff_worktree_shows_deletions_against_head() {
    let dir = dirty_repo();
    let root = dir.path();
    std::fs::remove_file(root.join("a.txt")).expect("rm a.txt");
    let browser = RepoBrowser::open(root).expect("open");
    let all = browser.diff_worktree(None).expect("diff");
    assert!(all.contains("diff --git a/a.txt b/a.txt"));
    assert!(all.contains("-one"), "deleted content shown: {all}");
}

#[test]
fn open_rejects_non_repository() {
    let dir = tempfile::tempdir().expect("tempdir");
    let err = RepoBrowser::open(dir.path()).expect_err("must fail");
    assert!(matches!(err, LocalError::Git(_)), "{err:?}");
}
