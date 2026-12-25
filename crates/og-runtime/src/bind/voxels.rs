//! `og.voxels`: grids of cells to collide with, kept by the world's physics.

use crate::engine::{engine, running};
use crate::host::wire::{self, FillVoxelsDesc, SetVoxelDesc, VoxelCell, VoxelsDesc};
use glam::Vec3;
use og_ecs::Entity;
use og_physics::PhysicsSystem;

fn physics(world: u32) -> Result<PhysicsSystem, String> {
    let physics = engine(world)?.state.borrow().physics.clone();
    physics.ok_or_else(|| "this engine has no physics".into())
}

fn err(e: og_core::Error) -> String {
    e.reason().to_string()
}

fn grid(handle: f64) -> Result<u64, String> {
    if handle.fract() != 0.0 || !(0.0..9_007_199_254_740_992.0).contains(&handle) {
        return Err(format!("{handle} is not a voxel grid"));
    }
    Ok(handle as u64)
}

pub fn og_voxels_create(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    let d: VoxelsDesc = wire::decode(desc, "desc")?;
    let handle = physics(world)?
        .create_voxels(&og_physics::VoxelsDesc {
            size: [d.size.x, d.size.y, d.size.z],
            cell: d.cell,
            cells: d.cells.unwrap_or_default(),
        })
        .map_err(err)?;
    engine(world)?.assets.borrow_mut().made(
        "Geometry",
        handle,
        "og.voxels.create",
        &[desc.unwrap_or_default()],
    );
    Ok(handle)
}

fn fill(world: u32, handle: f64, lo: [i32; 3], hi: [i32; 3], value: u32) -> Result<(), String> {
    let value = u8::try_from(value).map_err(|_| format!("desc.value is {value}: 0 to 255"))?;
    let grid = grid(handle)?;
    let changed = physics(world)?
        .fill_voxels(grid, lo, hi, value)
        .map_err(err)?;
    crate::bind::agents::with(world, |m| {
        let mut navs = og_core::lock(&m.navs);
        for [lo, hi] in changed {
            navs.ground_changed(grid, lo, hi, value != 0);
        }
    });
    Ok(())
}

pub fn og_voxels_set(world: u32, handle: f64, desc: Option<&[u8]>) -> Result<(), String> {
    let d: SetVoxelDesc = wire::decode(desc, "desc")?;
    let at = [d.x, d.y, d.z];
    fill(world, handle, at, at, d.value)
}

pub fn og_voxels_fill(world: u32, handle: f64, desc: Option<&[u8]>) -> Result<(), String> {
    let d: FillVoxelsDesc = wire::decode(desc, "desc")?;
    let (lo, hi) = (d.min, d.max);
    fill(
        world,
        handle,
        [lo.x, lo.y, lo.z],
        [hi.x, hi.y, hi.z],
        d.value,
    )
}

pub fn og_voxels_get(world: u32, handle: f64, x: i32, y: i32, z: i32) -> u32 {
    let value = physics(world)
        .and_then(|p| p.voxel(grid(handle)?, [x, y, z]).map_err(err))
        .unwrap_or(0);
    value.into()
}

pub fn og_voxels_cell_at(world: u32, entity: f64, point: &[u8]) -> Result<VoxelCell, String> {
    let point: Vec3 = wire::decode(Some(point), "point")?;
    let e = Entity::from_bits(entity as u64);
    let physics = physics(world)?;
    let (collider, placed) = if let Some(f) = running(world) {
        // SAFETY: the frame is published while its system runs, and no game
        // code is called here.
        let ctx = unsafe { f.ctx() };
        // matrix_world does not check that the system may read og.Transform.
        ctx.try_get::<og_physics::Transform>(e).map_err(err)?;
        let collider = ctx.get::<og_physics::Collider>(e).map_err(err)?;
        (collider, ctx.matrix_world(e).map_err(err)?)
    } else {
        let eng = engine(world)?;
        let w = eng.world_ref()?;
        let collider = w.get::<og_physics::Collider>(e).map_err(err)?;
        (collider, w.matrix_world(e).map_err(err)?)
    };
    let ([x, y, z], held) = physics.voxel_at(&collider, placed, point).map_err(err)?;
    Ok(VoxelCell {
        x,
        y,
        z,
        inside: held.is_some(),
        value: held.unwrap_or(0).into(),
    })
}

/// `og.voxels.destroy`: a snapshot that holds the grid still does, and a
/// restore makes it again.
pub fn og_voxels_destroy(world: u32, handle: f64) -> Result<(), String> {
    let (eng, physics, h) = (engine(world)?, physics(world)?, grid(handle)?);
    physics.voxel(h, [0; 3]).map_err(err)?;
    crate::world::assets::refuse_named(&eng, "og.voxels.destroy", "grid", &["Geometry"], &[h])?;
    let over = crate::bind::agents::with(world, |m| og_core::lock(&m.navs).over(h));
    if let Some(nav) = over.flatten() {
        return Err(format!(
            "og.voxels.destroy: navigation {nav} (og.nav.fromVoxels) is over the grid; og.nav.destroy it first"
        ));
    }
    physics.destroy_voxels(h).map_err(err)
}
