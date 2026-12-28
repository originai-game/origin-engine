//! World resources, time scaling, event queues, and state blocks.

use super::{
    MAX_NAME, ResourceCell, ResourceValue, World, busy, no_resource, resource_to_bytes, typed_ref,
};
use crate::entity::Entity;
use crate::registry::SchemaId;
use crate::state::{Block, StateBlock};
use og_core::reflect::Reflect;
use og_core::{Error, ErrorKind, Result, Time, TimeScale};
use std::cell::Ref;

impl World {
    // ---- resources --------------------------------------------------------

    /// Inserts or replaces resource `T`. `T` must be registered.
    pub fn insert_resource<T: Reflect>(&mut self, value: T) -> Result<()> {
        let id = self.id::<T>()?;
        let bytes = self.registry.encode(id, &value)?; // a layout mismatch is refused here, once
        self.registry.check_value(id, &bytes)?;
        self.resources[id.0 as usize] = Some(ResourceCell::new(
            ResourceValue::Typed(Box::new(value)),
            self.write_clock.next(),
        ));
        self.registry.types[id.0 as usize].undone = false;
        Ok(())
    }

    /// Inserts or replaces resource `id` from packed bytes.
    pub fn insert_resource_bytes(&mut self, id: SchemaId, bytes: &[u8]) -> Result<()> {
        self.registry.check(id)?;
        self.registry.check_value(id, bytes)?;
        let info = self.registry.info(id);
        let value = match &info.rust {
            Some(rust) => ResourceValue::Typed((rust.decode)(&info.layout, bytes)?),
            None => ResourceValue::Raw(bytes.to_vec()),
        };
        self.resources[id.0 as usize] = Some(ResourceCell::new(value, self.write_clock.next()));
        self.registry.types[id.0 as usize].undone = false;
        Ok(())
    }

    pub fn remove_resource<T: Reflect>(&mut self) -> Result<()> {
        let id = self.id::<T>()?;
        if id == self.time_id {
            return Err(Error::new(
                ErrorKind::Invalid,
                "Time belongs to the world and cannot be removed",
            ));
        }
        match self.resources[id.0 as usize].take() {
            Some(_) => Ok(()),
            None => Err(no_resource(T::NAME)),
        }
    }

    /// Removes resource `id` (the byte form of [`Self::remove_resource`]).
    /// Refused for `Time` and for a resource that is not present.
    pub fn remove_resource_id(&mut self, id: SchemaId) -> Result<()> {
        self.registry.check(id)?;
        if id == self.time_id {
            return Err(Error::new(
                ErrorKind::Invalid,
                "Time belongs to the world and cannot be removed",
            ));
        }
        match self.resources[id.0 as usize].take() {
            Some(_) => Ok(()),
            None => Err(no_resource(self.registry.name(id))),
        }
    }

    /// Whether resource `id` is present.
    pub fn has_resource_id(&self, id: SchemaId) -> bool {
        self.resources
            .get(id.0 as usize)
            .is_some_and(|r| r.is_some())
    }

    pub fn has_resource<T: Reflect>(&self) -> bool {
        self.id::<T>()
            .is_ok_and(|id| self.resources[id.0 as usize].is_some())
    }

    pub(crate) fn resource_cell(&self, id: SchemaId) -> Result<&ResourceCell> {
        self.resources[id.0 as usize]
            .as_ref()
            .ok_or_else(|| no_resource(self.registry.name(id)))
    }

    /// Shared access to resource `T`.
    pub fn resource<T: Reflect>(&self) -> Result<Ref<'_, T>> {
        let id = self.id::<T>()?;
        typed_ref(self.resource_cell(id)?, T::NAME)
    }

    /// Exclusive access to resource `T`.
    pub fn resource_mut<T: Reflect>(&mut self) -> Result<&mut T> {
        let id = self.id::<T>()?;
        let stamp = self.write_clock.next();
        match self.resources[id.0 as usize]
            .as_mut()
            .map(|c| c.get_mut(stamp))
        {
            Some(ResourceValue::Typed(value)) => value
                .downcast_mut::<T>()
                .ok_or_else(|| no_resource(T::NAME)),
            _ => Err(no_resource(T::NAME)),
        }
    }

    /// The write clock at resource `id`'s last mutable access (a set, a
    /// system's write, an insert), `None` when it is not present: a reader
    /// that remembers [`Self::write_clock`] reads it again only once it is
    /// later. Not world state.
    pub fn resource_written(&self, id: SchemaId) -> Option<u64> {
        self.resources
            .get(id.0 as usize)?
            .as_ref()
            .map(ResourceCell::written)
    }

    /// Packed bytes of resource `id`.
    pub fn resource_bytes(&self, id: SchemaId) -> Result<Vec<u8>> {
        self.registry.check(id)?;
        let cell = self.resource_cell(id)?;
        let value = cell
            .try_borrow()
            .map_err(|_| busy(self.registry.name(id)))?;
        resource_to_bytes(&self.registry, id, &value)
    }

    /// The current tick's clock.
    pub fn time(&self) -> Time {
        *self
            .resource::<Time>()
            .expect("Time is a resource of every world")
    }

    /// Slow motion and hit stop (the default when a restored snapshot had none).
    pub fn time_scale(&self) -> TimeScale {
        self.resource::<TimeScale>().map(|s| *s).unwrap_or_default()
    }

    /// The time groups' scales (og.TimeGroups) once a game uses them.
    pub fn time_groups(&self) -> Option<og_core::TimeGroups> {
        self.resource::<og_core::TimeGroups>().ok().map(|g| *g)
    }

    /// The pace of `e`'s time group under `groups` ([`og_core::TimeGroups::pace`]):
    /// 1 for an entity in none (no og.TimeGroup, or the type not registered).
    pub fn group_pace(&self, groups: &og_core::TimeGroups, e: Entity) -> f32 {
        self.get::<og_core::TimeGroup>(e)
            .map_or(1.0, |t| groups.pace(t.group))
    }

    /// How fast the particles and composed effects of `e` play: the global
    /// scale times its group's. Hit stops and slow-motion elements hold them
    /// only when `held` (og.Vfx.pauseOnHitStop).
    pub fn effect_pace(
        &self,
        time: &TimeScale,
        groups: Option<&og_core::TimeGroups>,
        e: Entity,
        held: bool,
    ) -> f32 {
        let group = groups.and_then(|g| Some((g, self.get::<og_core::TimeGroup>(e).ok()?.group)));
        let (global, own) = if held {
            let global = if time.hit_stop > 0 {
                0.0
            } else {
                time.scale * time.pace
            };
            (global, group.map_or(1.0, |(g, i)| g.pace(i)))
        } else {
            (time.scale, group.map_or(1.0, |(g, i)| g.scale(i)))
        };
        global.max(0.0) * own
    }

    /// Sets a time group's scale, refused before og.TimeGroups is
    /// registered, for a group past 15 or a scale outside 0..10.
    pub fn set_group_scale(&mut self, group: u32, scale: f32) -> Result<()> {
        self.resource_mut::<og_core::TimeGroups>()?
            .set(group, scale)
    }

    /// Starts or extends one time group's hit stop
    /// ([`og_core::TimeGroups::stop`]), refused before og.TimeGroups is
    /// registered.
    pub fn group_hit_stop(&mut self, group: u32, ticks: u32) -> Result<()> {
        self.resource_mut::<og_core::TimeGroups>()?
            .stop(group, ticks)
    }

    /// The scaled length of the current tick ([`TimeScale::dt`]).
    pub fn scaled_dt(&self) -> f32 {
        self.time_scale().dt(&self.time())
    }

    /// Sets the global time scale (0 to [`og_core::time::MAX_TIME_SCALE`]).
    pub fn set_time_scale(&mut self, scale: f32) -> Result<()> {
        let mut s = self.time_scale();
        s.scale = check_scale(scale)?;
        self.insert_resource(s)
    }

    /// Starts (or extends) a hit stop of `ticks` ticks: it never shortens one in progress.
    pub fn hit_stop(&mut self, ticks: u32) -> Result<()> {
        let mut s = self.time_scale();
        s.hit_stop = s.hit_stop.max(ticks);
        self.insert_resource(s)
    }

    // ---- events -----------------------------------------------------------

    /// Sends event `T`; systems read it during the next [`Self::step`].
    pub fn send<T: Reflect>(&mut self, event: T) -> Result<()> {
        let id = self.id::<T>()?;
        let bytes = self.registry.encode(id, &event)?;
        self.registry.check_value(id, &bytes)?;
        self.events[id.0 as usize].get_mut().pending.push(&bytes);
        Ok(())
    }

    /// Sends event `id` from packed bytes.
    /// Marks event `id` as one the input path delivers (og-input's sink
    /// calls it for every intent): its queue is the player's input, which a
    /// restart check leaves out as it does og.KeyDown's.
    pub fn note_input_event(&self, id: SchemaId) {
        self.input_events.borrow_mut().insert(id);
    }

    /// The names of the event types [`World::note_input_event`] marked.
    pub fn input_events(&self) -> Vec<String> {
        let ids = self.input_events.borrow();
        ids.iter()
            .map(|id| self.registry.name(*id).to_owned())
            .collect()
    }

    pub fn send_bytes(&mut self, id: SchemaId, bytes: &[u8]) -> Result<()> {
        self.registry.check(id)?;
        self.registry.check_value(id, bytes)?;
        self.events[id.0 as usize].get_mut().pending.push(bytes);
        Ok(())
    }

    /// Events of type `T` sent since the start of the last step (by systems
    /// during it, or by the host since); they are delivered at the next step.
    pub fn pending_events<T: Reflect>(&self) -> Result<Vec<T>> {
        let id = self.id::<T>()?;
        let queue = self.events[id.0 as usize].borrow();
        queue
            .pending
            .iter()
            .map(|b| self.registry.decode(id, b))
            .collect()
    }

    /// Whether event `id` has at least one pending event queued for next tick (zero-alloc).
    #[inline]
    pub fn has_pending_events(&self, id: SchemaId) -> bool {
        self.events
            .get(id.0 as usize)
            .is_some_and(|q| !q.borrow().pending.is_empty())
    }

    /// Packed bytes of the events of `id` sent since the start of the last
    /// step (the byte form of [`Self::pending_events`]).
    pub fn pending_events_bytes(&self, id: SchemaId) -> Result<Vec<Vec<u8>>> {
        self.registry.check(id)?;
        Ok(self.events[id.0 as usize].borrow().pending.to_vecs())
    }

    // ---- names --------------------------------------------------------------

    // ---- state blocks -------------------------------------------------------

    /// The form of state block `name`'s saved `bytes` (another world's
    /// snapshot's too: [`StateBlock::form`]), og.ecs's own included; `None`
    /// when this world has no such block.
    pub fn block_form(
        &self,
        name: &str,
        bytes: &[u8],
    ) -> Option<Result<og_core::block_form::BlockForm>> {
        if name == crate::reactive::BLOCK {
            return Some(self.reactive_form(bytes));
        }
        let b = self.blocks.iter().find(|b| b.name == name)?;
        Some(b.block.form(bytes))
    }

    /// Adds a state block ([`StateBlock`]) under `name`: snapshots save it,
    /// the world hash covers it and restores bring it back. A world with a
    /// block writes its bytes in snapshots. Refused for an empty name, one longer
    /// than 256 bytes, or one already taken.
    pub fn add_state_block(&mut self, name: &str, block: Box<dyn StateBlock>) -> Result<()> {
        if name.is_empty() || name.len() > MAX_NAME {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("a state block name is 1 to {MAX_NAME} bytes, got '{name}'"),
            ));
        }
        if self.blocks.iter().any(|b| b.name == name) || name == crate::reactive::BLOCK {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("the state block '{name}' is already added"),
            ));
        }
        self.blocks.push(Block {
            name: name.to_owned(),
            block,
        });
        Ok(())
    }

    /// Whether the world has the state block `name`.
    pub fn has_state_block(&self, name: &str) -> bool {
        self.blocks.iter().any(|b| b.name == name)
    }

    /// The world has every state block it starts with: one added from now on
    /// is added on a first use, and a restore of a snapshot from before that
    /// use takes it away again, for the next use to add. The ones it has now
    /// start empty instead when a snapshot does not hold them, as every block
    /// of a world never told so does.
    pub fn assembled(&mut self) {
        self.own_blocks = self.blocks.len();
    }

    /// Extracts per-entity state across all registered state blocks for `entities`
    /// (in block registration order, omitting blocks with no data for `entities`).
    pub fn extract_block_entities(
        &self,
        entities: &[crate::Entity],
    ) -> Result<Vec<EntityBlockState>> {
        if entities.is_empty() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for b in &self.blocks {
            let rows = b.block.extract_entities(entities)?;
            if !rows.is_empty() {
                out.push((b.name.clone(), rows));
            }
        }
        Ok(out)
    }

    /// Restores per-entity state produced by [`Self::extract_block_entities`]
    /// into the state block named `block_name`.
    pub fn restore_block_entities(
        &mut self,
        block_name: &str,
        rows: &[(crate::Entity, Vec<u8>)],
    ) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        if let Some(b) = self.blocks.iter_mut().find(|b| b.name == block_name) {
            b.block.restore_entities(rows)?;
        }
        Ok(())
    }
}

/// One state block's extracted per-entity payloads: `(block_name, [(entity, bytes)])`.
pub type EntityBlockState = (String, Vec<(crate::Entity, Vec<u8>)>);

/// A valid [`TimeScale::scale`].
pub(crate) fn check_scale(scale: f32) -> Result<f32> {
    if scale.is_finite() && (0.0..=og_core::time::MAX_TIME_SCALE).contains(&scale) {
        Ok(scale)
    } else {
        Err(Error::new(
            ErrorKind::Invalid,
            format!(
                "time scale {scale} is outside 0..={}",
                og_core::time::MAX_TIME_SCALE
            ),
        ))
    }
}
