//! Service-level flow tests over real temp-dir fixtures (no network).
#![allow(missing_docs, clippy::assert_is_empty, clippy::too_many_lines)]

use uuid::Uuid;

use super::service::{LIST_CAP, RAW_FILE_MAX, TEXT_PAGE_BYTES_CAP};
use super::test_support::{error_code, fixture, write, TempDir};

#[tokio::test]
async fn list_one_level_hidden_and_ignored() {
    let dir = TempDir::new();
    write(dir.path(), "visible.txt", b"a");
    write(dir.path(), ".hidden.txt", b"b");
    write(dir.path(), "sub/inside.txt", b"c");
    write(dir.path(), "node_modules/pkg/index.js", b"d");
    write(dir.path(), ".git/config", b"e");
    let fx = fixture(&[dir.path()]).await;

    let listing = fx
        .service
        .list(fx.workspace, fx.user, None, false, false)
        .await
        .unwrap();
    assert_eq!(listing.path, "");
    assert!(!listing.truncated);
    assert!(!listing.incomplete);
    let names: Vec<&str> = listing
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, vec!["sub", "visible.txt"]);

    let with_hidden = fx
        .service
        .list(fx.workspace, fx.user, None, true, false)
        .await
        .unwrap();
    assert!(with_hidden
        .entries
        .iter()
        .any(|entry| entry.name == ".hidden.txt"));

    let sub = fx
        .service
        .list(fx.workspace, fx.user, Some("sub".into()), false, false)
        .await
        .unwrap();
    assert_eq!(sub.path, "sub");
    assert_eq!(sub.entries.len(), 1);
    assert_eq!(sub.entries[0].name, "inside.txt");
    assert_eq!(sub.entries[0].kind, "file");
    assert_eq!(sub.entries[0].size, Some(1));

    let respect = fx
        .service
        .list(fx.workspace, fx.user, None, false, true)
        .await
        .unwrap();
    assert!(respect.incomplete);
}

#[tokio::test]
async fn list_truncation_caps_entries() {
    let dir = TempDir::new();
    for index in 0..(LIST_CAP + 3) {
        write(dir.path(), &format!("f{index:04}.txt"), b"x");
    }
    let fx = fixture(&[dir.path()]).await;
    let listing = fx
        .service
        .list(fx.workspace, fx.user, None, false, false)
        .await
        .unwrap();
    assert_eq!(listing.entries.len(), LIST_CAP);
    assert!(listing.truncated);
}

#[tokio::test]
async fn stat_kind_bytes_and_version() {
    let dir = TempDir::new();
    write(dir.path(), "hello.txt", b"hello");
    write(dir.path(), "sub/nested.txt", b"xy");
    let fx = fixture(&[dir.path()]).await;

    let file = fx
        .service
        .stat(fx.workspace, fx.user, Some("hello.txt".into()))
        .await
        .unwrap();
    assert_eq!(file.kind, "file");
    assert_eq!(file.bytes, Some(5));
    assert_eq!(file.path, "hello.txt");
    assert!(file.absolute_path.ends_with("/hello.txt"));
    assert!(file.version.ends_with("-5"), "{}", file.version);
    let millis = file.version.split('-').next().unwrap();
    assert!(millis.parse::<u64>().is_ok(), "{}", file.version);

    let sub = fx
        .service
        .stat(fx.workspace, fx.user, Some("sub".into()))
        .await
        .unwrap();
    assert_eq!(sub.kind, "directory");
    assert_eq!(sub.bytes, None);
    assert!(sub.version.ends_with("-0"), "{}", sub.version);
}

#[tokio::test]
async fn text_pagination_offset_limit_eof() {
    let dir = TempDir::new();
    write(dir.path(), "lines.txt", b"one\ntwo\nthree\nfour\nfive");
    let fx = fixture(&[dir.path()]).await;

    let page = fx
        .service
        .text(
            fx.workspace,
            fx.user,
            Some("lines.txt".into()),
            None,
            Some(2),
        )
        .await
        .unwrap();
    assert_eq!(page.text, "one\ntwo");
    assert_eq!(page.lines, 2);
    assert_eq!(page.offset, 1);
    assert!(!page.eof);

    let tail = fx
        .service
        .text(
            fx.workspace,
            fx.user,
            Some("lines.txt".into()),
            Some(4),
            Some(10),
        )
        .await
        .unwrap();
    assert_eq!(tail.text, "four\nfive");
    assert_eq!(tail.lines, 2);
    assert!(tail.eof);

    let past = fx
        .service
        .text(
            fx.workspace,
            fx.user,
            Some("lines.txt".into()),
            Some(99),
            None,
        )
        .await
        .unwrap();
    assert_eq!(past.text, "");
    assert_eq!(past.lines, 0);
    assert!(past.eof);
}

#[tokio::test]
async fn text_utf8_nul_binary_and_too_large() {
    let dir = TempDir::new();
    write(dir.path(), "utf8.txt", "héllo wörld".as_bytes());
    write(dir.path(), "nul.txt", b"ab\0cd");
    write(dir.path(), "binary.txt", &[0xff, 0xfe, 0xfd]);
    let large = write(dir.path(), "large.bin", b"");
    std::fs::File::create(&large)
        .unwrap()
        .set_len(RAW_FILE_MAX + 1)
        .unwrap();
    let fx = fixture(&[dir.path()]).await;

    let ok = fx
        .service
        .text(fx.workspace, fx.user, Some("utf8.txt".into()), None, None)
        .await
        .unwrap();
    assert_eq!(ok.text, "héllo wörld");

    assert_eq!(
        error_code(
            &fx.service
                .text(fx.workspace, fx.user, Some("nul.txt".into()), None, None)
                .await
        ),
        "not-text"
    );
    assert_eq!(
        error_code(
            &fx.service
                .text(fx.workspace, fx.user, Some("binary.txt".into()), None, None)
                .await
        ),
        "not-text"
    );
    assert_eq!(
        error_code(
            &fx.service
                .text(fx.workspace, fx.user, Some("large.bin".into()), None, None)
                .await
        ),
        "too-large"
    );
}

#[tokio::test]
async fn text_page_byte_cap_stops_before_eof() {
    let dir = TempDir::new();
    let line = "a".repeat(512);
    let content = vec![line; 6000].join("\n");
    write(dir.path(), "big.txt", content.as_bytes());
    let fx = fixture(&[dir.path()]).await;

    let page = fx
        .service
        .text(fx.workspace, fx.user, Some("big.txt".into()), None, None)
        .await
        .unwrap();
    assert!(page.text.len() <= TEXT_PAGE_BYTES_CAP);
    assert!(page.lines < 5000);
    assert!(!page.eof);
}

#[tokio::test]
async fn raw_window_boundary_and_past_eof() {
    let dir = TempDir::new();
    write(dir.path(), "data.bin", b"0123456789");
    let fx = fixture(&[dir.path()]).await;

    let window = fx
        .service
        .raw(
            fx.workspace,
            fx.user,
            Some("data.bin".into()),
            Some(3),
            Some(4),
        )
        .await
        .unwrap();
    assert_eq!(window, b"3456");

    let short = fx
        .service
        .raw(
            fx.workspace,
            fx.user,
            Some("data.bin".into()),
            Some(8),
            Some(100),
        )
        .await
        .unwrap();
    assert_eq!(short, b"89");

    let past = fx
        .service
        .raw(
            fx.workspace,
            fx.user,
            Some("data.bin".into()),
            Some(20),
            Some(4),
        )
        .await
        .unwrap();
    assert!(past.is_empty());

    let zero = fx
        .service
        .raw(
            fx.workspace,
            fx.user,
            Some("data.bin".into()),
            Some(0),
            Some(0),
        )
        .await
        .unwrap();
    assert!(zero.is_empty());
}

#[tokio::test]
async fn raw_too_large_rejected() {
    let dir = TempDir::new();
    let large = write(dir.path(), "big.bin", b"");
    std::fs::File::create(&large)
        .unwrap()
        .set_len(RAW_FILE_MAX + 1)
        .unwrap();
    let fx = fixture(&[dir.path()]).await;
    assert_eq!(
        error_code(
            &fx.service
                .raw(fx.workspace, fx.user, Some("big.bin".into()), None, None)
                .await
        ),
        "too-large"
    );
}

#[tokio::test]
async fn traversal_and_absolute_outside_root_rejected() {
    let dir = TempDir::new();
    write(dir.path(), "sub/file.txt", b"x");
    let fx = fixture(&[dir.path()]).await;

    assert_eq!(
        error_code(
            &fx.service
                .stat(fx.workspace, fx.user, Some("sub/../file.txt".into()))
                .await
        ),
        "outside-workspace"
    );
    assert_eq!(
        error_code(
            &fx.service
                .stat(fx.workspace, fx.user, Some("../etc/passwd".into()))
                .await
        ),
        "outside-workspace"
    );
    let absolute = format!("{}/outside.txt", dir.path().parent().unwrap().display());
    assert_eq!(
        error_code(&fx.service.stat(fx.workspace, fx.user, Some(absolute)).await),
        "outside-workspace"
    );
    assert_eq!(
        error_code(
            &fx.service
                .text(fx.workspace, fx.user, None, None, None)
                .await
        ),
        "bad-request"
    );
}

#[tokio::test]
async fn wrong_kind_not_regular_file_and_not_directory() {
    let dir = TempDir::new();
    write(dir.path(), "sub/file.txt", b"x");
    let fx = fixture(&[dir.path()]).await;

    assert_eq!(
        error_code(
            &fx.service
                .text(fx.workspace, fx.user, Some("sub".into()), None, None)
                .await
        ),
        "not-regular-file"
    );
    assert_eq!(
        error_code(
            &fx.service
                .raw(fx.workspace, fx.user, Some("sub".into()), None, None)
                .await
        ),
        "not-regular-file"
    );
    assert_eq!(
        error_code(
            &fx.service
                .list(
                    fx.workspace,
                    fx.user,
                    Some("sub/file.txt".into()),
                    false,
                    false
                )
                .await
        ),
        "not-directory"
    );
}

#[tokio::test]
async fn missing_and_foreign_workspace_negative() {
    let dir = TempDir::new();
    write(dir.path(), "file.txt", b"x");
    let fx = fixture(&[dir.path()]).await;
    let other_user = Uuid::now_v7();

    assert_eq!(
        error_code(
            &fx.service
                .list(fx.workspace, other_user, None, false, false)
                .await
        ),
        "not-found"
    );
    assert_eq!(
        error_code(
            &fx.service
                .stat(fx.workspace, fx.user, Some("missing.txt".into()))
                .await
        ),
        "not-found"
    );
    assert_eq!(
        error_code(
            &fx.service
                .list(Uuid::now_v7(), fx.user, None, false, false)
                .await
        ),
        "not-found"
    );
}
