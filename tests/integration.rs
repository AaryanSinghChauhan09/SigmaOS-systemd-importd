// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for the sigmaos-importd binary.

use std::io::Write;
use std::process::Command;

fn binary() -> std::path::PathBuf {
    // Use the binary built by cargo test
    let mut p = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    // current_exe is in target/debug/deps — go up to target/debug
    if p.ends_with("deps") {
        p.pop();
    }
    p.join("sigmaos-importd")
}

/// Create a minimal gzip-magic file (starts with \x1f\x8b).
fn make_gzip_file() -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    // gzip magic bytes followed by zeroes
    let mut data = vec![0x1f_u8, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00];
    data.extend_from_slice(&[0u8; 512]);
    f.write_all(&data).unwrap();
    f.flush().unwrap();
    f
}

/// Create a real tar file with two entries using the system tar command.
fn make_tar_file() -> Option<tempfile::NamedTempFile> {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(dir.path().join("alpha.txt"), b"hello").unwrap();
    std::fs::write(dir.path().join("beta.txt"), b"world").unwrap();

    let out = tempfile::NamedTempFile::new().unwrap();
    let tar_bin = std::env::var("SIGMAOS_TAR_BIN").unwrap_or_else(|_| "tar".to_string());
    let ok = Command::new(&tar_bin)
        .args(["-cf"])
        .arg(out.path())
        .arg("-C")
        .arg(dir.path())
        .arg(".")
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        Some(out)
    } else {
        None
    }
}

/// Create a tar with a path-traversal entry manually (raw 512-byte block).
fn make_evil_tar_file() -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    let mut block = [0u8; 512];
    // name: "../evil.sh"
    let name = b"../evil.sh";
    block[..name.len()].copy_from_slice(name);
    // mode
    block[100..108].copy_from_slice(b"0000644\0");
    // size = 0
    block[124..136].copy_from_slice(b"00000000000\0");
    // typeflag = regular file
    block[156] = b'0';
    // checksum field — fill spaces then compute
    block[148..156].copy_from_slice(b"        ");
    let cksum: u32 = block.iter().map(|&b| b as u32).sum();
    let cksum_str = format!("{:06o}\0 ", cksum);
    block[148..156].copy_from_slice(cksum_str.as_bytes());
    // Write header + two zero blocks (end-of-archive)
    f.write_all(&block).unwrap();
    f.write_all(&[0u8; 1024]).unwrap();
    f.flush().unwrap();
    f
}

/// Create a tar with only safe entries (the two-entry tar from make_tar_file, or a manual safe one).
fn make_safe_tar_file() -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    let mut block = [0u8; 512];
    let name = b"safe_file.txt";
    block[..name.len()].copy_from_slice(name);
    block[100..108].copy_from_slice(b"0000644\0");
    block[124..136].copy_from_slice(b"00000000000\0");
    block[156] = b'0';
    block[148..156].copy_from_slice(b"        ");
    let cksum: u32 = block.iter().map(|&b| b as u32).sum();
    let cksum_str = format!("{:06o}\0 ", cksum);
    block[148..156].copy_from_slice(cksum_str.as_bytes());
    f.write_all(&block).unwrap();
    f.write_all(&[0u8; 1024]).unwrap();
    f.flush().unwrap();
    f
}

/// 4.1 detect on a byte slice starting with \x1f\x8b: output contains "TarCompressed" and "Gzip"
#[test]
fn test_detect_gzip_output() {
    let file = make_gzip_file();
    let bin = binary();
    if !bin.exists() {
        eprintln!("binary not found, skipping: {}", bin.display());
        return;
    }
    let out = Command::new(&bin)
        .arg("detect")
        .arg(file.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("TarCompressed"),
        "expected TarCompressed in: {stdout}"
    );
    assert!(stdout.contains("Gzip"), "expected Gzip in: {stdout}");
}

/// 4.2 detect --json on a tar file: JSON parses, format == "Tar"
#[test]
fn test_detect_json_tar() {
    let Some(tar_file) = make_tar_file() else {
        eprintln!("tar not available, skipping test_detect_json_tar");
        return;
    };
    let bin = binary();
    if !bin.exists() {
        eprintln!("binary not found, skipping");
        return;
    }
    let out = Command::new(&bin)
        .arg("detect")
        .arg("--json")
        .arg(tar_file.path())
        .output()
        .unwrap();
    assert!(out.status.success(), "detect --json failed: {:?}", out);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect("valid JSON");
    assert_eq!(
        parsed["format"].as_str().unwrap_or(""),
        "Tar",
        "expected format=Tar, got: {parsed}"
    );
}

/// 4.3 list-tar on a tar with 2 entries: both names printed
#[test]
fn test_list_tar_two_entries() {
    let Some(tar_file) = make_tar_file() else {
        eprintln!("tar not available, skipping test_list_tar_two_entries");
        return;
    };
    let bin = binary();
    if !bin.exists() {
        eprintln!("binary not found, skipping");
        return;
    }
    let out = Command::new(&bin)
        .arg("list-tar")
        .arg(tar_file.path())
        .output()
        .unwrap();
    assert!(out.status.success(), "list-tar failed: {:?}", out);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("alpha.txt"),
        "expected alpha.txt in: {stdout}"
    );
    assert!(
        stdout.contains("beta.txt"),
        "expected beta.txt in: {stdout}"
    );
}

/// 4.4 check-tar on a tar with ../evil.sh: exit 1, ../evil.sh in stderr
#[test]
fn test_check_tar_unsafe() {
    let evil_tar = make_evil_tar_file();
    let bin = binary();
    if !bin.exists() {
        eprintln!("binary not found, skipping");
        return;
    }
    let out = Command::new(&bin)
        .arg("check-tar")
        .arg(evil_tar.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "expected exit 1 for unsafe tar");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("../evil.sh"),
        "expected ../evil.sh in stderr: {stderr}"
    );
}

/// 4.5 check-tar on a safe tar: exit 0
#[test]
fn test_check_tar_safe() {
    let safe_tar = make_safe_tar_file();
    let bin = binary();
    if !bin.exists() {
        eprintln!("binary not found, skipping");
        return;
    }
    let out = Command::new(&bin)
        .arg("check-tar")
        .arg(safe_tar.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "expected exit 0 for safe tar");
}
