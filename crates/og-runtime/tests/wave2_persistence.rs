//! Wave 2 persistence integration tests:
//! - `og.PersistentId` mint/find/restore through the host ABI;
//! - Cross-build `og-save:` loading (matching schemas pass across different engine build strings);
//! - `SaveEdit` migrating component types & fields inside unloaded persisted `StreamCell`s (`og.cells`).

use og_runtime::wire::ToJson;
use og_runtime::{
    Dispatch, Hooks, og_engine_create, og_engine_frame, og_game_game, og_host_begin_bundle,
    og_reflect_define_component, og_save_edit_close, og_save_edit_drop_type, og_save_edit_records,
    og_save_edit_rename_field, og_save_edit_rename_type, og_save_edit_set_records,
    og_save_edit_text, og_world_find_persistent, og_world_get, og_world_insert,
    og_world_mint_persistent_id, og_world_open_save, og_world_restore, og_world_snapshot,
    og_world_spawn, set_hooks,
};
use serde_json::{Value, json};
use std::rc::Rc;

struct NoopHooks;

impl Hooks for NoopHooks {
    fn dispatch(&self, _call: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
}

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&og_runtime::wire::WireValue::from(v))
}

fn make_engine(seed: u32, components: &[(&str, Value)]) -> u32 {
    set_hooks(Rc::new(NoopHooks));
    og_host_begin_bundle();
    for (name, fields) in components {
        og_reflect_define_component((*name).into(), &wire(fields.clone())).unwrap();
    }
    let game = og_game_game(Some(&wire(json!({
        "seed": seed,
        "tickRate": 60,
        "saveVersion": 2
    }))));
    let eng = og_engine_create(game, &wire(json!({}))).unwrap();
    let frame = og_engine_frame(eng, 0.0);
    assert!(frame.ok, "{frame:?}");
    eng
}

/// Rewrites the `OGSV` envelope's engine build identity string (and updates its FNV-1a checksum)
/// to simulate a save written by another engine build.
fn rewrite_ogsv_build_identity(save_text: &str, foreign_build: &str) -> String {
    let b64 = save_text.strip_prefix("og-save:").expect("og-save prefix");
    let deflated = og_core::base64::decode(b64).expect("base64");
    let payload = miniz_oxide::inflate::decompress_to_vec(&deflated).expect("inflate");
    assert_eq!(&payload[..4], b"OGSV");
    let header = &payload[..24];
    let body = &payload[24..];
    let old_len = u32::from_le_bytes(body[..4].try_into().unwrap()) as usize;
    let rest = &body[4 + old_len..];

    let mut new_body = Vec::with_capacity(4 + foreign_build.len() + rest.len());
    new_body.extend_from_slice(&(foreign_build.len() as u32).to_le_bytes());
    new_body.extend_from_slice(foreign_build.as_bytes());
    new_body.extend_from_slice(rest);
    let new_hash = og_core::hash::hash_bytes(&new_body);

    let mut new_payload = Vec::with_capacity(24 + new_body.len());
    new_payload.extend_from_slice(&header[..12]);
    new_payload.extend_from_slice(&new_hash.to_le_bytes());
    new_payload.extend_from_slice(&header[20..24]);
    new_payload.extend_from_slice(&new_body);

    let recompressed = miniz_oxide::deflate::compress_to_vec(&new_payload, 6);
    format!("og-save:{}", og_core::base64::encode(&recompressed))
}

#[test]
fn persistent_id_host_abi_and_cross_build_ogsv_restore() {
    let comps = [(
        "W2Marker",
        json!([{ "name": "score", "kind": "u32", "default": 0, "options": {} }]),
    )];
    let eng = make_engine(7, &comps);

    let e = og_world_spawn(eng, Some(&wire(json!({ "name": "hero" })))).unwrap();
    let pid = og_world_mint_persistent_id(eng).unwrap();
    assert!(pid.hi != 0 || pid.lo != 0);
    og_world_insert(
        eng,
        e as f64,
        "og.PersistentId".into(),
        Some(&wire(json!({ "hi": pid.hi, "lo": pid.lo }))),
    )
    .unwrap();
    og_world_insert(
        eng,
        e as f64,
        "W2Marker".into(),
        Some(&wire(json!({ "score": 99 }))),
    )
    .unwrap();

    assert_eq!(og_world_find_persistent(eng, pid.hi, pid.lo), Some(e));

    let save = og_world_snapshot(eng, None).unwrap();
    let foreign_save = rewrite_ogsv_build_identity(&save, "other-engine-build-v2027");

    // Restoring a cross-build OGSV into a fresh engine preserves PersistentId lookup and data.
    let eng2 = make_engine(7, &comps);
    og_world_restore(eng2, foreign_save, None).unwrap();
    let found = og_world_find_persistent(eng2, pid.hi, pid.lo).expect("found after restore");
    let marker = og_world_get(eng2, found as f64, "W2Marker".into()).unwrap();
    assert_eq!(marker.to_json()["score"], json!(99));
}

#[test]
fn save_edit_migrates_unloaded_persisted_cell_rows() {
    let v1_comps = [
        (
            "W2Chest",
            json!([{ "name": "gold", "kind": "u32", "default": 0, "options": {} }]),
        ),
        (
            "W2Junk",
            json!([{ "name": "flag", "kind": "u32", "default": 0, "options": {} }]),
        ),
    ];
    let eng_v1 = make_engine(11, &v1_comps);

    // Ensure og.StreamCell + og.cells block are attached, and place a live entity with W2Chest.
    let cell = og_world_spawn(eng_v1, Some(&wire(json!({ "name": "cell_a" })))).unwrap();
    og_world_insert(
        eng_v1,
        cell as f64,
        "og.StreamCell".into(),
        Some(&wire(
            json!({ "persist": true, "autoCapture": true, "load": 10.0 }),
        )),
    )
    .unwrap();
    let live_chest = og_world_spawn(eng_v1, Some(&wire(json!({ "name": "live_chest" })))).unwrap();
    og_world_insert(
        eng_v1,
        live_chest as f64,
        "W2Chest".into(),
        Some(&wire(json!({ "gold": 50 }))),
    )
    .unwrap();
    og_world_insert(
        eng_v1,
        live_chest as f64,
        "W2Junk".into(),
        Some(&wire(json!({ "flag": 1 }))),
    )
    .unwrap();

    let save = og_world_snapshot(eng_v1, None).unwrap();

    // Inject an unloaded kept row into the saved og.cells state block inside the snapshot,
    // mimicking a persisted cell that was already unloaded when the snapshot was taken.
    let mut snap_edit =
        og_ecs::SnapshotEdit::from_bytes(&og_runtime::save_snapshot_bytes(&save).unwrap()).unwrap();
    let chest_hash = snap_edit.schema("W2Chest").unwrap().layout_hash();
    let junk_hash = snap_edit.schema("W2Junk").unwrap().layout_hash();
    let kept_entity_id: u64 = (1u64 << 32) | 9999;

    // Encode a kept Store with one cell and one unloaded row holding W2Chest(gold=77) + W2Junk(flag=3).
    let mut cells_bytes = Vec::new();
    {
        let mut w = og_core::bytes::ByteWriter::new(&mut cells_bytes);
        w.u32(1); // 1 kept cell
        w.u64(cell);
        w.u32(1); // 1 row
        w.u64(kept_entity_id);
        w.str("unloaded_chest");
        w.bool(true); // has persistent_id
        w.u32(0x1111);
        w.u32(0x2222);
        w.u32(2); // 2 components
        w.str("W2Chest");
        w.u64(chest_hash);
        w.sized(&77u32.to_le_bytes());
        w.str("W2Junk");
        w.u64(junk_hash);
        w.sized(&3u32.to_le_bytes());
        w.u32(0); // 0 blocks
        w.u32(0); // 0 loading
        w.u32(0); // 0 retries
    }
    snap_edit.set_block("og.cells", cells_bytes).unwrap();
    let injected_bytes = snap_edit.to_bytes();

    // Re-wrap injected_bytes into OGSV save text via the original envelope.
    let injected_save = {
        let b64 = save.strip_prefix("og-save:").unwrap();
        let deflated = og_core::base64::decode(b64).unwrap();
        let payload = miniz_oxide::inflate::decompress_to_vec(&deflated).unwrap();
        let body = &payload[24..];
        let eng_len = u32::from_le_bytes(body[..4].try_into().unwrap()) as usize;
        let snap_off = 4 + eng_len;
        let old_snap_len =
            u32::from_le_bytes(body[snap_off..snap_off + 4].try_into().unwrap()) as usize;
        let ui_tail = &body[snap_off + 4 + old_snap_len..];

        let mut new_body = Vec::new();
        new_body.extend_from_slice(&body[..snap_off]);
        new_body.extend_from_slice(&(injected_bytes.len() as u32).to_le_bytes());
        new_body.extend_from_slice(&injected_bytes);
        new_body.extend_from_slice(ui_tail);
        let hash = og_core::hash::hash_bytes(&new_body);
        let mut out = Vec::new();
        out.extend_from_slice(&payload[..12]);
        out.extend_from_slice(&hash.to_le_bytes());
        out.extend_from_slice(&payload[20..24]);
        out.extend_from_slice(&new_body);
        format!(
            "og-save:{}",
            og_core::base64::encode(&miniz_oxide::deflate::compress_to_vec(&out, 6))
        )
    };

    // v2 build declares W2Stash (coins) instead of W2Chest (gold) / W2Junk.
    let v2_comps = [(
        "W2Stash",
        json!([{ "name": "coins", "kind": "u32", "default": 0, "options": {} }]),
    )];
    let eng_v2 = make_engine(11, &v2_comps);

    // Open with SaveEdit: records("W2Chest") sees BOTH live_chest (50) and unloaded_chest (77)!
    let edit = og_world_open_save(eng_v2, injected_save).unwrap();
    let recs = og_save_edit_records(edit, "W2Chest".into()).unwrap();
    assert_eq!(recs.len(), 2);
    assert!(
        recs.iter()
            .any(|r| r.entity == Some(kept_entity_id) && r.value.to_json()["gold"] == json!(77))
    );

    // Rename field gold -> coins, rename type W2Chest -> W2Stash, drop W2Junk, then setRecords.
    og_save_edit_rename_field(edit, "W2Chest".into(), "gold".into(), "coins".into()).unwrap();
    og_save_edit_rename_type(edit, "W2Chest".into(), "W2Stash".into()).unwrap();
    og_save_edit_drop_type(edit, "W2Junk".into()).unwrap();
    og_save_edit_set_records(
        edit,
        "W2Stash".into(),
        Some(&wire(json!({
            "into": "W2Stash",
            "records": [
                { "entity": live_chest as f64, "value": { "coins": 55 } },
                { "entity": kept_entity_id as f64, "value": { "coins": 88 } }
            ]
        }))),
    )
    .unwrap();

    let migrated_text = og_save_edit_text(edit).unwrap();
    og_save_edit_close(edit);

    // Inspect the migrated og.cells block to prove unloaded row migrated cleanly!
    let migrated_snap =
        og_ecs::SnapshotEdit::from_bytes(&og_runtime::save_snapshot_bytes(&migrated_text).unwrap())
            .unwrap();
    let stash_hash = migrated_snap.schema("W2Stash").unwrap().layout_hash();
    let raw_cells = migrated_snap.block("og.cells").expect("og.cells present");
    let mut r = og_core::bytes::ByteReader::new(raw_cells, "og.cells");
    assert_eq!(r.u32().unwrap(), 1); // 1 cell
    assert_eq!(r.u64().unwrap(), cell);
    assert_eq!(r.u32().unwrap(), 1); // 1 row
    assert_eq!(r.u64().unwrap(), kept_entity_id);
    assert_eq!(r.string().unwrap(), "unloaded_chest");
    assert!(r.bool().unwrap()); // persistent_id
    assert_eq!(r.u32().unwrap(), 0x1111);
    assert_eq!(r.u32().unwrap(), 0x2222);
    assert_eq!(r.u32().unwrap(), 1); // W2Junk dropped, only W2Stash remains
    assert_eq!(r.string().unwrap(), "W2Stash");
    assert_eq!(r.u64().unwrap(), stash_hash);
    assert_eq!(r.sized().unwrap(), &88u32.to_le_bytes());

    // And restoring the migrated save into eng_v2 succeeds cleanly!
    og_world_restore(eng_v2, migrated_text, None).unwrap();
    let live_v2 = og_world_get(eng_v2, live_chest as f64, "W2Stash".into()).unwrap();
    assert_eq!(live_v2.to_json()["coins"], json!(55));
}
