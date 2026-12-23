# SigmaOS-systemd-importd

Disk image import component for SigmaOS. Detects image formats from magic bytes,
inspects tar archives, checks for path-traversal hazards, and suggests import actions.

## Subcommands

### `detect [--json] <image-file>`

Identify the format of a disk image by reading its magic bytes.

```sh
sigmaos-importd detect rootfs.tar.gz
# format: TarCompressed compression: Gzip

sigmaos-importd detect --json rootfs.tar
# {"format":"Tar","compression":null,"suggested_action":"UnpackToDir"}
```

Detectable formats: `Tar`, `TarCompressed`, `Cpio`, `CpioCompressed`, `RawDisk`,
`Filesystem`, `Unknown`. See [wiki/Format-Detection.md](wiki/Format-Detection.md)
for the full magic-byte table.

### `list-tar <tar-file>`

List every entry in an uncompressed tar archive.

```sh
sigmaos-importd list-tar rootfs.tar
# ./etc DIR 0 mode=755
# ./etc/hostname FILE 13 mode=644
# ../evil.sh FILE 42 mode=755 UNSAFE
```

Output columns: `<name> <DIR|FILE> <size-bytes> mode=<octal> [UNSAFE]`

### `check-tar <tar-file>`

Validate a tar archive for path-traversal safety.

- **Exit 0** — all entries are safe (no absolute paths, no `..` components).
- **Exit 1** — unsafe paths found; each unsafe path is printed to stderr.

```sh
sigmaos-importd check-tar rootfs.tar && echo safe || echo unsafe
```

### `plan <image-file> <target-path>`

Detect the image format and print the suggested import action.

```sh
sigmaos-importd plan disk.img /dev/sda
# WriteRaw { target: "/dev/sda" }
```

## Environment Variables

| Variable          | Default | Description                                          |
|-------------------|---------|------------------------------------------------------|
| `SIGMAOS_LOG`     | `warn`  | Tracing log level (`error`, `warn`, `info`, `debug`, `trace`) |
| `SIGMAOS_TAR_BIN` | `tar`   | Path to the `tar` binary used in tests and CLI       |

## Security

The `check-tar` subcommand and `check_tar_safety` library function protect against
**path-traversal attacks**: any tar entry whose name starts with `/` or contains a
`..` component is flagged as unsafe. Always run `check-tar` before extracting an
untrusted archive.

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## What's next

- Declared next milestone: Hardware and runtime integration
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO)
- [SigmaOS-recovery-system](https://github.com/AaryanSinghChauhan09/SigmaOS-recovery-system) — SigmaOS system recovery and rollback system
