use purl_ecma427::{canonicalize, is_registered_type, is_valid, Mode, PackageUrl, SPEC_COMMIT};

fn canon(text: &str) -> String {
    canonicalize(text).unwrap_or_else(|error| panic!("{text:?}: {error}"))
}

fn lenient(text: &str) -> String {
    PackageUrl::parse_with(text, Mode::Lenient)
        .unwrap_or_else(|error| panic!("{text:?}: {error}"))
        .to_string()
}

#[test]
fn canonical_encoding() {
    let purl = PackageUrl::builder("generic", "a b\u{e4}")
        .version("1.0+build")
        .qualifier("download_url", "https://x.org/a b?c=d&e#f")
        .build()
        .unwrap();
    assert_eq!(
        purl.to_string(),
        "pkg:generic/a%20b%C3%A4@1.0%2Bbuild?download_url=https:%2F%2Fx.org%2Fa%20b%3Fc%3Dd%26e%23f"
    );
    assert_eq!(PackageUrl::parse(&purl.to_string()).unwrap(), purl);
    let deb = PackageUrl::builder("deb", "attr")
        .namespace("debian")
        .version("1:2.4.47-2+b1")
        .build()
        .unwrap();
    assert_eq!(deb.to_string(), "pkg:deb/debian/attr@1:2.4.47-2%2Bb1");
    assert_eq!(
        PackageUrl::builder("generic", "\u{1F600}").build().unwrap().to_string(),
        "pkg:generic/%F0%9F%98%80"
    );
}

#[test]
fn normalization() {
    let cases = [
        ("PKG://PyPI/Requests@2.0", "pkg:pypi/requests@2.0"),
        ("pkg:///npm/foo", "pkg:npm/foo"),
        ("pkg:pypi/Django_Rest.Framework", "pkg:pypi/django-rest-framework"),
        ("pkg:pypi/a--b__c..d", "pkg:pypi/a-b-c-d"),
        ("pkg:npm/@babel/core@7.0.0", "pkg:npm/%40babel/core@7.0.0"),
        ("pkg:github/Package-URL/PURL-Spec", "pkg:github/package-url/purl-spec"),
        ("pkg:generic/x#a/./b/../c/", "pkg:generic/x#a/b/c"),
        ("pkg:generic/x?b=2&a=1&c=", "pkg:generic/x?a=1&b=2"),
        (
            "pkg:generic/x?checksum=sha1:aa,sha256:bb",
            "pkg:generic/x?checksum=sha1:aa%2Csha256:bb",
        ),
        ("pkg:git/github.com/Owner/Repo@abc", "pkg:git/github.com/Owner/Repo@abc"),
        ("pkg:x-unregistered/Name@V", "pkg:x-unregistered/Name@V"),
        ("pkg:otp/asn1#SRC/Asn1ct.erl", "pkg:otp/asn1#src/asn1ct.erl"),
        ("pkg:cpan/drolsky/DateTime@1.55", "pkg:cpan/DROLSKY/DateTime@1.55"),
        ("pkg:git/h/a%2F", "pkg:git/h/a"),
        ("pkg:generic/%2Fa%2Fb%2F", "pkg:generic/a%2Fb"),
        ("pkg:generic/x?a=1&A=", "pkg:generic/x?a=1"),
        ("pkg:generic/x?a=&a=b", "pkg:generic/x?a=b"),
        ("pkg:generic/x?a=b&a=", "pkg:generic/x?a=b"),
        ("pkg:generic/x@", "pkg:generic/x"),
    ];
    for (given, expected) in cases {
        assert_eq!(canon(given), expected, "{given}");
    }
}

#[test]
fn mlflow_hosts() {
    let cases = [
        ("http://[x", false),
        ("https://notdatabricks.example.com/", false),
        ("https://databricks.com.evil.example/", false),
        ("adb-1.azuredatabricks.net/api", true),
        ("https://ADB-1.AzureDatabricks.NET/api", true),
        ("https://user@x.databricks.com:443/a", true),
        ("https://x.databricks.com./", true),
        ("https://databricks.com/", true),
    ];
    for (url, lowercased) in cases {
        let purl = PackageUrl::builder("mlflow", "Model")
            .qualifier("repository_url", url)
            .build()
            .unwrap();
        assert_eq!(purl.name(), if lowercased { "model" } else { "Model" }, "{url}");
    }
}

#[test]
fn invalid() {
    let chrome = format!("pkg:chrome-extension/{}", "a".repeat(32));
    let cases = [
        "",
        "pkg",
        "pkg:",
        "pkg:pypi",
        "pkg:pypi/",
        "foo:pypi/x",
        "pkg:1pypi/x",
        "pkg:py_pi/x",
        "pkg:pypi/x%",
        "pkg:pypi/x%2",
        "pkg:pypi/x%zz",
        "pkg:pypi/%FF",
        "pkg:pypi/x?a",
        "pkg:pypi/x?a=1&a=2",
        "pkg:pypi/x?A=1",
        "pkg:pypi/x?1a=1",
        "pkg:pypi/ns/x",
        "pkg:maven/x",
        "pkg:julia/x",
        "pkg:chrome-extension/abc",
        "pkg:cpan/URI::PackageURL",
        "pkg:swift/github.com/x",
        "pkg:generic/x#a%2Fb",
        "pkg:generic/a%2Fb/x",
        "pkg:git/h/%2F",
        "pkg:generic/%2F",
        "pkg:git/h//",
        "pkg:git/h/a/%2F/b",
        "pk\u{212a}g:generic/x",
    ];
    for given in cases {
        assert!(PackageUrl::parse(given).is_err(), "{given:?}");
        assert!(!is_valid(given));
    }
    for suffix in ["%0A", "@1.2%0A", "@%D9%A1.%D9%A2", "@1.2.3.4.5", "@1..2"] {
        assert!(!is_valid(&format!("{chrome}{suffix}")), "{suffix}");
    }
    assert!(is_valid(&format!("{chrome}@1.2.3.4")));
    assert!(is_valid("pkg:pub/Bad")); // lowercased before the pattern check
    assert!(!is_valid("pkg:pub/-bad"));
    assert!(is_valid("pkg:pub/good_name"));
    assert!(is_valid("pkg:pypi/requests@2.0"));
}

#[test]
fn lenient_keys() {
    assert_eq!(lenient("pkg:pypi/x?A=1"), "pkg:pypi/x?a=1");
    assert!(PackageUrl::parse_with("pkg:pypi/x?A=1&a=2", Mode::Lenient).is_err());
    assert!(PackageUrl::parse_with("pkg:generic/x?\u{212a}ey=v", Mode::Lenient).is_err());
    let built = PackageUrl::builder("pypi", "x")
        .qualifier("File_Name", "x.whl")
        .mode(Mode::Lenient)
        .build()
        .unwrap();
    assert_eq!(built.to_string(), "pkg:pypi/x?file_name=x.whl");
    assert!(PackageUrl::builder("pypi", "x")
        .qualifier("File_Name", "x.whl")
        .build()
        .is_err());
}

#[test]
fn builder() {
    assert!(PackageUrl::builder("", "x").build().is_err());
    assert!(PackageUrl::builder("pypi", "").build().is_err());
    assert!(PackageUrl::builder("pypi", "x")
        .qualifier("a", "1")
        .qualifier("A", "2")
        .mode(Mode::Lenient)
        .build()
        .is_err());
    assert_eq!(
        PackageUrl::builder("generic", "x")
            .namespace("/a//b/")
            .build()
            .unwrap()
            .to_string(),
        "pkg:generic/a/b/x"
    );
    assert_eq!(
        PackageUrl::builder("pypi", "x")
            .qualifier("a", "")
            .qualifier("b", "1")
            .build()
            .unwrap()
            .to_string(),
        "pkg:pypi/x?b=1"
    );
    assert_eq!(
        PackageUrl::builder("git", "a//b")
            .namespace("h")
            .build()
            .unwrap()
            .to_string(),
        "pkg:git/h/a/b"
    );
    assert!(PackageUrl::builder("git", "/").namespace("h/a").build().is_err());
    assert_eq!(
        PackageUrl::builder("generic", "x")
            .version("")
            .subpath("")
            .namespace("")
            .build()
            .unwrap()
            .to_string(),
        "pkg:generic/x"
    );
}

#[test]
fn accessors_and_traits() {
    let purl: PackageUrl = "pkg:pypi/Django@5.0?file_name=x.whl#src".parse().unwrap();
    assert_eq!(purl.ty(), "pypi");
    assert_eq!(purl.name(), "django");
    assert_eq!(purl.namespace(), None);
    assert_eq!(purl.version(), Some("5.0"));
    assert_eq!(purl.qualifiers().get("file_name").map(String::as_str), Some("x.whl"));
    assert_eq!(purl.subpath(), Some("src"));
    assert!(purl.type_is_registered());
    assert!(!PackageUrl::parse("pkg:x-unregistered/x").unwrap().type_is_registered());
    assert!(is_registered_type("PyPI"));
    assert!(!is_registered_type("hac\u{212a}age"));
    assert_eq!(SPEC_COMMIT.len(), 40);
    let error = PackageUrl::parse("pkg:julia/x").unwrap_err();
    assert!(error.to_string().contains("uuid"));
    let mut set = std::collections::HashSet::new();
    set.insert(purl.clone());
    assert!(set.contains(&PackageUrl::parse("pkg:pypi/django@5.0?file_name=x.whl#src").unwrap()));
}

#[test]
fn unicode_16_case_mapping() {
    assert_eq!(purl_ecma427::UNICODE_VERSION, "16.0.0");
    let cases = [
        ("pkg:pypi/%EA%9F%8E", "pkg:pypi/%EA%9F%8E"),
        ("pkg:pypi/%EA%9F%8C", "pkg:pypi/%EA%9F%8D"),
        ("pkg:luarocks/%CA%95%CE%A3", "pkg:luarocks/%CA%95%CF%82"),
        ("pkg:luarocks/%CE%A3", "pkg:luarocks/%CF%83"),
        ("pkg:pypi/%C4%B0", "pkg:pypi/i%CC%87"),
        ("pkg:cpan/%C6%9B/x", "pkg:cpan/%EA%9F%9C/x"),
        ("pkg:cpan/stra%C3%9Fe/x", "pkg:cpan/STRASSE/x"),
    ];
    for (given, expected) in cases {
        assert_eq!(canon(given), expected, "{given}");
    }
    use purl_ecma427::case::lower;
    assert_eq!(lower("A'\u{3a3}'"), "a'\u{3c2}'");
    assert_eq!(lower("A\u{3a3}B"), "a\u{3c3}b");
    assert_eq!(lower("'\u{3a3}"), "'\u{3c3}");
}
