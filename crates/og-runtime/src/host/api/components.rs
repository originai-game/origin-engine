//! World's components: tested, inserted, removed, read and written.

use super::*;
use std::cell::RefCell;

thread_local! {
    static COMP_SCRATCH: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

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
    let Ok(w) = eng.world_ref() else { return false };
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
            let e = live(&eng, "world.insert", entity_id, |e| {
                // SAFETY: The frame is published while its system runs.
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
            Ok(eng.world_ref()?.is_alive(e))
        })?;
        let (layout, id) = component(&eng, &comp)?;
        let value = wire::decode::<wire::WireValue>(value, "value")?.to_json();
        let bytes = layout.encode(None, Some(&value))?;
        layout.check_ranges(&value)?;
        crate::bind::anim::validate_attachment_edit(&eng, &*eng.world_ref()?, e, &comp, &bytes)?;
        before_structural(&eng);
        eng.world()?.insert_bytes(e, id, &bytes).map_err(err)
    })()
}

pub fn og_world_remove(world: u32, entity_id: f64, comp: String) -> Result<(), String> {
    if let Some(f) = running(world) {
        return (|| {
            let eng = engine(world)?;
            let e = live(&eng, "world.remove", entity_id, |e| {
                // SAFETY: The frame is published while its system runs.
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
            Ok(eng.world_ref()?.is_alive(e))
        })?;
        let (_, id) = component(&eng, &comp)?;
        before_structural(&eng);
        eng.world()?.remove_id(e, id).map_err(err)
    })()
}

pub fn og_world_get(world: u32, entity_id: f64, comp: String) -> Result<wire::WireValue, String> {
    component_read_typed(world, entity_id, &comp)
}

/// Internal typed read directly from packed ECS bytes (`FromPacked`, zero OGWire double serialization).
pub(crate) fn component_read_typed<T: wire::FromPacked + Default>(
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
            let e = live(&eng, "world.get", entity_id, |e| {
                // SAFETY: The frame is published while its system runs.
                Ok(unsafe { f.ctx() }.is_alive(e))
            })?;
            let (layout, id) = running_record(&eng, comp, RecordKind::Component)?;
            // SAFETY: the frame is published while its system runs.
            let ctx = unsafe { f.ctx() };
            if f.views.borrow().any_borrowed_component(id) {
                let (entity, system) = conflict_names(&eng, f, ctx, e);
                return Err(held_by_view(
                    og_core::Error::with_code(
                        og_core::ErrorCode::ViewBorrowConflict,
                        format!("'{comp}' is borrowed"),
                    ),
                    comp,
                    "world.get",
                    &entity,
                    &system,
                ));
            }
            let bytes = ctx.get_bytes(e, id).map_err(|err| {
                let (entity, system) = conflict_names(&eng, f, ctx, e);
                held_by_view(err, comp, "world.get", &entity, &system)
            })?;
            read(&layout, &bytes)
        })();
    }
    (|| {
        let eng = engine(world)?;
        let e = live(&eng, "world.get", entity_id, |e| {
            Ok(eng.world_ref()?.is_alive(e))
        })?;
        let (layout, id) = component(&eng, comp)?;
        let bytes = eng.world_ref()?.get_bytes(e, id).map_err(err)?;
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
    engine(world)?.world_ref()?.matrix_world(e).map_err(err)
}

pub fn og_transform_local_to_world(
    world: u32,
    entity_id: f64,
    point: &[u8],
) -> Result<glam::Vec3, String> {
    let p: glam::Vec3 = wire::decode(Some(point), "point")?;
    let m = og_transform_matrix_world(world, entity_id)?;
    Ok(m.transform_point3(p))
}

pub fn og_transform_world_to_local(
    world: u32,
    entity_id: f64,
    point: &[u8],
) -> Result<glam::Vec3, String> {
    let p: glam::Vec3 = wire::decode(Some(point), "point")?;
    let m = og_transform_matrix_world(world, entity_id)?;
    Ok(m.inverse().transform_point3(p))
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
    ctx: &og_ecs::SystemContext<'_>,
    e: og_ecs::Entity,
) -> (String, String) {
    let entity = match ctx.name_of(e) {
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
            let e = live(&eng, "world.set", entity_id, |e| {
                // SAFETY: The frame is published while its system runs.
                Ok(unsafe { f.ctx() }.is_alive(e))
            })?;
            let (layout, id) = running_record(&eng, &comp, RecordKind::Component)?;
            let value = wire::decode::<wire::WireValue>(Some(value), "value")?.to_json();
            // SAFETY: single `&mut SystemContext` borrow — `conflict_names` borrows
            // `&*ctx` instead of re-deriving a second `&mut SystemContext` from `f.ctx()`.
            let ctx = unsafe { f.ctx() };
            if f.views.borrow().any_borrowed_component(id) {
                let (entity, system) = conflict_names(&eng, f, ctx, e);
                return Err(held_by_view(
                    og_core::Error::with_code(
                        og_core::ErrorCode::ViewBorrowConflict,
                        format!("'{comp}' is borrowed"),
                    ),
                    &comp,
                    "world.set",
                    &entity,
                    &system,
                ));
            }
            let current = match ctx.get_bytes(e, id) {
                Ok(bytes) => bytes,
                Err(err) => {
                    let (entity, system) = conflict_names(&eng, f, ctx, e);
                    return Err(held_by_view(err, &comp, "world.set", &entity, &system));
                }
            };
            let bytes = layout.encode(Some(&current), Some(&value))?;
            crate::data_plane::command_buffer::validate_packed_ranges(&layout, &bytes, u64::MAX)
                .map_err(err)?;
            ctx.set_bytes(e, id, &bytes).map_err(|err| {
                let (entity, system) = conflict_names(&eng, f, ctx, e);
                held_by_view(err, &comp, "world.set", &entity, &system)
            })
        })();
    }
    (|| {
        let eng = engine(world)?;
        let e = live(&eng, "world.set", entity_id, |e| {
            Ok(eng.world_ref()?.is_alive(e))
        })?;
        let (layout, id) = component(&eng, &comp)?;
        let value = wire::decode::<wire::WireValue>(Some(value), "value")?.to_json();
        let w = eng.world_ref()?;
        let current = w.get_bytes(e, id).map_err(err)?;
        let bytes = layout.encode(Some(&current), Some(&value))?;
        crate::data_plane::command_buffer::validate_packed_ranges(&layout, &bytes, u64::MAX)
            .map_err(err)?;
        crate::bind::anim::validate_attachment_edit(&eng, &w, e, &comp, &bytes)?;
        // In-place overwrite moves no archetype memory: use `set_bytes` without detaching views.
        let res = w.set_bytes(e, id, &bytes).map_err(err);
        if res.is_ok() {
            crate::data_plane::frame_header::bump_world_change_rev(w.change_tick_typed().0 as u32);
        }
        res
    })()
}

/// `og_engine_read_component`: the packed bytes of component `component`
/// (its number, `og_engine_component_id`) of an entity, written to
/// `SHARED_BYTES[SCRATCH_OFFSET..]`. Answers the layout epoch they were read
/// under, or 0 when refused: `og_world_get` then says why.
pub fn og_engine_read_component(world: u32, entity_id: f64, component: u32) -> u32 {
    let read = || -> Option<u32> {
        let eng = engine(world).ok()?;
        let e = entity(entity_id).ok()?;
        let id = og_ecs::SchemaId::from_index(component);
        COMP_SCRATCH.with(|cell| {
            let mut bytes = cell.borrow_mut();
            match running(world) {
                // SAFETY: the frame is published while its system runs.
                Some(f) => unsafe { f.ctx() }.get_bytes_into(e, id, &mut bytes).ok()?,
                None => eng
                    .world_ref()
                    .ok()?
                    .get_bytes_into(e, id, &mut bytes)
                    .ok()?,
            }
            let off = og_api::shared_layout::SCRATCH_OFFSET;
            if bytes.len() > og_api::shared_layout::SCRATCH_LEN {
                return None;
            }
            crate::host::shared::with(|s| {
                s.get_mut(off..off + bytes.len())?.copy_from_slice(&bytes);
                Some(())
            })?;
            Some(crate::engine::layout_epoch())
        })
    };
    read().unwrap_or(0)
}

/// `og_engine_write_component`: in-place masked overwrite of component fields
/// from `SHARED_BYTES[SCRATCH_OFFSET..]` using the 64-bit `dirty_field_mask` in
/// `FrameHeader` (`0x70..0x78`). Runs unified `validate_packed_ranges` and never
/// triggers `before_structural` (preserving external N-API column buffers).
pub fn og_engine_write_component(world: u32, entity_id: f64, component: u32, epoch: u32) -> u32 {
    let current = crate::engine::layout_epoch();
    if epoch != current {
        return current;
    }
    let mask = crate::data_plane::frame_header::dirty_field_mask();
    let write = || -> Option<()> {
        let eng = engine(world).ok()?;
        let e = entity(entity_id).ok()?;
        let id = og_ecs::SchemaId::from_index(component);
        let off = og_api::shared_layout::SCRATCH_OFFSET;
        COMP_SCRATCH.with(|cell| {
            let mut bytes = cell.borrow_mut();
            if let Some(f) = running(world) {
                // SAFETY: the frame is published while its system runs.
                let ctx = unsafe { f.ctx() };
                ctx.get_bytes_into(e, id, &mut bytes).ok()?;
                if bytes.len() > og_api::shared_layout::SCRATCH_LEN {
                    return None;
                }
                {
                    let st = eng.state.borrow();
                    let name = st.names_by_id.get(component as usize)?;
                    let layout = st.layouts.get(name)?;
                    crate::host::shared::with(|s| {
                        let src = s.get(off..off + bytes.len())?;
                        crate::data_plane::command_buffer::apply_masked_fields(
                            layout, &mut bytes, src, mask,
                        )
                        .ok()?;
                        crate::data_plane::command_buffer::validate_packed_ranges(
                            layout, &bytes, mask,
                        )
                        .ok()
                    })?;
                }
                return ctx.set_bytes(e, id, &bytes).ok();
            }
            // In-place overwrite: moves no archetype rows, so NEVER calls `before_structural`!
            eng.world_ref()
                .ok()?
                .get_bytes_into(e, id, &mut bytes)
                .ok()?;
            if bytes.len() > og_api::shared_layout::SCRATCH_LEN {
                return None;
            }
            let schema_name: String = {
                let st = eng.state.borrow();
                let name = st.names_by_id.get(component as usize)?;
                let layout = st.layouts.get(name)?;
                crate::host::shared::with(|s| {
                    let src = s.get(off..off + bytes.len())?;
                    crate::data_plane::command_buffer::apply_masked_fields(
                        layout, &mut bytes, src, mask,
                    )
                    .ok()?;
                    crate::data_plane::command_buffer::validate_packed_ranges(layout, &bytes, mask)
                        .ok()
                })?;
                layout.schema.clone()
            };
            let w = eng.world_ref().ok()?;
            crate::bind::anim::validate_attachment_edit(&eng, &w, e, &schema_name, &bytes).ok()?;
            w.set_bytes(e, id, &bytes).ok()?;
            crate::data_plane::frame_header::bump_world_change_rev(w.change_tick_typed().0 as u32);
            Some(())
        })
    };
    write().map_or(0, |()| current)
}
