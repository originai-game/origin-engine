//! Property-based codec fuzzing and roundtrip tests for `og-input`:
//! 1. Arbitrary and `OGIA`-prefixed malformed byte slices into `ActionMap::restore_state`
//!    must never panic or OOM.
//! 2. Valid `ActionMap::save_state -> restore_state` roundtrips identically.

use og_input::actions::{ActionDesc, ActionKind, ActionMap, Binding, OGIA_MAGIC};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 256,
        ..ProptestConfig::default()
    })]

    #[test]
    fn restore_state_never_panics_on_malformed_bytes(
        raw in prop::collection::vec(any::<u8>(), 0..2048),
    ) {
        let base = ActionMap::default();
        let _ = base.restore_state(&raw);

        let mut with_magic = OGIA_MAGIC.to_vec();
        with_magic.extend_from_slice(&raw);
        let _ = base.restore_state(&with_magic);
    }

    #[test]
    fn action_map_binary_codec_roundtrips_deterministically(
        names in prop::collection::vec("[a-z][a-z0-9_]{0,12}", 1..8),
        deadzone in 0.0f32..0.9,
        threshold in 0.05f32..0.95,
        toggle in any::<bool>(),
    ) {
        let mut map = ActionMap::default();
        let mut seen = Vec::new();
        for name in names {
            if seen.contains(&name) {
                continue;
            }
            seen.push(name.clone());
            map.define(ActionDesc {
                name,
                kind: ActionKind::Button,
                context: "gameplay".into(),
                label: "Action".into(),
                bindings: vec![Binding {
                    control: "Space".into(),
                    scale: 1.0,
                    deadzone,
                    ..Binding::default()
                }],
                threshold,
                deadzone,
                hold_ms: 250.0,
                buffer_ticks: 4,
                locked: false,
                toggle,
            })
            .unwrap();
        }
        let saved = map.save_state();
        let restored = map.restore_state(&saved).expect("valid OGIA must restore");
        prop_assert_eq!(restored.save_state(), saved);
    }
}
