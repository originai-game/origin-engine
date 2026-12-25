//! Zero-copy in-process rollback snapshot for `og.physics`.
//!
//! `PhysicsRollbackFrame` clones Rapier's simulation sets in memory so every
//! `SharedShape` (`TriMesh`, `HeightField`, `ConvexPolyhedron`, `Polyline`)
//! shares its underlying immutable geometry via `Arc::clone()` — zero bincode
//! serialization and zero asset-shape reconstruction during 60 Hz rollback.

#[cfg(feature = "dim2")]
use crate::PROFILE_2D;
#[cfg(feature = "dim3")]
use crate::PROFILE_3D;
use crate::lock;
use crate::shared::{Push, Shared};
use std::any::Any;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use og_core::IdMap;

/// Immutable in-memory rollback frame stored behind `Arc<dyn Any + Send + Sync>`.
pub(crate) struct PhysicsRollbackFrame {
    pub profile: u8,
    pub pushes: Vec<Push>,
    pub voxels: crate::voxels::Voxels,
    pub stale_meshes: BTreeSet<u64>,
    pub field_edits: IdMap<u64, BTreeSet<u32>>,
    #[cfg(feature = "dim3")]
    pub sim3: Option<Box<crate::dim3::Sim>>,
    #[cfg(feature = "dim2")]
    pub sim2: Option<Box<crate::dim2::Sim>>,
}

/// Captures a rollback frame directly from `shared`.
pub(crate) fn capture(shared: &Shared) -> Arc<dyn Any + Send + Sync> {
    let pushes = shared.pushes.clone();
    let voxels = shared.voxels.clone();
    let (stale_meshes, field_edits) = (shared.stale_meshes.clone(), shared.field_edits.clone());
    #[cfg(feature = "dim3")]
    if let Some(sim) = shared.sim3.as_deref() {
        let cloned = lock(sim).clone_for_rollback();
        return Arc::new(PhysicsRollbackFrame {
            profile: PROFILE_3D as u8,
            pushes,
            voxels,
            stale_meshes,
            field_edits,
            sim3: Some(Box::new(cloned)),
            #[cfg(feature = "dim2")]
            sim2: None,
        });
    }
    #[cfg(feature = "dim2")]
    if let Some(sim) = shared.sim2.as_deref() {
        let cloned = lock(sim).clone_for_rollback();
        return Arc::new(PhysicsRollbackFrame {
            profile: PROFILE_2D as u8,
            pushes,
            voxels,
            stale_meshes,
            field_edits,
            #[cfg(feature = "dim3")]
            sim3: None,
            sim2: Some(Box::new(cloned)),
        });
    }
    Arc::new(PhysicsRollbackFrame {
        profile: 0,
        pushes,
        voxels,
        stale_meshes,
        field_edits,
        #[cfg(feature = "dim3")]
        sim3: None,
        #[cfg(feature = "dim2")]
        sim2: None,
    })
}

/// Restores a rollback frame previously produced by [`capture`] into `shared`.
pub(crate) fn restore(shared: &mut Shared, snap: &dyn Any) -> bool {
    let Some(frame) = snap.downcast_ref::<PhysicsRollbackFrame>() else {
        return false;
    };
    shared.ahead = None;
    shared.travel.clear();
    #[cfg(feature = "dim3")]
    {
        shared.restored = None;
        shared.sim3 = None;
    }
    #[cfg(feature = "dim2")]
    {
        shared.sim2 = None;
    }
    shared.stale_meshes = frame.stale_meshes.clone();
    shared.field_edits = frame.field_edits.clone();
    shared.pushes = frame.pushes.clone();
    shared.voxels = frame.voxels.clone();
    shared.ragdoll_targets.clear();
    shared.garment_poses.clear();
    shared.nothing = false;

    match u32::from(frame.profile) {
        #[cfg(feature = "dim3")]
        PROFILE_3D => {
            if let Some(sim) = frame.sim3.as_deref() {
                shared.sim3 = Some(Arc::new(Mutex::new(Box::new(sim.clone_for_rollback()))));
            }
        }
        #[cfg(feature = "dim2")]
        PROFILE_2D => {
            if let Some(sim) = frame.sim2.as_deref() {
                shared.sim2 = Some(Arc::new(Mutex::new(Box::new(sim.clone_for_rollback()))));
            }
        }
        _ => {}
    }
    true
}
