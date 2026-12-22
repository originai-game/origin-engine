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
    // The halo is ground too: a neighbour's edit beside the edge reaches it.
    let halo = t.layout.cell() * t.layout.halo as f32;
    let half = size * 0.5 + halo;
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
        t.field = Some(cooked.height_field().map_err(|e| e.to_string())?);
    }
    if t.field.as_ref().is_some_and(|d| d.control.is_none()) && t.layout.control > 0 {
        let control = t.control()?.cloned();
        t.field.as_mut().expect("decoded above").control = control;
    }
    Ok(t.field.as_mut().expect("decoded above"))
}

/// A map that cuts nothing is no map, as a terrain made without one.
fn cutting(m: Arc<[u8]>) -> Option<Arc<[u8]>> {
    m.iter().any(|b| *b != 0).then_some(m)
}

/// Replaces a field's hole map whole, its halo's with it; answers the
/// field's cells that changed.
fn set_holes(d: &mut TerrainData, holes: &Arc<[u8]>) -> Result<u32, String> {
    let (own, around) = split_holes(holes.to_vec(), d.columns, d.rows, d.halo_samples())
        .map_err(|e| format!("holes {e}"))?;
    let holes = own.expect("a map was given");
    let changed = match &d.holes {
        Some(old) => old
            .iter()
            .zip(holes.iter())
            .filter(|(a, b)| (**a != 0) != (**b != 0))
            .count(),
        None => holes.iter().filter(|b| **b != 0).count(),
    };
    d.holes = cutting(holes);
    if let Some(h) = &mut d.halo {
        h.holes = around.and_then(cutting);
    }
    Ok(changed as u32)
}

type Region = Option<(Vec2, Vec2)>;

/// Replay can apply several operations before publishing the final field.
pub(super) fn apply_op(t: &mut LoadedTerrain, op: &TerrainEditOp) -> Result<(u32, Region), String> {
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
    t.mark_dirty(region);
    Ok((n, region))
}

pub(super) fn edit_loaded(
    eng: &Engine,
    i: usize,
    op: TerrainEditOp,
) -> Result<TerrainEdit, String> {
    let (touched, region, render, data, collision) = {
        let mut rs = eng.render.borrow_mut();
        let t = &mut rs.terrain.loaded[i];
        let (n, region) = apply_op(t, &op)?;
        t.generation = next_generation();
        (
            n,
            region,
            t.render,
            t.field.clone().expect("edited"),
            t.collision,
        )
    };
    let id = terrain_id(&eng.render.borrow().terrain, i);
    let stamp = op.stamp_id().unwrap_or(0);
    let paint = matches!(&op, TerrainEditOp::Brush(brush) if brush.mode as usize == 4);
    log_of(eng)
        .lock()
        .expect("the edit log")
        .edits
        .push((id, op));
    {
        let mut rs = eng.render.borrow_mut();
        // In place: the renderer builds again only the tiles the edit
        // reaches.
        match region {
            Some((lo, hi)) => rs.scene.edit_terrain(render, data.clone(), lo, hi),
            None => rs.scene.set_terrain(render, data.clone()),
        };
        let RenderState { scene, terrain, .. } = &mut *rs;
        terrain.streamer.edited(i, scene.terrain_tiles(render));
    }
    if collision && !paint {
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
        stamp,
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
        edit_loaded(&eng, i, TerrainEditOp::Brush(b))
    })()
}

pub fn og_terrain_set_holes(world: u32, data: f64, holes: &[u8]) -> Result<TerrainEdit, String> {
    let eng = engine(world)?;
    replay_if_restored(&eng)?;
    let i = index_of(&eng, data)?;
    let holes: Vec<u8> = wire::decode(Some(holes), "holes")?;
    edit_loaded(&eng, i, TerrainEditOp::SetHoles(Arc::from(holes)))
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
