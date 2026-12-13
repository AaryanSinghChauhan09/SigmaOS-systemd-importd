// SPDX-License-Identifier: GPL-3.0-or-later
//! Property-based tests for sigmaos-systemd-importd.

use proptest::prelude::*;
use systemd_importd::{check_tar_safety, detect_format_bytes, parse_tar_header, TarEntry};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// P1 — detect_format_bytes never panics on arbitrary byte input.
    #[test]
    fn p1_detect_format_bytes_never_panics(data: Vec<u8>) {
        let _ = detect_format_bytes(&data);
    }

    /// P2 — parse_tar_header never panics on exactly 512-byte input.
    #[test]
    fn p2_parse_tar_header_never_panics(data in proptest::collection::vec(any::<u8>(), 512)) {
        let _ = parse_tar_header(&data);
    }

    /// P3 — check_tar_safety subset invariant:
    /// the number of unsafe entries returned ≤ total entries,
    /// and every returned path matches an entry with unsafe_path=true.
    #[test]
    fn p3_check_tar_safety_subset_invariant(
        entries in proptest::collection::vec(
            (
                "[a-zA-Z0-9./]{0,20}",  // name
                0u64..1024,             // size
                any::<u8>(),            // typeflag
                0u32..0o777,            // mode
                any::<bool>(),          // unsafe_path
            ),
            0..50,
        )
    ) {
        let tar_entries: Vec<TarEntry> = entries
            .into_iter()
            .map(|(name, size, typeflag, mode, unsafe_path)| TarEntry {
                name,
                size,
                typeflag,
                mode,
                unsafe_path,
            })
            .collect();

        let unsafe_found = check_tar_safety(&tar_entries);

        // The number of reported unsafe entries must not exceed total entries.
        prop_assert!(unsafe_found.len() <= tar_entries.len());

        // Every reported entry must correspond to an entry that has unsafe_path = true.
        for msg in &unsafe_found {
            let path = msg.strip_prefix("unsafe path: ").unwrap_or(msg);
            let found = tar_entries.iter().any(|e| e.unsafe_path && e.name == path);
            prop_assert!(found, "reported unsafe path '{}' not found in entries", path);
        }

        // Every entry with unsafe_path = true must appear in the result.
        let unsafe_names: std::collections::HashSet<&str> = unsafe_found
            .iter()
            .map(|s| s.strip_prefix("unsafe path: ").unwrap_or(s))
            .collect();
        for e in &tar_entries {
            if e.unsafe_path {
                prop_assert!(
                    unsafe_names.contains(e.name.as_str()),
                    "unsafe entry '{}' missing from check_tar_safety result",
                    e.name
                );
            }
        }
    }
}
