//! Property-based parser fuzzing and roundtrip tests for `og-blob`:
//! 1. Arbitrary byte slices and LZ4 payloads never panic or OOM.
//! 2. Valid `BlobWriter` blobs roundtrip every section cleanly; truncations and
//!    single-byte corruptions never panic.

use og_blob::{Blob, BlobWriter, HEADER_SIZE, Header, MAGIC, lz4};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 256,
        ..ProptestConfig::default()
    })]

    #[test]
    fn arbitrary_bytes_never_panic_blob_parse_or_lz4(
        raw in prop::collection::vec(any::<u8>(), 0..2048),
        expected_len in 0usize..65536,
    ) {
        let _ = Blob::parse(&raw, "fuzz.ogb");

        let mut with_magic = Vec::with_capacity(MAGIC.len() + raw.len());
        with_magic.extend_from_slice(&MAGIC);
        with_magic.extend_from_slice(&raw);
        let _ = Blob::parse(&with_magic, "fuzz-magic.ogb");

        let _ = lz4::decompress(&raw, expected_len);
    }

    #[test]
    fn blob_writer_roundtrips_and_resists_mutation_and_truncation(
        type_hash in any::<u64>(),
        cook_stamp in any::<u64>(),
        sections in prop::collection::vec(
            (
                "[a-z][a-z0-9_.]{0,15}",
                prop::collection::vec(any::<u8>(), 0..256),
                prop_oneof![Just(1u32), Just(4), Just(16), Just(64)],
            ),
            1..8,
        ),
        flip_pos in any::<usize>(),
        flip_mask in 1u8..=255,
        trunc_ratio in 0usize..100,
    ) {
        let mut writer = BlobWriter::new(type_hash, cook_stamp);
        let mut unique = Vec::new();
        for (name, data, align) in sections {
            if !unique.iter().any(|(n, _): &(String, Vec<u8>)| *n == name) {
                writer.raw(&name, data.clone(), align);
                unique.push((name, data));
            }
        }
        let encoded = writer.finish();
        let parsed = Blob::parse(&encoded, "roundtrip.ogb").expect("valid blob must parse");
        let prefix = &encoded[..HEADER_SIZE];
        prop_assert_eq!(Header::parse(prefix, "prefix").unwrap(), *parsed.header());
        prop_assert!(Header::parse(&prefix[..HEADER_SIZE - 1], "short").is_err());
        let mut reserved = prefix.to_vec();
        reserved[52] = 1;
        prop_assert!(Header::parse(&reserved, "reserved").is_err());
        prop_assert_eq!(parsed.header().type_hash, type_hash);
        prop_assert_eq!(parsed.header().cook_stamp, cook_stamp);
        for (name, data) in &unique {
            prop_assert_eq!(parsed.raw(name).unwrap(), data.as_slice());
        }

        // Single-byte corruption must never panic.
        let mut mutated = encoded.clone();
        let idx = flip_pos % mutated.len();
        mutated[idx] ^= flip_mask;
        let _ = Blob::parse(&mutated, "mutated.ogb");

        // Arbitrary truncation must return Err cleanly (never panic).
        let cut = (encoded.len() * trunc_ratio) / 100;
        if cut < encoded.len() {
            prop_assert!(Blob::parse(&encoded[..cut], "truncated.ogb").is_err());
        }
    }
}
