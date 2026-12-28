//! $O(N \log N)$ symmetric snapshot comparison with structured `BlockForm` diffs.
//!
//! Indexes entities in a `BTreeMap<u64, &Row>`, traverses resources, events, and
//! `StateScope::Sim` blocks over the symmetric union of local and remote keys
//! (never missing remote-only items), and invokes `StateBlock::form` callbacks
//! when available to report per-entity, per-field module desyncs.

use crate::state::{Block, Forms, MAX_DIFFERENCES, Queue, Row, Snapshot};
use og_core::StateScope;
use og_core::block_form::{BlockForm, Field, Record};
use og_core::reflect::{FieldSchema, FieldType};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn f32_at(b: &[u8], i: usize) -> f32 {
    f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().expect("4 bytes"))
}

fn num(x: f32) -> Value {
    if x.is_finite() {
        json!(x)
    } else {
        json!(x.to_string())
    }
}

/// A field's packed bytes as JSON: numbers, vectors as lists, a bool, an
/// enum's variant name, text up to its first zero byte, a list field's
/// elements up to its length.
pub fn field_json(f: &FieldSchema, b: &[u8]) -> Value {
    match f.ty {
        FieldType::F32 => num(f32_at(b, 0)),
        FieldType::F64 => {
            let x = f64::from_le_bytes(b[..8].try_into().expect("8 bytes"));
            if x.is_finite() {
                json!(x)
            } else {
                json!(x.to_string())
            }
        }
        FieldType::I32 => json!(i32::from_le_bytes(b[..4].try_into().expect("4 bytes"))),
        FieldType::U32 => json!(u32::from_le_bytes(b[..4].try_into().expect("4 bytes"))),
        FieldType::I64 => json!(i64::from_le_bytes(b[..8].try_into().expect("8 bytes"))),
        FieldType::U64 => json!(u64::from_le_bytes(b[..8].try_into().expect("8 bytes"))),
        FieldType::Vec2 | FieldType::Vec3 | FieldType::Vec4 | FieldType::Quat | FieldType::Mat4 => {
            Value::Array((0..b.len() / 4).map(|i| num(f32_at(b, i))).collect())
        }
        FieldType::Bool => json!(b[0] != 0),
        FieldType::Ease => json!(
            og_core::ease::Ease::from_bytes(b)
                .expect("validated ease")
                .to_text()
        ),
        FieldType::Enum => {
            let i = u32::from_le_bytes(b[..4].try_into().expect("4 bytes")) as usize;
            match f.variants.get(i) {
                Some(v) => json!(v),
                None => json!(i),
            }
        }
        FieldType::Str(_) => {
            let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
            json!(String::from_utf8_lossy(&b[..end]))
        }
        FieldType::List(element, _) => Value::Array(
            og_core::list_elements(f.ty, b)
                .map(|e| field_json(&FieldSchema::new("", element.field_type()), e))
                .collect(),
        ),
    }
}

/// The fields of one record that differ, as `{ field, local, remote }`.
fn field_changes(
    a: &Snapshot,
    ta: usize,
    ba: &[u8],
    b: &Snapshot,
    tb: usize,
    bb: &[u8],
) -> Vec<Value> {
    let (sa, sb) = (&a.types[ta], &b.types[tb]);
    let mut out = Vec::new();
    for (i, f) in sa.schema.fields.iter().enumerate() {
        let ra = sa.layout.range(i);
        let other = sb.schema.fields.iter().position(|g| g.name == f.name);
        match other {
            Some(j) => {
                let rb = sb.layout.range(j);
                let (x, y) = (&ba[ra], &bb[rb]);
                if x != y {
                    out.push(json!({
                        "field": f.name,
                        "local": field_json(f, x),
                        "remote": field_json(&sb.schema.fields[j], y),
                    }));
                }
            }
            None => out
                .push(json!({ "field": f.name, "local": field_json(f, &ba[ra]), "remote": null })),
        }
    }
    for (j, g) in sb.schema.fields.iter().enumerate() {
        if !sa.schema.fields.iter().any(|f| f.name == g.name) {
            let rb = sb.layout.range(j);
            out.push(json!({ "field": g.name, "local": null, "remote": field_json(g, &bb[rb]) }));
        }
    }
    out
}

fn block_field_json(f: &Field) -> Value {
    match f {
        Field::Entity(e) => json!(e),
        Field::Entities(es) => json!(es),
        Field::Handle(h) => json!(h),
        Field::Tick(t) => json!(t),
        Field::Until(t) => json!(t),
        Field::Value(v) => v.clone(),
    }
}

fn field_map(fields: &[(String, Field)]) -> BTreeMap<&str, &Field> {
    fields.iter().map(|(k, v)| (k.as_str(), v)).collect()
}

fn diff_block_fields(a: &[(String, Field)], b: &[(String, Field)]) -> Vec<Value> {
    let ma = field_map(a);
    let mb = field_map(b);
    let keys: BTreeSet<&str> = ma.keys().chain(mb.keys()).copied().collect();
    let mut out = Vec::new();
    for k in keys {
        match (ma.get(k), mb.get(k)) {
            (Some(fa), Some(fb)) if fa != fb => {
                out.push(json!({
                    "field": k,
                    "local": block_field_json(fa),
                    "remote": block_field_json(fb),
                }));
            }
            (Some(fa), None) => {
                out.push(json!({ "field": k, "local": block_field_json(fa), "remote": null }));
            }
            (None, Some(fb)) => {
                out.push(json!({ "field": k, "local": null, "remote": block_field_json(fb) }));
            }
            _ => {}
        }
    }
    out
}

fn record_key(r: &Record) -> (u64, String, String) {
    (
        r.entity,
        r.kind.clone(),
        block_field_json(&r.key).to_string(),
    )
}

fn diff_block_forms(
    block_name: &str,
    local_bytes: &[u8],
    remote_bytes: &[u8],
    forms: Forms<'_>,
) -> Value {
    let (Some(Ok(BlockForm::Entities(la))), Some(Ok(BlockForm::Entities(rb)))) = (
        forms(block_name, local_bytes),
        forms(block_name, remote_bytes),
    ) else {
        return json!({
            "block": block_name,
            "localBytes": local_bytes.len(),
            "remoteBytes": remote_bytes.len(),
        });
    };

    let global_diffs = diff_block_fields(&la.global, &rb.global);
    let map_a: BTreeMap<(u64, String, String), &Record> =
        la.entities.iter().map(|r| (record_key(r), r)).collect();
    let map_b: BTreeMap<(u64, String, String), &Record> =
        rb.entities.iter().map(|r| (record_key(r), r)).collect();
    let all_keys: BTreeSet<(u64, String, String)> =
        map_a.keys().chain(map_b.keys()).cloned().collect();

    let mut entity_diffs = Vec::new();
    for k in all_keys {
        if entity_diffs.len() >= MAX_DIFFERENCES {
            break;
        }
        match (map_a.get(&k), map_b.get(&k)) {
            (Some(ra), Some(rb_rec)) => {
                let fields = diff_block_fields(&ra.fields, &rb_rec.fields);
                if !fields.is_empty() {
                    entity_diffs.push(json!({
                        "entity": ra.entity,
                        "kind": ra.kind,
                        "key": block_field_json(&ra.key),
                        "fields": fields,
                    }));
                }
            }
            (Some(ra), None) => {
                entity_diffs.push(json!({
                    "entity": ra.entity,
                    "kind": ra.kind,
                    "key": block_field_json(&ra.key),
                    "only": "local",
                }));
            }
            (None, Some(rb_rec)) => {
                entity_diffs.push(json!({
                    "entity": rb_rec.entity,
                    "kind": rb_rec.kind,
                    "key": block_field_json(&rb_rec.key),
                    "only": "remote",
                }));
            }
            (None, None) => {}
        }
    }

    json!({
        "block": block_name,
        "localBytes": local_bytes.len(),
        "remoteBytes": remote_bytes.len(),
        "global": global_diffs,
        "entities": entity_diffs,
    })
}

/// A replay comparison. Changes carry reflected record values or a module's
/// own structured `BlockForm` report.
pub struct SnapshotDiff {
    pub differs: bool,
    pub components: Vec<Value>,
    pub only_local: Vec<String>,
    pub only_remote: Vec<String>,
    pub resources: Vec<Value>,
    pub events: Vec<Value>,
    pub blocks: Vec<Value>,
    pub allocator: bool,
    pub truncated: usize,
}

/// Seam 5 structured lockstep/replay desync fact built from [`SnapshotDiff`]
/// and `StateBlock::form` entity/field comparisons.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesyncDiffFact {
    pub differs: bool,
    pub tick: Option<u64>,
    pub local_hash: Option<u64>,
    pub remote_hash: Option<u64>,
    pub components: Vec<Value>,
    pub only_local: Vec<String>,
    pub only_remote: Vec<String>,
    pub resources: Vec<Value>,
    pub events: Vec<Value>,
    pub blocks: Vec<Value>,
    pub allocator: bool,
    pub truncated: usize,
}

impl DesyncDiffFact {
    pub fn to_json(&self) -> Value {
        json!({
            "differs": self.differs,
            "tick": self.tick,
            "localHash": self.local_hash.map(|h| format!("{h:016x}")),
            "remoteHash": self.remote_hash.map(|h| format!("{h:016x}")),
            "components": self.components,
            "entities": { "onlyLocal": self.only_local, "onlyRemote": self.only_remote },
            "resources": self.resources,
            "events": self.events,
            "blocks": self.blocks,
            "allocator": self.allocator,
            "truncated": self.truncated,
        })
    }
}

impl SnapshotDiff {
    /// Converts this diff into a canonical Seam 5 [`DesyncDiffFact`].
    pub fn into_fact(
        self,
        tick: Option<u64>,
        local_hash: Option<u64>,
        remote_hash: Option<u64>,
    ) -> DesyncDiffFact {
        DesyncDiffFact {
            differs: self.differs,
            tick,
            local_hash,
            remote_hash,
            components: self.components,
            only_local: self.only_local,
            only_remote: self.only_remote,
            resources: self.resources,
            events: self.events,
            blocks: self.blocks,
            allocator: self.allocator,
            truncated: self.truncated,
        }
    }

    /// The external probe's desync report (JSON-RPC, not the host ABI).
    pub fn into_json(self) -> Value {
        json!({
            "differs": self.differs,
            "components": self.components,
            "entities": { "onlyLocal": self.only_local, "onlyRemote": self.only_remote },
            "resources": self.resources,
            "events": self.events,
            "blocks": self.blocks,
            "allocator": self.allocator,
            "truncated": self.truncated,
        })
    }
}

/// Compares `local` and `remote` in $O(N \log N)$ time over the symmetric union
/// of entities and their `StateScope::Sim` components, resources, events and blocks.
pub fn diff(local: &Snapshot, remote: &Snapshot) -> SnapshotDiff {
    diff_with_forms(local, remote, &|_, _| None)
}

/// Same as [`diff`], additionally invoking `forms` to produce entity/field-level
/// diffs for `StateScope::Sim` module blocks whose bytes differ.
pub fn diff_with_forms(local: &Snapshot, remote: &Snapshot, forms: Forms<'_>) -> SnapshotDiff {
    let mut components = Vec::new();
    let mut truncated = 0usize;
    let mut push = |list: &mut Vec<Value>, v: Value| {
        if list.len() < MAX_DIFFERENCES {
            list.push(v);
        } else {
            truncated += 1;
        }
    };

    let local_rows: BTreeMap<u64, &Row> = local.rows.iter().map(|r| (r.entity, r)).collect();
    let remote_rows: BTreeMap<u64, &Row> = remote.rows.iter().map(|r| (r.entity, r)).collect();

    let mut only_local = Vec::new();
    for row in &local.rows {
        let Some(&other) = remote_rows.get(&row.entity) else {
            only_local.push(local.entity_id(row.entity));
            continue;
        };
        let remote_comps: BTreeMap<&str, (usize, &[u8])> = other
            .components
            .iter()
            .filter(|(u, _)| !remote.is_session_type(*u))
            .map(|(u, b)| (remote.type_name(*u), (*u, b.as_slice())))
            .collect();
        let mut seen_local = BTreeSet::new();
        for (t, bytes) in &row.components {
            if local.is_session_type(*t) {
                continue;
            }
            let name = local.type_name(*t);
            seen_local.insert(name);
            match remote_comps.get(name) {
                Some(&(u, b2)) => {
                    let fields = field_changes(local, *t, bytes, remote, u, b2);
                    if !fields.is_empty() {
                        push(
                            &mut components,
                            json!({ "entity": local.entity_id(row.entity), "component": name, "fields": fields }),
                        );
                    }
                }
                None => push(
                    &mut components,
                    json!({ "entity": local.entity_id(row.entity), "component": name, "only": "local", "local": local.record_json(*t, bytes) }),
                ),
            }
        }
        for (u, b2) in &other.components {
            let name = remote.type_name(*u);
            if !remote.is_session_type(*u) && !seen_local.contains(name) {
                push(
                    &mut components,
                    json!({ "entity": local.entity_id(row.entity), "component": name, "only": "remote", "remote": remote.record_json(*u, b2) }),
                );
            }
        }
    }
    let only_remote: Vec<String> = remote
        .rows
        .iter()
        .filter(|r| !local_rows.contains_key(&r.entity))
        .map(|r| remote.entity_id(r.entity))
        .collect();

    // Symmetric union over StateScope::Sim resources.
    let local_res: BTreeMap<&str, (usize, &[u8])> = local
        .resources
        .iter()
        .filter(|(t, _)| !local.is_session_type(*t))
        .map(|(t, b)| (local.type_name(*t), (*t, b.as_slice())))
        .collect();
    let remote_res: BTreeMap<&str, (usize, &[u8])> = remote
        .resources
        .iter()
        .filter(|(u, _)| !remote.is_session_type(*u))
        .map(|(u, b)| (remote.type_name(*u), (*u, b.as_slice())))
        .collect();
    let res_keys: BTreeSet<&str> = local_res.keys().chain(remote_res.keys()).copied().collect();
    let mut resources = Vec::new();
    for name in res_keys {
        match (local_res.get(name), remote_res.get(name)) {
            (Some(&(t, ba)), Some(&(u, bb))) => {
                let fields = field_changes(local, t, ba, remote, u, bb);
                if !fields.is_empty() {
                    resources.push(json!({ "resource": name, "fields": fields }));
                }
            }
            (Some(_), None) => resources.push(json!({ "resource": name, "only": "local" })),
            (None, Some(_)) => resources.push(json!({ "resource": name, "only": "remote" })),
            (None, None) => {}
        }
    }

    // Symmetric union over StateScope::Sim event queues.
    let local_ev: BTreeMap<&str, &Queue> = local
        .events
        .iter()
        .filter(|q| !local.is_session_type(q.ty))
        .map(|q| (local.type_name(q.ty), q))
        .collect();
    let remote_ev: BTreeMap<&str, &Queue> = remote
        .events
        .iter()
        .filter(|q| !remote.is_session_type(q.ty))
        .map(|q| (remote.type_name(q.ty), q))
        .collect();
    let ev_keys: BTreeSet<&str> = local_ev.keys().chain(remote_ev.keys()).copied().collect();
    let mut events = Vec::new();
    let count = |r: Option<&&Queue>| r.map_or(0, |r| r.current.len() + r.pending.len());
    for name in ev_keys {
        let (la, rb) = (local_ev.get(name), remote_ev.get(name));
        let same = match (la, rb) {
            (Some(a), Some(b)) => a.current == b.current && a.pending == b.pending,
            (Some(a), None) => a.current.is_empty() && a.pending.is_empty(),
            (None, Some(b)) => b.current.is_empty() && b.pending.is_empty(),
            (None, None) => true,
        };
        if !same {
            events.push(json!({ "event": name, "local": count(la), "remote": count(rb) }));
        }
    }

    // Symmetric union over StateScope::Sim blocks with optional BlockForm drill-down.
    let local_blk: BTreeMap<&str, &Block> = local
        .blocks
        .iter()
        .filter(|b| b.scope == StateScope::Sim)
        .map(|b| (b.name.as_str(), b))
        .collect();
    let remote_blk: BTreeMap<&str, &Block> = remote
        .blocks
        .iter()
        .filter(|b| b.scope == StateScope::Sim)
        .map(|b| (b.name.as_str(), b))
        .collect();
    let blk_keys: BTreeSet<&str> = local_blk.keys().chain(remote_blk.keys()).copied().collect();
    let mut blocks = Vec::new();
    for name in blk_keys {
        match (local_blk.get(name), remote_blk.get(name)) {
            (Some(a), Some(b)) => {
                if a.bytes != b.bytes {
                    blocks.push(diff_block_forms(name, &a.bytes, &b.bytes, forms));
                }
            }
            (Some(a), None) => {
                blocks.push(json!({ "block": name, "only": "local", "localBytes": a.bytes.len(), "remoteBytes": null }));
            }
            (None, Some(b)) => {
                blocks.push(json!({ "block": name, "only": "remote", "localBytes": null, "remoteBytes": b.bytes.len() }));
            }
            (None, None) => {}
        }
    }

    let allocator = local.slots != remote.slots || local.free != remote.free;
    let differs = !components.is_empty()
        || !only_local.is_empty()
        || !only_remote.is_empty()
        || !resources.is_empty()
        || !events.is_empty()
        || !blocks.is_empty()
        || allocator;
    SnapshotDiff {
        differs,
        components,
        only_local,
        only_remote,
        resources,
        events,
        blocks,
        allocator,
        truncated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_core::block_form::Records;

    fn empty_snap() -> Snapshot {
        Snapshot {
            types: Vec::new(),
            slots: Vec::new(),
            free: Vec::new(),
            rows: Vec::new(),
            resources: Vec::new(),
            events: Vec::new(),
            names: Vec::new(),
            tags: Vec::new(),
            blocks: Vec::new(),
            resume: None,
        }
    }

    #[test]
    fn detects_remote_only_block_and_diffs_block_form_fields() {
        let mut local = empty_snap();
        let mut remote = empty_snap();
        local.blocks.push(Block {
            name: "og.physics".into(),
            scope: StateScope::Sim,
            bytes: vec![1, 2, 3],
        });
        remote.blocks.push(Block {
            name: "og.physics".into(),
            scope: StateScope::Sim,
            bytes: vec![1, 2, 4],
        });
        remote.blocks.push(Block {
            name: "og.ai".into(),
            scope: StateScope::Sim,
            bytes: vec![9, 9],
        });

        let d = diff_with_forms(&local, &remote, &|name, bytes| {
            if name != "og.physics" {
                return None;
            }
            let vx = if bytes[2] == 3 { 1.25f32 } else { 1.249f32 };
            Some(Ok(BlockForm::Entities(Records {
                global: vec![("gravity".into(), Field::of(&-9.81f32))],
                entities: vec![Record::new(42, "body").field("velocity.x", Field::of(&vx))],
            })))
        });
        assert!(d.differs);
        assert_eq!(d.blocks.len(), 2);
        let ai = d.blocks.iter().find(|b| b["block"] == "og.ai").unwrap();
        assert_eq!(ai["only"], "remote");

        let phys = d
            .blocks
            .iter()
            .find(|b| b["block"] == "og.physics")
            .unwrap();
        assert_eq!(phys["entities"][0]["entity"], 42);
        assert_eq!(phys["entities"][0]["fields"][0]["field"], "velocity.x");
    }
}
