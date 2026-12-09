//! Terrain edits: the brush, stamps, hole maps and layers.

use super::*;

/// Applies a brush to a terrain's data; answers the samples it touched
/// and the rectangle of the terrain's space it can have changed.
pub(crate) fn apply(t: &mut LoadedTerrain, b: &TerrainBrush) -> Result<(u32, Vec2, Vec2), String> {
    // raise, lower, flatten, smooth, paint, hole, fill.
    let mode = b.mode as usize;
    let m = placed(b.origin, b.quaternion, b.scale);
    let (along, up) = scales(m);
    let world_center = b.center;
    let center = m.inverse().transform_point3(world_center);
    let world_radius = b.radius;
    let world_strength = b.strength;
    // In the terrain's space: the radius across it, raise and lower up it.
    let radius = world_radius / along;
    let strength = if mode <= 1 {
        world_strength / up
    } else {
        world_strength
    };
    let falloff = b.falloff;
    if !(world_radius > 0.0 && radius.is_finite() && world_strength >= 0.0 && strength.is_finite())
    {
        return Err("TerrainBrush.radius must be positive and strength at least 0".into());
    }
    let size = t.size();
    let c = Vec2::new(center.x, center.z);
    let half = size * 0.5;
    let (lo, hi) = (c - Vec2::splat(radius), c + Vec2::splat(radius));
    if c.x + radius < -half.x
        || c.x - radius > half.x
        || c.y + radius < -half.y
        || c.y - radius > half.y
    {
        return Err(format!(
            "the brush at ({}, {}) with radius {world_radius} misses the terrain ({} × {} m of its own space around ({}, {}))",
            world_center.x, world_center.z, size.x, size.y, m.w_axis.x, m.w_axis.z
        ));
    }
    if mode == 4 {
        let layer = b.layer;
        if layer as usize >= t.layers.len().max(1)
            || layer as usize >= og_render::MAX_TERRAIN_LAYERS
        {
            return Err(format!(
                "TerrainBrush.layer {layer}: the terrain has {} layer(s)",
                t.layers.len()
            ));
        }
    }
    let pages = t.layers.len().div_ceil(4).max(1);
    let d = whole_field(t)?;
    let touched = og_render::terrain_edit::apply(
        d,
        &og_render::terrain_edit::Brush {
            mode: mode as u32,
            center,
            radius,
            falloff,
            strength,
            layer: b.layer as usize,
            pages,
        },
    );
    Ok((touched, lo, hi))
}

/// Loaded terrain `i`'s asset id, as the edit log names it.
pub(super) fn terrain_id(t: &TerrainState, i: usize) -> String {
    t.by_id
        .iter()
        .find(|(_, k)| **k == i)
        .map(|(id, _)| id.clone())
        .unwrap_or_default()
}

/// The whole field of `t` in memory, decoded from its cook the first time:
/// its heights and holes, and its control map with them. A terrain loaded
/// with collision holds its heights alone until its first edit, whichever
/// kind that is; the edited field is what the renderer then draws from, so
/// one without its control map would lose its layers' blend.
fn whole_field(t: &mut LoadedTerrain) -> Result<&mut TerrainData, String> {
    if t.field.is_none() {
        let cooked = t
            .cooked
            .as_ref()
            .ok_or("runtime terrain is missing its heightfield")?;
        t.field = Some(cooked.field().map_err(|e| e.to_string())?);
    }
    if let (Some(field), Some(cooked)) = (t.field.as_mut(), t.cooked.as_ref())
        && field.control.is_none()
        && cooked.layout.control > 0
    {
        field.control = cooked.splat_control().map_err(|e| e.to_string())?;
    }
    Ok(t.field.as_mut().expect("decoded above"))
}

/// Replaces a field's hole map whole; answers the cells that changed.
fn set_holes(d: &mut TerrainData, holes: &Arc<[u8]>) -> Result<u32, String> {
    let cells = (d.columns as usize - 1) * (d.rows as usize - 1);
    if holes.len() != cells {
        return Err(format!(
            "holes has {} bytes; ({} - 1) x ({} - 1) cells take {cells}",
            holes.len(),
            d.columns,
            d.rows
        ));
    }
    let changed = match &d.holes {
        Some(old) => old
            .iter()
            .zip(holes.iter())
            .filter(|(a, b)| (**a != 0) != (**b != 0))
            .count(),
        None => holes.iter().filter(|b| **b != 0).count(),
    };
    // A map that cuts nothing is no map, as a terrain made without one.
    d.holes = holes.iter().any(|b| *b != 0).then(|| holes.clone());
    Ok(changed as u32)
}

/// Applies a logged edit to loaded terrain `i` (and logs it and hands its
/// heights to physics, unless replaying).
pub(super) fn edit_loaded(
    eng: &Engine,
    i: usize,
    op: &TerrainEditOp,
    log: bool,
) -> Result<TerrainEdit, String> {
    let (touched, snapshot, collision) = {
        let mut rs = eng.render.borrow_mut();
        let t = &mut rs.terrain.loaded[i];
        // The points it changed and the rectangle of the terrain's space
        // they are in (`None`: anywhere in it).
        let (n, region) = match op {
            TerrainEditOp::Brush(brush) => {
                let (n, lo, hi) = apply(t, brush)?;
                (n, Some((lo, hi)))
            }
            TerrainEditOp::Stamp { patch, .. } => {
                let patch = patch.as_ref().ok_or("a stamp taken back is not applied")?;
                let d = whole_field(t)?;
                (patch.apply(d)?, Some(patch.region(d)))
            }
            TerrainEditOp::SetHoles(holes) => (set_holes(whole_field(t)?, holes)?, None),
        };
        t.edited = true;
        t.generation = next_generation();
        t.mark_dirty(region);
        let snapshot = (t.render, t.field.clone().expect("edited"), region);
        (n, snapshot, t.collision)
    };
    if log {
        let id = terrain_id(&eng.render.borrow().terrain, i);
        log_of(eng)
            .lock()
            .expect("the edit log")
            .edits
            .push((id, op.clone()));
    }
    let (render, data, region) = snapshot;
    {
        let mut rs = eng.render.borrow_mut();
        // In place: the renderer builds again only the tiles the edit
        // reaches.
        match region {
            Some((lo, hi)) => rs.scene.edit_terrain(render, data.clone(), lo, hi),
            None => rs.scene.set_terrain(render, data.clone()),
        };
        rs.terrain.streamer.forget(i);
    }
    // A replay registers the final heights once (`replay_if_restored`).
    let paint = matches!(op, TerrainEditOp::Brush(brush) if brush.mode as usize == 4);
    if collision && log && !paint {
        match region {
            // Physics rebuilds only the chunks of its colliders under it.
            Some((lo, hi)) => edit_heightfield(eng, GEOMETRY_BASE + i as u64, &data, lo, hi)?,
            None => set_heightfield(eng, GEOMETRY_BASE + i as u64, &data)?,
        }
    }
    let (lo, hi) = data.range();
    Ok(TerrainEdit {
        samples: touched,
        min_height: lo,
        max_height: hi,
        stamp: op.stamp_id().unwrap_or(0),
    })
}

pub fn og_terrain_edit(
    world: u32,
    data: f64,
    brush: Option<&[u8]>,
) -> Result<crate::host::wire::TerrainEdit, String> {
    (|| {
        let eng = engine(world)?;
        replay_if_restored(&eng)?;
        let i = index_of(&eng, data)?;
        let b = wire::decode(brush, "brush")?;
        edit_loaded(&eng, i, &TerrainEditOp::Brush(b), true)
    })()
}

pub fn og_terrain_set_holes(world: u32, data: f64, holes: &[u8]) -> Result<TerrainEdit, String> {
    let eng = engine(world)?;
    replay_if_restored(&eng)?;
    let i = index_of(&eng, data)?;
    let holes: Vec<u8> = wire::decode(Some(holes), "holes")?;
    edit_loaded(&eng, i, &TerrainEditOp::SetHoles(Arc::from(holes)), true)
}

pub fn og_terrain_stamp(world: u32, desc: Option<&[u8]>) -> Result<TerrainEdit, String> {
    (|| {
        let eng = engine(world)?;
        let d: TerrainStampDesc = wire::decode(desc, "desc")?;
        let given = wire::decode::<wire::WireValue>(desc, "desc")?.to_json();
        // The transforms are read from the desc as given: a quaternion
        // without `w` (or a null member) reads as the stamp always read it.
        stamp::stamp(&eng, &d, &given)
    })()
}

pub fn og_terrain_unstamp(world: u32, data: f64, stamp: u32) -> Result<TerrainEdit, String> {
    (|| stamp::unstamp(&*engine(world)?, data, stamp))()
}

/// A layer texture's handle as og.load.texture answered it (0: none).
fn texture_handle(rs: &RenderState, texture: Option<og_render::TextureHandle>) -> u64 {
    texture
        .and_then(|t| rs.textures.iter().position(|h| *h == t))
        .map_or(0, handle)
}

fn layer_desc(rs: &RenderState, l: &TerrainLayer) -> TerrainLayerDesc {
    TerrainLayerDesc {
        albedo: texture_handle(rs, l.albedo),
        normal: texture_handle(rs, l.normal),
        color: Color {
            r: l.color.x,
            g: l.color.y,
            b: l.color.z,
        },
        roughness: l.roughness,
        tile: l.tile,
        triplanar: l.triplanar,
        normal_strength: l.normal_strength,
        slope_min: l.slope[0],
        slope_max: l.slope[1],
        slope_fade: l.slope_fade,
        altitude_min: l.altitude[0],
        altitude_max: l.altitude[1],
        altitude_fade: l.altitude_fade,
        anti_tiling: l.anti_tiling,
        height_contrast: l.height_contrast,
        cover: l.cover,
        macro_tint: l.macro_tint,
        macro_color: Color {
            r: l.macro_color.x,
            g: l.macro_color.y,
            b: l.macro_color.z,
        },
        macro_relief: l.macro_relief,
        displacement: l.displacement,
        cell_variation: l.cell_variation,
        surface_only: l.surface_only,
        detail: l.detail,
        detail_strength: l.detail_strength,
    }
}

pub fn og_terrain_layer(
    world: u32,
    data: f64,
    index: u32,
) -> Result<crate::host::wire::TerrainLayerDesc, String> {
    (|| {
        let eng = engine(world)?;
        let i = index_of(&eng, data)?;
        let rs = eng.render.borrow();
        let t = &rs.terrain.loaded[i];
        t.layers
            .get(index as usize)
            .map(|l| layer_desc(&rs, l))
            .ok_or_else(|| format!("layer {index}: the terrain has {} layer(s)", t.layers.len()))
    })()
}

pub fn og_terrain_set_layer(
    world: u32,
    data: f64,
    index: u32,
    layer: Option<&[u8]>,
) -> Result<(), String> {
    match (|| -> Result<(), String> {
        let eng = engine(world)?;
        let i = index_of(&eng, data)?;
        let v: TerrainLayerDesc = wire::decode(layer, "layer")?;
        let mut rs = eng.render.borrow_mut();
        let new = super::layer_from_desc(&rs, &v)?;
        let t = &mut rs.terrain.loaded[i];
        let count = t.layers.len();
        let l = t
            .layers
            .get_mut(index as usize)
            .ok_or_else(|| format!("layer {index}: the terrain has {count} layer(s)"))?;
        *l = new;
        Ok(())
    })() {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}
