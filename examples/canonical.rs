//! Reads hex-encoded strings from stdin, one per line, and prints the canonical
//! form in strict and lenient mode (hex, or "ERR"). Used by scripts/differential.py.

use std::io::{self, BufRead, Write};

use purl_ecma427::{Mode, PackageUrl};

fn main() {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let bytes: Vec<u8> = (0..line.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&line[i..i + 2], 16).unwrap())
            .collect();
        let text = String::from_utf8(bytes).unwrap();
        let fields: Vec<String> = [Mode::Strict, Mode::Lenient]
            .iter()
            .map(|&mode| match PackageUrl::parse_with(&text, mode) {
                Ok(purl) => purl.to_string().bytes().map(|b| format!("{b:02x}")).collect(),
                Err(_) => "ERR".to_owned(),
            })
            .collect();
        writeln!(out, "{}", fields.join(" ")).unwrap();
    }
}
