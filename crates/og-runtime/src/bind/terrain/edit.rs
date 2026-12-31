//! Terrain edits: the brush, stamps, hole maps and layers.

use super::*;

/// og.terrain.edit's brush on the grid of `t`'s ground.
fn brush(t: &LoadedTerrain, b: &TerrainBrush) -> Result<Edit, String> {
    let m = placed(b.origin, b.quaternion, b.scale);
    let (along, up) = scales(m);
    let center = m.inverse().transform_point3(b.center);
    // raise, lower, flatten, smooth, paint, hole, fill.
    let mode = b.mode as u32;
    // In the terrain's space: the radius across it, raise and lower up it.
    let radius = b.radius / along;
    let strength = if mode <= 1 {
        b.strength / up
    } else {
        b.strength
    };
    if !(b.radius > 0.0 && radius.is_finite() && b.strength >= 0.0 && strength.is_finite()) {
        return Err("TerrainBrush.radius must be positive and strength at least 0".into());
    }
    let size = t.size();
    // The halo is ground too: a neighbour's edit beside the edge reaches it.
    let half = size * 0.5 + t.layout.cell() * t.layout.halo as f32;
    if center.x + radius < -half.x
        || center.x - radius > half.x
        || center.z + radius < -half.y
        || center.z - radius > half.y
        || !center.is_finite()
    {
        return Err(format!(
            "the brush at ({}, {}) with radius {} misses the terrain ({} × {} m of its own space around ({}, {}))",
            b.center.x, b.center.z, b.radius, size.x, size.y, m.w_axis.x, m.w_axis.z
        ));
    }
    if mode == 4
        && (b.layer as usize >= t.layers.len().max(1)
            || b.layer as usize >= og_render::MAX_TERRAIN_LAYERS)
    {
        return Err(format!(
            "TerrainBrush.layer {}: the terrain has {} layer(s)",
            b.layer,
            t.layers.len()
        ));
    }
    Ok(Edit::Brush(og_render::terrain_edit::Brush {
        mode,
        center: t.on_grid(center),
        height: center.y,
        radius,
        falloff: b.falloff,
        strength,
        layer: b.layer as usize,
    }))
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

/// Makes `edit` on `t`'s field; answers the points of its own it covered.
/// Replay applies several before publishing the final field.
pub(super) fn apply_edit(t: &mut LoadedTerrain, edit: &Edit) -> Result<u32, String> {
    let pages = t.layers.len().div_ceil(4).max(1);
    let n = edit.apply(whole_field(t)?, pages);
    t.edited = true;
    let (lo, hi) = t.local(&edit.rect(t.layout.cell()));
    t.mark_dirty(lo, hi);
    Ok(n)
}

/// Logs `edit`, made through terrain `i`, and makes it on every loaded
/// terrain of its ground that it touches.
pub(super) fn edit_loaded(eng: &Engine, i: usize, edit: Edit) -> Result<TerrainEdit, String> {
    let paint = matches!(&edit, Edit::Brush(b) if b.mode == 4);
    let mut samples = 0;
    let mut fields = Vec::new();
    {
        let mut rs = eng.render.borrow_mut();
        let RenderState { scene, terrain, .. } = &mut *rs;
        let ground = terrain.loaded[i].ground.clone();
        let rect = edit.rect(terrain.loaded[i].layout.cell());
        let touched: Vec<usize> = terrain
            .loaded
            .iter()
            .filter(|(_, t)| t.ground == ground && t.rect().meets(&rect))
            .map(|(k, _)| k)
            .collect();
        for k in touched {
            let t = &mut terrain.loaded[k];
            let (lo, hi) = t.local(&rect);
            let place = t.place(lo, hi);
            let n = apply_edit(t, &edit)?;
            if k == i {
                samples = n;
            }
            t.generation = next_generation();
            let data = t.field.clone().expect("edited");
            // In place: the renderer builds again only the tiles the edit
            // reaches.
            scene.edit_terrain(t.render, data.clone(), lo, hi);
            let held = scene.terrain_tiles(t.render);
            terrain.streamer.edited(k, held, Some(place));
            if t.collision {
                fields.push((k, (!paint).then_some(data), lo, hi));
            }
        }
    }
    // Physics rebuilds only the chunks of its colliders under it.
    for (k, data, lo, hi) in fields {
        if let Some(data) = data {
            edit_heightfield(eng, GEOMETRY_BASE + k as u64, &data, lo, hi)?;
        }
        ground::set(eng, k)?;
    }
    let rs = eng.render.borrow();
    let t = &rs.terrain.loaded[i];
    let shared = log_of(eng);
    let mut log = shared.lock().expect("the edit log");
    log.last += 1;
    let number = log.last;
    let stamp = matches!(edit, Edit::Stamp { .. });
    log.grounds
        .entry(t.ground.clone())
        .or_insert_with(|| Edits::new(t.layout.cell(), t.layers.len()))
        .insert(number, edit);
    let (lo, hi) = t.range();
    Ok(TerrainEdit {
        samples,
        min_height: lo,
        max_height: hi,
        stamp: if stamp { number } else { 0 },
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
        let edit = self::brush(&eng.render.borrow().terrain.loaded[i], &b)?;
        edit_loaded(&eng, i, edit)
    })()
}

pub fn og_terrain_set_holes(world: u32, data: f64, holes: &[u8]) -> Result<TerrainEdit, String> {
    let eng = engine(world)?;
    replay_if_restored(&eng)?;
    let i = index_of(&eng, data)?;
    let holes: Vec<u8> = wire::decode(Some(holes), "holes")?;
    let rect = {
        let rs = eng.render.borrow();
        let l = &rs.terrain.loaded[i].layout;
        split_holes(holes.clone(), l.columns, l.rows, l.halo).map_err(|e| format!("holes {e}"))?;
        let samples = rs.terrain.loaded[i].rect();
        Rect {
            size: samples.size.map(|n| n - 1),
            ..samples
        }
    };
    let cells = holes.into();
    edit_loaded(&eng, i, Edit::Holes { rect, cells })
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
        .and_then(|t| rs.textures.position(&t))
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
        directed: l.directed,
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
        bedding: l.bedding,
        surface_only: l.surface_only,
        detail: l.detail,
        detail_strength: l.detail_strength,
        surface_tag: l.surface_tag,
        // Everything else its ground says stands in `soft`.
        ground: (l.soft.powder).then_some(crate::host::wire::TerrainGround::Snow),
        soft: crate::host::wire::TerrainSoftDesc {
            depth: Some(l.soft.depth),
            firmness: Some(l.soft.firmness),
            rim: Some(l.soft.rim),
            recovery: Some(l.soft.recovery),
            print: Some(l.soft.print),
            clods: Some(l.soft.clods),
            slope: Some(l.soft.slope),
            dust: Some(l.soft.dust),
            dark: Some(l.pressed.dark),
            gloss: Some(l.pressed.gloss),
        },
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
        drop(rs);
        crate::world::assets::numbers::changed(&eng, i);
        ground::set(&eng, i)
    })() {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}
