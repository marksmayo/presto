//! The tokens that guard an agent's port and the session server: from the operating system's
//! random source, 128 bits, compared without stopping at the first different byte.

use presto::secure::{same, token};

#[test]
fn a_token_is_128_bits_of_hex() {
    let t = token();
    assert_eq!(t.len(), 32);
    assert!(t.bytes().all(|b| b.is_ascii_hexdigit()), "{t}");
}

#[test]
fn tokens_differ_and_do_not_follow_the_clock_or_the_pid() {
    let all: std::collections::HashSet<String> = (0..64).map(|_| token()).collect();
    assert_eq!(all.len(), 64);
    let pid = format!("{:x}", std::process::id());
    assert!(all.iter().all(|t| !t.starts_with(&pid)), "a token that begins with the pid");
    // Every nibble position takes more than a few values: not a counter or a clock.
    for i in 0..32 {
        let seen: std::collections::HashSet<u8> = all.iter().map(|t| t.as_bytes()[i]).collect();
        assert!(seen.len() > 4, "position {i} took only {seen:?}");
    }
}

#[test]
fn comparing_tokens_says_whether_they_are_equal() {
    assert!(same("abc", "abc"));
    assert!(!same("abc", "abd"));
    assert!(!same("abc", "ab"));
    assert!(!same("", "abc"));
}

#[test]
fn an_empty_token_matches_nothing() {
    // An agent started without a token must refuse every caller, not accept the empty one.
    assert!(!same("", ""));
}
