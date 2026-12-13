# Changelog

This page mirrors the [CHANGELOG.md](../CHANGELOG.md) at the repository root.

---

## [0.2.0] — Unreleased (rolling)

### Added
- `sigmaos-importd` CLI binary with four subcommands: `detect`, `list-tar`, `check-tar`, `plan`
- `--json` flag for `detect` subcommand
- `DetectOutput` struct with `format`, `compression`, `suggested_action` fields
- `serde::Serialize` / `serde::Deserialize` derives on `ImageFormat`, `Compression`, `ImportAction`
- Structured tracing via `tracing` crate; level controlled by `SIGMAOS_LOG`
- `SIGMAOS_TAR_BIN` env var override for the tar binary
- Integration test suite (`tests/integration.rs`)
- Property-based tests (`tests/prop_tests.rs`)
- CI pipeline (`.github/workflows/ci.yml`)
- Updated `COMPONENT.toml` with `[cross_references]` and `[capabilities]`
- Five wiki pages under `wiki/`

### Changed
- Package name lowercased to `sigmaos-systemd-importd`
- Version bumped from `0.1.0` to `0.2.0`
- `#![forbid(unsafe_code)]` enforced at crate root

### Fixed
- `tar_roundtrip_real_file` test respects `SIGMAOS_TAR_BIN` override

---

## [0.1.0]

- Initial implementation: format detection, tar header parser, import planner, unit tests.
