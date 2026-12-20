//! Checks for the permitted-characters patterns of registered type definitions
//! (ECMA-262 regular expressions, applied with JSON Schema "pattern" semantics:
//! an unanchored search). scripts/generate.py maps each pattern to one of these.

/// `^[a-p]{32}$`: a Chrome extension ID.
pub(crate) fn chrome_extension_id(value: &str) -> bool {
    value.len() == 32 && value.bytes().all(|byte| (b'a'..=b'p').contains(&byte))
}

/// `^\d+(\.\d+){0,3}$`: one to four dot-separated runs of ASCII digits.
pub(crate) fn one_to_four_dotted_numbers(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    (1..=4).contains(&parts.len())
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

/// `^[a-z0-9_]` (unanchored at the end): the first character is a lowercase ASCII letter, digit or underscore.
pub(crate) fn starts_with_lowercase_digit_or_underscore(value: &str) -> bool {
    value
        .bytes()
        .next()
        .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}
