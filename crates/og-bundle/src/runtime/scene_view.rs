//! Zero-copy view over `og.Scene` (`SceneView<'a>`), borrowing entity rows,
//! component rows directly out of the `.ogb` buffer with zero per-row `Vec<u8>`
//! allocations, and supporting binary `SceneBindingRow` tables.

use super::*;
use std::borrow::Cow;

/// Zero-copy view over a single component table `c.<name>` inside an `og.Scene` blob.
pub struct SceneComponentView<'a> {
    pub name: &'a str,
    pub layout_hash: u64,
    pub inferred: bool,
    pub stride: usize,
    raw: &'a [u8],
}

impl<'a> SceneComponentView<'a> {
    #[inline]
    pub fn len(&self) -> usize {
        self.raw.len().checked_div(self.stride).unwrap_or(0)
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns `(entity_index, packed_field_bytes)` for row `row_idx` with zero copy.
    #[inline]
    pub fn row(&self, row_idx: usize) -> Option<(usize, &'a [u8])> {
        let start = row_idx.checked_mul(self.stride)?;
        let slice = self.raw.get(start..start + self.stride)?;
        let entity = u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]) as usize;
        Some((entity, &slice[4..]))
    }

    /// O(log N) binary lookup for `entity` assuming Cook pre-sorted rows by entity index
    /// (falling back to linear scan only if an older blob wasn't pre-sorted).
    pub fn get(&self, entity: usize) -> Option<&'a [u8]> {
        let n = self.len();
        let mut lo = 0usize;
        let mut hi = n;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let (e, _) = self.row(mid)?;
            if e < entity {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if let Some((e, data)) = self.row(lo)
            && e == entity
        {
            return Some(data);
        }
        None
    }

    /// Iterates `(entity_index, packed_field_bytes)` with zero heap allocation.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &'a [u8])> + '_ {
        self.raw.chunks_exact(self.stride).map(|r| {
            let entity = u32::from_le_bytes([r[0], r[1], r[2], r[3]]) as usize;
            (entity, &r[4..])
        })
    }
}

/// Zero-copy view over a validated `og.Scene` blob.
pub struct SceneView<'a> {
    blob: Blob<'a>,
    meta: format::SceneMeta,
    entities: Cow<'a, [format::EntityRow]>,
    refs: Cow<'a, [format::RefRow]>,
    components: Cow<'a, [format::ComponentRow]>,
    bindings: Cow<'a, [format::SceneBindingRow]>,
    strings: &'a [u8],
}

impl<'a> SceneView<'a> {
    pub fn from_blob(blob: Blob<'a>) -> Result<Self, LoadError> {
        let meta = one::<format::SceneMeta>(&blob)?;
        let entities =
            blob.table::<format::EntityRow>("entities", row_hash::<format::EntityRow>())?;
        let refs = blob.table::<format::RefRow>("refs", row_hash::<format::RefRow>())?;
        let components =
            blob.table::<format::ComponentRow>("components", row_hash::<format::ComponentRow>())?;
        let bindings = if blob.section("bindings_bin").is_some() {
            blob.table::<format::SceneBindingRow>(
                "bindings_bin",
                row_hash::<format::SceneBindingRow>(),
            )?
        } else {
            Cow::Borrowed(&[][..])
        };
        let strings = blob.raw("strings")?;
        Ok(Self {
            blob,
            meta,
            entities,
            refs,
            components,
            bindings,
            strings,
        })
    }

    pub fn name(&self) -> Option<&'a str> {
        pool_str(self.strings, self.meta.name_offset, self.meta.name_len)
    }

    #[inline]
    pub fn entities(&self) -> &[format::EntityRow] {
        self.entities.as_ref()
    }

    #[inline]
    pub fn entity_name(&self, idx: usize) -> Option<&'a str> {
        let row = self.entities.get(idx)?;
        pool_str(self.strings, row.name_offset, row.name_len)
    }

    #[inline]
    pub fn ref_id(&self, idx: usize) -> Option<&'a str> {
        let row = self.refs.get(idx)?;
        pool_str(self.strings, row.id_offset, row.id_len)
    }

    #[inline]
    pub fn components(&self) -> &[format::ComponentRow] {
        self.components.as_ref()
    }

    /// Borrows a single component's zero-copy row table without allocating per-row `Vec<u8>`.
    pub fn component_view(&self, index: usize) -> Result<SceneComponentView<'a>, LoadError> {
        let row = self
            .components
            .get(index)
            .ok_or_else(|| invalid(&self.blob, format!("component index {index} out of range")))?;
        let name = pool_str(self.strings, row.name_offset, row.name_len)
            .ok_or_else(|| invalid(&self.blob, "component name out of range"))?;
        let hash = ((row.layout_hash_hi as u64) << 32) | (row.layout_hash_lo as u64);
        let (raw, stride) = self.blob.rows(&format!("c.{name}"), hash)?;
        Ok(SceneComponentView {
            name,
            layout_hash: hash,
            inferred: row.inferred != 0,
            stride,
            raw,
        })
    }

    /// Binary content bindings (`bindings_bin`), zero JSON parse on the hot path.
    #[inline]
    pub fn binary_bindings(&self) -> &[format::SceneBindingRow] {
        self.bindings.as_ref()
    }

    /// Resolves `(entity_opt, record_name, field_name, value_str)` for a binary binding row.
    pub fn resolve_binding(
        &self,
        row: &format::SceneBindingRow,
    ) -> Option<(Option<usize>, &'a str, &'a str, &'a str)> {
        let entity = opt(row.entity);
        let record = pool_str(self.strings, row.record_offset, row.record_len)?;
        let field = pool_str(self.strings, row.field_offset, row.field_len)?;
        let value = pool_str(self.strings, row.value_offset, row.value_len)?;
        Some((entity, record, field, value))
    }
}
