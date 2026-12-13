# Development

## Prerequisites

- Rust stable (1.70+)
- `tar` (GNU or BSD) in `PATH`

## Build

```sh
cargo build
```

## Test

```sh
SIGMAOS_TAR_BIN=tar cargo test
```

The `SIGMAOS_TAR_BIN` variable overrides which `tar` binary is used in tests
that create real tar archives. Defaults to `tar`.

## Lint and Format

```sh
cargo fmt
cargo clippy -- -D warnings
```

Both must pass before committing.

## Environment Variables

| Variable          | Default | Purpose                                   |
|-------------------|---------|-------------------------------------------|
| `SIGMAOS_LOG`     | `warn`  | Tracing log level for the CLI binary      |
| `SIGMAOS_TAR_BIN` | `tar`   | Tar binary used by tests and the CLI      |

## Running the Binary Locally

```sh
cargo run --bin sigmaos-importd -- detect --json some-image.tar.gz
cargo run --bin sigmaos-importd -- list-tar archive.tar
cargo run --bin sigmaos-importd -- check-tar archive.tar
cargo run --bin sigmaos-importd -- plan disk.img /mnt/target
```

## CI

GitHub Actions runs five jobs on every push to `main` and every pull request:

1. **fmt** — `cargo fmt --check`
2. **clippy** — `cargo clippy -- -D warnings`
3. **build** — `cargo build`
4. **test** — `cargo test` with `SIGMAOS_TAR_BIN=tar`
5. **audit** — `cargo audit`

Cargo registry and `target/` are cached between runs using `actions/cache`.

## Contributing

- Follow the existing code style (no `unsafe`, `tracing` not `log`).
- Update `CHANGELOG.md` under `## [Unreleased]` with a summary of your change.
- Ensure `cargo fmt`, `cargo clippy -- -D warnings`, and `cargo test` all pass.
- Push directly to `main`; no release tags.
