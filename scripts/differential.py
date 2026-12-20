"""Compare this crate with the Python package purl-ecma427 on random PURL strings.

Usage, from the repository root:
    cargo build --release --example canonical
    uv run --no-project --with-editable ../purl-ecma427 python -I scripts/differential.py 20000
"""

import random
import subprocess
import sys

from purl_ecma427 import PurlError, parse

ATOMS = [
    "pkg:", "PKG:", "pkg://", "pypi/", "npm/", "maven/", "git/", "github/", "golang/", "generic/", "deb/", "swift/",
    "cpan/", "mlflow/", "chrome-extension/", "otp/", "x-type/", "/", "//", "@", "?", "#", "=", "&", "%", "%2F",
    "%40", "%20", "%C3%A4", "%FF", "%3A", "%0A", "%D9%A1", ":", "::", ".", "..", "-", "_", "~", "+", ",", " ", "a",
    "B", "Django_Rest.Framework", "@babel", "core", "1.0", "1.2.3.4.5", "a=b", "A=", "a=", "Arch=x",
    "repository_url=https://x.databricks.com/y", "repository_url=adb-1.azuredatabricks.net",
    "repository_url=https://u@X.Databricks.com:1/", "repository_url=http://[x", "#SRC/X", "ä", "Σ",
    "\U0001f600", "\x00", "K", "uuid=1", "checksum=sha1:a,sha256:b", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "%2F%2F",
    "%EA%9F%8C", "%EA%9F%8E", "%C6%9B", "%CE%A3", "\u03a3", "\u0295", "%C4%B0", "\u0130", "%C3%9F", "luarocks/",
]


def python(text, strict):
    try:
        return str(parse(text, strict=strict))
    except PurlError:
        return None


def main():
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 10000
    rng = random.Random(4270)
    inputs = []
    for _ in range(count):
        parts = [rng.choice(["pkg:", "pkg:", "PKG:", ""])] + [rng.choice(ATOMS) for _ in range(rng.randint(1, 12))]
        inputs.append("".join(parts))
    proc = subprocess.run(
        ["target/release/examples/canonical"],
        input="".join(text.encode().hex() + "\n" for text in inputs),
        capture_output=True, text=True, check=True,
    )
    mismatches = valid = 0
    for text, line in zip(inputs, proc.stdout.splitlines()):
        for label, strict, field in zip(("strict", "lenient"), (True, False), line.split(" ")):
            got = None if field == "ERR" else bytes.fromhex(field).decode()
            want = python(text, strict)
            valid += want is not None
            if want != got:
                mismatches += 1
                if mismatches <= 10:
                    print(f"{label} {text!r}\n  python: {want!r}\n  rust:   {got!r}")
    print(f"{len(inputs)} strings ({valid} valid results), {mismatches} mismatches")
    sys.exit(1 if mismatches else 0)


main()
