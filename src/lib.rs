// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! SigmaOS-systemd-importd: disk image import model.
//!
//! - Image format detection from magic bytes: tar (`ustar`),
//!   gzip/xz/zstd/bzip2/lz4/zstd compression wrappers, cpio `newc`,
//!   raw disk images (GPT `EFI PART`, MBR partition table, filesystem
//!   superblocks ext4/xfs/btrfs).
//! - Tar header parser (ustar/pax-lite): name, size, typeflag, mode —
//!   enough for import listing and path-traversal safety checks.
//! - Import plan: image → suggested import actions
//!   (unpack-to-directory, dd-to-device, mount-loop).
//!
//! Env: SIGMAOS_LOG (tracing level), SIGMAOS_TAR_BIN (tar binary override).

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Detected image format.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ImageFormat {
    /// POSIX tar archive.
    Tar,
    /// Compressed tar (compression kind recorded).
    TarCompressed(Compression),
    /// cpio newc archive.
    Cpio,
    /// Cpio compressed.
    CpioCompressed(Compression),
    /// Raw disk image with partition table or filesystem.
    RawDisk,
    /// Filesystem image without partition table.
    Filesystem,
    /// Unknown.
    Unknown,
}

/// Compression formats detectable by magic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Compression {
    Gzip,
    Xz,
    Zstd,
    Bzip2,
    Lz4,
    Lzo,
}

impl Compression {
    /// Decompression command name.
    pub fn cmd(self) -> &'static str {
        match self {
            Self::Gzip => "gzip",
            Self::Xz => "xz",
            Self::Zstd => "zstd",
            Self::Bzip2 => "bzip2",
            Self::Lz4 => "lz4",
            Self::Lzo => "lzop",
        }
    }
    /// Decompress flag.
    pub fn flag(self) -> &'static str {
        match self {
            Self::Gzip => "-d",
            Self::Xz => "-d",
            Self::Zstd => "-d",
            Self::Bzip2 => "-d",
            Self::Lz4 => "-d",
            Self::Lzo => "-d",
        }
    }
}

/// Detect compression from the first bytes of a file.
pub fn detect_compression(head: &[u8]) -> Option<Compression> {
    if head.starts_with(&[0x1F, 0x8B]) {
        Some(Compression::Gzip)
    } else if head.starts_with(&[0xFD, b'7', b'z', b'X', b'Z', 0x00]) {
        Some(Compression::Xz)
    } else if head.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
        Some(Compression::Zstd)
    } else if head.starts_with(&[0x42, 0x5A, 0x68]) {
        Some(Compression::Bzip2)
    } else if head.starts_with(&[0x02, 0x21, 0x4C, 0x18]) {
        Some(Compression::Lz4)
    } else if head.starts_with(&[0x89, 0x4C, 0x5A, 0x4F]) {
        Some(Compression::Lzo)
    } else {
        None
    }
}

/// Read first `n` bytes of a file for format detection.
pub fn head_bytes(path: &Path, n: usize) -> io::Result<Vec<u8>> {
    let mut f = File::open(path)?;
    let mut buf = vec![0u8; n];
    let got = f.read(&mut buf)?;
    buf.truncate(got);
    Ok(buf)
}

/// Detect image format by sniffing magic (first 1024 bytes).
pub fn detect_format(path: &Path) -> io::Result<ImageFormat> {
    let head = head_bytes(path, 1024)?;
    Ok(detect_format_bytes(&head))
}

/// Pure byte-based format detection (testable).
pub fn detect_format_bytes(head: &[u8]) -> ImageFormat {
    // Compression wrapper → peek can't decompress here; report as
    // compressed and let caller chain detection.
    if let Some(c) = detect_compression(head) {
        return ImageFormat::TarCompressed(c);
    }
    // cpio newc magic "070701" / "070702" (crc).
    if head.len() >= 6 && (&head[..6] == b"070701" || &head[..6] == b"070702") {
        return ImageFormat::Cpio;
    }
    // tar: "ustar" at offset 257.
    if head.len() >= 262 && &head[257..262] == b"ustar" {
        return ImageFormat::Tar;
    }
    // GPT: "EFI PART" at LBA1 offset 512 — need >512 bytes.
    if head.len() >= 520 && &head[512..520] == b"EFI PART" {
        return ImageFormat::RawDisk;
    }
    // MBR: partition entries at 446..510 with nonzero type bytes.
    if head.len() >= 512 {
        let types: Vec<u8> = (446..462).step_by(16).map(|i| head[i + 4]).collect();
        if types.iter().any(|&t| t != 0 && t != 0xEE) {
            return ImageFormat::RawDisk;
        }
        // Single filesystem superblocks.
        if head.len() >= 1080 && &head[1080..1082] == b"\x53\xEF" {
            return ImageFormat::Filesystem; // ext magic
        }
        if head.len() >= 4096 && &head[4096..4100] == b"XFSB" {
            return ImageFormat::Filesystem; // xfs
        }
        if head.len() >= 65536 && &head[65608..65612] == b"_BHR" {
            return ImageFormat::Filesystem; // btrfs at 0x10040
        }
    }
    ImageFormat::Unknown
}

/// A parsed tar entry.
#[derive(Debug, Clone)]
pub struct TarEntry {
    /// Entry name (NUL-trimmed).
    pub name: String,
    /// File size in bytes.
    pub size: u64,
    /// Type flag ('0' file, '5' dir, '2' symlink, etc.).
    pub typeflag: u8,
    /// Octal mode.
    pub mode: u32,
    /// Whether the name escapes the extraction root (../, absolute).
    pub unsafe_path: bool,
}

impl TarEntry {
    /// True for regular files and directories.
    pub fn is_file(&self) -> bool {
        self.typeflag == b'0' || self.typeflag == 0
    }
    pub fn is_dir(&self) -> bool {
        self.typeflag == b'5'
    }
}

fn parse_octal(field: &[u8]) -> u64 {
    let mut v = 0u64;
    for &b in field {
        if b == 0 || b == b' ' {
            break;
        }
        if (b'0'..=b'7').contains(&b) {
            v = v * 8 + (b - b'0') as u64;
        }
    }
    v
}

/// Parse one 512-byte tar header block.
pub fn parse_tar_header(block: &[u8]) -> Option<TarEntry> {
    if block.len() < 512 {
        return None;
    }
    // All-zero block = end of archive.
    if block.iter().all(|&b| b == 0) {
        return None;
    }
    let name_end = block[..100].iter().position(|&b| b == 0).unwrap_or(100);
    let name = String::from_utf8_lossy(&block[..name_end]).to_string();
    let size = parse_octal(&block[124..136]);
    let mode = parse_octal(&block[100..108]) as u32;
    let typeflag = block[156];
    // Path traversal: absolute paths or .. components.
    let unsafe_path = name.starts_with('/') || name.split('/').any(|c| c == "..");
    Some(TarEntry {
        name,
        size,
        typeflag,
        mode,
        unsafe_path,
    })
}

/// Iterate tar entries from an uncompressed tar file.
pub fn read_tar(path: &Path) -> io::Result<Vec<TarEntry>> {
    let mut f = File::open(path)?;
    let mut entries = Vec::new();
    let mut block = [0u8; 512];
    loop {
        let n = f.read(&mut block)?;
        if n < 512 {
            break;
        }
        match parse_tar_header(&block) {
            None => break, // zero block or EOF
            Some(e) => {
                // Skip file data: ceil(size/512) blocks.
                let data_blocks = e.size.div_ceil(512);
                if data_blocks > 0 {
                    let mut skipped = 0u64;
                    let mut buf = [0u8; 8192];
                    let remaining = data_blocks * 512;
                    while skipped < remaining {
                        let want = std::cmp::min((remaining - skipped) as usize, buf.len());
                        let r = f.read(&mut buf[..want])?;
                        if r == 0 {
                            break;
                        }
                        skipped += r as u64;
                    }
                }
                entries.push(e);
            }
        }
    }
    Ok(entries)
}

/// Import plan for a detected format.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ImportAction {
    /// Extract archive into a directory tree.
    UnpackToDir { target: PathBuf },
    /// Write raw image to a block device/file.
    WriteRaw { target: PathBuf },
    /// Mount filesystem image via loop device.
    MountLoop { target: PathBuf },
    /// Decompress first, then decide.
    DecompressThen(Box<ImportAction>),
}

/// Suggest an import action for a format+target.
pub fn suggest_action(format: &ImageFormat, target: &Path) -> ImportAction {
    match format {
        ImageFormat::Tar | ImageFormat::Cpio => ImportAction::UnpackToDir {
            target: target.to_path_buf(),
        },
        ImageFormat::TarCompressed(_) | ImageFormat::CpioCompressed(_) => {
            ImportAction::DecompressThen(Box::new(ImportAction::UnpackToDir {
                target: target.to_path_buf(),
            }))
        }
        ImageFormat::RawDisk | ImageFormat::Filesystem => ImportAction::WriteRaw {
            target: target.to_path_buf(),
        },
        ImageFormat::Unknown => ImportAction::UnpackToDir {
            target: target.to_path_buf(),
        },
    }
}

/// Validate tar entries for safe extraction: all names must be
/// relative and free of `..`.
pub fn check_tar_safety(entries: &[TarEntry]) -> Vec<String> {
    entries
        .iter()
        .filter(|e| e.unsafe_path)
        .map(|e| format!("unsafe path: {}", e.name))
        .collect()
}

/// Output structure for `detect` subcommand JSON mode.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DetectOutput {
    pub format: String,
    pub compression: Option<String>,
    pub suggested_action: String,
}

impl DetectOutput {
    pub fn from_format(fmt: &ImageFormat, target: &Path) -> Self {
        let (format, compression) = match fmt {
            ImageFormat::Tar => ("Tar".to_string(), None),
            ImageFormat::TarCompressed(c) => {
                ("TarCompressed".to_string(), Some(format!("{:?}", c)))
            }
            ImageFormat::Cpio => ("Cpio".to_string(), None),
            ImageFormat::CpioCompressed(c) => {
                ("CpioCompressed".to_string(), Some(format!("{:?}", c)))
            }
            ImageFormat::RawDisk => ("RawDisk".to_string(), None),
            ImageFormat::Filesystem => ("Filesystem".to_string(), None),
            ImageFormat::Unknown => ("Unknown".to_string(), None),
        };
        let action = suggest_action(fmt, target);
        let suggested_action = match &action {
            ImportAction::UnpackToDir { .. } => "UnpackToDir".to_string(),
            ImportAction::WriteRaw { .. } => "WriteRaw".to_string(),
            ImportAction::MountLoop { .. } => "MountLoop".to_string(),
            ImportAction::DecompressThen(_) => "DecompressThen(UnpackToDir)".to_string(),
        };
        Self {
            format,
            compression,
            suggested_action,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_gzip_magic() {
        assert_eq!(
            detect_compression(&[0x1F, 0x8B, 0x08]),
            Some(Compression::Gzip)
        );
        assert_eq!(
            detect_compression(&[0x28, 0xB5, 0x2F, 0xFD]),
            Some(Compression::Zstd)
        );
        assert_eq!(detect_compression(b"hello"), None);
    }

    #[test]
    fn detect_tar_by_ustar() {
        let mut head = vec![0u8; 512];
        head[257..262].copy_from_slice(b"ustar");
        assert_eq!(detect_format_bytes(&head), ImageFormat::Tar);
    }

    #[test]
    fn detect_cpio() {
        assert_eq!(detect_format_bytes(b"070701"), ImageFormat::Cpio);
    }

    #[test]
    fn detect_gpt_raw() {
        let mut head = vec![0u8; 1024];
        head[512..520].copy_from_slice(b"EFI PART");
        assert_eq!(detect_format_bytes(&head), ImageFormat::RawDisk);
    }

    #[test]
    fn tar_header_parse() {
        let mut block = [0u8; 512];
        block[..4].copy_from_slice(b"file");
        block[100..108].copy_from_slice(b"0000644\0");
        block[124..136].copy_from_slice(b"00000000012\0");
        block[156] = b'0';
        let e = parse_tar_header(&block).unwrap();
        assert_eq!(e.name, "file");
        assert_eq!(e.size, 10);
        assert_eq!(e.mode, 0o644);
        assert!(e.is_file());
        assert!(!e.unsafe_path);
    }

    #[test]
    fn tar_unsafe_path() {
        let mut block = [0u8; 512];
        block[..10].copy_from_slice(b"../evil.sh");
        let e = parse_tar_header(&block).unwrap();
        assert!(e.unsafe_path);
        let mut block2 = [0u8; 512];
        block2[..5].copy_from_slice(b"/etc/");
        let e2 = parse_tar_header(&block2).unwrap();
        assert!(e2.unsafe_path);
    }

    #[test]
    fn tar_roundtrip_real_file() {
        // Build a tiny tar with `tar` CLI if available, else skip.
        let dir = std::env::temp_dir().join(format!("importd-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src/sub")).unwrap();
        std::fs::write(dir.join("src/a.txt"), "hello").unwrap();
        std::fs::write(dir.join("src/sub/b.txt"), "world").unwrap();
        let tar_path = dir.join("test.tar");
        let tar_bin = std::env::var("SIGMAOS_TAR_BIN").unwrap_or_else(|_| "tar".to_string());
        let ok = std::process::Command::new(tar_bin)
            .args(["-cf"])
            .arg(&tar_path)
            .arg("-C")
            .arg(dir.join("src"))
            .arg(".")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            let entries = read_tar(&tar_path).unwrap();
            assert!(entries.len() >= 2);
            assert!(entries.iter().any(|e| e.name.contains("a.txt")));
            assert!(check_tar_safety(&entries).is_empty());
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn suggest_actions() {
        assert!(matches!(
            suggest_action(&ImageFormat::Tar, Path::new("/tmp/x")),
            ImportAction::UnpackToDir { .. }
        ));
        assert!(matches!(
            suggest_action(&ImageFormat::RawDisk, Path::new("/dev/sda")),
            ImportAction::WriteRaw { .. }
        ));
        assert!(matches!(
            suggest_action(
                &ImageFormat::TarCompressed(Compression::Gzip),
                Path::new("/tmp/x")
            ),
            ImportAction::DecompressThen(_)
        ));
    }

    #[test]
    fn detect_output_from_format() {
        let fmt = ImageFormat::TarCompressed(Compression::Gzip);
        let out = DetectOutput::from_format(&fmt, Path::new("/tmp/x"));
        assert_eq!(out.format, "TarCompressed");
        assert_eq!(out.compression.as_deref(), Some("Gzip"));
        assert_eq!(out.suggested_action, "DecompressThen(UnpackToDir)");
    }
}
