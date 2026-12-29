//! A component's rows as a system read them last, kept for its next tick:
//! a row nobody wrote since is not decoded again, so rows at rest cost a
//! look at their archetype's write stamp ([`ArchetypeView::written`]).
//!
//! What is kept is only what the rows decode to. It is no world state: a
//! restore stamps every column again, and a system that starts from nothing
//! kept reads the same. For systems only (a view taken outside one may be
//! written through unseen).

use crate::host::codec::Layout;
use crate::host::wire::FromPacked;
use og_ecs::{ArchetypeView, Entity, QueryDesc, SystemContext};

/// One row: what it decodes to, and what the system noted beside it.
pub(crate) struct Row<T, N> {
    pub entity: Entity,
    /// Its archetype (`ArchetypeView::archetype_index`), and where in it.
    pub at: (usize, usize),
    pub bytes: Vec<u8>,
    pub value: T,
    /// Another number whenever `bytes` are others.
    pub version: u64,
    /// Kept for as long as the entity has the component.
    pub note: N,
}

/// The rows, in entity order.
pub(crate) struct Kept<T, N = ()> {
    /// Per archetype its index and its columns' stamp; `None`: unknown.
    seen: Option<Vec<(usize, u64)>>,
    pub rows: Vec<Row<T, N>>,
    versions: u64,
}

impl<T, N> Default for Kept<T, N> {
    fn default() -> Self {
        Self {
            seen: None,
            rows: Vec::new(),
            versions: 0,
        }
    }
}

fn reason(e: og_core::Error) -> String {
    e.reason().to_string()
}

fn views<'w>(
    ctx: &SystemContext<'w>,
    layout: &Layout,
    beside: Option<&str>,
) -> Result<Vec<ArchetypeView<'w>>, String> {
    let q = QueryDesc {
        read: (std::iter::once(layout.schema.clone()))
            .chain(beside.map(str::to_string))
            .collect(),
        ..QueryDesc::default()
    };
    Ok(ctx.query_with(&q).map_err(reason)?.collect())
}

impl<T: FromPacked + Default, N: Default> Kept<T, N> {
    /// Reads the component `layout` describes, of the entities that have
    /// `beside` too.
    pub fn read(
        &mut self,
        ctx: &SystemContext<'_>,
        layout: &Layout,
        beside: Option<&str>,
    ) -> Result<(), String> {
        let id = ctx.id_by_name(&layout.schema).map_err(reason)?;
        let views = views(ctx, layout, beside)?;
        let seen: Option<Vec<(usize, u64)>> = (views.iter())
            .map(|a| Some((a.archetype_index(), a.written(id)?)))
            .collect();
        if seen.is_some() && seen == self.seen {
            return Ok(());
        }
        // Unknown until every row is read: a failure keeps nothing.
        self.seen = None;
        let columns = (views.iter())
            .map(|a| a.component_bytes(id))
            .collect::<og_core::Result<Vec<_>>>()
            .map_err(reason)?;
        let mut order: Vec<(Entity, usize, usize)> = Vec::new();
        for (v, a) in views.iter().enumerate() {
            order.extend((a.entities().iter().enumerate()).map(|(row, e)| (*e, v, row)));
        }
        // (Runs in order already: the stable sort finds them.)
        order.sort_by_key(|(e, ..)| e.index());
        let mut old = std::mem::take(&mut self.rows).into_iter().peekable();
        self.rows.reserve(order.len());
        for (entity, v, row) in order {
            let cells = |c: &'_ [u8]| {
                let n = c.len() / views[v].len();
                row * n..(row + 1) * n
            };
            while old.next_if(|o| o.entity.index() < entity.index()).is_some() {}
            let was = old.next_if(|o| o.entity == entity);
            let same = was.as_ref().is_some_and(|o| {
                let mut from = 0;
                columns[v].iter().all(|c| {
                    let cell = &c[cells(c)];
                    from += cell.len();
                    o.bytes[from - cell.len()..from] == *cell
                })
            });
            let at = (views[v].archetype_index(), row);
            self.rows.push(match was {
                Some(o) if same => Row { at, ..o },
                was => {
                    let bytes: Vec<u8> = (columns[v].iter())
                        .flat_map(|c| c[cells(c)].iter().copied())
                        .collect();
                    self.versions += 1;
                    Row {
                        entity,
                        at,
                        value: layout.read(&bytes)?,
                        bytes,
                        version: self.versions,
                        note: was.map_or_else(N::default, |o| o.note),
                    }
                }
            });
        }
        self.seen = seen;
        Ok(())
    }

    /// Writes row `i`, in the world and here.
    pub fn write(
        &mut self,
        ctx: &SystemContext<'_>,
        layout: &Layout,
        i: usize,
        bytes: Vec<u8>,
    ) -> Result<(), String> {
        let id = ctx.id_by_name(&layout.schema).map_err(reason)?;
        let row = &mut self.rows[i];
        ctx.set_bytes(row.entity, id, &bytes).map_err(reason)?;
        self.versions += 1;
        row.version = self.versions;
        row.value = layout.read(&bytes)?;
        row.bytes = bytes;
        Ok(())
    }

    /// After the last [`Self::write`] of a tick: what the system wrote
    /// itself it need not read back.
    pub fn settle(
        &mut self,
        ctx: &SystemContext<'_>,
        layout: &Layout,
        beside: Option<&str>,
    ) -> Result<(), String> {
        let id = ctx.id_by_name(&layout.schema).map_err(reason)?;
        self.seen = (views(ctx, layout, beside)?.iter())
            .map(|a| Some((a.archetype_index(), a.written(id)?)))
            .collect();
        Ok(())
    }

    /// The row of `entity` at or after `from`, for one who asks in entity
    /// order.
    pub fn seek(&self, from: &mut usize, entity: Entity) -> Option<&Row<T, N>> {
        while self.rows.get(*from)?.entity.index() < entity.index() {
            *from += 1;
        }
        self.rows.get(*from).filter(|r| r.entity == entity)
    }
}
