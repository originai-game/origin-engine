//! World's entities: named, spawned, despawned and found.

use super::*;

pub fn og_world_get_tick(world: u32) -> u32 {
    if let Some(f) = running(world) {
        // SAFETY: the frame is published while its system runs.
        return unsafe { f.ctx() }.time().tick as u32;
    }
    engine(world)
        .and_then(|e| e.world_ref().map(|w| w.time().tick as u32))
        .unwrap_or(0)
}

pub(crate) fn set_name(eng: &Engine, e: Entity, name: &str) {
    runtime_name(eng, e, name);
    eng.state
        .borrow_mut()
        .name_ops
        .push(NameOp::Set(e, name.to_string()));
}

/// The runtime's own view of a name (og.world.find reads it at once).
pub(super) fn runtime_name(eng: &Engine, e: Entity, name: &str) {
    let mut st = eng.state.borrow_mut();
    if let Some(old) = st.name_of.insert(e.to_bits(), name.to_string()) {
        st.names.remove(&old);
    }
    st.names.insert(name.to_string(), e.to_bits());
}

/// Whether `name` is taken: the runtime's table gives it to an entity that
/// `alive` says is alive. A name leaves with its entity however it went (a
/// despawn inside a system when that system returns, a hook's, a cell's
/// unload), not when the table is next brought in line with the world.
pub(crate) fn name_taken(eng: &Engine, name: &str, alive: impl Fn(Entity) -> bool) -> bool {
    let bits = eng.state.borrow().names.get(name).copied();
    bits.is_some_and(|b| alive(Entity::from_bits(b)))
}

pub(crate) fn forget_name(eng: &Engine, e: Entity) {
    let mut st = eng.state.borrow_mut();
    if let Some(name) = st.name_of.remove(&e.to_bits()) {
        st.names.remove(&name);
        st.name_ops.push(NameOp::Remove(e, name));
    }
}

/// [`spawn`] for the engine's own entities (a glTF's lights).
pub(crate) fn spawn_entity(
    eng: &Engine,
    call: &str,
    desc: &wire::SpawnDesc,
) -> Result<Entity, String> {
    spawn(eng, call, desc)
}

/// Packs `og.Transform` directly into 40 little-endian bytes (`position: Vec3`,
/// `quaternion: Quat`, `scale: Vec3`), zero `serde_json::Value` allocations.
pub(super) fn pack_spawn_transform(desc: &wire::SpawnDesc) -> Vec<u8> {
    let mut out = Vec::with_capacity(40);
    out.extend_from_slice(&desc.position.x.to_le_bytes());
    out.extend_from_slice(&desc.position.y.to_le_bytes());
    out.extend_from_slice(&desc.position.z.to_le_bytes());
    out.extend_from_slice(&desc.quaternion.x.to_le_bytes());
    out.extend_from_slice(&desc.quaternion.y.to_le_bytes());
    out.extend_from_slice(&desc.quaternion.z.to_le_bytes());
    out.extend_from_slice(&desc.quaternion.w.to_le_bytes());
    out.extend_from_slice(&desc.scale.x.to_le_bytes());
    out.extend_from_slice(&desc.scale.y.to_le_bytes());
    out.extend_from_slice(&desc.scale.z.to_le_bytes());
    out
}

pub(crate) fn spawn(eng: &Engine, _call: &str, d: &wire::SpawnDesc) -> Result<Entity, String> {
    let name = &d.name;
    if !name.is_empty() {
        World::validate_name(name).map_err(err)?;
        if name_taken(eng, name, |e| eng.world_ref().is_ok_and(|w| w.is_alive(e))) {
            return Err(format!("an entity named '{name}' already exists"));
        }
    }
    let mut components = Vec::new();
    if !d.bare {
        let (_, id) = component(eng, "og.Transform")?;
        components.push((id, pack_spawn_transform(d)));
    }
    if let Some(p) = d.parent {
        let parent = Entity::from_bits(p);
        if !eng.world_ref()?.is_alive(parent) {
            return Err(format!("the parent {parent} is not alive"));
        }
        let (_, id) = component(eng, "og.Parent")?;
        components.push((id, p.to_le_bytes().to_vec()));
    }
    before_structural(eng);
    let e = eng.world()?.spawn_bytes(components).map_err(err)?;
    if !name.is_empty() {
        set_name(eng, e, name);
    }
    eng.state
        .borrow_mut()
        .game_spawned
        .insert(e.to_bits(), spawn_source(&d.source));
    Ok(e)
}

/// A desc's `source` (SpawnDesc): the line that spawned the entity, kept
/// outside a publish build.
pub(super) fn spawn_source(source: &str) -> Option<std::sync::Arc<str>> {
    if cfg!(feature = "publish") || source.is_empty() {
        return None;
    }
    Some(source.into())
}

/// `world.spawn` inside a system: queued, applied when the system returns
/// (its id is usable at once); every component it gets must be among the
/// system's writes.
pub(super) fn spawn_in_system(
    eng: &Engine,
    f: &crate::engine::Frame,
    call: &str,
    d: &wire::SpawnDesc,
) -> Result<Entity, String> {
    let name = &d.name;
    if !name.is_empty() {
        World::validate_name(name).map_err(err)?;
    }
    if !name.is_empty()
        && (name_taken(eng, name, |e| {
            // SAFETY: The frame is published while its system runs.
            unsafe { f.ctx() }.is_alive(e)
        }) || eng.state.borrow().held_names.contains(name))
    {
        return Err(format!("an entity named '{name}' already exists"));
    }
    let mut components = Vec::new();
    if !d.bare {
        let (_, id) = running_record(eng, "og.Transform", RecordKind::Component)?;
        components.push((id, pack_spawn_transform(d)));
    }
    if let Some(p) = d.parent {
        let (_, id) = running_record(eng, "og.Parent", RecordKind::Component)?;
        components.push((id, p.to_le_bytes().to_vec()));
    }
    queued_structural();
    // SAFETY: the frame is published while its system runs.
    let e = unsafe { f.ctx() }
        .spawn_bytes(components)
        .map_err(|e| {
            // The system never named og.Transform or og.Parent itself: say
            // that spawn writes them.
            let access = e.kind() == og_core::ErrorKind::Access;
            let reason = err(e);
            let cause = if !access {
                None
            } else if reason.ends_with("access to 'og.Parent'") {
                Some("with parent writes og.Parent; add og.Parent to the system's writes")
            } else if reason.ends_with("access to 'og.Transform'") {
                Some("writes og.Transform unless the desc says bare: true; add og.Transform to the system's writes")
            } else {
                None
            };
            match cause {
                Some(c) => format!("{reason} ({call} {c})"),
                None => reason,
            }
        })?;
    if !name.is_empty() {
        // Into the world with the spawn, when the system returns: a
        // snapshot a later system takes this tick has it.
        runtime_name(eng, e, name);
        // SAFETY: as above.
        unsafe { f.ctx() }.set_name(e, name);
    }
    eng.state
        .borrow_mut()
        .game_spawned
        .insert(e.to_bits(), spawn_source(&d.source));
    Ok(e)
}

pub fn og_world_spawn(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    if let Some(f) = running(world) {
        return (|| {
            let eng = engine(world)?;
            let desc: wire::SpawnDesc = wire::decode(desc, "desc")?;
            spawn_in_system(&eng, f, "world.spawn", &desc).map(Entity::to_bits)
        })();
    }
    (|| {
        let eng = engine(world)?;
        let desc: wire::SpawnDesc = wire::decode(desc, "desc")?;
        spawn(&eng, "world.spawn", &desc).map(Entity::to_bits)
    })()
}

/// `e` and every entity whose og.Parent chain reaches it, children first.
/// Uses `og-ecs`'s persistent bidirectional `HierarchyIndex` for strict `O(subtree_size)` traversal.
pub(crate) fn with_descendants(world: &World, root: Entity) -> Result<Vec<Entity>, String> {
    let mut out = world.descendants_of(root);
    out.reverse();
    Ok(out)
}

pub fn og_world_despawn(world: u32, entity_id: f64) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        if let Some(f) = running(world) {
            let e = live(&eng, "world.despawn", entity_id, |e| {
                // SAFETY: The frame is published while its system runs.
                Ok(unsafe { f.ctx() }.is_alive(e))
            })?;
            queued_structural();
            // SAFETY: as above.
            let ctx = unsafe { f.ctx() };
            // Its descendants as they are when the despawn applies (a child
            // this system spawned under it included), children first.
            ctx.defer(move |w| {
                let bad = |e: String| og_core::Error::new(og_core::ErrorKind::Invalid, e);
                for d in with_descendants(w, e).map_err(bad)? {
                    if d != e && w.is_alive(d) {
                        w.despawn(d)?;
                    }
                }
                Ok(())
            });
            return ctx.despawn(e).map_err(err);
        }
        let e = live(&eng, "world.despawn", entity_id, |e| {
            Ok(eng.world_ref()?.is_alive(e))
        })?;
        let all = with_descendants(&*eng.world_ref()?, e)?;
        before_structural(&eng);
        for d in all {
            eng.world()?.despawn(d).map_err(err)?;
            forget_name(&eng, d);
            eng.state.borrow_mut().game_spawned.remove(&d.to_bits());
        }
        Ok(())
    })()
}

pub fn og_world_alive(world: u32, entity_id: f64) -> bool {
    let Ok(e) = entity(entity_id) else {
        return false;
    };
    if let Some(f) = running(world) {
        // SAFETY: the frame is published while its system runs.
        return unsafe { f.ctx() }.is_alive(e);
    }
    engine(world)
        .and_then(|eng| eng.world_ref().map(|w| w.is_alive(e)))
        .unwrap_or(false)
}

pub fn og_world_find(world: u32, name: String) -> Option<u64> {
    let found = engine(world).ok().and_then(|eng| {
        let st = eng.state.borrow();
        st.names.get(&name).copied()
    });
    found.filter(|&bits| og_world_alive(world, bits as f64))
}

pub fn og_world_find_persistent(world: u32, hi: u32, lo: u32) -> Option<u64> {
    if let Some(f) = running(world) {
        // SAFETY: the frame is published while its system runs.
        return unsafe { f.ctx() }
            .find_persistent(hi, lo)
            .map(|e| e.to_bits());
    }
    engine(world)
        .ok()
        .and_then(|eng| eng.world_ref().ok()?.find_persistent(hi, lo))
        .map(|e| e.to_bits())
}

pub fn og_world_mint_persistent_id(world: u32) -> Result<wire::record::PersistentId, String> {
    if let Some(f) = running(world) {
        // SAFETY: the frame is published while its system runs.
        let ctx = unsafe { f.ctx() };
        let mut rng = match ctx.resource_mut::<og_core::Rng>() {
            Ok(r) => r,
            Err(e) => {
                if let Ok(eng) = engine(world) {
                    undeclared(&eng, f.system, "write", <og_core::Rng as Reflect>::NAME);
                }
                return Err(e.reason().to_string());
            }
        };
        loop {
            let hi = rng.next_u32();
            let lo = rng.next_u32();
            if (hi != 0 || lo != 0) && ctx.find_persistent(hi, lo).is_none() {
                return Ok(wire::record::PersistentId { hi, lo });
            }
        }
    }
    let eng = engine(world)?;
    let mut w = eng.world()?;
    let pid = w.mint_persistent_id().map_err(err)?;
    Ok(wire::record::PersistentId {
        hi: pid.hi,
        lo: pid.lo,
    })
}

/// `world.prefabOf`: the entity's og.PrefabLink, or null (no link, a dead
/// entity, or a world that never placed a prefab).
pub fn og_world_prefab_of(world: u32, entity_id: f64) -> Option<wire::record::PrefabLink> {
    use crate::host::codec::{Rec, Row};

    let eng = engine(world).ok()?;
    let entity = entity(entity_id).ok()?;
    let read = |layout: &Layout, bytes: &[u8]| {
        let row = Row::new(layout, bytes);
        Some(wire::record::PrefabLink {
            prefab: row.uint("prefab")?,
            node: row.uint("node")? as u32,
            root: row.uint("root")?,
        })
    };
    if let Some(frame) = running(world) {
        let (layout, id) =
            running_record(&eng, crate::world::prefab::LINK, RecordKind::Component).ok()?;
        // SAFETY: the frame is published while its system runs.
        let bytes = unsafe { frame.ctx() }.get_bytes(entity, id).ok()?;
        return read(&layout, &bytes);
    }
    let (layout, id) = component(&eng, crate::world::prefab::LINK).ok()?;
    let bytes = eng.world_ref().ok()?.get_bytes(entity, id).ok()?;
    read(&layout, &bytes)
}

pub fn og_world_name_of(world: u32, entity_id: f64) -> Option<String> {
    let name = engine(world).ok().and_then(|eng| {
        let st = eng.state.borrow();
        st.name_of.get(&(entity_id as u64)).cloned()
    });
    name.filter(|_| og_world_alive(world, entity_id))
}

pub fn og_world_set_name(world: u32, entity_id: f64, name: String) -> Result<(), String> {
    let eng = engine(world)?;
    let e = live(&eng, "world.setName", entity_id, |e| {
        if let Some(f) = running(world) {
            // SAFETY: the frame is published while its system runs.
            Ok(unsafe { f.ctx() }.is_alive(e))
        } else {
            Ok(eng.world_ref()?.is_alive(e))
        }
    })?;
    World::validate_name(&name).map_err(err)?;
    {
        let st = eng.state.borrow();
        if st.held_names.contains(&name)
            || st
                .names
                .get(&name)
                .is_some_and(|&bits| bits != e.to_bits() && og_world_alive(world, bits as f64))
        {
            return Err(format!("an entity named '{name}' already exists"));
        }
    }
    if let Some(f) = running(world) {
        runtime_name(&eng, e, &name);
        // SAFETY: as above. Names enter snapshots with the other queued commands.
        unsafe { f.ctx() }.set_name(e, &name);
    } else {
        set_name(&eng, e, &name);
    }
    Ok(())
}
