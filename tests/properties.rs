//! Property-based tests: invariants for every input.

use proptest::prelude::*;
use purl_ecma427::{Mode, PackageUrl};

fn atoms() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop::sample::select(vec![
            "pkg:",
            "/",
            "@",
            "?",
            "#",
            "=",
            "&",
            "%",
            "%2F",
            "%40",
            "%20",
            "%C3%A4",
            "%FF",
            ":",
            ".",
            "-",
            "_",
            "~",
            "+",
            " ",
            "a",
            "Z",
            "0",
            "\u{e4}",
            "\u{1F600}",
            "\u{0}",
            "pypi/",
            "npm/",
            "git/",
            "cpan/",
            "mlflow/",
            "A=",
        ]),
        0..20,
    )
    .prop_map(|parts| parts.concat())
}

fn permitted(text: &str) -> bool {
    text.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b".-_~%:/@?=&#".contains(&b))
}

fn segment() -> impl Strategy<Value = String> {
    any::<String>().prop_filter("a path segment", |s| {
        !s.is_empty() && !s.contains('/') && s != "." && s != ".."
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3000))]

    #[test]
    fn parse_is_total_and_canonical_strings_are_stable(text in prop_oneof![any::<String>(), atoms()], lenient in any::<bool>()) {
        let mode = if lenient { Mode::Lenient } else { Mode::Strict };
        if let Ok(purl) = PackageUrl::parse_with(&text, mode) {
            let canonical = purl.to_string();
            prop_assert!(permitted(&canonical), "{}", canonical);
            let again = PackageUrl::parse(&canonical).unwrap();
            prop_assert_eq!(&again, &purl);
            prop_assert_eq!(again.to_string(), canonical);
        }
    }

    #[test]
    fn lenient_accepts_what_strict_accepts(text in prop_oneof![any::<String>(), atoms()]) {
        if let Ok(strict) = PackageUrl::parse(&text) {
            prop_assert_eq!(PackageUrl::parse_with(&text, Mode::Lenient).unwrap(), strict);
        }
    }

    #[test]
    fn built_purls_round_trip(
        ty in prop::sample::select(vec!["pypi", "npm", "generic", "git", "maven", "golang", "github", "x-test"]),
        name in segment(),
        namespace in proptest::option::of(proptest::collection::vec(segment(), 1..3).prop_map(|v| v.join("/"))),
        version in proptest::option::of(any::<String>()),
        qualifiers in proptest::collection::btree_map("[a-z][a-z0-9._-]{0,6}", any::<String>(), 0..3),
        subpath in proptest::option::of(proptest::collection::vec(segment(), 1..3).prop_map(|v| v.join("/"))),
    ) {
        let mut builder = PackageUrl::builder(ty, name);
        if let Some(v) = namespace { builder = builder.namespace(v); }
        if let Some(v) = version { builder = builder.version(v); }
        if let Some(v) = subpath { builder = builder.subpath(v); }
        for (k, v) in qualifiers { builder = builder.qualifier(k, v); }
        if let Ok(purl) = builder.build() {
            prop_assert!(permitted(&purl.to_string()));
            prop_assert_eq!(PackageUrl::parse(&purl.to_string()).unwrap(), purl.clone());
            let mut again = PackageUrl::builder(purl.ty(), purl.name());
            if let Some(v) = purl.namespace() { again = again.namespace(v); }
            if let Some(v) = purl.version() { again = again.version(v); }
            if let Some(v) = purl.subpath() { again = again.subpath(v); }
            for (k, v) in purl.qualifiers() { again = again.qualifier(k.clone(), v.clone()); }
            prop_assert_eq!(again.build().unwrap(), purl);
        }
    }
}
