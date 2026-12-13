# Format Detection

`detect_format_bytes` identifies disk image formats by reading magic bytes from the
start of the file. No decompression or full parse is performed; detection is based
solely on fixed byte patterns at known offsets.

## Detectable Formats

### Compression Wrappers

Detected before all other formats. When a compression magic is found, the format is
reported as `TarCompressed(<Compression>)` (the inner format is not inspected).

| Format  | Offset | Magic bytes (hex)             | Notes                     |
|---------|--------|-------------------------------|---------------------------|
| Gzip    | 0      | `1F 8B`                       | RFC 1952                  |
| Xz      | 0      | `FD 37 7A 58 5A 00`           | 6-byte magic              |
| Zstd    | 0      | `28 B5 2F FD`                 | 4-byte magic              |
| Bzip2   | 0      | `42 5A 68`                    | "BZh" header              |
| Lz4     | 0      | `02 21 4C 18`                 | LZ4 frame magic           |
| Lzo     | 0      | `89 4C 5A 4F`                 | LZO magic                 |

### Archive Formats

| Format    | Offset | Magic bytes / pattern          | Notes                                |
|-----------|--------|--------------------------------|--------------------------------------|
| Tar       | 257    | `75 73 74 61 72` ("ustar")     | POSIX ustar and GNU tar              |
| Cpio      | 0      | `30 37 30 37 30 31` ("070701") | cpio newc format                     |
| Cpio CRC  | 0      | `30 37 30 37 30 32` ("070702") | cpio newc with CRC                   |

### Disk Image Formats

| Format      | Offset | Magic bytes / pattern                      | Notes                              |
|-------------|--------|--------------------------------------------|-------------------------------------|
| GPT         | 512    | `45 46 49 20 50 41 52 54` ("EFI PART")     | GUID Partition Table header at LBA1 |
| MBR         | 446+4  | Non-zero partition type byte               | Traditional MBR partition table     |
| ext4        | 1080   | `53 EF`                                    | ext2/3/4 superblock magic           |
| XFS         | 0      | `58 46 53 42` ("XFSB")                     | XFS superblock                      |
| Btrfs       | 65608  | `5F 42 48 52` ("_BHR")                     | Btrfs superblock at offset 0x10040  |

## Detection Priority

1. Compression wrappers (checked first)
2. cpio (`070701` / `070702`)
3. tar (`ustar` at offset 257)
4. GPT (`EFI PART` at offset 512)
5. MBR (non-zero partition type bytes at 446+4)
6. ext4, XFS, Btrfs superblocks
7. `Unknown` (no magic matched)

## Notes

- The detector reads at most 1 024 bytes for most formats. Filesystem superblocks
  (ext4 at offset 1080, XFS at 4096, Btrfs at 65608) require more bytes; if the
  file is shorter, those checks are skipped.
- Compressed tars are reported as `TarCompressed(<Compression>)`. The inner format
  (e.g. tar vs. cpio) is not inspected without decompression.
