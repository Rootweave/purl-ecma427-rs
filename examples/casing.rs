//! Reads hex-encoded strings from stdin and prints hex(lower) and hex(upper) per line.
//! Used to compare the case tables with the Python package on every code point.

use std::io::{self, BufRead, Write};

fn main() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let hex = |s: &str| s.bytes().map(|b| format!("{b:02x}")).collect::<String>();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let bytes: Vec<u8> = (0..line.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&line[i..i + 2], 16).unwrap())
            .collect();
        let text = String::from_utf8(bytes).unwrap();
        writeln!(
            out,
            "{} {}",
            hex(&purl_ecma427::case::lower(&text)),
            hex(&purl_ecma427::case::upper(&text))
        )
        .unwrap();
    }
}
