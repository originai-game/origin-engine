//! World's components: tested, inserted, removed, read and written.

use super::*;

pub fn og_world_has(world: u32, entity_id: f64, comp: String) -> bool {
    let Ok(e) = entity(entity_id) else {
        return false;
    };
    let Ok(eng) = engine(world) else { return false };
    if let Some(f) = running(world) {
        // Inside a system or a hook: the entity's archetype, as world.get
        // reads it, whatever the caller's query holds (a hook has none).
        // SAFETY: the frame is published while its system runs.
        let ctx = unsafe { f.ctx() };
        return ctx
            .id_by_name(&comp)
            .is_ok_and(|id| ctx.components_of(e).is_ok_and(|c| c.contains(&id)));
    }
    let Ok(w) = eng.world() else { return false };
    match w.id_by_name(&comp) {
        Ok(id) => w.components_of(e).is_ok_and(|c| c.contains(&id)),
        Err(_) => false,
    }
}

pub fn og_world_insert(
    world: u32,
    entity_id: f64,
    comp: String,
    value: Option<&[u8]>,
) -> Result<(), String> {
    if let Some(f) = running(world) {
        return (|| {
            let eng = engine(world)?;
            // SAFETY: the frame is published while its system runs.
            let e = live(&eng, "world.insert", entity_id, |e| {
                Ok(unsafe { f.ctx() }.is_alive(e))
            })?;
            let (layout, id) = running_record(&eng, &comp, RecordKind::Component)?;
            let value = wire::decode::<wire::WireValue>(value, "value")?.to_json();
            let bytes = layout.encode(None, Some(&value))?;
            layout.check_ranges(&value)?;
            queued_structural();
            // SAFETY: the frame is published while its system runs.
            unsafe { f.ctx() }.insert_bytes(e, id, &bytes).map_err(err)
        })();
    }
    (|| {
        let eng = engine(world)?;
        let e = live(&eng, "world.insert", entity_id, |e| {
            Ok(eng.world()?.is_alive(e))
        })?;
        let (layout, id) = component(&eng, &comp)?;
        let value = wire::decode::<wire::WireValue>(value, "value")?.to_json();
        let bytes = layout.encode(None, Some(&value))?;
        layout.check_ranges(&value)?;
        crate::bind::anim::validate_attachment_edit(&eng, eng.world()?, e, &comp, &bytes)?;
        before_structural(&eng);
        eng.world()?.insert_bytes(e, id, &bytes).map_err(err)
    })()
}

pub fn og_world_remove(world: u32, entity_id: f64, comp: String) -> Result<(), String> {
    if let Some(f) = running(world) {
        return (|| {
            let eng = engine(world)?;
            // SAFETY: the frame is published while its system runs.
            let e = live(&eng, "world.remove", entity_id, |e| {
                Ok(unsafe { f.ctx() }.is_alive(e))
            })?;
            let (_, id) = running_record(&eng, &comp, RecordKind::Component)?;
            queued_structural();
            // SAFETY: the frame is published while its system runs.
            unsafe { f.ctx() }.remove_id(e, id).map_err(err)
        })();
    }
    (|| {
        let eng = engine(world)?;
        let e = live(&eng, "world.remove", entity_id, |e| {
            Ok(eng.world()?.is_alive(e))
        })?;
        let (_, id) = component(&eng, &comp)?;
        before_structural(&eng);
        eng.world()?.remove_id(e, id).map_err(err)
    })()
}

pub fn og_world_get(world: u32, entity_id: f64, comp: String) -> Result<wire::WireValue, String> {
    component_read_typed(world, entity_id, &comp)
}

/// Internal typed read with exactly world.get's entity, access and view checks.
pub(crate) fn component_read_typed<T: wire::FromWire + Default>(
    world: u32,
    entity_id: f64,
    comp: &str,
) -> Result<T, String> {
    component_read(world, entity_id, comp, |layout, bytes| layout.read(bytes))
}

fn component_read<T>(
    world: u32,
    entity_id: f64,
    comp: &str,
    read: impl Fn(&Layout, &[u8]) -> Result<T, String>,
) -> Result<T, String> {
    if let Some(f) = running(world) {
        return (|| {
            let eng = engine(world)?;
            // SAFETY: the frame is published while its system runs.
            let e = live(&eng, "world.get", entity_id, |e| {
                Ok(unsafe { f.ctx() }.is_alive(e))
            })?;
            let (layout, id) = running_record(&eng, comp, RecordKind::Component)?;
            // SAFETY: the frame is published while its system runs.
            let bytes = unsafe { f.ctx() }.get_bytes(e, id).map_err(|err| {
                let (entity, system) = conflict_names(&eng, f, e);
                held_by_view(err, comp, "world.get", &entity, &system)
            })?;
            read(&layout, &bytes)
        })();
    }
    (|| {
        let eng = engine(world)?;
        let e = live(&eng, "world.get", entity_id, |e| {
            Ok(eng.world()?.is_alive(e))
        })?;
        let (layout, id) = component(&eng, comp)?;
        let bytes = eng.world()?.get_bytes(e, id).map_err(err)?;
        read(&layout, &bytes)
    })()
}

/// og.transform.matrixWorld: the entity's og.Transform composed down its
/// og.Parent chain, a bone attachment's posed frame included, as it stands.
pub fn og_transform_matrix_world(world: u32, entity_id: f64) -> Result<glam::Mat4, String> {
    // world.get's live-entity and read-access checks, on og.Transform; its
    // fields are not decoded.
    component_read(world, entity_id, "og.Transform", |_, _| Ok(()))?;
    let e = entity(entity_id)?;
    if let Some(f) = running(world) {
        // SAFETY: the frame is published while its system runs.
        return unsafe { f.ctx() }.matrix_world(e).map_err(err);
    }
    engine(world)?.world()?.matrix_world(e).map_err(err)
}

/// `world.get`/`world.set` inside a system on an entity whose column of
/// `comp` a view of the system holds: the reason, naming the component, the
/// entity (its name, else `#<index>.<generation>`) and the system, with the
/// way through. The game's source line is added by the TypeScript side,
/// which sees the call's stack.
pub(super) fn held_by_view(
    e: og_core::Error,
    comp: &str,
    call: &str,
    entity: &str,
    system: &str,
) -> String {
    if e.kind() == og_core::ErrorKind::Access && e.reason().contains("is borrowed") {
        return format!(
            "{call} of '{comp}' on entity '{entity}' is refused: system '{system}' took a column view of '{comp}' (a.column) on this entity's archetype, and the view holds the column until the system returns; read and write the entity through that view's arrays (its row: a.entities), or call {call} before taking the view"
        );
    }
    err(e)
}

/// An entity as a borrow conflict names it, and the running system's name.
fn conflict_names(
    eng: &crate::engine::Engine,
    f: &crate::engine::Frame,
    e: og_ecs::Entity,
) -> (String, String) {
    // SAFETY: the frame is published while its system runs.
    let entity = match unsafe { f.ctx() }.name_of(e) {
        Some(name) => name.to_owned(),
        None => format!("#{}.{}", e.index(), e.generation()),
    };
    let system = eng
        .state
        .borrow()
        .systems
        .get(f.system)
        .map(|s| s.name.clone())
        .unwrap_or_default();
    (entity, system)
}

pub fn og_world_set(world: u32, entity_id: f64, comp: String, value: &[u8]) -> Result<(), String> {
    if let Some(f) = running(world) {
        return (|| {
            let eng = engine(world)?;
            // SAFETY: the frame is published while its system runs.
            let e = live(&eng, "world.set", entity_id, |e| {
                Ok(unsafe { f.ctx() }.is_alive(e))
            })?;
            let (layout, id) = running_record(&eng, &comp, RecordKind::Component)?;
            let value = wire::decode::<wire::WireValue>(Some(value), "value")?.to_json();
            // SAFETY: the frame is published while its system runs.
            let ctx = unsafe { f.ctx() };
            let (entity, system) = conflict_names(&eng, f, e);
            let held = |err| held_by_view(err, &comp, "world.set", &entity, &system);
            let current = ctx.get_bytes(e, id).map_err(held)?;
            let bytes = layout.encode(Some(&current), Some(&value))?;
            ctx.set_bytes(e, id, &bytes).map_err(held)
        })();
    }
    (|| {
        let eng = engine(world)?;
        let e = live(&eng, "world.set", entity_id, |e| {
            Ok(eng.world()?.is_alive(e))
        })?;
        let (layout, id) = component(&eng, &comp)?;
        let value = wire::decode::<wire::WireValue>(Some(value), "value")?.to_json();
        let w = eng.world()?;
        let current = w.get_bytes(e, id).map_err(err)?;
        let bytes = layout.encode(Some(&current), Some(&value))?;
        crate::bind::anim::validate_attachment_edit(&eng, w, e, &comp, &bytes)?;
        // Overwriting a present component moves nothing, but the runtime
        // treats every insert as structural so views never see a half-write.
        before_structural(&eng);
        eng.world()?.insert_bytes(e, id, &bytes).map_err(err)
    })()
}

/// `og_engine_read_component`: the packed bytes of component `component`
/// (its number, `og_engine_component_id`) of an entity, written to the
/// start of the shared buffer. Answers the layout epoch they were read
/// under, or 0 when refused: `og_world_get` then says why, so nothing is
/// logged or registered here.
pub fn og_engine_read_component(world: u32, entity_id: f64, component: u32) -> u32 {
    let read = || -> Option<u32> {
        let eng = engine(world).ok()?;
        let e = entity(entity_id).ok()?;
        let id = og_ecs::SchemaId::from_index(component);
        let bytes = match running(world) {
            // SAFETY: the frame is published while its system runs.
            Some(f) => unsafe { f.ctx() }.get_bytes(e, id).ok()?,
            None => eng.world().ok()?.get_bytes(e, id).ok()?,
        };
        crate::host::shared::with(|s| {
            s.get_mut(..bytes.len())?.copy_from_slice(&bytes);
            Some(())
        })?;
        Some(crate::engine::layout_epoch())
    };
    read().unwrap_or(0)
}

/// `og_engine_write_component`: overwrites the byte ranges the shared
/// buffer names in a component the entity has. The record is at the
/// buffer's start; from the next word boundary comes OGWire List<MemoryRange>. The
/// other bytes keep their value, as `og_world_set` keeps the fields a value
/// does not name. Answers the layout epoch: the write happened only when
/// that is `epoch`, the one the bytes were made with. 0 when refused:
/// `og_world_set` then says why.
pub fn og_engine_write_component(world: u32, entity_id: f64, component: u32, epoch: u32) -> u32 {
    let current = crate::engine::layout_epoch();
    if epoch != current {
        return current;
    }
    // The record with the named ranges taken from the shared buffer.
    let patched = |mut bytes: Vec<u8>| -> Option<Vec<u8>> {
        crate::host::shared::with(|s| {
            use wire::FromWire;
            let at = bytes.len().next_multiple_of(4);
            let ranges =
                Vec::<wire::MemoryRange>::from_wire(&mut wire::WireReader::new(s.get(at..)?))
                    .ok()?;
            for range in ranges {
                let from = range.offset as usize;
                let to = from.checked_add(range.size as usize)?;
                bytes.get_mut(from..to)?.copy_from_slice(s.get(from..to)?);
            }
            Some(bytes)
        })
    };
    let write = || -> Option<()> {
        let eng = engine(world).ok()?;
        let e = entity(entity_id).ok()?;
        let id = og_ecs::SchemaId::from_index(component);
        if let Some(f) = running(world) {
            // SAFETY: the frame is published while its system runs.
            let ctx = unsafe { f.ctx() };
            let bytes = patched(ctx.get_bytes(e, id).ok()?)?;
            return ctx.set_bytes(e, id, &bytes).ok();
        }
        // The entity has the component, so this overwrites and adds nothing.
        let bytes = patched(eng.world().ok()?.get_bytes(e, id).ok()?)?;
        let w = eng.world().ok()?;
        crate::bind::anim::validate_attachment_edit(&eng, w, e, &w.schema(id).ok()?.name, &bytes)
            .ok()?;
        before_structural(&eng);
        eng.world().ok()?.insert_bytes(e, id, &bytes).ok()
    };
    write().map_or(0, |()| current)
}
