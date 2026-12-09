//! Entity allocation, archetype placement, and component CRUD on [`World`].

use super::{Bundle, Location, PENDING, World, busy, dead, encode_bundle, two_mut};
use crate::entity::Entity;
use crate::reactive::HookEvent;
use crate::registry::SchemaId;
use crate::storage::Archetype;
use og_core::reflect::Reflect;
use og_core::{Error, ErrorKind, Result};

impl World {
    // ---- entities ---------------------------------------------------------

    pub(crate) fn archetype_for(&mut self, types: Vec<SchemaId>) -> u32 {
        if let Some(&id) = self.archetype_by_types.get(&types) {
            return id;
        }
        let id = u32::try_from(self.archetypes.len()).expect("fewer than 2^32 archetypes");
        let stamp = self.write_clock.next();
        for &comp in &types {
            let slot = comp.0 as usize;
            if slot >= self.archetypes_by_component.len() {
                self.archetypes_by_component.resize_with(slot + 1, Vec::new);
            }
            self.archetypes_by_component[slot].push(id as usize);
        }
        self.archetypes
            .push(Archetype::new(types.clone(), &self.registry, stamp));
        self.archetype_by_types.insert(types, id);
        self.track_archetype(id as usize);
        id
    }

    pub(crate) fn location(&self, e: Entity) -> Result<Location> {
        let entities = self.entities.borrow();
        entities.alloc.check(e.0).map_err(|_| dead(e))?;
        let loc = entities.locations[e.index() as usize];
        if loc.archetype == PENDING {
            return Err(Error::new(
                ErrorKind::NotFound,
                format!("entity {e} is spawned by the running system and placed when it ends"),
            ));
        }
        Ok(loc)
    }

    fn set_location(&mut self, e: Entity, archetype: u32, row: usize) {
        self.entities.get_mut().locations[e.index() as usize] = Location {
            archetype,
            row: row as u32,
        };
    }

    /// Sorts and validates spawn components: known types, packed sizes, no
    /// type twice. Done before an id is reserved, so a refused spawn leaves
    /// no trace.
    pub(crate) fn prepare(
        &self,
        mut components: Vec<(SchemaId, Vec<u8>)>,
    ) -> Result<Vec<(SchemaId, Vec<u8>)>> {
        for (id, bytes) in &components {
            self.registry.check(*id)?;
            self.registry.check_value(*id, bytes)?;
        }
        og_core::sort::sort_by_key(&mut components, |(id, _)| *id);
        if let Some(w) = components.windows(2).find(|w| w[0].0 == w[1].0) {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("a bundle holds '{}' twice", self.registry.name(w[0].0)),
            ));
        }
        Ok(components)
    }

    /// Places a live entity with no location into the archetype of
    /// [`Self::prepare`]d components (its tracked components added now).
    pub(crate) fn place(&mut self, e: Entity, components: Vec<(SchemaId, Vec<u8>)>) {
        let types = components.iter().map(|(id, _)| *id).collect();
        let a = self.archetype_for(types);
        let stamp = self.stamp();
        let wstamp = self.write_clock.next();
        let arch = &mut self.archetypes[a as usize];
        for (position, (id, bytes)) in components.iter().enumerate() {
            let layout = &self.registry.info(*id).layout;
            for (k, c) in arch.columns_of(position).enumerate() {
                arch.columns[c]
                    .get_mut()
                    .push(&bytes[layout.range(k)], wstamp);
            }
        }
        arch.entities.push(e);
        for position in 0..components.len() {
            arch.push_ticks(position, None, stamp);
        }
        let row = arch.len() - 1;
        for (id, bytes) in &components {
            self.sync_parent_bytes(e, *id, bytes);
            self.sync_persistent_bytes(e, *id, bytes);
        }
        self.set_location(e, a, row);
        self.structural += 1;
    }

    /// Spawns an entity with a bundle: `()` or a tuple of reflected values.
    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> Result<Entity> {
        let components = encode_bundle(&self.registry, bundle)?;
        self.spawn_bytes(components)
    }

    /// Spawns an entity from packed component bytes (the host form of
    /// [`Self::spawn`]), then runs the add hooks of its components; a hook's
    /// refusal is returned, and the entity stays.
    pub fn spawn_bytes(&mut self, components: Vec<(SchemaId, Vec<u8>)>) -> Result<Entity> {
        let e = self.spawn_quiet(components)?;
        let types = self.components_of(e)?;
        self.fire(HookEvent::Add, e, &types)?;
        Ok(e)
    }

    /// [`Self::spawn_bytes`] without hooks (a restore's spawns).
    pub(crate) fn spawn_quiet(&mut self, components: Vec<(SchemaId, Vec<u8>)>) -> Result<Entity> {
        let components = self.prepare(components)?;
        let e = self.entities.get_mut().reserve();
        self.place(e, components);
        Ok(e)
    }

    /// Removes an entity and all its components, running their remove hooks
    /// first (a hook's refusal is returned, and the entity stays). Its id is
    /// dead from now on.
    pub fn despawn(&mut self, e: Entity) -> Result<()> {
        let types = self.components_of(e)?;
        self.fire(HookEvent::Remove, e, &types)?;
        if !self.is_alive(e) {
            return Ok(()); // a hook despawned it
        }
        self.despawn_quiet(e)
    }

    /// [`Self::despawn`] without hooks.
    pub(crate) fn despawn_quiet(&mut self, e: Entity) -> Result<()> {
        let loc = self.location(e)?;
        let types = self.archetypes[loc.archetype as usize].types.clone();
        self.log_removed(e, &types);
        let wstamp = self.write_clock.next();
        if let Some(moved) =
            self.archetypes[loc.archetype as usize].swap_remove(loc.row as usize, wstamp)
        {
            self.set_location(moved, loc.archetype, loc.row as usize);
        }
        self.hierarchy.borrow_mut().remove_entity(e);
        self.persistent_index.borrow_mut().clear_entity(e);
        self.tags.clear_entity(e);
        let entities = self.entities.get_mut();
        entities.alloc.free(e.0)?;
        entities.locations[e.index() as usize] = Location {
            archetype: PENDING,
            row: 0,
        };
        if let Some(name) = self.names.remove(&e) {
            self.by_name.remove(&name);
        }
        self.structural += 1;
        self.despawns += 1;
        Ok(())
    }

    pub fn is_alive(&self, e: Entity) -> bool {
        self.entities.borrow().alloc.is_alive(e.0)
    }

    pub fn entity_count(&self) -> usize {
        self.entities.borrow().alloc.len()
    }

    /// Every live entity, in slot order.
    pub fn entities(&self) -> Vec<Entity> {
        let entities = self.entities.borrow();
        (0..entities.alloc.slot_count() as u32)
            .filter_map(|i| entities.alloc.live_at(i).map(Entity))
            .collect()
    }

    pub fn archetype_count(&self) -> usize {
        self.archetypes.len()
    }

    /// The component types an entity has, in id order.
    pub fn components_of(&self, e: Entity) -> Result<Vec<SchemaId>> {
        let loc = self.location(e)?;
        Ok(self.archetypes[loc.archetype as usize].types.clone())
    }

    /// Adds component `T` to `e`, or overwrites it if present.
    pub fn insert<T: Reflect>(&mut self, e: Entity, value: T) -> Result<()> {
        let id = self.id::<T>()?;
        let bytes = self.registry.encode(id, &value)?;
        self.insert_bytes(e, id, &bytes)
    }

    /// Adds (or overwrites) component `id` from packed bytes. An add runs
    /// the component's add hooks; a hook's refusal is returned, and the
    /// component stays.
    pub fn insert_bytes(&mut self, e: Entity, id: SchemaId, bytes: &[u8]) -> Result<()> {
        if self.insert_quiet(e, id, bytes)? {
            self.fire(HookEvent::Add, e, &[id])?;
        }
        Ok(())
    }

    /// [`Self::insert_bytes`] without hooks: whether it added the component
    /// (rather than overwriting it).
    pub(crate) fn insert_quiet(&mut self, e: Entity, id: SchemaId, bytes: &[u8]) -> Result<bool> {
        self.registry.check(id)?;
        self.registry.check_value(id, bytes)?;
        let loc = self.location(e)?;
        let src = loc.archetype as usize;
        let row = loc.row as usize;
        let layout = &self.registry.info(id).layout;
        let stamp = self.stamp();
        let wstamp = self.write_clock.next();
        if let Some(position) = self.archetypes[src].position(id) {
            let arch = &mut self.archetypes[src];
            for (k, c) in arch.columns_of(position).enumerate() {
                arch.columns[c]
                    .get_mut()
                    .set_row(row, &bytes[layout.range(k)], wstamp);
            }
            arch.diff_row(position, row, stamp);
            self.sync_parent_bytes(e, id, bytes);
            self.sync_persistent_bytes(e, id, bytes);
            return Ok(false);
        }
        let dst = if let Some(cached) = self.archetypes[src].edges.get_add(id) {
            cached as usize
        } else {
            let mut types = self.archetypes[src].types.clone();
            let at = types.binary_search(&id).unwrap_err();
            types.insert(at, id);
            let target = self.archetype_for(types);
            self.archetypes[src].edges.set_add(id, target);
            self.archetypes[target as usize]
                .edges
                .set_remove(id, src as u32);
            target as usize
        };
        let layout = &self.registry.info(id).layout;
        let (s, d) = two_mut(&mut self.archetypes, src, dst);
        let mut carried = Vec::with_capacity(d.types.len());
        for (position, &ty) in d.types.iter().enumerate() {
            let dst_cols = d.columns_of(position);
            match s.position(ty) {
                Some(sp) => {
                    for (sc, dc) in s.columns_of(sp).zip(dst_cols) {
                        d.columns[dc]
                            .get_mut()
                            .push(s.columns[sc].get_mut().row(row), wstamp);
                    }
                    carried.push(s.take_row_ticks(sp, row));
                }
                None => {
                    for (k, dc) in dst_cols.enumerate() {
                        d.columns[dc]
                            .get_mut()
                            .push(&bytes[layout.range(k)], wstamp);
                    }
                    carried.push(None);
                }
            }
        }
        d.entities.push(e);
        for (position, from) in carried.into_iter().enumerate() {
            d.push_ticks(position, from, stamp);
        }
        let new_row = d.len() - 1;
        let moved = s.swap_remove(row, wstamp);
        if let Some(moved) = moved {
            self.set_location(moved, src as u32, row);
        }
        self.sync_parent_bytes(e, id, bytes);
        self.sync_persistent_bytes(e, id, bytes);
        self.set_location(e, dst as u32, new_row);
        self.structural += 1;
        Ok(true)
    }

    /// Removes component `T` from `e`. Refused if `e` does not have it.
    pub fn remove<T: Reflect>(&mut self, e: Entity) -> Result<()> {
        let id = self.id::<T>()?;
        self.remove_id(e, id)
    }

    /// Removes component `id` from `e`, running its remove hooks first (a
    /// hook's refusal is returned, and the component stays).
    pub fn remove_id(&mut self, e: Entity, id: SchemaId) -> Result<()> {
        self.registry.check(id)?;
        let loc = self.location(e)?;
        if self.archetypes[loc.archetype as usize].has(id) {
            self.fire(HookEvent::Remove, e, &[id])?;
            if !self.is_alive(e) || !self.archetypes[self.location(e)?.archetype as usize].has(id) {
                return Ok(()); // a hook took it away
            }
        }
        self.remove_quiet(e, id)
    }

    /// [`Self::remove_id`] without hooks.
    pub(crate) fn remove_quiet(&mut self, e: Entity, id: SchemaId) -> Result<()> {
        self.registry.check(id)?;
        let loc = self.location(e)?;
        let src = loc.archetype as usize;
        let row = loc.row as usize;
        if !self.archetypes[src].has(id) {
            return Err(Error::new(
                ErrorKind::NotFound,
                format!("entity {e} has no '{}'", self.registry.name(id)),
            ));
        }
        self.log_removed(e, &[id]);
        let dst = if let Some(cached) = self.archetypes[src].edges.get_remove(id) {
            cached as usize
        } else {
            let mut types = self.archetypes[src].types.clone();
            let at = types.binary_search(&id).expect("checked present");
            types.remove(at);
            let target = self.archetype_for(types);
            self.archetypes[src].edges.set_remove(id, target);
            self.archetypes[target as usize]
                .edges
                .set_add(id, src as u32);
            target as usize
        };
        let stamp = self.stamp();
        let wstamp = self.write_clock.next();
        let (s, d) = two_mut(&mut self.archetypes, src, dst);
        let mut carried = Vec::with_capacity(d.types.len());
        for (position, &ty) in d.types.iter().enumerate() {
            let sp = s.position(ty).expect("subset of the source archetype");
            for (sc, dc) in s.columns_of(sp).zip(d.columns_of(position)) {
                d.columns[dc]
                    .get_mut()
                    .push(s.columns[sc].get_mut().row(row), wstamp);
            }
            carried.push(s.take_row_ticks(sp, row));
        }
        d.entities.push(e);
        for (position, from) in carried.into_iter().enumerate() {
            d.push_ticks(position, from, stamp);
        }
        let new_row = d.len() - 1;
        if let Some(moved) = s.swap_remove(row, wstamp) {
            self.set_location(moved, src as u32, row);
        }
        if self.parent_id == Some(id) {
            self.hierarchy.borrow_mut().clear_parent(e);
        }
        if self.persistent_id == Some(id) {
            self.persistent_index.borrow_mut().clear_entity(e);
        }
        self.set_location(e, dst as u32, new_row);
        self.structural += 1;
        self.despawns += 1;
        Ok(())
    }

    /// Whether `e` has component `T`.
    pub fn has<T: Reflect>(&self, e: Entity) -> Result<bool> {
        let id = self.id::<T>()?;
        let loc = self.location(e)?;
        Ok(self.archetypes[loc.archetype as usize].has(id))
    }

    /// A copy of component `T` of `e`.
    pub fn get<T: Reflect>(&self, e: Entity) -> Result<T> {
        let id = self.id::<T>()?;
        let bytes = self.get_bytes(e, id)?;
        self.registry.decode(id, &bytes)
    }

    /// Reads component `T` of `e` if present, returning `Ok(None)` without
    /// formatting an error string when `e` is dead or lacks `T`.
    pub fn try_get<T: Reflect>(&self, e: Entity) -> Result<Option<T>> {
        let id = self.id::<T>()?;
        let Ok(loc) = self.location(e) else {
            return Ok(None);
        };
        let arch = &self.archetypes[loc.archetype as usize];
        let Some(position) = arch.position(id) else {
            return Ok(None);
        };
        let mut buf = [0u8; 256];
        let size = self.registry.info(id).layout.size();
        if size <= buf.len() {
            let mut offset = 0;
            for c in arch.columns_of(position) {
                let col = arch.columns[c]
                    .try_borrow()
                    .map_err(|_| busy(self.registry.name(id)))?;
                let row_bytes = col.row(loc.row as usize);
                buf[offset..offset + row_bytes.len()].copy_from_slice(row_bytes);
                offset += row_bytes.len();
            }
            self.registry.decode(id, &buf[..offset]).map(Some)
        } else {
            let mut out = Vec::with_capacity(size);
            if !arch.read_packed(position, loc.row as usize, &mut out) {
                return Err(busy(self.registry.name(id)));
            }
            self.registry.decode(id, &out).map(Some)
        }
    }

    /// Packed bytes of component `id` of `e`, written into a caller-owned buffer.
    pub fn get_bytes_into(&self, e: Entity, id: SchemaId, out: &mut Vec<u8>) -> Result<()> {
        self.registry.check(id)?;
        let loc = self.location(e)?;
        let arch = &self.archetypes[loc.archetype as usize];
        let position = arch.position(id).ok_or_else(|| {
            Error::new(
                ErrorKind::NotFound,
                format!("entity {e} has no '{}'", self.registry.name(id)),
            )
        })?;
        out.clear();
        if !arch.read_packed(position, loc.row as usize, out) {
            return Err(busy(self.registry.name(id)));
        }
        Ok(())
    }

    /// Packed bytes of component `id` of `e`.
    pub fn get_bytes(&self, e: Entity, id: SchemaId) -> Result<Vec<u8>> {
        self.registry.check(id)?;
        let loc = self.location(e)?;
        let arch = &self.archetypes[loc.archetype as usize];
        let position = arch.position(id).ok_or_else(|| {
            Error::new(
                ErrorKind::NotFound,
                format!("entity {e} has no '{}'", self.registry.name(id)),
            )
        })?;
        let mut out = Vec::with_capacity(self.registry.info(id).layout.size());
        if !arch.read_packed(position, loc.row as usize, &mut out) {
            return Err(busy(self.registry.name(id)));
        }
        Ok(out)
    }

    /// Overwrites a component the entity already has, without a structural
    /// change (usable while columns of other components are borrowed).
    pub fn set_bytes(&self, e: Entity, id: SchemaId, bytes: &[u8]) -> Result<()> {
        self.set_in_place(e, id, bytes)
    }

    /// Overwrites a component the entity already has, without a structural
    /// change (usable while columns of other components are borrowed).
    pub(crate) fn set_in_place(&self, e: Entity, id: SchemaId, bytes: &[u8]) -> Result<()> {
        self.registry.check(id)?;
        self.registry.check_value(id, bytes)?;
        let loc = self.location(e)?;
        let arch = &self.archetypes[loc.archetype as usize];
        let position = arch.position(id).ok_or_else(|| {
            Error::new(
                ErrorKind::NotFound,
                format!("entity {e} has no '{}'", self.registry.name(id)),
            )
        })?;
        let layout = &self.registry.info(id).layout;
        let wstamp = self.write_clock.next();
        for (k, c) in arch.columns_of(position).enumerate() {
            let mut col = arch.columns[c]
                .try_borrow_mut()
                .map_err(|_| busy(self.registry.name(id)))?;
            col.set_row(loc.row as usize, &bytes[layout.range(k)], wstamp);
        }
        self.sync_parent_bytes(e, id, bytes);
        Ok(())
    }
}
