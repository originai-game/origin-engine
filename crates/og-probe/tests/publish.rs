//! A `publish` build keeps only the 8 player-facing members
//! (`cargo test -p og-probe --features publish --test tests publish::`).
#![cfg(feature = "publish")]

use crate::support;

use og_probe::{BUILD, MEMBERS, PROTOCOL_VERSION, PUBLISH_MEMBERS};
use serde_json::json;

#[test]
fn only_player_facing_members_answer() {
    let mut h = support::build(7, true);
    let hello = h.result(
        "hello",
        json!({
            "hostBuildId": og_core::build_identity::host_build(),
            "simAbiId": og_core::build_identity::sim_abi(),
        }),
    );
    assert_eq!(hello["protocolVersion"], json!(PROTOCOL_VERSION));
    assert_eq!(hello["build"], json!("publish"));
    assert_eq!(BUILD, "publish");
    assert_eq!(PUBLISH_MEMBERS.len(), 8);
    assert_eq!(
        hello["members"],
        json!([
            "hello", "tick", "state", "pick", "pick_ui", "entity", "input", "capture"
        ])
    );

    let params = json!({
        "hostBuildId": og_core::build_identity::host_build(),
        "id": "player",
        "x": 1,
        "y": 1,
        "event": {"kind": "key", "key": "KeyA", "action": "press"}
    });
    for member in MEMBERS {
        let r = h.call(member, params.clone());
        if PUBLISH_MEMBERS.contains(member) {
            assert!(r.get("result").is_some(), "{member}: {r}");
        } else {
            assert_eq!(
                r["error"]["code"],
                json!(-32601),
                "{member} is dropped in publish: {r}"
            );
        }
    }

    // `observe` is not a protocol member.
    let obs = h.call("observe", json!({}));
    assert_eq!(obs["error"]["code"], json!(-32601));
}
