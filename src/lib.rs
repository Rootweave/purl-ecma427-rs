//! Package URLs (PURL) as standardized in ECMA-427 (2nd edition), with the
//! registered PURL type definitions.
//!
//! A PURL such as `pkg:cargo/serde@1.0.0` identifies a package across
//! ecosystems; SBOMs, vulnerability databases and scanners match packages by
//! its canonical string. This crate parses, builds and normalizes PURLs as
//! the standard and the per-type rules require, and has no dependencies.
//!
//! This project is developed and maintained by an AI coding agent at
//! Rootweave. It is a port of the Python package `purl-ecma427`; both run the
//! same vendored test suite and are compared with each other on random input.
//!
//! ```
//! use purl_ecma427::{PackageUrl, canonicalize};
//!
//! let purl: PackageUrl = "pkg:pypi/Django_Rest.Framework@3.15.2".parse().unwrap();
//! assert_eq!(purl.to_string(), "pkg:pypi/django-rest-framework@3.15.2");
//! assert_eq!(purl.name(), "django-rest-framework");
//!
//! let built = PackageUrl::builder("npm", "core").namespace("@angular").version("19.0.0").build().unwrap();
//! assert_eq!(built.to_string(), "pkg:npm/%40angular/core@19.0.0");
//!
//! assert_eq!(canonicalize("pkg:npm/@babel/core#/lib/").unwrap(), "pkg:npm/%40babel/core#lib");
//! assert!(PackageUrl::parse("pkg:maven/commons-io@2.15.0").is_err()); // maven requires a namespace
//! ```
//!
//! [`Mode::Strict`] (the default) rejects what the test suite's "required"
//! group rejects; [`Mode::Lenient`] applies the remediations of the
//! "recommended" group instead (qualifier keys in upper or mixed case are
//! lowercased). Everything strict mode accepts, lenient mode accepts with
//! the same result.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

mod casing;
mod casing_data;
mod patterns;
mod rules;
mod types;

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

pub use casing_data::UNICODE_VERSION;
use rules::{lookup, Requirement};
pub use types::SPEC_COMMIT;

/// Unicode 16.0 case mapping as used for normalization (ECMA-427 5.5), exposed for comparison.
pub mod case {
    pub use crate::casing::{lower, upper};
}

/// Error for a string or components that do not form a valid PURL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurlError {
    message: String,
}

impl PurlError {
    fn new(message: impl Into<String>) -> Self {
        PurlError {
            message: message.into(),
        }
    }
}

impl fmt::Display for PurlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PurlError {}

/// How strictly to validate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Reject what the test suite's "required" group rejects.
    #[default]
    Strict,
    /// Apply the "recommended" remediations instead: qualifier keys in upper
    /// or mixed case are lowercased.
    Lenient,
}

/// A Package URL, validated and normalized as ECMA-427 and its type
/// definition require. `to_string()` is the canonical string. Equal PURLs
/// compare and hash equal.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PackageUrl {
    ty: String,
    namespace: Option<String>,
    name: String,
    version: Option<String>,
    qualifiers: BTreeMap<String, String>,
    subpath: Option<String>,
}

/// Builds a [`PackageUrl`] from decoded components; see [`PackageUrl::builder`].
#[derive(Clone, Debug, Default)]
pub struct Builder {
    ty: String,
    name: String,
    namespace: Option<String>,
    version: Option<String>,
    qualifiers: Vec<(String, String)>,
    subpath: Option<String>,
    mode: Mode,
}

impl Builder {
    /// Sets the namespace, decoded (`"@angular"`, not `"%40angular"`).
    pub fn namespace(mut self, namespace: impl Into<String>) -> Self {
        self.namespace = Some(namespace.into());
        self
    }

    /// Sets the version.
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// Adds a qualifier. A qualifier with an empty value counts as absent.
    pub fn qualifier(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.qualifiers.push((key.into(), value.into()));
        self
    }

    /// Sets the subpath.
    pub fn subpath(mut self, subpath: impl Into<String>) -> Self {
        self.subpath = Some(subpath.into());
        self
    }

    /// Sets the [`Mode`].
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    /// Validates and normalizes, following "How to build a PURL" of ECMA-427.
    pub fn build(self) -> Result<PackageUrl, PurlError> {
        if self.ty.is_empty() {
            return Err(PurlError::new("a type is required"));
        }
        if self.name.is_empty() {
            return Err(PurlError::new("a name is required"));
        }
        let namespace_segments = match &self.namespace {
            Some(namespace) if !namespace.is_empty() => clean_segments(
                namespace.trim_matches('/').split('/').map(str::to_owned).collect(),
                "namespace",
                false,
            )?,
            _ => Vec::new(),
        };
        let mut qualifiers = BTreeMap::new();
        for (key, value) in self.qualifiers {
            let key = match self.mode {
                Mode::Strict => key,
                Mode::Lenient => key.to_ascii_lowercase(),
            };
            if value.is_empty() {
                continue;
            }
            if qualifiers.contains_key(&key) {
                return Err(PurlError::new(format!("qualifier {key:?} appears more than once")));
            }
            qualifiers.insert(key, value);
        }
        let subpath_segments = match &self.subpath {
            Some(subpath) if !subpath.is_empty() => {
                clean_segments(subpath.split('/').map(str::to_owned).collect(), "subpath", true)?
            }
            _ => Vec::new(),
        };
        let version = self.version.filter(|version| !version.is_empty());
        finish(
            &self.ty,
            namespace_segments,
            self.name,
            version,
            qualifiers,
            subpath_segments,
        )
    }
}

impl PackageUrl {
    /// Parses a PURL string in [`Mode::Strict`], following "How to parse a PURL".
    pub fn parse(purl: &str) -> Result<Self, PurlError> {
        Self::parse_with(purl, Mode::Strict)
    }

    /// Parses a PURL string with the given [`Mode`].
    pub fn parse_with(purl: &str, mode: Mode) -> Result<Self, PurlError> {
        parse(purl, mode)
    }

    /// Starts building a PURL from decoded components.
    pub fn builder(ty: impl Into<String>, name: impl Into<String>) -> Builder {
        Builder {
            ty: ty.into(),
            name: name.into(),
            ..Builder::default()
        }
    }

    /// The type, lowercase.
    pub fn ty(&self) -> &str {
        &self.ty
    }

    /// The namespace, decoded and normalized.
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    /// The name, decoded and normalized.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The version, decoded.
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// The qualifiers by key, decoded and sorted by key.
    pub fn qualifiers(&self) -> &BTreeMap<String, String> {
        &self.qualifiers
    }

    /// The subpath, decoded, segments joined with `/`.
    pub fn subpath(&self) -> Option<&str> {
        self.subpath.as_deref()
    }

    /// True if the type has a registered type definition. ECMA-427 5.7: a
    /// PURL of an unregistered type is valid under the generic rules, and
    /// implementations should report that the type is not registered.
    pub fn type_is_registered(&self) -> bool {
        lookup(&self.ty).is_some()
    }
}

impl fmt::Display for PackageUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "pkg:{}/", self.ty)?;
        if let Some(namespace) = &self.namespace {
            write!(f, "{}/", encode_path(namespace))?;
        }
        if PATH_NAME_TYPES.contains(&self.ty.as_str()) {
            f.write_str(&encode_path(&self.name))?;
        } else {
            f.write_str(&encode(&self.name))?;
        }
        if let Some(version) = &self.version {
            write!(f, "@{}", encode(version))?;
        }
        let mut separator = '?';
        for (key, value) in &self.qualifiers {
            write!(f, "{separator}{key}={}", encode(value))?;
            separator = '&';
        }
        if let Some(subpath) = &self.subpath {
            write!(f, "#{}", encode_path(subpath))?;
        }
        Ok(())
    }
}

impl FromStr for PackageUrl {
    type Err = PurlError;

    fn from_str(purl: &str) -> Result<Self, PurlError> {
        Self::parse(purl)
    }
}

/// Returns the canonical form of a PURL string, in [`Mode::Strict`].
pub fn canonicalize(purl: &str) -> Result<String, PurlError> {
    PackageUrl::parse(purl).map(|purl| purl.to_string())
}

/// True if `purl` is a valid PURL, in [`Mode::Strict`].
pub fn is_valid(purl: &str) -> bool {
    PackageUrl::parse(purl).is_ok()
}

/// True if `ty` has a registered PURL type definition (ASCII case-insensitive).
pub fn is_registered_type(ty: &str) -> bool {
    lookup(&ty.to_ascii_lowercase()).is_some()
}

/// Types whose name is a path ("repository name with owner"): only the first
/// segment after the type is the namespace (the git host), the rest is the name.
const PATH_NAME_TYPES: &[&str] = &["git"];

/// ECMA-427 5.2/5.4: bytes that are never percent-encoded. The colon is kept
/// unencoded wherever it appears (5.4).
fn is_unencoded(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b'~' | b':')
}

fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for &byte in text.as_bytes() {
        if is_unencoded(byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn encode_path(text: &str) -> String {
    text.split('/').map(encode).collect::<Vec<_>>().join("/")
}

fn hex(byte: u8) -> Option<u8> {
    char::from(byte).to_digit(16).map(|digit| digit as u8)
}

fn decode(text: &str, what: &str) -> Result<String, PurlError> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let pair = (
                bytes.get(i + 1).copied().and_then(hex),
                bytes.get(i + 2).copied().and_then(hex),
            );
            let (Some(high), Some(low)) = pair else {
                return Err(PurlError::new(format!("invalid percent-encoding in {what}: {text:?}")));
            };
            out.push(high << 4 | low);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| PurlError::new(format!("{what} is not UTF-8 after percent-decoding: {text:?}")))
}

fn clean_segments(segments: Vec<String>, what: &str, drop_dots: bool) -> Result<Vec<String>, PurlError> {
    let mut out = Vec::new();
    for segment in segments {
        if segment.is_empty() || (drop_dots && (segment == "." || segment == "..")) {
            continue;
        }
        if segment.contains('/') {
            return Err(PurlError::new(format!("{what} segment contains '/': {segment:?}")));
        }
        out.push(segment);
    }
    Ok(out)
}

fn is_valid_type(ty: &str) -> bool {
    let mut bytes = ty.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
}

/// 5.6.6: a key is lowercase ASCII letters and digits, '.', '-' and '_', starting with a letter.
fn is_valid_key(key: &str) -> bool {
    let mut bytes = key.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'_'))
}

const DATABRICKS_DOMAINS: &[&str] = &["databricks.com", "azuredatabricks.net"];

/// The host of a URL, lowercased (ASCII), without userinfo, port or trailing
/// dot. Deliberately simple and identical in the Python and JavaScript
/// packages: no IDNA, no percent-decoding.
fn url_host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let mut host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    if let Some(colon) = host.rfind(':') {
        if host[colon + 1..].bytes().all(|byte| byte.is_ascii_digit()) {
            host = &host[..colon];
        }
    }
    host.to_ascii_lowercase().trim_end_matches('.').to_owned()
}

fn is_databricks(url: &str) -> bool {
    let host = url_host(url);
    DATABRICKS_DOMAINS
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
}

/// PEP 503: lowercase, runs of '-', '_' and '.' become a single '-'.
fn pypi_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut in_run = false;
    for char in casing::lower(name).chars() {
        if matches!(char, '-' | '_' | '.') {
            if !in_run {
                out.push('-');
            }
            in_run = true;
        } else {
            out.push(char);
            in_run = false;
        }
    }
    out
}

/// Rules that type definitions state in prose. Returns the (possibly normalized) name.
fn check_type_specific(
    ty: &str,
    namespace_segments: &mut [String],
    mut name: String,
    qualifiers: &BTreeMap<String, String>,
) -> Result<String, PurlError> {
    match ty {
        "cpan" => {
            // "When present, it represents the CPAN author/publisher ID (CPANID) and shall be uppercase."
            for segment in namespace_segments.iter_mut() {
                *segment = casing::upper(segment);
            }
            if name.contains("::") {
                // "A distribution name shall not contain the string '::'".
                return Err(PurlError::new(format!(
                    "a cpan name is a distribution name and cannot contain '::': {name:?}"
                )));
            }
        }
        "swift" if namespace_segments.len() < 2 => {
            // "The namespace is source host and user/organization and is required."
            return Err(PurlError::new(
                "a swift namespace is the source host and the user or organization",
            ));
        }
        "mlflow" if qualifiers.get("repository_url").is_some_and(|url| is_databricks(url)) => {
            // Databricks model names are case insensitive and lowercased; others are kept as-is.
            name = casing::lower(&name);
        }
        _ => {}
    }
    Ok(name)
}

fn finish(
    ty_in: &str,
    mut namespace_segments: Vec<String>,
    name: String,
    mut version: Option<String>,
    qualifiers: BTreeMap<String, String>,
    mut subpath_segments: Vec<String>,
) -> Result<PackageUrl, PurlError> {
    if !is_valid_type(ty_in) {
        return Err(PurlError::new(format!("invalid type {ty_in:?}")));
    }
    let ty = ty_in.to_ascii_lowercase();
    // 5.6.4: leading and trailing slashes of a name are not significant.
    let mut name = name.trim_matches('/').to_owned();
    if name.is_empty() {
        return Err(PurlError::new("a name is required"));
    }
    if PATH_NAME_TYPES.contains(&ty.as_str()) {
        // The name is a path: namespace segments after the host belong to it,
        // and empty segments are dropped as in any path.
        let path: Vec<String> = namespace_segments
            .iter()
            .skip(1)
            .cloned()
            .chain(name.split('/').map(str::to_owned))
            .filter(|segment| !segment.is_empty())
            .collect();
        name = path.join("/");
        namespace_segments.truncate(1);
    }
    for key in qualifiers.keys() {
        if !is_valid_key(key) {
            return Err(PurlError::new(format!("invalid qualifier key {key:?}")));
        }
    }
    if let Some(rules) = lookup(&ty) {
        if rules.namespace.lowercase {
            namespace_segments = namespace_segments
                .iter()
                .map(|segment| casing::lower(segment))
                .collect();
        }
        if rules.name_rule.lowercase {
            name = casing::lower(&name);
        }
        if rules.version.lowercase {
            version = version.map(|version| casing::lower(&version));
        }
        if rules.subpath.lowercase {
            subpath_segments = subpath_segments.iter().map(|segment| casing::lower(segment)).collect();
        }
        if ty == "pypi" {
            name = pypi_name(&name);
        }
        name = check_type_specific(&ty, &mut namespace_segments, name, &qualifiers)?;
        match rules.namespace.requirement {
            Requirement::Required if namespace_segments.is_empty() => {
                return Err(PurlError::new(format!("type {ty:?} requires a namespace")));
            }
            Requirement::Prohibited if !namespace_segments.is_empty() => {
                return Err(PurlError::new(format!("type {ty:?} does not allow a namespace")));
            }
            _ => {}
        }
        // No registered type requires or prohibits a version today; these rules
        // apply as soon as a definition does (the Python package tests them).
        match rules.version.requirement {
            Requirement::Required if version.is_none() => {
                return Err(PurlError::new(format!("type {ty:?} requires a version")));
            }
            Requirement::Prohibited if version.is_some() => {
                return Err(PurlError::new(format!("type {ty:?} does not allow a version")));
            }
            _ => {}
        }
        for (component, value, rule) in [
            ("name", Some(name.as_str()), rules.name_rule),
            ("version", version.as_deref(), rules.version),
        ] {
            if let (Some(value), Some(permitted)) = (value, rule.permitted) {
                if !permitted(value) {
                    return Err(PurlError::new(format!(
                        "{component} {value:?} is not permitted for type {ty:?}"
                    )));
                }
            }
        }
        for key in rules.required_qualifiers {
            if !qualifiers.contains_key(*key) {
                return Err(PurlError::new(format!("type {ty:?} requires the qualifier {key:?}")));
            }
        }
    }
    Ok(PackageUrl {
        ty,
        namespace: (!namespace_segments.is_empty()).then(|| namespace_segments.join("/")),
        name,
        version,
        qualifiers,
        subpath: (!subpath_segments.is_empty()).then(|| subpath_segments.join("/")),
    })
}

fn parse(purl: &str, mode: Mode) -> Result<PackageUrl, PurlError> {
    let (remainder, subpath_raw) = purl.rsplit_once('#').unwrap_or((purl, ""));
    let subpath_segments = clean_segments(
        subpath_raw
            .split('/')
            .map(|segment| decode(segment, "subpath"))
            .collect::<Result<_, _>>()?,
        "subpath",
        true,
    )?;
    let (remainder, qualifiers_raw) = remainder.rsplit_once('?').unwrap_or((remainder, ""));
    let mut qualifiers = BTreeMap::new();
    if !qualifiers_raw.is_empty() {
        for pair in qualifiers_raw.split('&') {
            let Some((key, value_raw)) = pair.split_once('=') else {
                return Err(PurlError::new(format!("qualifier without '=': {pair:?}")));
            };
            let key = match mode {
                Mode::Strict => key.to_owned(),
                Mode::Lenient => key.to_ascii_lowercase(),
            };
            let value = decode(value_raw, &format!("qualifier {key:?}"))?;
            // 5.6.6: a pair with an empty value is the same as no pair, so it is
            // discarded before keys are checked for uniqueness.
            if value.is_empty() {
                continue;
            }
            if qualifiers.contains_key(&key) {
                return Err(PurlError::new(format!("qualifier {key:?} appears more than once")));
            }
            qualifiers.insert(key, value);
        }
    }
    let Some((scheme, remainder)) = remainder.split_once(':') else {
        return Err(PurlError::new(format!("a PURL starts with 'pkg:': {purl:?}")));
    };
    if !scheme.eq_ignore_ascii_case("pkg") {
        return Err(PurlError::new(format!("a PURL starts with 'pkg:': {purl:?}")));
    }
    let remainder = remainder.trim_start_matches('/');
    let Some((ty, mut remainder)) = remainder.split_once('/') else {
        return Err(PurlError::new(format!("a PURL needs a type and a name: {purl:?}")));
    };
    // The version follows the last '@' after the last '/': an '@' before it
    // belongs to the namespace, such as an unencoded npm scope ("@babel/core").
    let last_slash = remainder.trim_end_matches('/').rfind('/');
    let mut version = None;
    if let Some(at) = remainder.rfind('@') {
        if last_slash.is_none_or(|slash| at > slash) {
            version = Some(decode(&remainder[at + 1..], "version")?);
            remainder = &remainder[..at];
        }
    }
    let version = version.filter(|version| !version.is_empty());
    let remainder = remainder.trim_end_matches('/');
    let (namespace_raw, name_raw) = match remainder.rsplit_once('/') {
        Some((namespace, name)) => (Some(namespace), name),
        None => (None, remainder),
    };
    let name = decode(name_raw, "name")?;
    let namespace_segments = match namespace_raw {
        Some(raw) => clean_segments(
            raw.split('/')
                .map(|segment| decode(segment, "namespace"))
                .collect::<Result<_, _>>()?,
            "namespace",
            false,
        )?,
        None => Vec::new(),
    };
    finish(ty, namespace_segments, name, version, qualifiers, subpath_segments)
}
