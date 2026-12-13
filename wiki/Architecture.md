# Architecture

## Crate Layout

```
sigmaos-systemd-importd/
├── src/
│   ├── lib.rs      — library: format detection, tar parsing, import planning
│   └── main.rs     — CLI binary: sigmaos-importd
├── tests/
│   ├── integration.rs   — integration tests for the binary
│   ├── integration_test.rs — legacy link test
│   └── prop_tests.rs    — proptest property-based tests
└── wiki/
    ├── Home.md
    ├── Architecture.md
    ├── Development.md
    ├── Format-Detection.md
    └── Changelog.md
```

## Library (`src/lib.rs`)

| Public Item            | Purpose                                                          |
|------------------------|------------------------------------------------------------------|
| `ImageFormat`          | Enum of all detectable image formats                            |
| `Compression`          | Enum of detectable compression wrappers                         |
| `TarEntry`             | Parsed tar header: name, size, typeflag, mode, unsafe_path      |
| `DetectOutput`         | Serialisable output struct for the `detect` subcommand          |
| `detect_compression`   | Identify compression format from magic bytes                    |
| `detect_format_bytes`  | Pure format detection from a byte slice (no I/O)                |
| `detect_format`        | Format detection from a file path (reads first 1 024 bytes)     |
| `parse_tar_header`     | Parse a single 512-byte tar header block                        |
| `read_tar`             | Read all entries from an uncompressed tar file                  |
| `check_tar_safety`     | Report entries with path-traversal risk                         |
| `suggest_action`       | Map `ImageFormat` to a recommended `ImportAction`               |

## Data Flow

```
image file
    │
    ▼
head_bytes(path, 1024)
    │
    ▼
detect_format_bytes(&head)   →  ImageFormat
    │
    ▼
suggest_action(format, target)  →  ImportAction
    │
    ▼
printed / logged
```

For tar files:

```
tar file
    │
    ▼
read_tar(path)   →  Vec<TarEntry>
    │
    ├── list-tar: print each entry
    └── check-tar: check_tar_safety(&entries)  →  Vec<String> unsafe paths
```

## Safety Constraints

- `#![forbid(unsafe_code)]` at the crate root; no `unsafe` blocks anywhere.
- Path traversal is detected at parse time: any entry whose name starts with `/`
  or contains a `..` component sets `TarEntry::unsafe_path = true`.
