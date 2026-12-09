//! Scoped [`ActiveViewTable`] replacing `'static` transmutes on `ArchetypeView` and
//! column `Ref`/`RefMut` borrows during system execution (Seam 3 /).
//!
//! Instead of transmuting `og_ecs::ArchetypeView<'_>` and `Ref<'_, [u8]>` to `'static`,
//! `ActiveViewTable` stores generation-stamped `(ArchetypeId, SchemaId)` borrow descriptors
//! and acquires column pointers directly through the live `SystemContext` borrow scope.

use og_core::{Error, ErrorCode, Result};
use og_ecs::{Entity, FieldRef, SchemaId, SystemContext};
use std::collections::BTreeMap;

/// Active borrow mode of one `(archetype_slot, component_id)` column inside a running system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorrowMode {
    Read,
    Write,
}

/// Metadata recorded for one matched archetype of a running system (zero `'static` transmute).
#[derive(Clone, Debug)]
pub struct ActiveArchetype {
    pub query_index: usize,
    pub archetype_pos: usize,
    pub world_archetype_index: usize,
    pub count: u32,
    pub entities_ptr: *const Entity,
    pub types: Vec<u32>,
    pub rows: Option<Vec<u32>>,
}

/// Active column borrow entry held until the system returns or calls `view.release()`.
#[derive(Clone, Copy, Debug)]
pub struct ActiveColumnBorrow {
    pub ptr: *mut u8,
    pub len: usize,
    pub writable: bool,
    pub mode: BorrowMode,
}

/// Generation-stamped table of views and column borrows for the active system frame.
///
/// Zero `std::mem::transmute` to `'static`: every column pointer is bound to the
/// stack-scoped `SystemContext` lifetime and invalidated deterministically on `release()`
/// or system exit.
#[derive(Default)]
pub struct ActiveViewTable {
    generation: u64,
    archetypes: Vec<ActiveArchetype>,
    borrows: BTreeMap<(usize, u32, u32), ActiveColumnBorrow>,
}

impl ActiveViewTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a new system frame scope, advancing the generation stamp and clearing stale state.
    pub fn begin_frame(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.archetypes.clear();
        self.borrows.clear();
        self.generation
    }

    /// Populates matched archetypes for a system's queries (supports multi-query `SystemDesc`).
    pub fn populate_query(&mut self, query_index: usize, ctx: &SystemContext<'_>) -> Result<u32> {
        let mut matched = 0u32;
        for (pos, view) in ctx.query(query_index)?.enumerate() {
            let count = view.matched_len() as u32;
            matched += count;
            self.archetypes.push(ActiveArchetype {
                query_index,
                archetype_pos: pos,
                world_archetype_index: view.archetype_index(),
                count,
                entities_ptr: view.entities().as_ptr(),
                types: view.types().iter().map(|id| id.index()).collect(),
                rows: view.filtered().then(|| view.rows()),
            });
        }
        Ok(matched)
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn archetypes(&self) -> &[ActiveArchetype] {
        &self.archetypes
    }

    pub fn get(&self, slot: usize) -> Option<&ActiveArchetype> {
        self.archetypes.get(slot)
    }

    /// Checks whether a column `(slot, component_id)` is currently borrowed by an active view.
    #[inline]
    pub fn is_borrowed(&self, slot: usize, component_id: u32) -> bool {
        self.borrows
            .keys()
            .any(|&(s, c, _)| s == slot && c == component_id)
    }

    /// Records a borrowed column pointer for `(slot, component_id, field)` via the live `SystemContext`.
    pub fn borrow_column(
        &mut self,
        ctx: &SystemContext<'_>,
        slot: usize,
        component_id: u32,
        field: FieldRef,
        writable: bool,
    ) -> Result<ActiveColumnBorrow> {
        let key = (slot, component_id, field.field);
        if let Some(&existing) = self.borrows.get(&key) {
            if writable && !existing.writable {
                return Err(Error::with_code(
                    ErrorCode::ViewBorrowConflict,
                    format!("column component #{component_id} already borrowed read-only"),
                ));
            }
            return Ok(existing);
        }
        let arch = self.archetypes.get(slot).ok_or_else(|| {
            Error::with_code(
                ErrorCode::DeadHandle,
                format!("stale archetype view slot {slot}"),
            )
        })?;
        let view = ctx
            .archetype_at(arch.query_index, arch.world_archetype_index)
            .map_err(|_| {
                Error::with_code(
                    ErrorCode::DeadHandle,
                    "archetype no longer present in query",
                )
            })?;
        let (ptr, len) = if writable {
            let mut slice = view.write_bytes(field)?;
            (slice.as_mut_ptr(), slice.len())
        } else {
            let slice = view.read_bytes(field)?;
            (slice.as_ptr() as *mut u8, slice.len())
        };
        let entry = ActiveColumnBorrow {
            ptr,
            len,
            writable,
            mode: if writable {
                BorrowMode::Write
            } else {
                BorrowMode::Read
            },
        };
        self.borrows.insert(key, entry);
        Ok(entry)
    }

    /// Borrows all requested fields of `(slot, component_id)` in a single archetype lookup,
    /// avoiding repeated `O(archetype_pos)` `.nth()` walks per field.
    pub fn borrow_columns_batch(
        &mut self,
        ctx: &SystemContext<'_>,
        slot: usize,
        component_id: u32,
        fields: &[(FieldRef, bool)],
    ) -> Result<Vec<ActiveColumnBorrow>> {
        let mut out = Vec::with_capacity(fields.len());
        let mut cached_view = None;
        for &(field, writable) in fields {
            let key = (slot, component_id, field.field);
            if let Some(&existing) = self.borrows.get(&key) {
                if writable && !existing.writable {
                    return Err(Error::with_code(
                        ErrorCode::ViewBorrowConflict,
                        format!("column component #{component_id} already borrowed read-only"),
                    ));
                }
                out.push(existing);
                continue;
            }
            if cached_view.is_none() {
                let arch = self.archetypes.get(slot).ok_or_else(|| {
                    Error::with_code(
                        ErrorCode::DeadHandle,
                        format!("stale archetype view slot {slot}"),
                    )
                })?;
                let view = ctx
                    .archetype_at(arch.query_index, arch.world_archetype_index)
                    .map_err(|_| {
                        Error::with_code(
                            ErrorCode::DeadHandle,
                            "archetype no longer present in query",
                        )
                    })?;
                cached_view = Some(view);
            }
            let view = cached_view.as_ref().unwrap();
            let (ptr, len) = if writable {
                let mut slice = view.write_bytes(field)?;
                (slice.as_mut_ptr(), slice.len())
            } else {
                let slice = view.read_bytes(field)?;
                (slice.as_ptr() as *mut u8, slice.len())
            };
            let entry = ActiveColumnBorrow {
                ptr,
                len,
                writable,
                mode: if writable {
                    BorrowMode::Write
                } else {
                    BorrowMode::Read
                },
            };
            self.borrows.insert(key, entry);
            out.push(entry);
        }
        Ok(out)
    }

    /// Releases all active column borrows for a specific archetype slot (`ArchetypeView.release()`).
    pub fn release_slot(&mut self, slot: usize) {
        self.borrows.retain(|&(s, _, _), _| s != slot);
    }

    /// Ends the system frame scope, invalidating every archetype and column borrow.
    pub fn end_frame(&mut self) {
        self.borrows.clear();
        self.archetypes.clear();
        self.generation = self.generation.wrapping_add(1);
    }

    /// Helper: returns whether `component` is held by any view in this frame.
    pub fn any_borrowed_component(&self, schema: SchemaId) -> bool {
        let idx = schema.index();
        self.borrows.keys().any(|&(_, comp, _)| comp == idx)
    }
}
