use super::{
    MAX_DIFFERENCES, Queue, Row, SESSION_BLOCKS, SESSION_EVENTS, SESSION_RESOURCES, Snapshot,
};
use og_core::reflect::{FieldSchema, FieldType};
use serde_json::{Value, json};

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
        // The elements up to its length, each as its number type alone.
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
    out
}

/// A replay comparison. Changes carry reflected record values or a module's
/// own report; the envelope is independent of its external serialization.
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

impl SnapshotDiff {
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

/// What differs between this peer's snapshot (`local`) and another's
/// (`remote`) of the same tick, leaving out each peer's session:
///
/// ```text
/// { differs, components: [{ entity, component, fields: [{ field, local, remote }] }],
///   entities: { onlyLocal: [id], onlyRemote: [id] },
///   resources: [{ resource, fields: [...] }],
///   events: [{ event, local, remote }]    (queued counts)
///   blocks: [{ block, localBytes, remoteBytes }]   (module state: physics, animation, ...)
///   allocator: bool, truncated: n }
/// ```
///
/// Components are listed in the local snapshot's entity order, so the first
/// one is the first that differs in storage order.
pub fn diff(local: &Snapshot, remote: &Snapshot) -> SnapshotDiff {
    let mut components = Vec::new();
    let mut truncated = 0usize;
    let mut push = |list: &mut Vec<Value>, v: Value| {
        if list.len() < MAX_DIFFERENCES {
            list.push(v);
        } else {
            truncated += 1;
        }
    };
    fn by_entity(s: &Snapshot, e: u64) -> Option<&Row> {
        s.rows.iter().find(|r| r.entity == e)
    }
    let mut only_local = Vec::new();
    for row in &local.rows {
        let Some(other) = by_entity(remote, row.entity) else {
            only_local.push(local.entity_id(row.entity));
            continue;
        };
        for (t, bytes) in &row.components {
            let name = local.type_name(*t);
            let theirs = other
                .components
                .iter()
                .find(|(u, _)| remote.type_name(*u) == name);
            match theirs {
                Some((u, b2)) => {
                    let fields = field_changes(local, *t, bytes, remote, *u, b2);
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
            if !row
                .components
                .iter()
                .any(|(t, _)| local.type_name(*t) == name)
            {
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
        .filter(|r| by_entity(local, r.entity).is_none())
        .map(|r| remote.entity_id(r.entity))
        .collect();
    let mut resources = Vec::new();
    for (t, bytes) in &local.resources {
        let name = local.type_name(*t);
        if SESSION_RESOURCES.contains(&name) {
            continue;
        }
        if let Some((u, b2)) = remote
            .resources
            .iter()
            .find(|(u, _)| remote.type_name(*u) == name)
        {
            let fields = field_changes(local, *t, bytes, remote, *u, b2);
            if !fields.is_empty() {
                resources.push(json!({ "resource": name, "fields": fields }));
            }
        } else {
            resources.push(json!({ "resource": name, "only": "local" }));
        }
    }
    let mut events = Vec::new();
    for q in &local.events {
        let name = local.type_name(q.ty);
        if SESSION_EVENTS.contains(&name) {
            continue;
        }
        let theirs = remote
            .events
            .iter()
            .find(|r| remote.type_name(r.ty) == name);
        let same = theirs.is_some_and(|r| r.current == q.current && r.pending == q.pending);
        if !same {
            let count = |r: Option<&Queue>| r.map_or(0, |r| r.current.len() + r.pending.len());
            events.push(json!({ "event": name, "local": count(Some(q)), "remote": count(theirs) }));
        }
    }
    let mut blocks = Vec::new();
    for (name, bytes) in &local.blocks {
        if SESSION_BLOCKS.contains(&name.as_str()) {
            continue;
        }
        let theirs = remote
            .blocks
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, b)| b);
        if theirs != Some(bytes) {
            blocks.push(json!({ "block": name, "localBytes": bytes.len(), "remoteBytes": theirs.map(Vec::len) }));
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
