use super::{Block, MAGIC, Queue, Reader, Row, Snapshot, decode_scope};
use og_core::StateScope;
use og_core::hash::StableHasher;
use og_core::hash_writer::HashWriter;
use og_core::reflect::FieldType;
use std::collections::BTreeMap;

const HASH_MAGIC: &[u8; 4] = b"OGHS";
const NAMES_TAG: &[u8; 4] = b"NAME";
const TAGS_TAG: &[u8; 4] = b"TAGS";
const BLOCKS_TAG: &[u8; 4] = b"BLOK";
const RESUME_TAG: &[u8; 4] = b"RSUM";

impl Snapshot {
    /// Deterministic hash over all `StateScope::Sim` state in this decoded snapshot
    /// (filtering strictly by `Type::scope` and `Block::scope`).
    pub fn shared_hash(&self) -> u64 {
        let mut h = StableHasher::new();
        let sim_types: Vec<usize> = self
            .types
            .iter()
            .enumerate()
            .filter_map(|(i, t)| (t.scope == StateScope::Sim).then_some(i))
            .collect();
        h.write_u32(sim_types.len() as u32);
        for &i in &sim_types {
            let t = &self.types[i];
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
                if self.is_session_type(*t) {
                    continue;
                }
                h.write_u32(*t as u32);
                h.write(bytes);
            }
        }
        for (t, bytes) in &self.resources {
            if self.is_session_type(*t) {
                continue;
            }
            h.write_str(self.type_name(*t));
            h.write(bytes);
        }
        for q in &self.events {
            if self.is_session_type(q.ty) {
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
        for (t, words) in &self.tags {
            if self.is_session_type(*t) {
                continue;
            }
            h.write_str(self.type_name(*t));
            h.write_u32(words.len() as u32);
            for &word in words {
                h.write_u64(word);
            }
        }
        for b in &self.blocks {
            if b.scope != StateScope::Sim {
                continue;
            }
            h.write_str(&b.name);
            h.write_u64(b.bytes.len() as u64);
            h.write(&b.bytes);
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

    /// Portable hash within `table` (a [`Snapshot::portable_table`]),
    /// independent of layout hashes and storage order, over `StateScope::Sim`
    /// records and blocks.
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
                    if self.is_session_type(*t) {
                        return None;
                    }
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
                if self.is_session_type(*t) {
                    return None;
                }
                let name = self.type_name(*t);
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
                if self.is_session_type(q.ty) {
                    return None;
                }
                let name = self.type_name(q.ty);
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
        let mut blocks: Vec<&Block> = self
            .blocks
            .iter()
            .filter(|b| b.scope == StateScope::Sim)
            .collect();
        blocks.sort_by(|a, b| a.name.cmp(&b.name));
        h.write_u32(blocks.len() as u32);
        for b in blocks {
            h.write_str(&b.name);
            h.write_u64(b.bytes.len() as u64);
            h.write(&b.bytes);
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

struct ParsedField<'a> {
    name: &'a str,
    ty_name: &'a str,
    is_enum: bool,
    variants: std::ops::Range<usize>,
    size: usize,
}

struct HashedType<'a> {
    name: &'a str,
    hash: u64,
    sim_idx: Option<usize>,
    fields: std::ops::Range<usize>,
    size: usize,
}

/// Deterministic 64-bit FNV-1a hash of an `OGWS` snapshot (`SnapshotMode::Full`
/// or `SnapshotMode::SimOnly`), streaming the exact same `OGHS` byte sequence as
/// `og_ecs::World::world_hash()`.
///
/// Guarantees:
/// `world.world_hash() == shared_hash(&world.snapshot()).unwrap()`
/// `world.world_hash() == shared_hash(&world.snapshot_with_mode(SnapshotMode::SimOnly)).unwrap()`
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

    let mut w = HashWriter::new();
    w.0.write(HASH_MAGIC);

    // 1. Types (filtered to StateScope::Sim with compact 0..sim_count ordinals).
    let n = r.count(12)?;
    let mut types = Vec::with_capacity(n);
    let mut fields_pool = Vec::new();
    let mut variants_pool = Vec::new();
    let mut sim_count = 0usize;
    for _ in 0..n {
        let name = text(r.sized()?)?;
        let hash = r.u64()?;
        let scope = decode_scope(r.u8()?)?;
        let sim_idx = (scope == StateScope::Sim).then(|| {
            let idx = sim_count;
            sim_count += 1;
            idx
        });
        let field_count = r.count(12)?;
        let first_field = fields_pool.len();
        let mut size = 0usize;
        for _ in 0..field_count {
            let fname = text(r.sized()?)?;
            let tname = text(r.sized()?)?;
            let ty = FieldType::parse(tname)
                .ok_or_else(|| format!("snapshot: '{name}.{fname}' has type '{tname}'"))?;
            let vcount = r.count(4)?;
            let first_var = variants_pool.len();
            for _ in 0..vcount {
                variants_pool.push(text(r.sized()?)?);
            }
            let fsize = ty.size();
            size += fsize;
            fields_pool.push(ParsedField {
                name: fname,
                ty_name: tname,
                is_enum: ty == FieldType::Enum,
                variants: first_var..variants_pool.len(),
                size: fsize,
            });
        }
        types.push(HashedType {
            name,
            hash,
            sim_idx,
            fields: first_field..fields_pool.len(),
            size,
        });
    }
    w.write_length(sim_count);
    for t in &types {
        let Some(sim_idx) = t.sim_idx else { continue };
        w.write_length(sim_idx);
        w.write_str(t.name);
        w.write_u64(t.hash);
        let fslice = &fields_pool[t.fields.clone()];
        w.write_length(fslice.len());
        for f in fslice {
            w.write_str(f.name);
            w.write_str(f.ty_name);
            if f.is_enum {
                let vslice = &variants_pool[f.variants.clone()];
                w.write_length(vslice.len());
                for v in vslice {
                    w.write_str(v);
                }
            }
        }
    }

    let type_at = |i: usize| -> Result<&HashedType<'_>, String> {
        types
            .get(i)
            .ok_or_else(|| format!("snapshot: type index {i} out of range"))
    };

    // 2. Entity allocator.
    let slots = r.count(5)?;
    w.write_length(slots);
    for slot in r.take(slots * 5)?.as_chunks::<5>().0 {
        let generation = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
        w.write_length(generation);
        w.write_u8(u8::from(slot[4] == 1));
    }
    let free = r.count(4)?;
    w.write_length(free);
    for raw in r.take(free * 4)?.as_chunks::<4>().0 {
        w.write_length(u32::from_le_bytes(*raw) as usize);
    }

    // 3. Archetypes (filtered to StateScope::Sim columns).
    let arch_count = r.count(8)?;
    w.write_length(arch_count);
    let mut stored = Vec::new();
    for _ in 0..arch_count {
        let k = r.count(4)?;
        stored.clear();
        let mut arch_sim_count = 0usize;
        for _ in 0..k {
            let t = r.u32()?;
            let ty = type_at(t)?;
            if ty.sim_idx.is_some() {
                arch_sim_count += 1;
            }
            stored.push(t);
        }
        w.write_length(arch_sim_count);
        for &t in &stored {
            if let Some(sim_idx) = types[t].sim_idx {
                w.write_length(sim_idx);
            }
        }
        let count = r.count(8)?;
        w.write_length(count);
        let entities = r.take(count * 8)?;
        w.0.write(entities);
        for &t in &stored {
            let keep = types[t].sim_idx.is_some();
            for f in &fields_pool[types[t].fields.clone()] {
                let col = r.take(count * f.size)?;
                if keep {
                    w.0.write(col);
                }
            }
        }
    }

    // 4. Resources (StateScope::Sim only).
    let res_count = r.count(8)?;
    let mut sim_res = Vec::with_capacity(res_count);
    for _ in 0..res_count {
        let ty = type_at(r.u32()?)?;
        let value = r.sized()?;
        if let Some(sim_idx) = ty.sim_idx {
            sim_res.push((sim_idx, value));
        }
    }
    w.write_length(sim_res.len());
    for (sim_idx, value) in sim_res {
        w.write_length(sim_idx);
        w.write_sized(value);
    }

    // 5. Events (StateScope::Sim only, non-empty queues).
    let ev_count = r.count(12)?;
    let mut sim_ev = Vec::with_capacity(ev_count);
    for _ in 0..ev_count {
        let ty = type_at(r.u32()?)?;
        let c_len = r.count(ty.size)?;
        let c_bytes = r.take(c_len * ty.size)?;
        let p_len = r.count(ty.size)?;
        let p_bytes = r.take(p_len * ty.size)?;
        if let Some(sim_idx) = ty.sim_idx
            && (c_len > 0 || p_len > 0)
        {
            sim_ev.push((sim_idx, c_len, c_bytes, p_len, p_bytes));
        }
    }
    w.write_length(sim_ev.len());
    for (sim_idx, c_len, c_bytes, p_len, p_bytes) in sim_ev {
        w.write_length(sim_idx);
        w.write_length(c_len);
        w.0.write(c_bytes);
        w.write_length(p_len);
        w.0.write(p_bytes);
    }

    // 6. Names.
    let name_count = r.count(12)?;
    if name_count > 0 {
        w.0.write(NAMES_TAG);
        w.write_length(name_count);
        for _ in 0..name_count {
            w.write_u64(r.u64()?);
            w.write_str(text(r.sized()?)?);
        }
    }

    // 7. Sparse ZST tags (StateScope::Sim only).
    let tag_count = r.count(8)?;
    let mut sim_tags = Vec::with_capacity(tag_count);
    for _ in 0..tag_count {
        let ty = type_at(r.u32()?)?;
        let word_count = r.count(8)?;
        let raw_words = r.take(word_count * 8)?;
        if let Some(sim_idx) = ty.sim_idx
            && word_count > 0
        {
            sim_tags.push((sim_idx, word_count, raw_words));
        }
    }
    if !sim_tags.is_empty() {
        w.0.write(TAGS_TAG);
        w.write_length(sim_tags.len());
        for (sim_idx, word_count, raw_words) in sim_tags {
            w.write_length(sim_idx);
            w.write_length(word_count);
            w.0.write(raw_words);
        }
    }

    // 8. State blocks (StateScope::Sim only).
    let block_count = r.count(9)?;
    let mut sim_blocks = Vec::with_capacity(block_count);
    for _ in 0..block_count {
        let name = text(r.sized()?)?;
        let scope = decode_scope(r.u8()?)?;
        let data = r.sized()?;
        if scope == StateScope::Sim {
            sim_blocks.push((name, data));
        }
    }
    if !sim_blocks.is_empty() {
        w.0.write(BLOCKS_TAG);
        w.write_length(sim_blocks.len());
        for (name, data) in sim_blocks {
            w.write_str(name);
            w.0.write(data);
        }
    }

    // 9. Mid-tick resume marker.
    let resume = text(r.sized()?)?;
    if !resume.is_empty() {
        w.0.write(RESUME_TAG);
        w.write_str(resume);
    }

    if !r.0.is_done() {
        return Err(format!("snapshot: {} trailing bytes", r.0.remaining()));
    }
    Ok(w.finish())
}
