//! Unicode 16.0 case mapping, as ECMA-427 5.5 requires, independent of the
//! Unicode version of the Rust compiler.

use crate::casing_data::{CASED, CASE_IGNORABLE, LOWER, UPPER};

fn in_ranges(ranges: &[(u32, u32)], cp: u32) -> bool {
    ranges
        .binary_search_by(|&(first, last)| {
            if cp < first {
                std::cmp::Ordering::Greater
            } else if cp > last {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

fn mapping(table: &[(u32, &'static str)], cp: u32) -> Option<&'static str> {
    table
        .binary_search_by_key(&cp, |&(from, _)| from)
        .ok()
        .map(|index| table[index].1)
}

/// The Final_Sigma condition of Unicode 3.13 (Table 3-17), as CPython implements it.
fn final_sigma(chars: &[char], index: usize) -> bool {
    let mut j = index;
    while j > 0 && in_ranges(CASE_IGNORABLE, chars[j - 1] as u32) {
        j -= 1;
    }
    if j == 0 || !in_ranges(CASED, chars[j - 1] as u32) {
        return false;
    }
    let mut j = index + 1;
    while j < chars.len() && in_ranges(CASE_IGNORABLE, chars[j] as u32) {
        j += 1;
    }
    j == chars.len() || !in_ranges(CASED, chars[j] as u32)
}

/// Full default lowercase mapping of Unicode 16.0 (culture-invariant), with Final_Sigma.
pub fn lower(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (index, &char) in chars.iter().enumerate() {
        if char == '\u{3a3}' {
            out.push(if final_sigma(&chars, index) {
                '\u{3c2}'
            } else {
                '\u{3c3}'
            });
        } else if let Some(mapped) = mapping(LOWER, char as u32) {
            out.push_str(mapped);
        } else {
            out.push(char);
        }
    }
    out
}

/// Full default uppercase mapping of Unicode 16.0 (culture-invariant).
pub fn upper(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for char in text.chars() {
        match mapping(UPPER, char as u32) {
            Some(mapped) => out.push_str(mapped),
            None => out.push(char),
        }
    }
    out
}
