# Changelog

All notable changes to this project are documented in this file.

Format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

This project uses a **rolling-release** model: changes land on `main` continuously
and are not tagged as numbered releases. Version numbers in `Cargo.toml` and
`COMPONENT.toml` reflect the current state of `main`.

---

## [0.2.0] — Unreleased (rolling)

### Added
- `sigmaos-importd` CLI binary with four subcommands: `detect`, `list-tar`, `check-tar`, `plan`
- `--json` flag for `detect` subcommand — machine-readable `DetectOutput` struct
- `DetectOutput` struct with `format`, `compression`, `suggested_action` fields
- `serde::Serialize` / `serde::Deserialize` derives on `ImageFormat`, `Compression`, `ImportAction`
- Structured tracing via `tracing` crate; log level controlled by `SIGMAOS_LOG` env var
- `SIGMAOS_TAR_BIN` env var override for the tar binary used in tests and CLI
- Integration test suite (`tests/integration.rs`) covering all five binary subcommand scenarios
- Property-based tests (`tests/prop_tests.rs`) for `detect_format_bytes`, `parse_tar_header`, and `check_tar_safety`
- CI pipeline (`.github/workflows/ci.yml`): `fmt`, `clippy`, `build`, `test`, `audit` jobs with `actions/cache`
- Updated `COMPONENT.toml` with `[cross_references]` and `[capabilities]` tables
- Wiki pages: `Home.md`, `Architecture.md`, `Development.md`, `Format-Detection.md`, `Changelog.md`

### Changed
- Package name lowercased to `sigmaos-systemd-importd`
- Version bumped from `0.1.0` to `0.2.0`
- `#![forbid(unsafe_code)]` enforced at crate root

### Fixed
- `tar_roundtrip_real_file` test now respects `SIGMAOS_TAR_BIN` override

---

## [0.1.0]

- Initial implementation: format detection, tar header parser, import planner, unit tests.
