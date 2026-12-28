//! Schema migration planning and state-block decoding for snapshots.

use super::{MigrationReport, SnapType};
use crate::registry::{Registry, SchemaId};
use crate::state::Block;
use crate::world::ResourceValue;
use og_core::reflect::{FieldSchema, FieldType};
use og_core::{Error, ErrorKind, Result, StateScope};
use std::any::Any;

pub(super) enum BlockAction {
    Apply(Option<Box<dyn Any + Send>>),
    Keep,
    /// A block added on a first use the snapshot is from before
    /// ([`crate::World::assembled`]).
    Remove,
}

/// Each block's decoded state from a snapshot. A `StateScope::Session` block
/// absent from a `SimOnly` snapshot keeps its live session state; one past the
/// `own` the world was assembled with is removed.
pub(super) fn decode_blocks(
    blocks: &[Block],
    own: usize,
    saved: &[(&str, StateScope, &[u8])],
    mut report: Option<&mut MigrationReport>,
) -> Result<Vec<BlockAction>> {
    for (name, _, _) in saved {
        if *name != crate::reactive::BLOCK && !blocks.iter().any(|b| b.name == *name) {
            match report.as_deref_mut() {
                Some(r) => r.dropped.push(format!("state block {name}")),
                None => {
                    return Err(Error::new(
                        ErrorKind::NotFound,
                        format!("snapshot: state block '{name}' is not added to this world"),
                    ));
                }
            }
        }
    }
    blocks
        .iter()
        .enumerate()
        .map(|(k, b)| match saved.iter().find(|(n, ..)| *n == b.name) {
            Some((_, _, bytes)) => b
                .block
                .decode(bytes)
                .map(|d| BlockAction::Apply(Some(d)))
                .map_err(|e| e.context(format!("snapshot: state block '{}'", b.name))),
            None if b.block.scope() == StateScope::Session => Ok(BlockAction::Keep),
            None if k >= own => Ok(BlockAction::Remove),
            None => {
                if let Some(r) = report.as_deref_mut() {
                    r.warnings.push(format!(
                        "state block {} is not in the snapshot; it starts empty",
                        b.name
                    ));
                }
                Ok(BlockAction::Apply(None))
            }
        })
        .collect()
}

/// Where one field of this world's type comes from.
#[derive(Clone, Debug)]
enum Source {
    /// The snapshot field with this index, byte for byte.
    Copy(usize),
    /// The snapshot enum field with this index, its indices mapped by
    /// variant name (`None`: the variant is gone, use the default).
    Enum(usize, Vec<Option<u32>>),
    /// The snapshot string field with this index, of another capacity:
    /// its text when it fits, else the default (empty).
    Text(usize),
    /// The snapshot list field with this index, of another capacity (the
    /// same element type): its elements when they fit, else the default
    /// (empty). Never truncated.
    List(usize),
    /// The field's default.
    Default,
}

/// How one snapshot type becomes one of this world's types.
pub(crate) struct Plan {
    pub(crate) target: SchemaId,
    /// `None`: the layouts are identical, copy everything.
    fields: Option<Vec<Source>>,
    /// Byte ranges of the snapshot type's fields.
    source_ranges: Vec<std::ops::Range<usize>>,
    /// The snapshot type's field types.
    source_types: Vec<FieldType>,
    /// This world's field types.
    types: Vec<FieldType>,
    /// Default bytes of each of this world's fields.
    defaults: Vec<Vec<u8>>,
}

impl Plan {
    fn mapped_enum(&self, k: usize, map: &[Option<u32>], raw: &[u8], out: &mut Vec<u8>) {
        let i = u32::from_le_bytes(raw.try_into().expect("an enum is 4 bytes"));
        match map.get(i as usize).copied().flatten() {
            Some(j) => out.extend_from_slice(&j.to_le_bytes()),
            None => out.extend_from_slice(&self.defaults[k]),
        }
    }

    /// A string of another capacity as field `k`: its text, zero-padded,
    /// or the default when the text does not fit.
    fn text(&self, k: usize, raw: &[u8], out: &mut Vec<u8>) {
        let size = self.defaults[k].len();
        let text = og_core::unpack_str(raw).as_bytes();
        if text.len() <= size {
            out.extend_from_slice(text);
            out.resize(out.len() + size - text.len(), 0);
        } else {
            out.extend_from_slice(&self.defaults[k]);
        }
    }

    /// A list of another capacity as field `k`: its count lane and
    /// elements, zero-padded, or the default when it holds more than fit.
    fn list(&self, k: usize, f: usize, raw: &[u8], out: &mut Vec<u8>) {
        let (ty, size) = (self.types[k], self.defaults[k].len());
        let lane = ty.scalar().size();
        match og_core::list_len(self.source_types[f], raw) {
            Some(n) if lane * (n + 1) <= size => {
                out.extend_from_slice(&raw[..lane * (n + 1)]);
                out.resize(out.len() + size - lane * (n + 1), 0);
            }
            _ => out.extend_from_slice(&self.defaults[k]),
        }
    }

    /// One packed value of the snapshot type as this world's type.
    pub(crate) fn convert(&self, value: &[u8], out: &mut Vec<u8>) {
        let Some(fields) = &self.fields else {
            out.extend_from_slice(value);
            return;
        };
        for (k, source) in fields.iter().enumerate() {
            match source {
                Source::Copy(f) => out.extend_from_slice(&value[self.source_ranges[*f].clone()]),
                Source::Enum(f, map) => {
                    self.mapped_enum(k, map, &value[self.source_ranges[*f].clone()], out)
                }
                Source::Text(f) => self.text(k, &value[self.source_ranges[*f].clone()], out),
                Source::List(f) => self.list(k, *f, &value[self.source_ranges[*f].clone()], out),
                Source::Default => out.extend_from_slice(&self.defaults[k]),
            }
        }
    }

    /// Field `k` of this world's type for `rows` rows, from the snapshot
    /// type's columns.
    pub(super) fn column(&self, k: usize, rows: usize, columns: &[&[u8]], out: &mut Vec<u8>) {
        match self.fields.as_ref().map(|f| &f[k]) {
            None => out.extend_from_slice(columns[k]),
            Some(Source::Copy(f)) => out.extend_from_slice(columns[*f]),
            Some(Source::Enum(f, map)) => {
                for raw in columns[*f].as_chunks::<4>().0 {
                    self.mapped_enum(k, map, raw, out);
                }
            }
            Some(Source::Text(f)) => {
                let n = self.source_ranges[*f].len();
                for raw in columns[*f].chunks_exact(n) {
                    self.text(k, raw, out);
                }
            }
            Some(Source::List(f)) => {
                let n = self.source_ranges[*f].len();
                for raw in columns[*f].chunks_exact(n) {
                    self.list(k, *f, raw, out);
                }
            }
            Some(Source::Default) => {
                for _ in 0..rows {
                    out.extend_from_slice(&self.defaults[k]);
                }
            }
        }
    }
}

pub(crate) fn plan(
    registry: &Registry,
    t: &SnapType,
    target: SchemaId,
    report: &mut MigrationReport,
) -> Result<Plan> {
    let info = registry.info(target);
    let mut offset = 0;
    let source_ranges = t
        .sizes
        .iter()
        .map(|&n| {
            offset += n;
            offset - n..offset
        })
        .collect();
    let defaults = info
        .schema
        .fields
        .iter()
        .map(FieldSchema::default_bytes)
        .collect();
    let types = info.schema.fields.iter().map(|f| f.ty).collect();
    let source_types = t.schema.fields.iter().map(|f| f.ty).collect();
    if info.layout_hash == t.hash {
        return Ok(Plan {
            target,
            fields: None,
            source_ranges,
            source_types,
            types,
            defaults,
        });
    }
    let snap = &t.schema;
    report.migrated.push(t.name.clone());
    let mut fields = Vec::with_capacity(info.schema.fields.len());
    for f in &info.schema.fields {
        let at = format!("{}.{}", t.name, f.name);
        let source = match snap.field_index(&f.name) {
            None => {
                report.added.push(at);
                Source::Default
            }
            Some(i)
                if snap.fields[i].ty.is_string()
                    && f.ty.is_string()
                    && snap.fields[i].ty != f.ty =>
            {
                if snap.fields[i].ty.size() > f.ty.size() {
                    report.warnings.push(format!(
                        "{at} changed from {} to {}; a text longer than {} bytes starts empty",
                        snap.fields[i].ty.name(),
                        f.ty.name(),
                        f.ty.size()
                    ));
                }
                Source::Text(i)
            }
            Some(i)
                if snap.fields[i].ty.is_list()
                    && f.ty.is_list()
                    && snap.fields[i].ty.scalar() == f.ty.scalar()
                    && snap.fields[i].ty != f.ty =>
            {
                if snap.fields[i].ty.lanes() > f.ty.lanes() {
                    report.warnings.push(format!(
                        "{at} changed from {} to {}; a list longer than {} starts empty",
                        snap.fields[i].ty.name(),
                        f.ty.name(),
                        f.ty.lanes() - 1
                    ));
                }
                Source::List(i)
            }
            Some(i) if snap.fields[i].ty != f.ty => {
                report.warnings.push(format!(
                    "{at} changed type from {} to {}; it starts at its default",
                    snap.fields[i].ty.name(),
                    f.ty.name()
                ));
                report.removed.push(at.clone());
                report.added.push(at);
                Source::Default
            }
            Some(i) if f.ty == FieldType::Enum && snap.fields[i].variants != f.variants => {
                let map: Vec<Option<u32>> = snap.fields[i]
                    .variants
                    .iter()
                    .map(|v| f.variants.iter().position(|w| w == v).map(|j| j as u32))
                    .collect();
                let gone: Vec<&str> = snap.fields[i]
                    .variants
                    .iter()
                    .zip(&map)
                    .filter(|(_, m)| m.is_none())
                    .map(|(v, _)| v.as_str())
                    .collect();
                if !gone.is_empty() {
                    report.warnings.push(format!(
                        "{at}: variant(s) {} no longer exist; values holding them start at the default",
                        gone.join(", ")
                    ));
                }
                Source::Enum(i, map)
            }
            Some(i) => Source::Copy(i),
        };
        fields.push(source);
    }
    for f in &snap.fields {
        if info.schema.field_index(&f.name).is_none() {
            report.removed.push(format!("{}.{}", t.name, f.name));
        }
    }
    Ok(Plan {
        target,
        fields: Some(fields),
        source_ranges,
        source_types,
        types,
        defaults,
    })
}

pub(super) fn resource_value(
    registry: &Registry,
    id: SchemaId,
    data: &[u8],
) -> Result<ResourceValue> {
    let info = registry.info(id);
    Ok(match &info.rust {
        Some(rust) => ResourceValue::Typed((rust.decode)(&info.layout, data)?),
        None => ResourceValue::Raw(data.to_vec()),
    })
}
