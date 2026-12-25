use super::*;

#[test]
fn sha256_known_vector() {
    // "hello" → 2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824
    assert_eq!(
        sha256_hex_bytes(b"hello"),
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );
}

#[test]
fn basename_strips_both_separator_styles() {
    assert_eq!(basename("dir/sub/notes.txt").as_deref(), Some("notes.txt"));
    assert_eq!(basename("C:\\tmp\\x.md").as_deref(), Some("x.md"));
    assert_eq!(basename("   ").as_deref(), None);
    assert_eq!(basename("..").as_deref(), None);
}

#[test]
fn parses_file_and_metadata_parts() {
    let body = "--X\r\nContent-Disposition: form-data; name=\"metadata\"\r\n\r\n{\"file_hash\":\"abc\"}\r\n--X\r\nContent-Disposition: form-data; name=\"file\"; filename=\"dir/a.txt\"\r\nContent-Type: text/plain\r\n\r\nhello\r\n--X--\r\n";
    let form = parse_multipart("multipart/form-data; boundary=X", &Bytes::from(body)).unwrap();
    assert_eq!(form.filename, "dir/a.txt");
    assert_eq!(form.content_type.as_deref(), Some("text/plain"));
    assert_eq!(&form.content[..], b"hello");
    assert_eq!(form.metadata.as_deref(), Some("{\"file_hash\":\"abc\"}"));
}

#[test]
fn quoted_boundary_and_binary_body() {
    let body = b"--a-b\r\nContent-Disposition: form-data; name=\"file\"; filename=\"x.bin\"\r\n\r\n\x00\x01\xff\r\n--a-b--";
    let form = parse_multipart(
        "multipart/form-data; boundary=\"a-b\"",
        &Bytes::copy_from_slice(body),
    )
    .unwrap();
    assert_eq!(&form.content[..], &[0, 1, 0xff]);
    assert_eq!(form.metadata, None);
}

#[test]
fn missing_file_or_bad_boundary_rejected() {
    let body = b"--X\r\nContent-Disposition: form-data; name=\"metadata\"\r\n\r\n{}\r\n--X--";
    assert!(parse_multipart("multipart/form-data; boundary=X", &Bytes::from_static(body)).is_err());
    assert!(parse_multipart("application/json", &Bytes::from_static(body)).is_err());
    assert!(parse_multipart(
        "multipart/form-data; boundary=X",
        &Bytes::from_static(b"junk")
    )
    .is_err());
}

#[test]
fn metadata_must_be_json_object() {
    assert_eq!(parse_metadata(None).unwrap(), serde_json::json!({}));
    assert!(parse_metadata(Some("{\"a\":1}")).is_ok());
    assert!(parse_metadata(Some("not-json")).is_err());
    assert!(parse_metadata(Some("[1,2]")).is_err());
}

#[test]
fn extracts_plain_text_and_markdown_verbatim() {
    assert_eq!(
        extract_text("notes.txt", Some("text/plain"), b"hello").unwrap(),
        Some("hello".to_string())
    );
    let md = b"# Title\n\n- point *one*\n";
    assert_eq!(
        extract_text("README.md", Some("text/markdown"), md).unwrap(),
        Some("# Title\n\n- point *one*\n".to_string())
    );
    // Extension alone qualifies when the part carries no content type.
    assert_eq!(
        extract_text("a.md", None, b"body").unwrap(),
        Some("body".to_string())
    );
    // UTF-8 BOM is stripped.
    assert_eq!(
        extract_text("a.txt", Some("text/plain"), b"\xef\xbb\xbfhi").unwrap(),
        Some("hi".to_string())
    );
}

#[test]
fn binary_and_blank_payloads_yield_no_text() {
    assert_eq!(
        extract_text("doc.pdf", Some("application/pdf"), b"%PDF-1.7").unwrap(),
        None
    );
    assert_eq!(
        extract_text("pic.png", Some("image/png"), b"hello").unwrap(),
        None
    );
    assert_eq!(
        extract_text("a.txt", Some("text/plain"), b"hi\x00there").unwrap(),
        None
    );
    assert_eq!(
        extract_text("a.txt", Some("text/plain"), b"   \n").unwrap(),
        None
    );
    assert_eq!(
        extract_text("blob.bin", Some("application/octet-stream"), b"plain").unwrap(),
        Some("plain".to_string())
    );
    assert_eq!(
        extract_text(
            "blob.bin",
            Some("application/octet-stream"),
            b"\x00\x01\xff"
        )
        .unwrap(),
        None
    );
}

#[test]
fn latin1_fallback_decodes_without_nul() {
    let text = extract_text("legacy.txt", Some("text/plain"), b"caf\xe9").unwrap();
    assert_eq!(text, Some("café".to_string()));
}
