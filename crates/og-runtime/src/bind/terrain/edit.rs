//! Terrain edits: the brush, stamps and layers.

use super::*;

/// An edit after boundary decoding; stamp patches are native save-log data.
pub(super) enum Edit {
    Brush(TerrainBrush),
    Stamp(Value),
}

impl Edit {
    pub(super) fn from_log(value: Value) -> Result<Self, String> {
        if value.get("stamp").is_some() {
            return Ok(Self::Stamp(value));
        }
        let bytes = wire::encode_value(&wire::WireValue::from(value));
        wire::decode(Some(&bytes), "brush").map(Self::Brush)
    }

    fn logged(&self) -> Value {
        match self {
            Self::Brush(b) => b.to_json(),
            Self::Stamp(p) => p.clone(),
        }
    }
}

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
    if t.field.is_none() {
        let cooked = t
            .cooked
            .as_ref()
            .ok_or("runtime terrain is missing its heightfield")?;
        t.field = Some(cooked.field().map_err(|e| e.to_string())?);
    } else if let (Some(field), Some(cooked)) = (t.field.as_mut(), t.cooked.as_ref())
        && field.control.is_none()
        && cooked.layout.control > 0
    {
        field.control = cooked.splat_control().map_err(|e| e.to_string())?;
    }
    t.edited = true;
    t.generation = next_generation();
    let d = t.field.as_mut().expect("decoded above");
    let touched = og_render::terrain_edit::apply(
        d,
        &og_render::terrain_edit::Brush {
            mode: mode as u32,
            center,
            radius,
            falloff,
            strength,
            layer: b.layer as usize,
            pages: t.layers.len().div_ceil(4).max(1),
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

/// Applies a brush or a stamp's patch to loaded terrain `i` (and logs it
/// and hands its heights to physics, unless replaying).
pub(super) fn edit_loaded(
    eng: &Engine,
    i: usize,
    b: &Edit,
    log: bool,
) -> Result<TerrainEdit, String> {
    {
        let (touched, snapshot, collision) = {
            let mut rs = eng.render.borrow_mut();
            let t = &mut rs.terrain.loaded[i];
            let (n, region) = if let Edit::Stamp(patch) = b {
                if t.field.is_none() {
                    let cooked = t
                        .cooked
                        .as_ref()
                        .ok_or("runtime terrain is missing its heightfield")?;
                    t.field = Some(cooked.field().map_err(|e| e.to_string())?);
                }
                let res = stamp::apply(t.field.as_mut().expect("decoded above"), patch)?;
                t.edited = true;
                t.generation = next_generation();
                res
            } else {
                let Edit::Brush(brush) = b else {
                    unreachable!()
                };
                let (n, lo, hi) = apply(t, brush)?;
                (n, Some((lo, hi)))
            };
            let snapshot = (t.render, t.field.clone().expect("edited"), region);
            (n, snapshot, t.collision)
        };
        if log {
            let id = terrain_id(&eng.render.borrow().terrain, i);
            log_of(eng)
                .lock()
                .expect("the edit log")
                .edits
                .push((id, b.logged().to_string()));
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
        let paint = matches!(b, Edit::Brush(brush) if brush.mode as usize == 4);
        if collision && log && !paint {
            match region {
                // Physics rebuilds only the chunks of its colliders under it.
                Some((lo, hi)) => edit_heightfield(eng, GEOMETRY_BASE + i as u64, &data, lo, hi)?,
                None => set_heightfield(eng, GEOMETRY_BASE + i as u64, &data)?,
            }
        }
        let (lo, hi) = data.range();
        let stamp = match b {
            Edit::Brush(_) => 0,
            Edit::Stamp(patch) => patch["stamp"].as_u64().unwrap_or(0) as u32,
        };
        Ok(TerrainEdit {
            samples: touched,
            min_height: lo,
            max_height: hi,
            stamp,
        })
    }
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
        edit_loaded(&eng, i, &Edit::Brush(b), true)
    })()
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

fn layer_desc(l: &TerrainLayer) -> TerrainLayerDesc {
    TerrainLayerDesc {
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
            .map(layer_desc)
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
        let t = &mut rs.terrain.loaded[i];
        let count = t.layers.len();
        let l = t
            .layers
            .get_mut(index as usize)
            .ok_or_else(|| format!("layer {index}: the terrain has {count} layer(s)"))?;
        // Its textures stay.
        *l = TerrainLayer {
            albedo: l.albedo,
            normal: l.normal,
            ..super::layer_from_desc(&v)
        };
        Ok(())
    })() {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}
