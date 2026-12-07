//! Property-based codec fuzzing and roundtrip tests for `og-timeline`:
//! 1. Arbitrary and magic-prefixed (`OGTL` / `OGPT`) malformed slices never panic or OOM.
//! 2. Generated `Timeline` and `PathDesc` lists roundtrip identically through binary codecs.

use og_core::math::Vec3;
use og_timeline::{
    EventKey, MarkerKey, PathDesc, PathKind, Timeline, Track, paths_from_bytes, paths_to_bytes,
};
use proptest::prelude::*;

fn arb_path_desc() -> impl Strategy<Value = PathDesc> {
    (
        prop::collection::vec(
            (-100.0f32..100.0, -100.0f32..100.0, -100.0f32..100.0),
            2..12,
        ),
        any::<bool>(),
        prop_oneof![
            Just(PathKind::Linear),
            Just(PathKind::CatmullRom),
            Just(PathKind::Bezier),
        ],
        0.0f32..1.0,
    )
        .prop_map(|(pts, closed, kind, tension)| PathDesc {
            points: pts
                .into_iter()
                .map(|(x, y, z)| Vec3::new(x, y, z))
                .collect(),
            closed,
            kind,
            tension,
        })
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 256,
        ..ProptestConfig::default()
    })]

    #[test]
    fn timeline_and_paths_decoders_never_panic_on_malformed_bytes(
        raw in prop::collection::vec(any::<u8>(), 0..2048),
    ) {
        let _ = Timeline::from_bytes(&raw);
        let _ = paths_from_bytes(&raw);

        let mut ogtl = b"OGTL".to_vec();
        ogtl.extend_from_slice(&raw);
        let _ = Timeline::from_bytes(&ogtl);

        let mut ogpt = b"OGPT".to_vec();
        ogpt.extend_from_slice(&raw);
        let _ = paths_from_bytes(&ogpt);
    }

    #[test]
    fn timeline_and_paths_binary_codec_roundtrips_exactly(
        name in "[a-zA-Z0-9_-]{0,24}",
        duration in 0.0f32..600.0,
        paths in prop::collection::vec(("[a-z0-9_]{1,12}", arb_path_desc()), 0..4),
        markers in prop::collection::vec((0.0f32..600.0, "[a-z0-9_]{1,12}"), 0..8),
        events in prop::collection::vec((0.0f32..600.0, "[a-z0-9_.]{1,16}", any::<bool>()), 0..8),
    ) {
        let tl = Timeline {
            name,
            duration,
            paths: paths.clone(),
            tracks: vec![
                Track::Marker(
                    markers
                        .into_iter()
                        .map(|(time, name)| MarkerKey { time, name })
                        .collect(),
                ),
                Track::Event(
                    events
                        .into_iter()
                        .map(|(time, action, retroactive)| EventKey {
                            time,
                            action,
                            retroactive,
                        })
                        .collect(),
                ),
            ],
        };

        let bytes = tl.to_bytes();
        let decoded = Timeline::from_bytes(&bytes).expect("valid timeline must decode");
        prop_assert_eq!(decoded.to_bytes(), bytes);

        let pbytes = paths_to_bytes(&paths);
        let pdec = paths_from_bytes(&pbytes).expect("valid paths must decode");
        prop_assert_eq!(paths_to_bytes(&pdec), pbytes);
    }
}
