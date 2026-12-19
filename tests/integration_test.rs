// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use systemd_importd::{detect_compression, Compression};

#[test]
fn detect_compression_identifies_gzip_and_zstd_magic() {
    // Arrange & Act & Assert
    assert_eq!(
        detect_compression(&[0x1f, 0x8b, 0x08, 0x00]),
        Some(Compression::Gzip)
    );
    assert_eq!(
        detect_compression(&[0x28, 0xb5, 0x2f, 0xfd]),
        Some(Compression::Zstd)
    );
    assert_eq!(detect_compression(&[0x00, 0x01, 0x02, 0x03]), None);
}
