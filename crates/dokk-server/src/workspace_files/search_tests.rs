//! Flow tests for search, multi-root resolution, and symlink confinement.
#![allow(missing_docs, clippy::assert_is_empty, clippy::too_many_lines)]

use super::search::SEARCH_MAX_MATCHES;
use super::test_support::{error_code, fixture, write, TempDir};
use super::types::WorkspaceFilesSearchRequest;

fn search_request(
    query: &str,
    excluded: Vec<String>,
    include_hidden: bool,
    respect_gitignore: bool,
) -> WorkspaceFilesSearchRequest {
    WorkspaceFilesSearchRequest {
        query: query.to_string(),
        excluded_paths: excluded,
        include_hidden,
        respect_gitignore,
    }
}

#[tokio::test]
async fn search_matches_exclusions_hidden_and_incomplete() {
    let dir = TempDir::new();
    write(dir.path(), "alpha.txt", b"");
    write(dir.path(), "sub/beta.txt", b"");
    write(dir.path(), ".dotfile", b"");
    write(dir.path(), "sub/gamma-alpha.log", b"");
    let fx = fixture(&[dir.path()]).await;

    let matches = fx
        .service
        .search(
            fx.workspace,
            fx.user,
            search_request("alpha", vec![], false, false),
        )
        .await
        .unwrap();
    let paths: Vec<&str> = matches.matches.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(paths, vec!["alpha.txt", "sub/gamma-alpha.log"]);
    assert!(!matches.truncated);
    assert!(!matches.incomplete);

    let excluded = fx
        .service
        .search(
            fx.workspace,
            fx.user,
            search_request("alpha", vec!["sub".to_string()], false, false),
        )
        .await
        .unwrap();
    assert_eq!(excluded.matches.len(), 1);
    assert_eq!(excluded.matches[0].path, "alpha.txt");

    let hidden = fx
        .service
        .search(
            fx.workspace,
            fx.user,
            search_request("dot", vec![], true, false),
        )
        .await
        .unwrap();
    assert_eq!(hidden.matches.len(), 1);

    let gitignore = fx
        .service
        .search(
            fx.workspace,
            fx.user,
            search_request("alpha", vec![], false, true),
        )
        .await
        .unwrap();
    assert!(gitignore.incomplete);

    assert_eq!(
        error_code(
            &fx.service
                .search(
                    fx.workspace,
                    fx.user,
                    search_request("   ", vec![], false, false)
                )
                .await
        ),
        "bad-request"
    );
}

#[tokio::test]
async fn search_truncation_at_match_cap() {
    let dir = TempDir::new();
    for index in 0..(SEARCH_MAX_MATCHES + 10) {
        write(dir.path(), &format!("needle-{index:03}.txt"), b"");
    }
    let fx = fixture(&[dir.path()]).await;

    let result = fx
        .service
        .search(
            fx.workspace,
            fx.user,
            search_request("needle", vec![], false, false),
        )
        .await
        .unwrap();
    assert_eq!(result.matches.len(), SEARCH_MAX_MATCHES);
    assert!(result.truncated);
}

#[tokio::test]
async fn multi_root_absolute_path_inside_secondary_root() {
    let main = TempDir::new();
    let secondary = TempDir::new();
    write(main.path(), "main.txt", b"m");
    write(secondary.path(), "secondary.txt", b"s");
    let fx = fixture(&[main.path(), secondary.path()]).await;

    let absolute = format!("{}/secondary.txt", secondary.path().display());
    let stat = fx
        .service
        .stat(fx.workspace, fx.user, Some(absolute))
        .await
        .unwrap();
    assert_eq!(stat.path, "secondary.txt");
    assert_eq!(stat.bytes, Some(1));
}

#[cfg(unix)]
#[tokio::test]
async fn symlink_escape_and_final_symlink_rejected() {
    use std::os::unix::fs::symlink;

    let dir = TempDir::new();
    let outside = TempDir::new();
    write(dir.path(), "real.txt", b"secret");
    write(outside.path(), "secret.txt", b"outside");
    std::fs::create_dir_all(dir.path().join("inside")).unwrap();
    symlink(
        dir.path().join("real.txt"),
        dir.path().join("inside/ok-link.txt"),
    )
    .unwrap();
    symlink(outside.path(), dir.path().join("escape")).unwrap();
    let fx = fixture(&[dir.path()]).await;

    // Final symlink rejected even though it points inside a root.
    assert_eq!(
        error_code(
            &fx.service
                .text(
                    fx.workspace,
                    fx.user,
                    Some("inside/ok-link.txt".into()),
                    None,
                    None
                )
                .await
        ),
        "outside-workspace"
    );
    // Directory symlink escaping the root is rejected on read and on listing.
    assert_eq!(
        error_code(
            &fx.service
                .stat(fx.workspace, fx.user, Some("escape/secret.txt".into()))
                .await
        ),
        "outside-workspace"
    );
    assert_eq!(
        error_code(
            &fx.service
                .list(fx.workspace, fx.user, Some("escape".into()), false, false)
                .await
        ),
        "outside-workspace"
    );

    // A directory symlink that resolves inside a root is followed for listing.
    symlink(dir.path().join("inside"), dir.path().join("inside-link")).unwrap();
    let listing = fx
        .service
        .list(
            fx.workspace,
            fx.user,
            Some("inside-link".into()),
            false,
            false,
        )
        .await
        .unwrap();
    assert!(listing
        .entries
        .iter()
        .any(|entry| entry.name == "ok-link.txt"));
}
