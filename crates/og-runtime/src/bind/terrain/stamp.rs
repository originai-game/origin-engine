//! Terrain stamps (T3): a mesh standing in for the ground where a height
//! field cannot reach (a cliff's face and lip, an arch, an overhang).
//! og.TerrainStamp draws it with its terrain (`super::extract`);
//! `og.terrain.stamp` makes the ground give way to it.
//!
//! The carve is gameplay state, so it is deterministic and replayable:
//! the mesh's triangles are taken into the terrain's own space and
//! rasterised from above over the height samples (carve) or the cells'
//! centres (hole), each point keeping the lowest triangle over it (its
//! underside). What the stamp changes is logged as that patch (a rectangle
//! of the grid and a value per point), not as the mesh: a restore replays
//! it exactly with no mesh loaded, and a stamp's later removal replays the
//! log without it.

use super::{Edit, Engine, GroundId, edit_loaded, index_of, log_of, placement, replay_if_restored};
use crate::host::wire::{TerrainEdit, TerrainStampDesc, TerrainStampMode};
use glam::{DVec3, Mat4, Vec3};
use og_render::terrain_edits::Rect;
use serde_json::Value;

/// `og.terrain.stamp`'s mesh in the terrain's own space: its triangles,
/// placed by the stamp's transform, then into the terrain's.
fn triangles(
    eng: &Engine,
    desc: &TerrainStampDesc,
    given: &Value,
) -> Result<Vec<[Vec3; 3]>, String> {
    let geometry = desc.geometry;
    let rs = eng.render.borrow();
    let mesh = crate::world::assets::index_of(geometry as f64)
        .and_then(|i| rs.geometries.get(i).copied())
        .and_then(|m| rs.scene.mesh(m))
        .ok_or_else(|| {
            format!("TerrainStampDesc.geometry {geometry} is not a loaded geometry with its mesh in memory")
        })?;
    let mesh = crate::bind::modules::mesh_of(mesh);
    let terrain = placement(&given["origin"], &given["quaternion"], &given["scale"]);
    let stamp = placement(
        &given["meshPosition"],
        &given["meshQuaternion"],
        &given["meshScale"],
    );
    let m: Mat4 = terrain.inverse() * stamp;
    let p: Vec<Vec3> = mesh
        .positions
        .iter()
        .map(|v| m.transform_point3(*v))
        .collect();
    Ok(mesh
        .indices
        .iter()
        .filter_map(|t| {
            Some([
                *p.get(t[0] as usize)?,
                *p.get(t[1] as usize)?,
                *p.get(t[2] as usize)?,
            ])
        })
        .collect())
}

/// `og.terrain.stamp` of `desc`, read from `given` (the desc as passed).
pub(crate) fn stamp(
    eng: &Engine,
    desc: &TerrainStampDesc,
    given: &Value,
) -> Result<TerrainEdit, String> {
    replay_if_restored(eng)?;
    let i = index_of(eng, desc.data as f64)?;
    let hole = desc.mode == TerrainStampMode::Hole;
    // The depth is the terrain's own metres, as its heights are.
    let up = placement(&given["origin"], &given["quaternion"], &given["scale"])
        .y_axis
        .truncate()
        .length()
        .max(1e-6);
    // A null depth (a NaN the game passed) is the default, as it was.
    let depth = if desc.depth.is_nan() {
        0.25
    } else {
        desc.depth
    };
    if !(depth >= 0.0 && depth.is_finite()) {
        return Err("TerrainStampDesc.depth must be at least 0".into());
    }
    let triangles = triangles(eng, desc, given)?;
    let (triangles, own, within) = {
        let rs = eng.render.borrow();
        let t = &rs.terrain.loaded[i];
        let own = Rect {
            start: t.layout.start,
            size: [t.layout.columns, t.layout.rows],
        };
        let on_grid = |v: Vec3| {
            let at = t.on_grid(v);
            DVec3::new(at.x, f64::from(v.y), at.y)
        };
        let on: Vec<_> = triangles.iter().map(|t| t.map(on_grid)).collect();
        // A terrain alone in its ground is all of it.
        let within = matches!(t.ground, GroundId::Terrain(_)).then_some(own);
        (on, own, within)
    };
    let (rect, values) = og_render::terrain_stamp::patch(&triangles, hole, depth / up, within)?
        .filter(|(rect, _)| rect.meets(&own))
        .ok_or_else(|| {
            format!(
                "the stamp's mesh ({} triangles) covers none of the terrain's {}: seen from above, it misses the terrain",
                triangles.len(),
                if hole { "cells" } else { "samples" }
            )
        })?;
    let values = values.into();
    edit_loaded(eng, i, Edit::Stamp { hole, rect, values })
}

pub(crate) fn unstamp(eng: &Engine, data: f64, stamp: u32) -> Result<TerrainEdit, String> {
    replay_if_restored(eng)?;
    let i = index_of(eng, data)?;
    let (rect, latest, touched, samples) = {
        let rs = eng.render.borrow();
        let t = &rs.terrain.loaded[i];
        let cell = t.layout.cell();
        let shared = log_of(eng);
        let mut log = shared.lock().expect("the edit log");
        let edits = log
            .grounds
            .get_mut(&t.ground)
            .filter(|e| matches!(e.get(stamp), Some(Edit::Stamp { .. })))
            .ok_or_else(|| format!("the terrain holds no stamp {stamp}"))?;
        let latest = edits.iter().next_back().is_some_and(|(n, _)| n == stamp);
        let edit = edits.remove(stamp).expect("found above");
        let rect = edit.rect(cell);
        let touched = rs
            .terrain
            .loaded
            .iter()
            .filter(|(_, o)| o.ground == t.ground && o.rect().meets(&rect))
            .map(|(k, _)| k)
            .collect();
        let samples = edit.covers();
        (rect, latest, touched, samples)
    };
    // A later smoothing brush can propagate changes outside the stamp.
    super::replay(eng, Some(&touched), latest.then_some(rect))?;
    let (lo, hi) = eng.render.borrow().terrain.loaded[i].range();
    Ok(TerrainEdit {
        samples,
        min_height: lo,
        max_height: hi,
        stamp,
    })
}
