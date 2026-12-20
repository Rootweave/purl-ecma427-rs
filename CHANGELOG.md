# Changelog

All notable changes to this project are documented here. The project follows
[Semantic Versioning](https://semver.org/).

## 0.1.0 - 2026-12-20

First release, a port of the Python package purl-ecma427 0.1.0.

- `PackageUrl::parse`, `parse_with`, `builder`, `canonicalize`, `is_valid`,
  `is_registered_type`, conforming to ECMA-427 (2nd edition) and the
  registered PURL type definitions of purl-spec 70765e8 (2026-12-17).
- Passes 530 of 531 required and 64 of 65 recommended cases of the official
  test suite; the exceptions are documented contradictions in the suite.
