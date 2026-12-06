//! `og.physics` state-block persistence, split cleanly by responsibility:
//! - [`ogph`]: fixed 12-byte `OGPH` binary container and unified payload
//! - [`collider_codec`]: narrow asset-shape codec scoped strictly to `rapier::ColliderSet`
//! - [`rollback`]: zero-copy in-process `Arc` rollback frames for 60 Hz rollback

pub(crate) mod collider_codec;
pub(crate) mod ogph;
pub(crate) mod rollback;

use super::*;
#[cfg(feature = "dim3")]
use ogph::OGPH_FLAG_HAS_HEIGHTFIELD;
use ogph::{OgphPayload, decode_ogph, encode_ogph};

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

impl StateBlock for PhysicsState {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        {
            let shared = lock(&self.0);
            let pushes = shared.pushes.clone();
            let mut saved_profile: Option<(u8, OgphPayload)> = None;

            #[cfg(feature = "dim3")]
            if let Some(sim) = shared.sim3.as_deref() {
                let (asset_shapes, sim_bytes) = dim3::save(&lock(sim))?;
                saved_profile = Some((
                    PROFILE_3D as u8,
                    OgphPayload {
                        pushes: pushes.clone(),
                        asset_shapes,
                        sim_bytes,
                    },
                ));
            }
            #[cfg(feature = "dim2")]
            if saved_profile.is_none()
                && let Some(sim) = shared.sim2.as_deref()
            {
                let (asset_shapes, sim_bytes) = dim2::save(&lock(sim))?;
                saved_profile = Some((
                    PROFILE_2D as u8,
                    OgphPayload {
                        pushes: pushes.clone(),
                        asset_shapes,
                        sim_bytes,
                    },
                ));
            }
            if saved_profile.is_none() && !pushes.is_empty() {
                saved_profile = Some((
                    0,
                    OgphPayload {
                        pushes,
                        asset_shapes: Vec::new(),
                        sim_bytes: Vec::new(),
                    },
                ));
            }
            if let Some((profile, payload)) = saved_profile {
                encode_ogph(&mut buf, profile, &payload)?;
            }
        }
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
        if bytes.is_empty() {
            return Ok(Box::new(Saved::Empty));
        }
        let (header, payload) = decode_ogph(bytes)?;
        let saved = match u32::from(header.profile) {
            0 => Saved::Pushes(payload.pushes),
            #[cfg(feature = "dim3")]
            PROFILE_3D => {
                let built = outside(|| dim3::load(&payload.sim_bytes, &mut lock(&self.0)))?;
                let has_hf = (header.flags & OGPH_FLAG_HAS_HEIGHTFIELD) != 0;
                let source = has_hf.then_some(Restored {
                    sim_bytes: payload.sim_bytes,
                    asset_shapes: payload.asset_shapes,
                });
                Saved::D3(Box::new(built), payload.pushes, source)
            }
            #[cfg(feature = "dim2")]
            PROFILE_2D => {
                let sim = outside(|| dim2::load(&payload.sim_bytes, &mut lock(&self.0)))?;
                Saved::D2(Box::new(sim), payload.pushes)
            }
            other => {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    format!("a {other}D physics world; this engine build lacks that profile"),
                ));
            }
        };
        Ok(Box::new(saved))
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
        let saved = *decoded
            .downcast::<Saved>()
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
        Ok(BlockForm::Entities(out))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        let mut shared = lock(&self.0);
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
        shared.nothing = false;
        let saved = decoded.map(|d| {
            *d.downcast::<Saved>()
                .expect("decoded by PhysicsState::decode")
        });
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
