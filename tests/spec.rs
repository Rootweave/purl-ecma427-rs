//! The official PURL test suite (package-url/purl-spec tests/, vendored in tests/data/spec, MIT).

use std::{collections::BTreeMap, fs, path::Path};

use purl_ecma427::{Mode, PackageUrl, PurlError};
use serde_json::{json, Value};

/// Contradictions in the suite, documented in the README (same as the Python package).
const DEVIATIONS: &[&str] = &["maven-014", "git-001"];

fn files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "json") {
            out.push(path);
        }
    }
}

fn cases() -> Vec<Value> {
    let mut paths = Vec::new();
    files(
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/spec")),
        &mut paths,
    );
    paths.sort();
    paths
        .iter()
        .flat_map(|path| {
            let data: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
            data["tests"].as_array().unwrap().clone()
        })
        .collect()
}

fn components(purl: &PackageUrl) -> Value {
    json!({
        "type": purl.ty(), "namespace": purl.namespace(), "name": purl.name(), "version": purl.version(),
        "qualifiers": if purl.qualifiers().is_empty() { None } else { Some(purl.qualifiers()) },
        "subpath": purl.subpath(),
    })
}

fn expected(case: &Value) -> Value {
    let mut output = case["expected_output"].clone();
    if let Some(object) = output.as_object_mut() {
        let qualifiers: BTreeMap<String, Value> = object
            .get("qualifiers")
            .and_then(Value::as_object)
            .map(|q| {
                q.iter()
                    .filter(|(_, v)| !v.is_null())
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            })
            .unwrap_or_default();
        object.insert(
            "qualifiers".into(),
            if qualifiers.is_empty() {
                Value::Null
            } else {
                json!(qualifiers)
            },
        );
    }
    output
}

fn text(value: &Value, key: &str) -> Option<String> {
    value[key].as_str().map(str::to_owned)
}

fn run(case: &Value, mode: Mode) -> Result<Value, PurlError> {
    let input = &case["input"];
    match case["test_type"].as_str().unwrap() {
        "parse" => PackageUrl::parse_with(input.as_str().unwrap(), mode).map(|p| components(&p)),
        "build" => {
            let mut builder = PackageUrl::builder(
                text(input, "type").unwrap_or_default(),
                text(input, "name").unwrap_or_default(),
            )
            .mode(mode);
            if let Some(v) = text(input, "namespace") {
                builder = builder.namespace(v);
            }
            if let Some(v) = text(input, "version") {
                builder = builder.version(v);
            }
            if let Some(v) = text(input, "subpath") {
                builder = builder.subpath(v);
            }
            if let Some(q) = input["qualifiers"].as_object() {
                for (k, v) in q {
                    builder = builder.qualifier(k.clone(), v.as_str().unwrap_or_default());
                }
            }
            builder.build().map(|p| json!(p.to_string()))
        }
        _ => PackageUrl::parse_with(input.as_str().unwrap(), mode).map(|p| json!(p.to_string())),
    }
}

fn passes(case: &Value, mode: Mode) -> bool {
    let result = run(case, mode);
    if case["expected_failure"].as_bool().unwrap_or(false) {
        result.is_err()
    } else {
        result.is_ok_and(|value| value == expected(case))
    }
}

#[test]
fn official_suite() {
    let cases = cases();
    assert!(cases.len() >= 596);
    let mut failures = Vec::new();
    for case in &cases {
        let id = case["test_case_id"].as_str().unwrap();
        let mode = if case["test_group"] == "required" {
            Mode::Strict
        } else {
            Mode::Lenient
        };
        let ok = passes(case, mode);
        if DEVIATIONS.contains(&id) {
            assert!(!ok, "{id} is a documented deviation but now passes: update DEVIATIONS");
        } else if !ok {
            failures.push(format!(
                "{id}: {} -> {:?}, expected {}",
                case["input"],
                run(case, mode),
                expected(case)
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn maven_014_passes_in_lenient_mode() {
    let cases = cases();
    let case = cases.iter().find(|c| c["test_case_id"] == "maven-014").unwrap();
    assert!(passes(case, Mode::Lenient));
}
