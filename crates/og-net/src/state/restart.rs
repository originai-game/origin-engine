use super::{MAX_DIFFERENCES, Queue, Snapshot, field_json};
use og_core::StateScope;
use og_core::block_form::{BlockForm, Field, Record, Records};
use og_core::hash::StableHasher;
use og_core::reflect::{FieldSchema, FieldType};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// What [`restart_diff`] leaves out: a type by name, all of it (an empty
/// list) or the fields it names.
pub type Ignore = BTreeMap<String, Vec<String>>;

/// The progress a game deliberately carries across a restart (`og run
/// --restart-keep`): each `Type.field` names a component's or a resource's
/// field the start's world declares, or is an error naming what does exist.
/// Answers the ignore table that leaves those fields out of [`restart_diff`]
/// and the report of each: its value at the fresh start and after the
/// restart, per paired entity for a component. Unlike [`Ignore`], which is
/// the engine's own (the clock), this is the game's stated carry-over.
pub fn restart_kept(
    start: &Snapshot,
    now: &Snapshot,
    keep: &[String],
) -> Result<(Ignore, Vec<Value>), String> {
    let mut ignore = Ignore::new();
    let mut kept = Vec::new();
    let pairing = pair(start, now);
    // A record's field by name, as JSON (null where its type lacks it).
    let read = |s: &Snapshot, t: usize, bytes: &[u8], field: &str| {
        let ty = &s.types[t];
        ty.schema
            .fields
            .iter()
            .position(|f| f.name == field)
            .map_or(Value::Null, |i| {
                field_json(&ty.schema.fields[i], &bytes[ty.layout.range(i)])
            })
    };
    for name in keep {
        let (ty, field) = name.rsplit_once('.').ok_or_else(|| {
            format!(
                "restart keep `{name}`: name a component's or a resource's field, as `Run.best`"
            )
        })?;
        let t = start
            .types
            .iter()
            .position(|x| x.name == ty)
            .ok_or_else(|| {
                format!("restart keep `{name}`: the world has no component or resource `{ty}`")
            })?;
        let fields = &start.types[t].schema.fields;
        if !fields.iter().any(|f| f.name == field) {
            let names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
            return Err(format!(
                "restart keep `{name}`: `{ty}` has no field `{field}` (its fields: {})",
                names.join(", ")
            ));
        }
        ignore
            .entry(ty.to_owned())
            .or_default()
            .push(field.to_owned());
        if let Some((_, bytes)) = start.resources.iter().find(|(u, _)| *u == t) {
            let now_value = now
                .resources
                .iter()
                .find(|(u, _)| now.type_name(*u) == ty)
                .map_or(Value::Null, |(u, b)| read(now, *u, b, field));
            kept.push(
                json!({ "name": name, "start": read(start, t, bytes, field), "now": now_value }),
            );
            continue;
        }
        for &(i, j) in &pairing.pairs {
            let (rs, rn) = (&start.rows[i], &now.rows[j]);
            let Some((_, bytes)) = rs.components.iter().find(|(u, _)| *u == t) else {
                continue;
            };
            let now_value = rn
                .components
                .iter()
                .find(|(u, _)| now.type_name(*u) == ty)
                .map_or(Value::Null, |(u, b)| read(now, *u, b, field));
            kept.push(json!({
                "name": name,
                "entity": start.entity_path(rs.entity),
                "start": read(start, t, bytes, field),
                "now": now_value,
            }));
        }
    }
    Ok((ignore, kept))
}

fn ignored<'a>(ignore: &'a Ignore, ty: &str) -> Option<&'a [String]> {
    ignore.get(ty).map(Vec::as_slice)
}

/// The entities of two worlds paired as a restart leaves them, whatever ids
/// the allocator gave them: by name; then a paired entity's unpaired
/// children (og.Parent) among the other's, within their component set in
/// storage order (spawn order once a set was emptied and filled again),
/// down the tree; then the top-level rest the same way, and last those
/// whose parent stayed unpaired. `now_to_start` maps an entity of `now` to
/// the one of `start` it stands for; `missing` and `extra` are rows left
/// over.
struct Pairing {
    now_to_start: std::collections::HashMap<u64, u64>,
    pairs: Vec<(usize, usize)>,
    missing: Vec<usize>,
    extra: Vec<usize>,
}

fn pair(start: &Snapshot, now: &Snapshot) -> Pairing {
    use std::collections::HashMap;
    let mut pairs = Vec::new();
    let (mut start_used, mut now_used) =
        (vec![false; start.rows.len()], vec![false; now.rows.len()]);
    // A name held by one entity on each side pairs them.
    let unique = |s: &Snapshot| -> HashMap<String, usize> {
        let mut seen: HashMap<String, Option<usize>> = HashMap::new();
        for (i, row) in s.rows.iter().enumerate() {
            if let Some(n) = s.name_of(row.entity) {
                seen.entry(n.to_owned())
                    .and_modify(|v| *v = None)
                    .or_insert(Some(i));
            }
        }
        seen.into_iter()
            .filter_map(|(n, i)| Some((n, i?)))
            .collect()
    };
    let now_names = unique(now);
    for (name, i) in unique(start) {
        if let Some(&j) = now_names.get(&name) {
            pairs.push((i, j));
            start_used[i] = true;
            now_used[j] = true;
        }
    }
    // Rows `a` of start and `b` of now not yet paired, paired within their
    // component set in storage order; the new pairs are returned.
    let by_set = |a: &[usize],
                  b: &[usize],
                  start_used: &mut [bool],
                  now_used: &mut [bool]|
     -> Vec<(usize, usize)> {
        let mut sets: HashMap<Vec<&str>, Vec<usize>> = HashMap::new();
        for &j in b.iter().filter(|&&j| !now_used[j]) {
            sets.entry(now.set_of(&now.rows[j])).or_default().push(j);
        }
        let mut next: HashMap<Vec<&str>, usize> = HashMap::new();
        let mut made = Vec::new();
        let free: Vec<usize> = a.iter().copied().filter(|&i| !start_used[i]).collect();
        for i in free {
            let set = start.set_of(&start.rows[i]);
            let k = next.entry(set.clone()).or_default();
            if let Some(&j) = sets.get(&set).and_then(|l| l.get(*k)) {
                *k += 1;
                made.push((i, j));
                start_used[i] = true;
                now_used[j] = true;
            }
        }
        made
    };
    let children = |s: &Snapshot| -> HashMap<u64, Vec<usize>> {
        let mut out: HashMap<u64, Vec<usize>> = HashMap::new();
        for (i, row) in s.rows.iter().enumerate() {
            if let Some(p) = s.parent_of(row) {
                out.entry(p).or_default().push(i);
            }
        }
        out
    };
    let (start_children, now_children) = (children(start), children(now));
    let down = |from: Vec<(usize, usize)>,
                start_used: &mut [bool],
                now_used: &mut [bool],
                pairs: &mut Vec<(usize, usize)>| {
        let mut queue = from;
        while let Some((i, j)) = queue.pop() {
            let (a, b) = (
                start_children.get(&start.rows[i].entity),
                now_children.get(&now.rows[j].entity),
            );
            if let (Some(a), Some(b)) = (a, b) {
                let made = by_set(a, b, start_used, now_used);
                pairs.extend_from_slice(&made);
                queue.extend(made);
            }
        }
    };
    down(pairs.clone(), &mut start_used, &mut now_used, &mut pairs);
    // Then the top-level rest, and their children after them; then those
    // whose parent stayed unpaired. A child of a paired parent pairs only
    // under it: never with another parent's child.
    let paired = |s: &Snapshot, used: &[bool]| -> std::collections::HashSet<u64> {
        (0..s.rows.len())
            .filter(|&i| used[i])
            .map(|i| s.rows[i].entity)
            .collect()
    };
    for orphans in [false, true] {
        let (ps, pn) = (paired(start, &start_used), paired(now, &now_used));
        let pick = |s: &Snapshot, p: &std::collections::HashSet<u64>| -> Vec<usize> {
            (0..s.rows.len())
                .filter(|&i| match s.parent_of(&s.rows[i]) {
                    None => !orphans,
                    Some(e) => orphans && !p.contains(&e),
                })
                .collect()
        };
        let made = by_set(
            &pick(start, &ps),
            &pick(now, &pn),
            &mut start_used,
            &mut now_used,
        );
        pairs.extend_from_slice(&made);
        down(made, &mut start_used, &mut now_used, &mut pairs);
    }
    pairs.sort_unstable();
    Pairing {
        now_to_start: pairs
            .iter()
            .map(|&(i, j)| (now.rows[j].entity, start.rows[i].entity))
            .collect(),
        pairs,
        missing: (0..start.rows.len()).filter(|&i| !start_used[i]).collect(),
        extra: (0..now.rows.len()).filter(|&j| !now_used[j]).collect(),
    }
}

/// What a u64 in field `field` of record type `ty` names in the engine's
/// registries (og-runtime's `world_handle_names`: `nav grid #…`,
/// `og.path.create #…`), so a handle given in another order compares by
/// what it names; empty for a value none gave.
pub type Names<'a> = &'a dyn Fn(&str, &str, u64) -> Vec<String>;

/// Whether a handle lane of `now` stands for the same thing as `start`'s:
/// equal bits, an entity paired with it, or a registry handle naming the
/// same thing (a grid, a behaviour).
fn same_handle(
    (ty, field): (&str, &str),
    start: &[u8],
    now: &[u8],
    map: &std::collections::HashMap<u64, u64>,
    names: Names<'_>,
) -> bool {
    if start == now {
        return true;
    }
    let bits = |b: &[u8]| u64::from_le_bytes(b.try_into().expect("8 bytes"));
    let (a, b) = (bits(start), bits(now));
    if map.get(&b) == Some(&a) {
        return true;
    }
    let (x, y) = (names(ty, field, a), names(ty, field, b));
    x.iter().any(|n| y.contains(n))
}

/// A tick number (unit `tick`, a u32) as an offset from its world's
/// og.Time tick.
fn tick_offset(s: &Snapshot, b: &[u8]) -> Option<i64> {
    let v = u32::from_le_bytes(b.try_into().ok()?);
    Some(i64::from(v) - s.clock()? as i64)
}

/// A world time (unit `time`, seconds on og.Time.elapsed) as an offset from
/// its world's elapsed time.
fn time_offset(s: &Snapshot, f: &FieldSchema, b: &[u8]) -> Option<f64> {
    let v = match f.ty {
        FieldType::F64 => f64::from_le_bytes(b.try_into().ok()?),
        FieldType::F32 => f64::from(f32::from_le_bytes(b.try_into().ok()?)),
        _ => return None,
    };
    Some(v - s.elapsed()?)
}

/// Whether a field is a stamp on the clock, which a restart cannot turn
/// back: a tick (unit `tick`) or a world time (unit `time`).
fn clock_unit(f: &FieldSchema, g: &FieldSchema) -> Option<&'static str> {
    match (f.unit.as_deref(), g.unit.as_deref()) {
        (Some("tick"), Some("tick")) => Some("tick"),
        (Some("time"), Some("time")) => Some("time"),
        _ => None,
    }
}

/// The fields of one record that differ after the pairing, as
/// `{ field, start, now }`, leaving out `skip`.
fn record_changes(
    (start, ts, bs): (&Snapshot, usize, &[u8]),
    (now, tn, bn): (&Snapshot, usize, &[u8]),
    skip: &[String],
    map: &std::collections::HashMap<u64, u64>,
    names: Names<'_>,
) -> Vec<Value> {
    let (ss, sn) = (&start.types[ts], &now.types[tn]);
    let mut out = Vec::new();
    for (i, f) in ss.schema.fields.iter().enumerate() {
        if skip.contains(&f.name) {
            continue;
        }
        let x = &bs[ss.layout.range(i)];
        let Some(j) = sn.schema.fields.iter().position(|g| g.name == f.name) else {
            out.push(json!({ "field": f.name, "start": field_json(f, x), "now": null }));
            continue;
        };
        let g = &sn.schema.fields[j];
        let y = &bn[sn.layout.range(j)];
        let at = (ss.name.as_str(), f.name.as_str());
        let same = match (f.ty, g.ty) {
            (FieldType::U64, FieldType::U64) => same_handle(at, x, y, map, names),
            // A stamp reads from each world's clock: a restart at tick 1870
            // that writes 1870 wrote a fresh start's 0. One value on both
            // sides (0 for "none") is the same too. A fresh start's 0 is
            // both its first tick and "none": a stamp on the restart's own
            // tick stands for either.
            (FieldType::U32, FieldType::U32) if clock_unit(f, g) == Some("tick") => {
                x == y
                    || match (tick_offset(start, x), tick_offset(now, y)) {
                        (Some(a), Some(b)) => a == b,
                        _ => false,
                    }
            }
            (FieldType::F64 | FieldType::F32, FieldType::F64 | FieldType::F32)
                if clock_unit(f, g) == Some("time") =>
            {
                x == y
                    || match (time_offset(start, f, x), time_offset(now, g, y)) {
                        // Below a nanosecond: the rounding of two sums.
                        (Some(a), Some(b)) => (a - b).abs() <= 1e-9,
                        _ => false,
                    }
            }
            (
                FieldType::List(og_core::Scalar::U64, _),
                FieldType::List(og_core::Scalar::U64, _),
            ) => {
                let (a, b): (Vec<&[u8]>, Vec<&[u8]>) = (
                    og_core::list_elements(f.ty, x).collect(),
                    og_core::list_elements(g.ty, y).collect(),
                );
                a.len() == b.len()
                    && a.iter()
                        .zip(&b)
                        .all(|(p, q)| same_handle(at, p, q, map, names))
            }
            _ => f.ty == g.ty && x == y,
        };
        if !same {
            // A tick number reads as how long ago it was, as a module record's does.
            let shown = |s: &Snapshot, f: &FieldSchema, b: &[u8]| match f.unit.as_deref() {
                // A declared default (never written) reads as itself.
                Some("tick") => match tick_offset(s, b) {
                    Some(o) if b != f.default_bytes().as_slice() => json!({ "ticksAgo": -o }),
                    _ => field_json(f, b),
                },
                Some("time") => time_offset(s, f, b)
                    .map_or_else(|| field_json(f, b), |o| json!({ "secondsAgo": -o })),
                _ => field_json(f, b),
            };
            out.push(
                json!({ "field": f.name, "start": shown(start, f, x), "now": shown(now, g, y) }),
            );
        }
    }
    out
}

/// A world's structural hash, the restart check's: entities in their
/// [`pair`] order (start's order; `now` maps through `pairing`), each by its
/// name and components by type name, a handle to a live entity as its place
/// in that order; resources and event queues by name, `ignore` and each
/// peer's session left out. Entity ids, the allocator, stamps on the clock
/// and module state blocks (which hold ids of their own) are not in it.
fn structural_hash(s: &Snapshot, order: &[usize], ignore: &Ignore, names: Names<'_>) -> u64 {
    use std::collections::HashMap;
    let place: HashMap<u64, u32> = order
        .iter()
        .enumerate()
        .map(|(k, &i)| (s.rows[i].entity, k as u32))
        .collect();
    let record = |h: &mut StableHasher, t: usize, bytes: &[u8], skip: &[String]| {
        let ty = &s.types[t];
        for (i, f) in ty.schema.fields.iter().enumerate() {
            if skip.contains(&f.name) {
                continue;
            }
            h.write_str(&f.name);
            // A stamp on the clock is left to the diff, which reads it from
            // each world's clock.
            if clock_unit(f, f).is_some() {
                continue;
            }
            let b = &bytes[ty.layout.range(i)];
            let lanes: Vec<&[u8]> = match f.ty {
                FieldType::U64 => vec![b],
                FieldType::List(og_core::Scalar::U64, _) => {
                    og_core::list_elements(f.ty, b).collect()
                }
                _ => {
                    h.write(b);
                    continue;
                }
            };
            h.write_u32(lanes.len() as u32);
            for lane in lanes {
                match place.get(&u64::from_le_bytes(lane.try_into().expect("8 bytes"))) {
                    Some(&k) => {
                        h.write(&[1]);
                        h.write_u32(k);
                    }
                    None => {
                        let bits = u64::from_le_bytes(lane.try_into().expect("8 bytes"));
                        match names(&ty.name, &f.name, bits).first() {
                            Some(name) => {
                                h.write(&[2]);
                                h.write_str(name);
                            }
                            None => {
                                h.write(&[0]);
                                h.write(lane);
                            }
                        }
                    }
                }
            }
        }
    };
    let mut h = StableHasher::new();
    h.write_u32(order.len() as u32);
    for &i in order {
        let row = &s.rows[i];
        h.write_str(s.name_of(row.entity).unwrap_or(""));
        let mut parts: Vec<(&str, usize, &[u8])> = row
            .components
            .iter()
            .map(|(t, b)| (s.type_name(*t), *t, b.as_slice()))
            .filter(|(n, _, _)| ignored(ignore, n).is_none_or(|f| !f.is_empty()))
            .collect();
        parts.sort_by_key(|p| p.0);
        for (name, t, bytes) in parts {
            h.write_str(name);
            record(&mut h, t, bytes, ignored(ignore, name).unwrap_or(&[]));
        }
    }
    let mut resources: Vec<(&str, usize, &[u8])> = s
        .resources
        .iter()
        .filter(|(t, _)| !s.is_session_type(*t))
        .map(|(t, b)| (s.type_name(*t), *t, b.as_slice()))
        .filter(|(n, _, _)| ignored(ignore, n).is_none_or(|f| !f.is_empty()))
        .collect();
    resources.sort_by_key(|p| p.0);
    for (name, t, bytes) in resources {
        h.write_str(name);
        record(&mut h, t, bytes, ignored(ignore, name).unwrap_or(&[]));
    }
    let mut events: Vec<&Queue> = s
        .events
        .iter()
        .filter(|q| !s.is_session_type(q.ty))
        .collect();
    events.sort_by_key(|q| s.type_name(q.ty));
    for q in events {
        let name = s.type_name(q.ty);
        if ignored(ignore, name).is_some_and(<[String]>::is_empty) {
            continue;
        }
        let skip = ignored(ignore, name).unwrap_or(&[]);
        h.write_str(name);
        // Only `pending` (matching `restart_diff`): `current` holds events
        // emitted on the tick before the compared tick. Hash order-independently
        // since recycled entity ids can reorder emitted events or swap symmetric
        // `(a, b)` pairs on restart.
        h.write_u32(q.pending.len() as u32);
        let mut sum: u64 = 0;
        let mut xor: u64 = 0;
        for e in &q.pending {
            let mut eh = StableHasher::new();
            let swapped = should_swap_pair(s, q.ty, e, &place);
            if swapped {
                let flipped = swap_pair_event(s, q.ty, e);
                record(&mut eh, q.ty, &flipped, skip);
            } else {
                record(&mut eh, q.ty, e, skip);
            }
            let v = eh.finish();
            sum = sum.wrapping_add(v);
            xor ^= v;
        }
        h.write_u64(sum);
        h.write_u64(xor);
    }
    h.finish()
}

/// The two sides of a symmetric physics pair event, which of them comes first
/// told by entity id (og.SurfaceContact's of two bodies alike): swapped where
/// `place(a) > place(b)` for order-independent comparison/hashing.
fn pair_sides(name: &str) -> Option<(&'static str, &'static str)> {
    match name {
        "og.CollisionStarted" | "og.CollisionEnded" | "og.Contact" => Some(("a", "b")),
        "og.SurfaceContact" => Some(("entity", "other")),
        _ => None,
    }
}

fn should_swap_pair(
    s: &Snapshot,
    ty_idx: usize,
    bytes: &[u8],
    place: &std::collections::HashMap<u64, u32>,
) -> bool {
    let ty = &s.types[ty_idx];
    let Some((a, b)) = pair_sides(&ty.name) else {
        return false;
    };
    let read_u64 = |field: &str| -> Option<u64> {
        let i = ty.schema.fields.iter().position(|f| f.name == field)?;
        let b = bytes.get(ty.layout.range(i))?;
        Some(u64::from_le_bytes(b.try_into().ok()?))
    };
    let (Some(a), Some(b)) = (read_u64(a), read_u64(b)) else {
        return false;
    };
    let pa = place.get(&a).copied().unwrap_or(u32::MAX);
    let pb = place.get(&b).copied().unwrap_or(u32::MAX);
    pa > pb
}

/// Returns a copy of a symmetric physics pair event with `(a, b)` swapped and
/// directional/side-specific fields adjusted (`normal` and `relativeVelocity`
/// negated, `surfaceTagA` <-> `surfaceTagB`, `Contact.sensor` 1 <-> 2).
fn swap_pair_event(s: &Snapshot, ty_idx: usize, bytes: &[u8]) -> Vec<u8> {
    let ty = &s.types[ty_idx];
    let mut out = bytes.to_vec();
    let range_of = |field: &str| -> Option<std::ops::Range<usize>> {
        let i = ty.schema.fields.iter().position(|f| f.name == field)?;
        Some(ty.layout.range(i))
    };
    let swap_fields = |buf: &mut [u8], f1: &str, f2: &str| {
        if let (Some(r1), Some(r2)) = (range_of(f1), range_of(f2))
            && r1.len() == r2.len()
        {
            let v1 = buf[r1.clone()].to_vec();
            let v2 = buf[r2.clone()].to_vec();
            buf[r1].copy_from_slice(&v2);
            buf[r2].copy_from_slice(&v1);
        }
    };
    let negate_vec3 = |buf: &mut [u8], f: &str| {
        if let Some(r) = range_of(f)
            && r.len() == 12
        {
            for k in 0..3 {
                let off = r.start + k * 4;
                let v = f32::from_le_bytes(buf[off..off + 4].try_into().expect("4 bytes"));
                buf[off..off + 4].copy_from_slice(&(-v).to_le_bytes());
            }
        }
    };
    if let Some((a, b)) = pair_sides(&ty.name) {
        swap_fields(&mut out, a, b);
    }
    if ty.name == "og.CollisionStarted" {
        negate_vec3(&mut out, "normal");
        negate_vec3(&mut out, "relativeVelocity");
        swap_fields(&mut out, "surfaceTagA", "surfaceTagB");
    } else if ty.name == "og.SurfaceContact" {
        negate_vec3(&mut out, "normal");
        negate_vec3(&mut out, "slip");
        swap_fields(&mut out, "surfaceTag", "otherSurfaceTag");
    } else if ty.name == "og.Contact"
        && let Some(r) = range_of("sensor")
        && r.len() == 4
    {
        let v = u32::from_le_bytes(out[r.clone()].try_into().expect("4 bytes"));
        let swapped = match v {
            1 => 2,
            2 => 1,
            other => other,
        };
        out[r].copy_from_slice(&swapped.to_le_bytes());
    }
    out
}

/// A state block's saved bytes in the form the world's own block reads them
/// (og-ecs's `World::block_form`): `None` for a block the world lacks.
pub type Forms<'a> = &'a dyn Fn(&str, &[u8]) -> Option<Result<BlockForm, String>>;

/// A tick field relative to `s`'s clock (og.Time.tick): how long ago a
/// [`Field::Tick`] was, how many ticks are left until a [`Field::Until`]
/// (none once passed); `None` for never or none. Without og.Time in the
/// snapshot, the tick itself.
fn relative(s: &Snapshot, f: &Field) -> Option<i64> {
    let now = s.clock().unwrap_or(0) as i64;
    match *f {
        Field::Tick(0) | Field::Until(0) => None,
        Field::Tick(t) => Some(now - t as i64),
        Field::Until(t) => Some(t as i64 - now).filter(|left| *left > 0),
        _ => None,
    }
}

/// Whether `now`'s field stands for `start`'s: entities through the
/// pairing, handles through the world's handle names, ticks relative to each
/// world's clock.
fn same_field(
    (s1, start): (&Snapshot, &Field),
    (s2, now): (&Snapshot, &Field),
    map: &std::collections::HashMap<u64, u64>,
    handles: Names<'_>,
) -> bool {
    let entity = |a: &u64, b: &u64| a == b || map.get(b) == Some(a);
    match (start, now) {
        (Field::Entity(a), Field::Entity(b)) => entity(a, b),
        (Field::Entities(a), Field::Entities(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| entity(x, y))
        }
        (Field::Handle(a), Field::Handle(b)) => {
            a == b || map.get(b) == Some(a) || {
                let (x, y) = (handles("", "", *a), handles("", "", *b));
                x.iter().any(|n| y.contains(n))
            }
        }
        // A fresh start's tick 0 is both its first tick and "never": a
        // stamp as old as the fresh start itself stands for either.
        (Field::Tick(a), Field::Tick(b)) => {
            let age = |s: &Snapshot, t: u64| s.clock().unwrap_or(0) as i64 - t as i64;
            relative(s1, start) == relative(s2, now) || age(s1, *a) == age(s2, *b)
        }
        (Field::Until(_), Field::Until(_)) => relative(s1, start) == relative(s2, now),
        (Field::Value(a), Field::Value(b)) => a == b,
        _ => false,
    }
}

/// A field as JSON: an entity by its path in its own world, a handle by its
/// first name (or bits), a tick by how long ago it was (`{ ticksAgo }`) or
/// how long is left (`{ ticksLeft }`).
fn field_value(s: &Snapshot, f: &Field, handles: Names<'_>) -> Value {
    let id = |e: u64| {
        if s.rows.iter().any(|r| r.entity == e) {
            json!(s.entity_path(e))
        } else if e == 0 {
            Value::Null
        } else {
            json!(format!("#{}.{} (not alive)", e as u32, e >> 32))
        }
    };
    match f {
        Field::Entity(e) => id(*e),
        Field::Entities(l) => Value::Array(l.iter().map(|e| id(*e)).collect()),
        Field::Handle(h) => handles("", "", *h)
            .into_iter()
            .next()
            .map_or_else(|| json!(*h), Value::String),
        Field::Tick(_) => relative(s, f).map_or(Value::Null, |n| json!({ "ticksAgo": n })),
        Field::Until(_) => relative(s, f).map_or(Value::Null, |n| json!({ "ticksLeft": n })),
        Field::Value(v) => v.clone(),
    }
}

/// A block's per-entity records that differ between the two worlds' forms,
/// read through the entity pairing: `{ block, entity, record, fields: [{ field, start, now }] }`,
/// or `only: "start" | "now"` for a record one world lacks (a body left
/// behind for an entity that is gone is one), and `{ block, global, start, now }`
/// for module-global state. Records of an extra or missing entity are left
/// to `entities`.
fn block_changes(
    name: &str,
    (start, a): (&Snapshot, &Records),
    (now, b): (&Snapshot, &Records),
    pairing: &Pairing,
    handles: Names<'_>,
) -> Vec<Value> {
    let map = &pairing.now_to_start;
    let mut out = Vec::new();
    for (g, f) in &a.global {
        match b.global.iter().find(|(h, _)| h == g) {
            Some((_, f2)) if same_field((start, f), (now, f2), map, handles) => {}
            other => out.push(json!({ "block": name, "global": g, "start": field_value(start, f, handles), "now": other.map(|(_, f2)| field_value(now, f2, handles)) })),
        }
    }
    for (g, f2) in &b.global {
        if !a.global.iter().any(|(h, _)| h == g) {
            out.push(
                json!({ "block": name, "global": g, "start": null, "now": field_value(now, f2, handles) }),
            );
        }
    }
    let alive = |s: &Snapshot, e: u64| s.rows.iter().any(|r| r.entity == e);
    let missing: std::collections::HashSet<u64> = pairing
        .missing
        .iter()
        .map(|&i| start.rows[i].entity)
        .collect();
    // A record's place in the start world's terms: its entity, kind and key, an entity read through the pairing.
    let key = |f: &Field, from_now: bool| -> String {
        let at = |e: &u64| {
            if from_now {
                map.get(e).copied().unwrap_or(u64::MAX ^ e)
            } else {
                *e
            }
        };
        match f {
            Field::Entity(e) => format!("e{}", at(e)),
            Field::Entities(l) => format!("{:?}", l.iter().map(at).collect::<Vec<_>>()),
            Field::Handle(h) => handles("", "", *h)
                .into_iter()
                .next()
                .map_or_else(|| format!("h{h}"), |n| format!("h:{n}")),
            Field::Tick(_) | Field::Until(_) => {
                format!("t{:?}", relative(if from_now { now } else { start }, f))
            }
            Field::Value(v) => v.to_string(),
        }
    };
    let label = |r: &Record| match &r.key {
        Field::Value(Value::Null) => r.kind.clone(),
        Field::Value(v) => format!("{} {v}", r.kind),
        other => format!("{} {}", r.kind, field_value(start, other, handles)),
    };
    let theirs: std::collections::HashMap<(u64, &str, String), &Record> = b
        .entities
        .iter()
        .filter_map(|r| {
            let e = match map.get(&r.entity) {
                Some(&e) => e,
                // An extra entity's records go with it.
                None if alive(now, r.entity) => return None,
                None => u64::MAX ^ r.entity,
            };
            Some(((e, r.kind.as_str(), key(&r.key, true)), r))
        })
        .collect();
    let mut seen = std::collections::HashSet::new();
    for r in &a.entities {
        if missing.contains(&r.entity) {
            continue;
        }
        let k = (r.entity, r.kind.as_str(), key(&r.key, false));
        let entity = field_value(start, &Field::Entity(r.entity), handles);
        match theirs.get(&k) {
            Some(r2) => {
                seen.insert(k);
                let mut fields = Vec::new();
                for (n, f) in &r.fields {
                    match r2.fields.iter().find(|(m, _)| m == n) {
                        Some((_, f2)) if same_field((start, f), (now, f2), map, handles) => {}
                        other => fields.push(json!({ "field": n, "start": field_value(start, f, handles), "now": other.map(|(_, f2)| field_value(now, f2, handles)) })),
                    }
                }
                for (n, f2) in &r2.fields {
                    if !r.fields.iter().any(|(m, _)| m == n) {
                        fields.push(
                            json!({ "field": n, "start": null, "now": field_value(now, f2, handles) }),
                        );
                    }
                }
                if !fields.is_empty() {
                    out.push(json!({ "block": name, "entity": entity, "record": label(r), "fields": fields }));
                }
            }
            None => out.push(
                json!({ "block": name, "entity": entity, "record": label(r), "only": "start" }),
            ),
        }
    }
    for (k, r2) in &theirs {
        if !seen.contains(k) {
            out.push(json!({ "block": name, "entity": field_value(now, &Field::Entity(r2.entity), handles), "record": label(r2), "only": "now" }));
        }
    }
    out
}

/// Structural restart comparison, before host or CLI serialization.
pub struct RestartDiff {
    pub differs: bool,
    pub hash: String,
    pub start_hash: String,
    pub components: Vec<Value>,
    pub names: Vec<Value>,
    pub missing: Vec<String>,
    pub extra: Vec<String>,
    pub resources: Vec<Value>,
    pub events: Vec<Value>,
    pub blocks: Vec<Value>,
    pub records: Vec<Value>,
    pub unchecked: Vec<String>,
    pub truncated: usize,
}

/// What differs between a fresh start's world (`start`) and the world after
/// a restart (`now`), structurally: entities paired by name, then in spawn
/// order within their component set; every handle field (u64, and lists of
/// them) read through that pairing; every module state block in the form
/// its own code gives it (`forms`, og-ecs's `World::block_form`): records
/// by paired entity, module-global state as is; the allocator's
/// generations and free list, each peer's session and `ignore` left out.
///
/// ```text
/// { differs, hash, startHash,
///   components: [{ entity, component, fields: [{ field, start, now }] | only: "start"|"now" }],
///   names: [{ entity, start, now }],
///   entities: { missing: [path], extra: [path] },
///   resources: [{ resource, fields | only }],
///   events: [{ event, start, now, index?, fields? }]  (counts, first differing payload's zero-based index and fields)
///   blocks: [{ block, startBytes, nowBytes }]   (a block that holds no entity id, by its bytes)
///   records: [{ block, entity, record, fields | only } | { block, global, start, now }],
///   unchecked: ["<block>: <why>"], truncated: n }
/// ```
///
/// Entities are named by path ([`Snapshot::entity_path`], the fresh
/// start's). A block the world cannot read by entity (it lacks the block,
/// or its form fails) is listed in `unchecked`, never passed. `hash` and
/// `startHash` are each world's structural hash (entities by their paired
/// place; module blocks left out).
pub fn restart_diff(
    start: &Snapshot,
    now: &Snapshot,
    ignore: &Ignore,
    forms: Forms<'_>,
    handles: Names<'_>,
) -> RestartDiff {
    let pairing = pair(start, now);
    let map = &pairing.now_to_start;
    let mut truncated = 0usize;
    let mut push = |list: &mut Vec<Value>, v: Value| {
        if list.len() < MAX_DIFFERENCES {
            list.push(v);
        } else {
            truncated += 1;
        }
    };
    let mut components = Vec::new();
    let mut names = Vec::new();
    for &(i, j) in &pairing.pairs {
        let (rs, rn) = (&start.rows[i], &now.rows[j]);
        let path = start.entity_path(rs.entity);
        let (ns, nn) = (start.name_of(rs.entity), now.name_of(rn.entity));
        if ns != nn {
            names.push(json!({ "entity": path, "start": ns, "now": nn }));
        }
        for (t, bytes) in &rs.components {
            let name = start.type_name(*t);
            let skip = ignored(ignore, name).unwrap_or(&[]);
            if ignored(ignore, name).is_some_and(<[String]>::is_empty) {
                continue;
            }
            match rn
                .components
                .iter()
                .find(|(u, _)| now.type_name(*u) == name)
            {
                Some((u, b2)) => {
                    let fields =
                        record_changes((start, *t, bytes), (now, *u, b2), skip, map, handles);
                    if !fields.is_empty() {
                        push(
                            &mut components,
                            json!({ "entity": path, "component": name, "fields": fields }),
                        );
                    }
                }
                None => push(
                    &mut components,
                    json!({ "entity": path, "component": name, "only": "start" }),
                ),
            }
        }
        for (u, _) in &rn.components {
            let name = now.type_name(*u);
            if !ignored(ignore, name).is_some_and(<[String]>::is_empty)
                && !rs
                    .components
                    .iter()
                    .any(|(t, _)| start.type_name(*t) == name)
            {
                push(
                    &mut components,
                    json!({ "entity": path, "component": name, "only": "now" }),
                );
            }
        }
    }
    let missing: Vec<String> = pairing
        .missing
        .iter()
        .map(|&i| start.entity_path(start.rows[i].entity))
        .collect();
    let extra: Vec<String> = pairing
        .extra
        .iter()
        .map(|&j| now.entity_path(now.rows[j].entity))
        .collect();
    let mut resources = Vec::new();
    for (t, bytes) in &start.resources {
        let name = start.type_name(*t);
        let skip = ignored(ignore, name);
        if start.is_session_type(*t) || skip.is_some_and(<[String]>::is_empty) {
            continue;
        }
        match now
            .resources
            .iter()
            .find(|(u, _)| now.type_name(*u) == name)
        {
            Some((u, b2)) => {
                let fields = record_changes(
                    (start, *t, bytes),
                    (now, *u, b2),
                    skip.unwrap_or(&[]),
                    map,
                    handles,
                );
                if !fields.is_empty() {
                    resources.push(json!({ "resource": name, "fields": fields }));
                }
            }
            None => resources.push(json!({ "resource": name, "only": "start" })),
        }
    }
    for (u, _) in &now.resources {
        let name = now.type_name(*u);
        if !now.is_session_type(*u)
            && !ignored(ignore, name).is_some_and(<[String]>::is_empty)
            && !start
                .resources
                .iter()
                .any(|(t, _)| start.type_name(*t) == name)
        {
            resources.push(json!({ "resource": name, "only": "now" }));
        }
    }
    let mut events = Vec::new();
    for q in &start.events {
        let name = start.type_name(q.ty);
        // Skip StateScope::Session queues and types the ignore table leaves out whole.
        if start.is_session_type(q.ty) || ignored(ignore, name).is_some_and(<[String]>::is_empty) {
            continue;
        }
        let theirs = now.events.iter().find(|r| now.type_name(r.ty) == name);
        let skip = ignored(ignore, name).unwrap_or(&[]);
        // Only what the compared tick sent (`pending`): the events it was
        // delivered were sent the tick before, which for a restart is the
        // old game's last tick and for a fresh start its start. Match as an
        // order-insensitive multiset (and allow swapped `(a, b)` on symmetric
        // physics pair events), since recycled entity indices on restart can
        // change emission order or which entity has the lower id.
        let changed = theirs.and_then(|r| {
            let symmetric = pair_sides(name).is_some();
            let mut used = vec![false; r.pending.len()];
            let mut first_mismatch: Option<(usize, Vec<Value>)> = None;
            for (index, x) in q.pending.iter().enumerate() {
                let matched = r.pending.iter().enumerate().position(|(j, y)| {
                    if used[j] {
                        return false;
                    }
                    if record_changes((start, q.ty, x), (now, r.ty, y), skip, map, handles)
                        .is_empty()
                    {
                        return true;
                    }
                    if symmetric {
                        let flipped = swap_pair_event(now, r.ty, y);
                        return record_changes(
                            (start, q.ty, x),
                            (now, r.ty, &flipped),
                            skip,
                            map,
                            handles,
                        )
                        .is_empty();
                    }
                    false
                });
                if let Some(j) = matched {
                    used[j] = true;
                } else if first_mismatch.is_none() {
                    let other = r
                        .pending
                        .iter()
                        .enumerate()
                        .find(|(j, _)| !used[*j])
                        .map(|(_, y)| y)
                        .or_else(|| r.pending.get(index));
                    if let Some(y) = other {
                        let fields =
                            record_changes((start, q.ty, x), (now, r.ty, y), skip, map, handles);
                        first_mismatch = Some((index, fields));
                    }
                }
            }
            first_mismatch
        });
        let count = theirs.map_or(0, |r| r.pending.len());
        if theirs.is_none() || q.pending.len() != count || changed.is_some() {
            let mut event = json!({ "event": name, "start": q.pending.len(), "now": count });
            if let Some((index, fields)) = changed {
                event["index"] = json!(index);
                event["fields"] = json!(fields);
            }
            events.push(event);
        }
    }
    for r in &now.events {
        let name = now.type_name(r.ty);
        if !now.is_session_type(r.ty)
            && !ignored(ignore, name).is_some_and(<[String]>::is_empty)
            && !r.pending.is_empty()
            && !start.events.iter().any(|q| start.type_name(q.ty) == name)
        {
            events.push(json!({ "event": name, "start": 0, "now": r.pending.len() }));
        }
    }
    let (mut blocks, mut records, mut unchecked) = (Vec::new(), Vec::new(), Vec::new());
    let mut block_names: Vec<&str> = start
        .blocks
        .iter()
        .filter(|b| b.scope == StateScope::Sim)
        .map(|b| b.name.as_str())
        .collect();
    for b in &now.blocks {
        if b.scope == StateScope::Sim && !block_names.contains(&b.name.as_str()) {
            block_names.push(b.name.as_str());
        }
    }
    for name in block_names {
        fn bytes_of<'s>(s: &'s Snapshot, name: &str) -> Option<&'s [u8]> {
            s.blocks
                .iter()
                .find(|b| b.name == name)
                .map(|b| b.bytes.as_slice())
        }
        let (ours, theirs) = (bytes_of(start, name), bytes_of(now, name));
        if ours == theirs {
            continue;
        }
        let (Some(ours), Some(theirs)) = (ours, theirs) else {
            blocks.push(json!({ "block": name, "startBytes": ours.map(<[u8]>::len), "nowBytes": theirs.map(<[u8]>::len) }));
            continue;
        };
        match (forms(name, ours), forms(name, theirs)) {
            (Some(Ok(BlockForm::Entities(a))), Some(Ok(BlockForm::Entities(b)))) => {
                for d in block_changes(name, (start, &a), (now, &b), &pairing, handles) {
                    push(&mut records, d);
                }
            }
            (Some(Ok(BlockForm::Global)), Some(Ok(BlockForm::Global))) => {
                blocks.push(
                    json!({ "block": name, "startBytes": ours.len(), "nowBytes": theirs.len() }),
                );
            }
            (Some(Err(e)), _) | (_, Some(Err(e))) => unchecked.push(format!("{name}: {e}")),
            (None, _) | (_, None) => {
                unchecked.push(format!("{name}: this world has no such block to read it"))
            }
            _ => blocks
                .push(json!({ "block": name, "startBytes": ours.len(), "nowBytes": theirs.len() })),
        }
    }
    let start_order: Vec<usize> = pairing
        .pairs
        .iter()
        .map(|p| p.0)
        .chain(pairing.missing.iter().copied())
        .collect();
    let now_order: Vec<usize> = pairing
        .pairs
        .iter()
        .map(|p| p.1)
        .chain(pairing.extra.iter().copied())
        .collect();
    let differs = !components.is_empty()
        || !names.is_empty()
        || !missing.is_empty()
        || !extra.is_empty()
        || !resources.is_empty()
        || !events.is_empty()
        || !blocks.is_empty()
        || !records.is_empty();
    RestartDiff {
        differs,
        hash: format!("{:016x}", structural_hash(now, &now_order, ignore, handles)),
        start_hash: format!(
            "{:016x}",
            structural_hash(start, &start_order, ignore, handles)
        ),
        components,
        names,
        missing,
        extra,
        resources,
        events,
        blocks,
        records,
        unchecked,
        truncated,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Row, Type};
    use super::*;
    use og_core::reflect::{Layout, Schema};

    fn ty(name: &str, fields: Vec<FieldSchema>) -> Type {
        let schema = Schema {
            name: name.into(),
            doc: String::new(),
            fields,
        };
        Type {
            name: name.into(),
            hash: 0,
            scope: StateScope::Sim,
            layout: Layout::of(&schema),
            schema,
        }
    }

    fn field(name: &str, t: FieldType, unit: Option<&str>, default: Option<f64>) -> FieldSchema {
        let mut f = FieldSchema::new(name, t);
        f.unit = unit.map(Into::into);
        f.default = default.map(|d| vec![d]);
        f
    }

    /// A world at `tick` (60 Hz) with one entity whose og.Vfx-like stamps
    /// and handle are given.
    fn world(tick: u32, stop: u32, start: u32, at: f64, handle: u64) -> Snapshot {
        let time = ty(
            "og.Time",
            vec![
                field("tick", FieldType::U32, Some("ticks"), None),
                field("elapsed", FieldType::F64, Some("s"), None),
            ],
        );
        let fx = ty(
            "Fx",
            vec![
                field("stopTick", FieldType::U32, Some("tick"), Some(0.0)),
                field(
                    "startTick",
                    FieldType::U32,
                    Some("tick"),
                    Some(f64::from(u32::MAX)),
                ),
                field("at", FieldType::F64, Some("time"), None),
                field("asset", FieldType::U64, None, None),
            ],
        );
        let mut bytes = Vec::new();
        bytes.extend(stop.to_le_bytes());
        bytes.extend(start.to_le_bytes());
        bytes.extend(at.to_le_bytes());
        bytes.extend(handle.to_le_bytes());
        let mut clock = tick.to_le_bytes().to_vec();
        clock.extend((f64::from(tick) / 60.0).to_le_bytes());
        Snapshot {
            types: vec![time, fx],
            slots: vec![(1, true)],
            free: vec![],
            rows: vec![Row {
                entity: 1 << 32,
                components: vec![(1, bytes)],
            }],
            resources: vec![(0, clock)],
            events: vec![],
            names: vec![(1 << 32, "fx".into())],
            tags: vec![],
            blocks: vec![],
            resume: None,
        }
    }

    fn fields(start: &Snapshot, now: &Snapshot, names: Names<'_>) -> Vec<String> {
        let d = restart_diff(start, now, &Ignore::new(), &|_, _| None, names);
        d.components
            .iter()
            .flat_map(|c| c["fields"].as_array().cloned().unwrap_or_default())
            .map(|f| f["field"].as_str().unwrap_or_default().to_owned())
            .collect()
    }

    /// A stamp on the clock reads from each world's clock; one value on both
    /// sides (0 for "none", a never-written default) is the same; another
    /// distance from the clock differs.
    #[test]
    fn a_stamp_on_the_clock_compares_by_how_long_ago_it_was() {
        let none = |_: &str, _: &str, _: u64| Vec::new();
        let start = world(1, 0, u32::MAX, 0.5, 7);
        // 144 ticks on: no stop written, never started, a time 0.5 s after
        // the restart's tick 0 as the fresh start's was after its own.
        let now = world(145, 0, u32::MAX, 144.0 / 60.0 + 0.5, 7);
        assert_eq!(fields(&start, &now, &none), Vec::<String>::new());
        // Stamped this tick on both sides.
        let (s, n) = (
            world(1, 1, 0, 0.5, 7),
            world(145, 145, 144, 144.0 / 60.0 + 0.5, 7),
        );
        assert_eq!(fields(&s, &n, &none), Vec::<String>::new());
        // Stamped on the first tick: a fresh start's 0, its declared default.
        let (s, n) = (
            world(1, 0, u32::MAX, 0.5, 7),
            world(145, 144, u32::MAX, 144.0 / 60.0 + 0.5, 7),
        );
        assert_eq!(fields(&s, &n, &none), Vec::<String>::new());
        // Started on the restart's tick, never on the fresh start's; the
        // time a second later; the stop at the old game's tick 0.
        let n = world(145, 1, 144, 144.0 / 60.0 + 1.5, 7);
        assert_eq!(fields(&start, &n, &none), ["stopTick", "startTick", "at"]);
    }

    /// A handle compares by what it names: the same asset made again
    /// reads the same; one with no name, or another name, differs.
    #[test]
    fn a_handle_compares_by_what_it_names() {
        let names = |_: &str, _: &str, h: u64| match h {
            7 | 9 => vec!["og.path.create #1".to_owned()],
            8 => vec!["og.path.create #2".to_owned()],
            _ => Vec::new(),
        };
        let start = world(1, 0, u32::MAX, 0.0, 7);
        let at = |h| world(1, 0, u32::MAX, 0.0, h);
        assert_eq!(fields(&start, &at(9), &names), Vec::<String>::new());
        assert_eq!(fields(&start, &at(8), &names), ["asset"]);
        assert_eq!(fields(&start, &at(10), &names), ["asset"]);
    }

    /// Two named containers, each holding one unnamed stack (og.Parent),
    /// with `slots` (a's stack, b's stack); the stacks are spawned b's first
    /// when `b_first`.
    fn containers(slots: (u32, u32), b_first: bool) -> Snapshot {
        let parent = ty(
            "og.Parent",
            vec![field("entity", FieldType::U64, None, None)],
        );
        let stack = ty("Stack", vec![field("slot", FieldType::U32, None, None)]);
        let (a, b) = (1u64 << 32, (1u64 << 32) | 1);
        let child = |e: u64, of: u64, slot: u32| Row {
            entity: e,
            components: vec![
                (0, of.to_le_bytes().to_vec()),
                (1, slot.to_le_bytes().to_vec()),
            ],
        };
        let (ca, cb) = (
            child(2 | (1 << 32), a, slots.0),
            child(3 | (1 << 32), b, slots.1),
        );
        let mut rows = vec![
            Row {
                entity: a,
                components: vec![],
            },
            Row {
                entity: b,
                components: vec![],
            },
        ];
        rows.extend(if b_first { [cb, ca] } else { [ca, cb] });
        Snapshot {
            types: vec![parent, stack],
            slots: vec![(1, true); 4],
            free: vec![],
            rows,
            resources: vec![],
            events: vec![],
            names: vec![(a, "a".into()), (b, "b".into())],
            tags: vec![],
            blocks: vec![],
            resume: None,
        }
    }

    /// An unnamed child pairs with the other world's child of its paired
    /// parent, whatever order the children were spawned in: never with
    /// another container's.
    #[test]
    fn an_unnamed_child_pairs_under_its_parent() {
        let none = |_: &str, _: &str, _: u64| Vec::new();
        let start = containers((1, 2), false);
        assert_eq!(
            fields(&start, &containers((1, 2), true), &none),
            Vec::<String>::new()
        );
        assert_eq!(fields(&start, &containers((1, 3), true), &none), ["slot"]);
    }

    /// Pending event queues match order-independently with symmetric `(a, b)`
    /// pair swapping (ignoring `current`), block `Field::Handle` resolves via
    /// `names`, and `elapsed()` falls back to `tick / rate` when `og.Time`
    /// has no explicit `elapsed` field.
    #[test]
    fn pending_events_match_as_symmetric_multiset_and_handles_resolve_by_name() {
        let time_ty = ty(
            "og.Time",
            vec![
                field("tick", FieldType::U32, None, None),
                field("rate", FieldType::U32, None, None),
            ],
        );
        let contact_ty = ty(
            "og.CollisionStarted",
            vec![
                field("a", FieldType::U64, None, None),
                field("b", FieldType::U64, None, None),
            ],
        );
        let pair_bytes = |a: u64, b: u64| -> Vec<u8> {
            let mut v = Vec::with_capacity(16);
            v.extend_from_slice(&a.to_le_bytes());
            v.extend_from_slice(&b.to_le_bytes());
            v
        };
        let time_bytes = |tick: u32, rate: u32| -> Vec<u8> {
            let mut v = Vec::with_capacity(8);
            v.extend_from_slice(&tick.to_le_bytes());
            v.extend_from_slice(&rate.to_le_bytes());
            v
        };
        let (a1, b1, c1) = (1u64 << 32, (1u64 << 32) | 1, (1u64 << 32) | 2);
        // On restart, entity ids flip order so (a, b) becomes (b, a) and event
        // order reverses; stale `current` events also appear on the restart tick.
        let (a2, b2, c2) = ((2u64 << 32) | 9, (2u64 << 32) | 4, (2u64 << 32) | 1);
        let snap = |tick: u32,
                    ids: (u64, u64, u64),
                    current: Vec<Vec<u8>>,
                    pending: Vec<Vec<u8>>,
                    block_bytes: Vec<u8>| {
            Snapshot {
                types: vec![time_ty.clone(), contact_ty.clone()],
                slots: vec![(2, true); 12],
                free: vec![],
                rows: vec![
                    Row {
                        entity: ids.0,
                        components: vec![],
                    },
                    Row {
                        entity: ids.1,
                        components: vec![],
                    },
                    Row {
                        entity: ids.2,
                        components: vec![],
                    },
                ],
                resources: vec![(0, time_bytes(tick, 60))],
                events: vec![Queue {
                    ty: 1,
                    current,
                    pending,
                }],
                names: vec![
                    (ids.0, "hero".into()),
                    (ids.1, "wall".into()),
                    (ids.2, "slime".into()),
                ],
                tags: vec![],
                blocks: vec![crate::state::Block {
                    name: "test.block".into(),
                    scope: StateScope::Sim,
                    bytes: block_bytes,
                }],
                resume: None,
            }
        };
        let start = snap(
            1,
            (a1, b1, c1),
            vec![],
            vec![pair_bytes(a1, b1), pair_bytes(a1, c1)],
            vec![1],
        );
        let now = snap(
            120,
            (a2, b2, c2),
            vec![pair_bytes(b2, c2)],
            vec![pair_bytes(c2, a2), pair_bytes(b2, a2)],
            vec![2],
        );
        assert!((start.elapsed().unwrap() - 1.0 / 60.0).abs() < 1e-9);
        assert!((now.elapsed().unwrap() - 2.0).abs() < 1e-9);
        let mut ignore = Ignore::new();
        ignore.insert("og.Time".into(), vec![]);
        let forms = |_name: &str, bytes: &[u8]| {
            let (entity, handle) = if bytes == [1] {
                (a1, 10u64)
            } else {
                (a2, 99u64)
            };
            Some(Ok(BlockForm::Entities(Records {
                entities: vec![Record {
                    entity,
                    kind: "anim".into(),
                    key: Field::Value(Value::Null),
                    fields: vec![("graph".into(), Field::Handle(handle))],
                }],
                global: vec![],
            })))
        };
        let names = |_ty: &str, _field: &str, h: u64| match h {
            10 | 99 => vec!["hero-graph".into()],
            _ => vec![],
        };
        let d = restart_diff(&start, &now, &ignore, &forms, &names);
        assert!(
            !d.differs,
            "symmetric pending events & matching handles should not differ: events={:?} records={:?}",
            d.events, d.records
        );
        assert_eq!(d.hash, d.start_hash);
    }
}
