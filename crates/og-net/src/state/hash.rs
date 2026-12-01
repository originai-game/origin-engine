use super::{
    MAGIC, Queue, Reader, Row, SESSION_BLOCKS, SESSION_EVENTS, SESSION_RESOURCES, Snapshot,
};
use og_core::hash::StableHasher;
use og_core::reflect::FieldType;
use std::collections::BTreeMap;

impl Snapshot {
    /// The hash two peers compare: the snapshot without each peer's session
    /// (module docs).
    pub fn shared_hash(&self) -> u64 {
        let mut h = StableHasher::new();
        h.write_u32(self.types.len() as u32);
        for t in &self.types {
            h.write_str(&t.name);
            h.write_u64(t.hash);
        }
        h.write_u32(self.slots.len() as u32);
        for (g, alive) in &self.slots {
            h.write_u32(*g);
            h.write(&[u8::from(*alive)]);
        }
        h.write_u32(self.free.len() as u32);
        for f in &self.free {
            h.write_u32(*f);
        }
        h.write_u32(self.rows.len() as u32);
        for row in &self.rows {
            h.write_u64(row.entity);
            for (t, bytes) in &row.components {
                h.write_u32(*t as u32);
                h.write(bytes);
            }
        }
        for (t, bytes) in &self.resources {
            if SESSION_RESOURCES.contains(&self.type_name(*t)) {
                continue;
            }
            h.write_str(self.type_name(*t));
            h.write(bytes);
        }
        for q in &self.events {
            if SESSION_EVENTS.contains(&self.type_name(q.ty)) {
                continue;
            }
            h.write_str(self.type_name(q.ty));
            for list in [&q.current, &q.pending] {
                h.write_u32(list.len() as u32);
                for e in list {
                    h.write(e);
                }
            }
        }
        for (e, name) in &self.names {
            h.write_u64(*e);
            h.write_str(name);
        }
        for (name, bytes) in &self.blocks {
            if SESSION_BLOCKS.contains(&name.as_str()) {
                continue;
            }
            h.write_str(name);
            h.write_u64(bytes.len() as u64);
            h.write(bytes);
        }
        if let Some(s) = &self.resume {
            h.write_str(s);
        }
        h.finish()
    }

    /// The portable hash's domain this snapshot spans: every type's name
    /// with its field names, in snapshot order (`og replay record` keeps it
    /// in the trace, `og replay compare` hashes a newer engine's world
    /// within it).
    pub fn portable_table(&self) -> BTreeMap<String, Vec<String>> {
        self.types
            .iter()
            .map(|t| {
                let fields = t.schema.fields.iter().map(|f| f.name.clone()).collect();
                (t.name.clone(), fields)
            })
            .collect()
    }

    /// One record's fields within `fields`, each by name with its bytes; a
    /// field the table names and this type no longer has hashes as missing.
    fn portable_record(&self, h: &mut StableHasher, t: usize, bytes: &[u8], fields: &[String]) {
        let ty = &self.types[t];
        for name in fields {
            h.write_str(name);
            match ty.schema.fields.iter().position(|f| &f.name == name) {
                Some(i) => {
                    let b = bytes.get(ty.layout.range(i)).unwrap_or(&[]);
                    h.write_u64(b.len() as u64);
                    h.write(b);
                }
                None => h.write_u64(u64::MAX),
            }
        }
    }

    /// [`Snapshot::shared_hash`] within `table` (a [`Snapshot::portable_table`]),
    /// independent of layout hashes and storage order: two engines' worlds
    /// hash equal when every type and field the table names holds the same
    /// bytes, whatever types or fields the newer one added; one the table
    /// names that is gone hashes differently. Entities by id, their
    /// components by type name, fields by name; resources, event queues and
    /// state blocks by name (each peer's session left out); names; the
    /// entity allocator.
    pub fn portable_hash(&self, table: &BTreeMap<String, Vec<String>>) -> u64 {
        let mut h = StableHasher::new();
        let mut rows: Vec<&Row> = self.rows.iter().collect();
        rows.sort_by_key(|r| r.entity);
        h.write_u32(rows.len() as u32);
        for row in rows {
            h.write_u64(row.entity);
            let mut parts: Vec<(&str, &[String], usize, &[u8])> = row
                .components
                .iter()
                .filter_map(|(t, b)| {
                    let name = self.type_name(*t);
                    table
                        .get(name)
                        .map(|f| (name, f.as_slice(), *t, b.as_slice()))
                })
                .collect();
            parts.sort_by_key(|p| p.0);
            h.write_u32(parts.len() as u32);
            for (name, fields, t, bytes) in parts {
                h.write_str(name);
                self.portable_record(&mut h, t, bytes, fields);
            }
        }
        let mut resources: Vec<(&str, &[String], usize, &[u8])> = self
            .resources
            .iter()
            .filter_map(|(t, b)| {
                let name = self.type_name(*t);
                if SESSION_RESOURCES.contains(&name) {
                    return None;
                }
                table
                    .get(name)
                    .map(|f| (name, f.as_slice(), *t, b.as_slice()))
            })
            .collect();
        resources.sort_by_key(|p| p.0);
        h.write_u32(resources.len() as u32);
        for (name, fields, t, bytes) in resources {
            h.write_str(name);
            self.portable_record(&mut h, t, bytes, fields);
        }
        let mut events: Vec<(&str, &[String], &Queue)> = self
            .events
            .iter()
            .filter_map(|q| {
                let name = self.type_name(q.ty);
                if SESSION_EVENTS.contains(&name) {
                    return None;
                }
                table.get(name).map(|f| (name, f.as_slice(), q))
            })
            .collect();
        events.sort_by_key(|p| p.0);
        h.write_u32(events.len() as u32);
        for (name, fields, q) in events {
            h.write_str(name);
            for list in [&q.current, &q.pending] {
                h.write_u32(list.len() as u32);
                for e in list {
                    self.portable_record(&mut h, q.ty, e, fields);
                }
            }
        }
        let mut blocks: Vec<&(String, Vec<u8>)> = self
            .blocks
            .iter()
            .filter(|(n, _)| !SESSION_BLOCKS.contains(&n.as_str()))
            .collect();
        blocks.sort_by(|a, b| a.0.cmp(&b.0));
        h.write_u32(blocks.len() as u32);
        for (name, bytes) in blocks {
            h.write_str(name);
            h.write_u64(bytes.len() as u64);
            h.write(bytes);
        }
        let mut names: Vec<&(u64, String)> = self.names.iter().collect();
        names.sort();
        h.write_u32(names.len() as u32);
        for (e, name) in names {
            h.write_u64(*e);
            h.write_str(name);
        }
        h.write_u32(self.slots.len() as u32);
        for (g, alive) in &self.slots {
            h.write_u32(*g);
            h.write(&[u8::from(*alive)]);
        }
        h.write_u32(self.free.len() as u32);
        for f in &self.free {
            h.write_u32(*f);
        }
        if let Some(s) = &self.resume {
            h.write_str(s);
        }
        h.finish()
    }
}

/// A type as [`shared_hash`] reads it: its name and where its fields' sizes
/// are in the table's list.
struct HashedType<'a> {
    name: &'a str,
    fields: std::ops::Range<usize>,
    /// Packed size in bytes.
    size: usize,
}

/// The archetypes section. With a hasher, every live entity's id bits and
/// its components (type index, packed bytes) in storage order, each row's
/// fields gathered from their columns; without one, only read. Returns the
/// number of rows.
fn hash_rows(
    r: &mut Reader<'_>,
    types: &[HashedType<'_>],
    sizes: &[usize],
    mut h: Option<&mut StableHasher>,
) -> Result<usize, String> {
    let mut rows = 0;
    // One archetype's components (type, first column) and columns (the
    // bytes of every row's field, the field's size).
    let mut stored: Vec<(usize, usize)> = Vec::new();
    let mut columns: Vec<(&[u8], usize)> = Vec::new();
    let arch_count = r.count(8)?;
    for _ in 0..arch_count {
        let k = r.count(4)?;
        stored.clear();
        for _ in 0..k {
            let t = r.u32()?;
            if t >= types.len() {
                return Err(format!("snapshot: type index {t} out of range"));
            }
            stored.push((t, 0));
        }
        let count = r.count(8)?;
        let entities = r.take(count * 8)?;
        columns.clear();
        for (t, first) in &mut stored {
            *first = columns.len();
            for &size in &sizes[types[*t].fields.clone()] {
                columns.push((r.take(count * size)?, size));
            }
        }
        rows += count;
        let Some(h) = h.as_deref_mut() else { continue };
        for i in 0..count {
            h.write(&entities[i * 8..(i + 1) * 8]);
            for (c, &(t, first)) in stored.iter().enumerate() {
                h.write_u32(t as u32);
                let end = stored.get(c + 1).map_or(columns.len(), |next| next.1);
                for &(column, size) in &columns[first..end] {
                    h.write(&column[i * size..(i + 1) * size]);
                }
            }
        }
    }
    Ok(rows)
}

/// [`Snapshot::shared_hash`] of a snapshot's bytes, read in place: the same
/// value as decoding it first, without building the entities (what lockstep
/// hashes after every tick). Refuses what [`Snapshot::decode`] refuses.
pub fn shared_hash(bytes: &[u8]) -> Result<u64, String> {
    fn text(bytes: &[u8]) -> Result<&str, String> {
        std::str::from_utf8(bytes).map_err(|_| "snapshot: text is not UTF-8".into())
    }
    let mut r = Reader::new(bytes);
    if r.take(4)? != MAGIC {
        return Err("not a world snapshot".into());
    }
    crate::state::text(r.0.build_identity())?;
    if crate::state::text(r.0.bool())? {
        return Err("snapshot: a selection is not a whole-world snapshot".into());
    }
    let mut h = StableHasher::new();
    let n = r.count(12)?;
    let mut types = Vec::with_capacity(n);
    let mut sizes = Vec::new();
    h.write_u32(n as u32);
    for _ in 0..n {
        let name = text(r.sized()?)?;
        h.write_str(name);
        h.write_u64(r.u64()?);
        let fields = r.count(12)?;
        let first = sizes.len();
        for _ in 0..fields {
            let fname = text(r.sized()?)?;
            let tname = text(r.sized()?)?;
            let ty = FieldType::parse(tname)
                .ok_or_else(|| format!("snapshot: '{name}.{fname}' has type '{tname}'"))?;
            sizes.push(ty.size());
            for _ in 0..r.count(4)? {
                text(r.sized()?)?;
            }
        }
        types.push(HashedType {
            name,
            fields: first..sizes.len(),
            size: sizes[first..].iter().sum(),
        });
    }
    let type_at = |i: usize| -> Result<&HashedType<'_>, String> {
        types
            .get(i)
            .ok_or_else(|| format!("snapshot: type index {i} out of range"))
    };
    let slots = r.count(5)?;
    h.write_u32(slots as u32);
    for slot in r.take(slots * 5)?.as_chunks::<5>().0 {
        h.write(&slot[..4]);
        h.write(&[u8::from(slot[4] == 1)]);
    }
    let free = r.count(4)?;
    h.write_u32(free as u32);
    h.write(r.take(free * 4)?);
    // The row count leads the rows, and only the archetypes hold it.
    let rows = hash_rows(&mut r.clone(), &types, &sizes, None)?;
    h.write_u32(rows as u32);
    hash_rows(&mut r, &types, &sizes, Some(&mut h))?;
    for _ in 0..r.count(8)? {
        let name = type_at(r.u32()?)?.name;
        let value = r.sized()?;
        if SESSION_RESOURCES.contains(&name) {
            continue;
        }
        h.write_str(name);
        h.write(value);
    }
    for _ in 0..r.count(12)? {
        let ty = type_at(r.u32()?)?;
        let shared = !SESSION_EVENTS.contains(&ty.name);
        if shared {
            h.write_str(ty.name);
        }
        // The events delivered this tick, then those for the next.
        for _ in 0..2 {
            let k = r.count(ty.size)?;
            let list = r.take(k * ty.size)?;
            if shared {
                h.write_u32(k as u32);
                h.write(list);
            }
        }
    }
    for _ in 0..r.count(12)? {
        h.write_u64(r.u64()?);
        h.write_str(text(r.sized()?)?);
    }
    {
        for _ in 0..r.count(8)? {
            let name = text(r.sized()?)?;
            let block = r.sized()?;
            if SESSION_BLOCKS.contains(&name) {
                continue;
            }
            h.write_str(name);
            h.write_u64(block.len() as u64);
            h.write(block);
        }
    }
    let resume = text(r.sized()?)?;
    if !resume.is_empty() {
        h.write_str(resume);
    }
    if !r.0.is_done() {
        return Err(format!("snapshot: {} trailing bytes", r.0.remaining()));
    }
    Ok(h.finish())
}
