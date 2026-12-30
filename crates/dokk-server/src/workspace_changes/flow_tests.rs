//! Service-level flow tests over real temp git repositories (no network).
#![allow(missing_docs, clippy::assert_is_empty, clippy::too_many_lines)]

use std::collections::HashMap;

use uuid::Uuid;

use super::service::FILE_COUNT_CAP;
use super::test_support::{error_code, fixture, git, git_init, write, TempDir};
use super::types::WorkspaceChangeFile;

#[tokio::test]
async fn clean_repo_lists_no_files_with_git_true() {
    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "a.txt", b"one\n");
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    let fx = fixture(&[dir.path()]).await;

    let changes = fx
        .service
        .changes(fx.workspace, fx.user, None, true)
        .await
        .unwrap();
    assert!(changes.git);
    assert_eq!(changes.root, dir.path().to_string_lossy());
    assert!(changes.branch.as_deref().is_some_and(|b| !b.is_empty()));
    assert!(changes.head.as_deref().is_some_and(|h| h.len() == 40));
    assert!(changes.files.is_empty());
    assert!(!changes.truncated);
}

#[tokio::test]
async fn non_git_root_reports_git_false() {
    let dir = TempDir::new();
    write(dir.path(), "a.txt", b"one\n");
    let fx = fixture(&[dir.path()]).await;

    let changes = fx
        .service
        .changes(fx.workspace, fx.user, None, true)
        .await
        .unwrap();
    assert!(!changes.git);
    assert!(changes.branch.is_none());
    assert!(changes.head.is_none());
    assert!(changes.files.is_empty());
}

#[tokio::test]
async fn statuses_and_numstat_for_modified_added_deleted_untracked() {
    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "a.txt", b"one\ntwo\n");
    write(dir.path(), "b.txt", b"bye\n");
    git(dir.path(), &["add", "a.txt", "b.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);

    write(dir.path(), "a.txt", b"one\ntwo\nthree\n");
    write(dir.path(), "new.txt", b"hello\nworld\n");
    git(dir.path(), &["add", "new.txt"]);
    git(dir.path(), &["rm", "-q", "b.txt"]);
    write(dir.path(), "u.txt", b"scratch\n");

    let fx = fixture(&[dir.path()]).await;
    let changes = fx
        .service
        .changes(fx.workspace, fx.user, None, true)
        .await
        .unwrap();
    let by_path: HashMap<&str, &WorkspaceChangeFile> =
        changes.files.iter().map(|f| (f.path.as_str(), f)).collect();
    assert_eq!(by_path.len(), 4);

    let a = by_path["a.txt"];
    assert_eq!(a.status, "modified");
    assert!(!a.staged);
    assert_eq!(a.additions, Some(1));
    assert_eq!(a.deletions, Some(0));

    let new = by_path["new.txt"];
    assert_eq!(new.status, "added");
    assert!(new.staged);
    assert_eq!(new.additions, Some(2));

    let b = by_path["b.txt"];
    assert_eq!(b.status, "deleted");
    assert!(b.staged);
    assert_eq!(b.deletions, Some(1));

    let u = by_path["u.txt"];
    assert_eq!(u.status, "untracked");
    assert!(!u.staged);
    assert_eq!(u.additions, None);
    assert!(!u.binary);
}

#[tokio::test]
async fn include_untracked_false_hides_untracked() {
    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "a.txt", b"one\n");
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    write(dir.path(), "u.txt", b"scratch\n");
    let fx = fixture(&[dir.path()]).await;

    let with = fx
        .service
        .changes(fx.workspace, fx.user, None, true)
        .await
        .unwrap();
    assert!(with.files.iter().any(|f| f.path == "u.txt"));

    let without = fx
        .service
        .changes(fx.workspace, fx.user, None, false)
        .await
        .unwrap();
    assert!(without.files.iter().all(|f| f.status != "untracked"));
}

#[tokio::test]
async fn staged_rename_is_reported_as_renamed() {
    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "old.txt", b"one\n");
    git(dir.path(), &["add", "old.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    git(dir.path(), &["mv", "old.txt", "new.txt"]);
    let fx = fixture(&[dir.path()]).await;

    let changes = fx
        .service
        .changes(fx.workspace, fx.user, None, true)
        .await
        .unwrap();
    let renamed = changes.files.iter().find(|f| f.path == "new.txt").unwrap();
    assert_eq!(renamed.status, "renamed");
    assert!(renamed.staged);
    assert!(!changes.files.iter().any(|f| f.path == "old.txt"));
}

#[tokio::test]
async fn binary_file_is_flagged_binary() {
    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "a.txt", b"seed\n");
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    write(dir.path(), "bin.dat", b"\x00\x01\x02");
    git(dir.path(), &["add", "bin.dat"]);
    let fx = fixture(&[dir.path()]).await;

    let changes = fx
        .service
        .changes(fx.workspace, fx.user, None, true)
        .await
        .unwrap();
    let bin = changes.files.iter().find(|f| f.path == "bin.dat").unwrap();
    assert_eq!(bin.status, "added");
    assert!(bin.binary);
    assert_eq!(bin.additions, None);
    assert_eq!(bin.deletions, None);
}

#[tokio::test]
async fn diff_returns_unified_diff_text() {
    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "a.txt", b"one\ntwo\n");
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    write(dir.path(), "a.txt", b"one\ntwo\nthree\n");
    let fx = fixture(&[dir.path()]).await;

    let d = fx
        .service
        .diff(fx.workspace, fx.user, Some("a.txt".into()), false, None)
        .await
        .unwrap();
    assert_eq!(d.path, "a.txt");
    assert!(!d.binary);
    assert!(d.diff.contains("diff --git"));
    assert!(d.diff.contains("+three"));
}

#[tokio::test]
async fn diff_staged_flag_switches_index_and_worktree() {
    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "a.txt", b"one\n");
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    write(dir.path(), "a.txt", b"one\ntwo\n");
    git(dir.path(), &["add", "a.txt"]);
    let fx = fixture(&[dir.path()]).await;

    let unstaged = fx
        .service
        .diff(fx.workspace, fx.user, Some("a.txt".into()), false, None)
        .await
        .unwrap();
    assert_eq!(unstaged.diff, "");

    let staged = fx
        .service
        .diff(fx.workspace, fx.user, Some("a.txt".into()), true, None)
        .await
        .unwrap();
    assert!(staged.diff.contains("+two"));
}

#[tokio::test]
async fn diff_binary_returns_empty_diff_with_binary_true() {
    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "a.txt", b"seed\n");
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    write(dir.path(), "bin.dat", b"\x00\x01\x02");
    git(dir.path(), &["add", "bin.dat"]);
    let fx = fixture(&[dir.path()]).await;

    let d = fx
        .service
        .diff(fx.workspace, fx.user, Some("bin.dat".into()), true, None)
        .await
        .unwrap();
    assert!(d.binary);
    assert_eq!(d.diff, "");
}

#[tokio::test]
async fn diff_rejects_traversal_flags_and_bad_base() {
    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "a.txt", b"one\n");
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    let fx = fixture(&[dir.path()]).await;

    assert_eq!(
        error_code(
            &fx.service
                .diff(fx.workspace, fx.user, Some("../x".into()), false, None)
                .await
        ),
        "outside-workspace"
    );
    assert_eq!(
        error_code(
            &fx.service
                .diff(
                    fx.workspace,
                    fx.user,
                    Some("/etc/passwd".into()),
                    false,
                    None
                )
                .await
        ),
        "outside-workspace"
    );
    assert_eq!(
        error_code(
            &fx.service
                .diff(fx.workspace, fx.user, Some("-flag".into()), false, None)
                .await
        ),
        "bad-request"
    );
    assert_eq!(
        error_code(
            &fx.service
                .diff(fx.workspace, fx.user, None, false, None)
                .await
        ),
        "bad-request"
    );
    assert_eq!(
        error_code(
            &fx.service
                .diff(
                    fx.workspace,
                    fx.user,
                    Some("a.txt".into()),
                    false,
                    Some("nope".into())
                )
                .await
        ),
        "bad-request"
    );
}

#[tokio::test]
async fn diff_non_git_root_is_not_a_git_repo() {
    let dir = TempDir::new();
    write(dir.path(), "a.txt", b"one\n");
    let fx = fixture(&[dir.path()]).await;

    assert_eq!(
        error_code(
            &fx.service
                .diff(fx.workspace, fx.user, Some("a.txt".into()), false, None)
                .await
        ),
        "not-a-git-repo"
    );
}

#[tokio::test]
async fn missing_and_foreign_workspace_negative() {
    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "a.txt", b"one\n");
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    let fx = fixture(&[dir.path()]).await;
    let other = Uuid::now_v7();

    assert_eq!(
        error_code(&fx.service.changes(fx.workspace, other, None, true).await),
        "not-found"
    );
    assert_eq!(
        error_code(
            &fx.service
                .changes(Uuid::now_v7(), fx.user, None, true)
                .await
        ),
        "not-found"
    );
    assert_eq!(
        error_code(
            &fx.service
                .diff(fx.workspace, other, Some("a.txt".into()), false, None)
                .await
        ),
        "not-found"
    );
}

#[tokio::test]
async fn file_count_cap_truncates() {
    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "seed.txt", b"one\n");
    git(dir.path(), &["add", "seed.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    for index in 0..(FILE_COUNT_CAP + 3) {
        write(dir.path(), &format!("u{index:04}.txt"), b"x");
    }
    let fx = fixture(&[dir.path()]).await;

    let changes = fx
        .service
        .changes(fx.workspace, fx.user, None, true)
        .await
        .unwrap();
    assert_eq!(changes.files.len(), FILE_COUNT_CAP);
    assert!(changes.truncated);
}
