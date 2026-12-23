use super::*;
use crate::auth::pkce::is_state_charset_valid;

#[test]
fn pkce_s256_known_answer_vector() {
    // RFC 7636 Appendix B.
    assert_eq!(s256_challenge(KAT_VERIFIER), KAT_CHALLENGE);
    assert_eq!(s256_challenge(KAT_VERIFIER).len(), CODE_CHALLENGE_LEN);
}

#[test]
fn verifier_length_and_charset() {
    let v = generate_code_verifier();
    assert_eq!(v.len(), 96);
    assert!(is_valid_code_verifier(&v));
    assert!(!is_valid_code_verifier("too short"));
    assert!(!is_valid_code_verifier(&"a".repeat(200)));
    assert!(!is_valid_code_verifier(&"a".repeat(42)));
    assert!(is_valid_code_verifier(&"a".repeat(43)));
    assert!(is_valid_code_verifier(&"a".repeat(128)));
    assert!(!is_valid_code_verifier(&"a".repeat(129)));
    assert!(!is_valid_code_verifier(&("a".repeat(43) + "!")));
}

#[test]
fn challenge_is_base64url_without_padding() {
    let c = s256_challenge(KAT_VERIFIER);
    assert!(!c.contains('='), "S256 challenge must not be padded");
    assert!(!c.contains('+') && !c.contains('/'), "must be url-safe");
}

#[test]
fn generated_state_satisfies_vendor_window() {
    let state = valid_state();
    assert!(
        (STATE_MIN_LEN..=STATE_MAX_LEN).contains(&state.len()),
        "state len {}",
        state.len()
    );
    assert!(is_state_charset_valid(&state));
}

#[test]
fn random_uuid_v4_is_canonical() {
    let id = random_uuid_v4();
    crate::transport::validate_uuid(&id).unwrap();
    assert_eq!(id.as_bytes()[14], b'4');
    assert!(matches!(id.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
    assert_ne!(id, random_uuid_v4());
}
