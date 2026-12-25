//! `og.physics` state-block persistence, split cleanly by responsibility:
//! - [`ogph`]: fixed 12-byte `OGPH` binary container and unified payload
//! - [`collider_codec`]: narrow asset-shape codec scoped strictly to `rapier::ColliderSet`
//! - [`rollback`]: zero-copy in-process `Arc` rollback frames for 60 Hz rollback

pub(crate) mod collider_codec;
pub(crate) mod ogph;
pub(crate) mod rollback;

use super::*;
use crate::voxels::Voxels;
#[cfg(feature = "dim3")]
use ogph::OGPH_FLAG_HAS_HEIGHTFIELD;
use ogph::{Remade, decode_ogph, encode_ogph};

pub(super) use og_physics_data::codec;
pub(crate) use og_physics_data::encode;

enum Saved {
    Empty,
    Pushes(Vec<Push>),
    #[cfg(feature = "dim3")]
    D3(Box<dim3::Sim>, Vec<Push>, Option<Restored>),
    #[cfg(feature = "dim2")]
    D2(Box<dim2::Sim>, Vec<Push>),
}

struct Decoded {
    saved: Saved,
    voxels: Voxels,
    remade: Remade,
}

impl Shared {
    /// What the next step rebuilds of a simulation with these shapes.
    fn remade(&self, shapes: &[ShapeKey]) -> Remade {
        let used = |handle: &&u64| shapes.iter().any(|k| k.mesh == **handle);
        let stale = self.stale_meshes.iter().filter(used);
        stale
            .map(|&handle| (handle, self.field_edits.get(&handle).cloned()))
            .collect()
    }
}

/// A restored 3D simulation's bytes, kept until the first step after the
/// restore: its asset shapes were built from the height fields registered
/// as it was decoded, which a world that ran on past an edit holds edited.
/// Until that step, a field registered with other heights (the terrain's
/// edit log replayed to the snapshot's) reloads the simulation from these
/// bytes over them ([`reload_restored`]) instead of rebuilding its
/// colliders, so the restored world steps as the snapshot's did.
#[cfg(feature = "dim3")]
pub(crate) struct Restored {
    sim_bytes: Vec<u8>,
    asset_shapes: Vec<ShapeKey>,
}

/// After a restore and before the next step, height field `handle` was
/// registered with other heights: the restored simulation is decoded again
/// from its bytes over them (its shape caches for the field dropped), its
/// colliders, contacts and handles as the snapshot had them. `false` when
/// no restored simulation built a shape from the field: the caller marks
/// it stale as usual.
#[cfg(feature = "dim3")]
pub(super) fn reload_restored(shared: &mut Shared, handle: u64) -> Result<bool> {
    let Some(source) = shared.restored.take() else {
        return Ok(false);
    };
    reload(shared, handle, source)
}

#[cfg(feature = "dim3")]
#[inline(never)]
fn reload(shared: &mut Shared, handle: u64, source: Restored) -> Result<bool> {
    if !source.asset_shapes.iter().any(|k| k.mesh == handle) {
        shared.restored = Some(source);
        return Ok(false);
    }
    shared.shapes3.retain(|k, _| k.mesh != handle);
    shared.chunks3.retain(|k, _| k.mesh != handle);
    let sim = outside(|| dim3::load(&source.sim_bytes, shared))?;
    shared.sim3 = Some(Arc::new(Mutex::new(Box::new(sim))));
    shared.restored = Some(source);
    Ok(true)
}

impl PhysicsState {
    /// Runs `load` with the voxel grids a save has, in place of the world's.
    fn over<T: Send>(
        &self,
        voxels: &Voxels,
        load: impl FnOnce(&mut Shared) -> Result<T> + Send,
    ) -> Result<T> {
        let shared = &mut *lock(&self.0);
        let own = std::mem::replace(&mut shared.voxels, voxels.clone());
        let loaded = outside(|| load(shared));
        shared.voxels = own;
        loaded
    }
}

impl StateBlock for PhysicsState {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        {
            let shared = lock(&self.0);
            let pushes = &shared.pushes;
            let mut voxels = Vec::new();
            if !shared.voxels.is_empty() {
                shared.voxels.encode(&mut voxels);
            }
            let mut wrote = false;

            #[cfg(feature = "dim3")]
            if let Some(sim) = shared.sim3.as_deref() {
                let (asset_shapes, sim_bytes) = dim3::save(&lock(sim))?;
                encode_ogph(
                    &mut buf,
                    PROFILE_3D as u8,
                    pushes,
                    &asset_shapes,
                    &sim_bytes,
                    &voxels,
                    &shared.remade(&asset_shapes),
                )?;
                wrote = true;
            }
            #[cfg(feature = "dim2")]
            if !wrote && let Some(sim) = shared.sim2.as_deref() {
                let (asset_shapes, sim_bytes) = dim2::save(&lock(sim))?;
                encode_ogph(
                    &mut buf,
                    PROFILE_2D as u8,
                    pushes,
                    &asset_shapes,
                    &sim_bytes,
                    &voxels,
                    &shared.remade(&asset_shapes),
                )?;
                wrote = true;
            }
            if !wrote && !(pushes.is_empty() && voxels.is_empty()) {
                encode_ogph(&mut buf, 0, pushes, &[], &[], &voxels, &Remade::new())?;
            }
        }
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
        if bytes.is_empty() {
            return Ok(Box::new(Decoded {
                saved: Saved::Empty,
                voxels: Voxels::default(),
                remade: Remade::new(),
            }));
        }
        let (header, payload) = decode_ogph(bytes)?;
        let voxels = match payload.voxels {
            [] => Voxels::default(),
            bytes => Voxels::decode(bytes)?,
        };
        let saved = match u32::from(header.profile) {
            0 => Saved::Pushes(payload.pushes),
            #[cfg(feature = "dim3")]
            PROFILE_3D => {
                let built = self.over(&voxels, |shared| dim3::load(payload.sim_bytes, shared))?;
                let has_hf = (header.flags & OGPH_FLAG_HAS_HEIGHTFIELD) != 0;
                let source = has_hf.then(|| Restored {
                    sim_bytes: payload.sim_bytes.to_vec(),
                    asset_shapes: payload.asset_shapes,
                });
                Saved::D3(Box::new(built), payload.pushes, source)
            }
            #[cfg(feature = "dim2")]
            PROFILE_2D => {
                let sim = self.over(&voxels, |shared| dim2::load(payload.sim_bytes, shared))?;
                Saved::D2(Box::new(sim), payload.pushes)
            }
            other => {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    format!("a {other}D physics world; this engine build lacks that profile"),
                ));
            }
        };
        Ok(Box::new(Decoded {
            saved,
            voxels,
            remade: payload.remade,
        }))
    }

    /// The saved simulation by entity, decoded as [`Self::decode`] decodes
    /// it (applied to nothing): each entity's bodies, colliders, joints,
    /// vehicles, ragdolls, ropes, cloths, fluids, soft volumes, garments,
    /// water and contacts, and in `global` the profile, gravity, integration
    /// parameters and the pushes not yet applied.
    fn form(&self, bytes: &[u8]) -> Result<og_core::block_form::BlockForm> {
        use og_core::block_form::{BlockForm, Field, Records};
        let profile = if bytes.is_empty() {
            0u32
        } else {
            let (header, _) = ogph::PhysicsHeader::read_from(bytes)?;
            u32::from(header.profile)
        };
        let decoded = self.decode(bytes)?;
        let Decoded {
            saved,
            voxels,
            remade,
        } = *decoded
            .downcast::<Decoded>()
            .expect("decoded by PhysicsState::decode");
        let mut out = Records::default();
        out.global.push(("profile".to_owned(), Field::of(&profile)));
        let pushes = match saved {
            Saved::Empty => Vec::new(),
            Saved::Pushes(p) => p,
            #[cfg(feature = "dim3")]
            Saved::D3(sim, p, _) => {
                sim.form(&mut out);
                p
            }
            #[cfg(feature = "dim2")]
            Saved::D2(sim, p) => {
                sim.form(&mut out);
                p
            }
        };
        out.global
            .push(("pushes".to_owned(), Field::of(&pushes.len())));
        for (i, p) in pushes.iter().enumerate() {
            let name = |f: &str| format!("push {i}.{f}");
            out.global.extend([
                (name("entity"), Field::Entity(p.entity)),
                (name("kind"), Field::of(&p.kind)),
                (name("vector"), Field::of(&p.vector)),
                (name("point"), Field::of(&p.point)),
            ]);
        }
        for (i, fields) in voxels.form().enumerate() {
            for (name, field) in fields {
                out.global.push((format!("voxels {i}.{name}"), field));
            }
        }
        for (handle, chunks) in &remade {
            let name = format!("rebuilds {handle}");
            out.global.push((name, Field::of(chunks)));
        }
        Ok(BlockForm::Entities(out))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        let mut shared = lock(&self.0);
        shared.ahead = None;
        shared.travel.clear();
        // The restored colliders are as saved, whatever was registered before.
        #[cfg(feature = "dim3")]
        {
            shared.restored = None;
            shared.sim3 = None;
        }
        #[cfg(feature = "dim2")]
        {
            shared.sim2 = None;
        }
        shared.stale_meshes.clear();
        shared.field_edits.clear();
        shared.pushes.clear();
        shared.ragdoll_targets.clear();
        shared.garment_poses.clear();
        let (saved, voxels) = decoded.map_or((None, Voxels::default()), |d| {
            let d = *d
                .downcast::<Decoded>()
                .expect("decoded by PhysicsState::decode");
            for (handle, chunks) in d.remade {
                shared.stale_meshes.insert(handle);
                if let Some(chunks) = chunks {
                    shared.field_edits.insert(handle, chunks);
                }
            }
            (Some(d.saved), d.voxels)
        });
        shared.voxels = voxels;
        // A save without a simulation is a world that had nothing to
        // simulate: its queries answer that, as they did when it was taken.
        // A save taken by a system resumes after that system, in a tick the
        // query system does not run in; a tick from its start finds out
        // again (`query_system`).
        shared.nothing = matches!(saved, None | Some(Saved::Empty | Saved::Pushes(_)));
        match saved {
            None | Some(Saved::Empty) => {}
            Some(Saved::Pushes(p)) => shared.pushes = p,
            #[cfg(feature = "dim3")]
            Some(Saved::D3(sim, p, source)) => {
                shared.sim3 = Some(Arc::new(Mutex::new(sim)));
                shared.pushes = p;
                shared.restored = source;
            }
            #[cfg(feature = "dim2")]
            Some(Saved::D2(sim, p)) => {
                shared.sim2 = Some(Arc::new(Mutex::new(sim)));
                shared.pushes = p;
            }
        }
    }

    /// The simulation in place and the points of the pushes not yet applied.
    /// Queries immediately read the shifted world.
    fn shift(&mut self, s: &og_ecs::Shift) {
        let mut shared = lock(&self.0);
        shared.ahead = None;
        // Moved in place: its bytes are no longer the simulation's.
        #[cfg(feature = "dim3")]
        {
            shared.restored = None;
            if let Some(sim) = shared.sim3.as_deref() {
                lock(sim).shift(s);
            }
        }
        #[cfg(feature = "dim2")]
        if let Some(sim) = shared.sim2.as_deref() {
            lock(sim).shift(s);
        }
        for p in &mut shared.pushes {
            p.point = p.point.map(|q| s.moved(q));
        }
        for poses in shared.ragdoll_targets.values_mut() {
            for (p, _) in poses {
                *p = s.moved(*p);
            }
        }
        for pose in shared.garment_poses.values_mut() {
            for p in &mut pose.targets {
                *p = s.moved(*p);
            }
        }
    }

    fn capture_rollback(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        Some(rollback::capture(&lock(&self.0)))
    }

    fn restore_rollback(&mut self, snap: &dyn Any) -> bool {
        rollback::restore(&mut lock(&self.0), snap)
    }
}

#[cfg(test)]
mod tests;
