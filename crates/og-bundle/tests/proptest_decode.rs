//! Property-based binary decoder fuzzing for `og-bundle`:
//! Arbitrary and magic-prefixed malformed byte slices into KTX2, QOA, Opus,
//! and meshoptimizer vertex/index decoders must never panic or OOM.

use og_bundle::{ktx2, meshopt_codec, opus, qoa};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 256,
        ..ProptestConfig::default()
    })]

    #[test]
    fn binary_decoders_never_panic_on_arbitrary_bytes(
        raw in prop::collection::vec(any::<u8>(), 0..2048),
        vertex_count in 0usize..64,
        vertex_size in prop_oneof![Just(4usize), Just(8), Just(16), Just(32)],
        index_count in 0usize..192,
    ) {
        let _ = ktx2::parse(&raw);
        let _ = ktx2::metadata(&raw);
        let _ = ktx2::decode_rgba8(&raw, 0);

        let _ = qoa::decode(&raw);
        let _ = qoa::split(&raw, 4);

        let _ = opus::index(&raw);
        let _ = opus::decode(&raw);
        let _ = opus::split(&raw, 4);

        let _ = meshopt_codec::decode_vertex_buffer(&raw, vertex_count, vertex_size);
        let _ = meshopt_codec::decode_index_buffer(&raw, index_count);
    }

    #[test]
    fn magic_prefixed_malformed_payloads_never_panic(
        tail in prop::collection::vec(any::<u8>(), 0..512),
    ) {
        // KTX2 identifier
        let mut ktx = vec![0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A];
        ktx.extend_from_slice(&tail);
        let _ = ktx2::parse(&ktx);
        let _ = ktx2::decode_rgba8(&ktx, 0);

        // QOA magic ("qoaf")
        let mut q = b"qoaf".to_vec();
        q.extend_from_slice(&tail);
        let _ = qoa::decode(&q);

        // OG Opus magic ("OGOP")
        let mut op = b"OGOP".to_vec();
        op.extend_from_slice(&tail);
        let _ = opus::index(&op);
        let _ = opus::decode(&op);
    }
}
