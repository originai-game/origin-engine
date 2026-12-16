//! A frame's 2D batch: the scene's sprites, text and tiles as sorted runs of instances.

use super::*;

/// The world rectangle an orthographic camera sees (for culling tiles).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ViewRect {
    pub min: Vec2,
    pub max: Vec2,
}

/// Appends the instances of a tile layer's chunks inside `view` and
/// touching `frustum` (each that is given), per repeat (repeats only with
/// `view`), and returns (quads, chunks). `lit`: the tiles take the 2D light
/// map as a lit sprite does (`build`'s `lit`).
pub(super) fn tile_instances(
    layer: &TileLayer,
    view: Option<ViewRect>,
    frustum: Option<&crate::frame::Frustum>,
    lit: f32,
    out: &mut Vec<SpriteInstance>,
    mut gpu: Option<(usize, &mut Vec<crate::tiles_gpu::TileDraw>)>,
) -> (u32, u32) {
    // Transform the view's corners into tile space. The bounding box is
    // conservative for rotated/sheared maps and keeps repeats local too.
    let basis = glam::Mat2::from_cols(layer.axes[0].truncate(), layer.axes[1].truncate());
    let view = view.and_then(|v| {
        if basis.determinant().abs() <= 1e-12 {
            return None;
        }
        let inv = basis.inverse();
        let mut bounds = ViewRect {
            min: Vec2::splat(f32::MAX),
            max: Vec2::splat(f32::MIN),
        };
        for p in [
            v.min,
            Vec2::new(v.min.x, v.max.y),
            v.max,
            Vec2::new(v.max.x, v.min.y),
        ] {
            let p = inv * (p - layer.origin.truncate());
            bounds.min = bounds.min.min(p);
            bounds.max = bounds.max.max(p);
        }
        Some(bounds)
    });
    let mut offsets: Vec<Vec2> = vec![Vec2::ZERO];
    if let Some(v) = view {
        // Repeats: every copy of the layer that can touch the view.
        let mut bounds = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for c in layer.chunks.iter() {
            bounds.0 = bounds.0.min(c.min);
            bounds.1 = bounds.1.max(c.max);
        }
        for axis in 0..2 {
            let Some(period) = layer.repeat[axis].filter(|p| *p > 0.0) else {
                continue;
            };
            let lo = (v.min[axis] - bounds.1[axis]) / period;
            let hi = (v.max[axis] - bounds.0[axis]) / period;
            let (lo, hi) = (lo.floor() as i64, hi.ceil() as i64);
            let mut next = Vec::new();
            for o in &offsets {
                for k in lo.max(-4096)..=hi.min(lo.max(-4096) + 4096) {
                    let mut n = *o;
                    n[axis] = k as f32 * period;
                    next.push(n);
                }
            }
            offsets = next;
        }
    }
    let (mut quads, mut chunks) = (0u32, 0u32);
    for off in offsets {
        let at = off;
        for (chunk, c) in layer.chunks.iter().enumerate() {
            if let Some(v) = view
                && (at.x + c.max.x < v.min.x
                    || at.x + c.min.x > v.max.x
                    || at.y + c.max.y < v.min.y
                    || at.y + c.min.y > v.max.y)
            {
                continue;
            }
            if let Some(f) = frustum {
                let (lo, hi) = chunk_box(layer, at, c);
                if !f.intersects_box(lo, hi) {
                    continue;
                }
            }
            chunks += 1;
            if let Some((layer, draws)) = &mut gpu {
                draws.push(crate::tiles_gpu::TileDraw {
                    layer: *layer,
                    chunk,
                    offset: off,
                    lit,
                });
                quads += c.quads.len() as u32;
                continue;
            }
            let first = out.len();
            for q in &c.quads {
                let p = layer.origin
                    + layer.axes[0] * (at.x + q.min.x)
                    + layer.axes[1] * (at.y + q.min.y);
                out.push(SpriteInstance {
                    position_rotation: [p.x, p.y, p.z, 0.0],
                    size_anchor: [q.size.x, q.size.y, 0.0, 0.0],
                    uv_rect: q.uv,
                    color: layer.color,
                    flash: NO_FLASH,
                    fx: [0.0, lit, 0.0],
                    ground: layer.axes[0].extend(0.0).to_array(),
                    layer: 0,
                    facing: FACING_AFFINE,
                    outline: layer.axes[1].extend(0.0).to_array(),
                    outline_color: [0; 4],
                });
            }
            for a in &c.animated {
                let total: f32 = a.durations.iter().sum();
                if total <= 0.0 || a.uvs.is_empty() {
                    continue;
                }
                let mut t = layer.time.rem_euclid(total);
                let mut frame = 0;
                for (i, d) in a.durations.iter().enumerate() {
                    if t < *d {
                        frame = i;
                        break;
                    }
                    t -= d;
                    frame = i;
                }
                if let Some(inst) = out.get_mut(first + a.quad as usize) {
                    inst.uv_rect = a.uvs[frame.min(a.uvs.len() - 1)];
                }
            }
            quads += c.quads.len() as u32;
        }
    }
    (quads, chunks)
}

/// The world box of chunk `c` of `layer` placed at `at` (a repeat's
/// offset, local units): the bounds of its four corners.
fn chunk_box(layer: &TileLayer, at: Vec2, c: &crate::TileChunk) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (x, y) in [
        (c.min.x, c.min.y),
        (c.max.x, c.min.y),
        (c.min.x, c.max.y),
        (c.max.x, c.max.y),
    ] {
        let p = layer.origin + layer.axes[0] * (at.x + x) + layer.axes[1] * (at.y + y);
        lo = lo.min(p);
        hi = hi.max(p);
    }
    (lo, hi)
}

/// Where a drawable's place in its layer comes from: a key of its own, or
/// its depth from the eye (back to front: a faced sprite without a key
/// that is not a billboard).
#[derive(Clone, Copy)]
enum Order {
    Fixed(f32),
    Depth(Vec3),
}

/// Which cameras draw a drawable: those that draw scene sprite `i` (its
/// layers, and its bounds in the eye's frustum), those whose mask admits
/// sprite `i`'s layers (its drop shadow: never culled), those whose mask
/// shares a bit with these layers (a 2D particle), or every one (text and
/// sprite meshes).
#[derive(Clone, Copy)]
enum Owner {
    Sprite(u32),
    ShadowOf(u32),
    Layers(u32),
    All,
}

/// What a drawable counts as in [`SpriteFrame`]'s counts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Sprite,
    Shadow,
    Glyph,
    Mesh,
}

/// The sort key of a drawable in its pass: (layer, order, source, tone),
/// ties in submission order (`seq`), as a stable sort of the frame's
/// drawables in submission order leaves them.
#[derive(Clone, Copy)]
struct SortKey {
    layer: i32,
    order: f32,
    source: RunSource,
    untonemapped: bool,
    seq: u32,
}

fn cmp_key(a: &SortKey, b: &SortKey) -> std::cmp::Ordering {
    a.layer
        .cmp(&b.layer)
        .then(a.order.total_cmp(&b.order))
        .then(a.source.cmp(&b.source))
        .then(a.untonemapped.cmp(&b.untonemapped))
        .then(a.seq.cmp(&b.seq))
}

/// A drawable of the shared, sorted section: its key, who draws it and its
/// instance in the frame's buffer (`u32::MAX`: a sprite mesh, its own
/// corners).
#[derive(Clone, Copy)]
struct Shared {
    key: SortKey,
    owner: Owner,
    kind: Kind,
    slot: u32,
}

/// A drawable each pass places itself: a faced sprite keyed by its depth
/// from the pass's eye.
struct Local {
    key: SortKey,
    at: Vec3,
    owner: Owner,
    inst: SpriteInstance,
}

/// A billboard ([`SpriteFrame::billboards`]): who draws it, where its depth
/// is measured from, its layer, source and instance, and whether it is
/// text.
struct Board {
    owner: Owner,
    at: Vec3,
    layer: i32,
    source: RunSource,
    inst: SpriteInstance,
    glyph: bool,
}

/// A frame's sprites, 2D particles and text as every pass that draws them
/// shares them ([`prepare`]): the instances that look the same from any
/// eye are in the frame's buffer once, sorted, so each pass ([`select`])
/// draws ranges of them and places only what depends on its eye (faced
/// sprites keyed by depth, billboards, tiles) after them.
#[derive(Default)]
pub(crate) struct SpriteSet {
    /// The scene's textures (for the tile layers' handles).
    texture_count: usize,
    /// Per scene sprite: its layers and, drawn non-empty, its bounds (the
    /// sphere round its anchor, its outline included).
    masks: Vec<u32>,
    bounds: Vec<Option<(Vec3, f32)>>,
    /// The sorted section ([`cmp_key`]).
    shared: Vec<Shared>,
    /// The glowing ones, again, by source (ties in submission order), each
    /// with its instance in the buffer.
    glow: Vec<(RunSource, Owner, u32)>,
    locals: Vec<Local>,
    boards: Vec<Board>,
    board_shadows: Vec<(Owner, RunSource, SpriteInstance)>,
    /// The first submission place of the 2D particles simulated in
    /// compute (one each, after the CPU's particles).
    gpu_seq: u32,
    mesh_ranges: Vec<(u32, u32)>,
    /// The 2D particles whose texture array is not uploaded or too small,
    /// with their layers: an error for a pass that draws them.
    errors: Vec<(u32, RenderError)>,
}

impl SpriteSet {
    fn clear(&mut self, texture_count: usize) {
        self.texture_count = texture_count;
        self.masks.clear();
        self.bounds.clear();
        self.shared.clear();
        self.glow.clear();
        self.locals.clear();
        self.boards.clear();
        self.board_shadows.clear();
        self.gpu_seq = 0;
        self.mesh_ranges.clear();
        self.errors.clear();
    }
}

/// Reusable per-pass scratch storage for [`select`].
#[derive(Default)]
pub(crate) struct SelectScratch {
    seen: Vec<Seen>,
}

/// Reusable CPU scratch storage and sort-key permutation cache across frames.
#[derive(Default)]
pub(crate) struct SpriteScratch {
    pub instances: Vec<SpriteInstance>,
    pub set: SpriteSet,
    raw: Vec<SpriteInstance>,
    glowing: Vec<(RunSource, Owner, SpriteInstance)>,
    prev_keys: Vec<SortKey>,
    prev_order: Vec<u32>,
    shared_scratch: Vec<Shared>,
    pub select: SelectScratch,
}

/// The view-independent half of a pass's 2D batch: validates the scene's
/// sprites, 2D particles (`extra`) and texts and makes their instances,
/// appending to `instances` the sorted section and the glowing ones (see
/// [`SpriteSet`]). `gpu_systems` is how many 2D particle systems are
/// simulated in compute; `array_layers(a)` the layers of an uploaded
/// texture array (`None`: not uploaded or removed); `lit(layer, light
/// mask)` is the light map a receiver takes, 0 unlit, else 1 + its strip
/// (`light2d::LightSlots`). A sprite or particle drawn from an array
/// ([`RenderScene::sprite_arrays`]) joins its array's run, and the glow
/// pass by array when it glows.
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare(
    scene: &RenderScene,
    texture_count: usize,
    array_layers: impl Fn(TextureArrayHandle) -> Option<u32>,
    extra: &[ExtraSprite],
    gpu_systems: usize,
    lit: impl Fn(i32, u32) -> f32,
    scratch: &mut SpriteScratch,
    instances: &mut Vec<SpriteInstance>,
) -> Result<(), RenderError> {
    // Per-sprite effects by index (the last entry for an index wins).
    let mut fx: HashMap<u32, &crate::SpriteFx> = HashMap::new();
    for f in &scene.sprite.sprite_fx {
        if f.sprite as usize >= scene.sprite.sprites.len() {
            return Err(RenderError::InvalidHandle(format!(
                "sprite_fx: sprite {} of {}",
                f.sprite,
                scene.sprite.sprites.len()
            )));
        }
        fx.insert(f.sprite, f);
    }
    let mut order: HashMap<u32, f32> = HashMap::new();
    for o in &scene.sprite.sprite_order {
        if o.sprite as usize >= scene.sprite.sprites.len() {
            return Err(RenderError::InvalidHandle(format!(
                "sprite_order: sprite {} of {}",
                o.sprite,
                scene.sprite.sprites.len()
            )));
        }
        order.insert(o.sprite, if o.key.is_finite() { o.key } else { 0.0 });
    }
    // Sprites drawn from texture arrays, by index (the last entry wins).
    let arrays = array_entries(
        &scene.sprite.sprite_arrays,
        scene.sprite.sprites.len(),
        "sprite",
        &array_layers,
    )?;
    // Drop shadows by sprite index (the last entry wins), under a sun.
    let mut shadows: HashMap<u32, (f32, crate::ShadowGround)> = HashMap::new();
    for s in &scene.sprite.sprite_shadows {
        if s.sprite as usize >= scene.sprite.sprites.len() {
            return Err(RenderError::InvalidHandle(format!(
                "sprite_shadows: sprite {} of {}",
                s.sprite,
                scene.sprite.sprites.len()
            )));
        }
        shadows.insert(s.sprite, (s.opacity.clamp(0.0, 1.0), s.ground));
    }
    let ground =
        shadow_ground(scene.lighting.light.direction_to_light).filter(|_| !shadows.is_empty());
    // Pixel outlines by sprite index (the last entry wins).
    let mut lines: HashMap<u32, &crate::SpriteOutline> = HashMap::new();
    for o in &scene.sprite.sprite_outlines {
        if o.sprite as usize >= scene.sprite.sprites.len() {
            return Err(RenderError::InvalidHandle(format!(
                "sprite_outlines: sprite {} of {}",
                o.sprite,
                scene.sprite.sprites.len()
            )));
        }
        lines.insert(o.sprite, o);
    }
    // Material shaders by sprite index (the last entry wins); a material
    // without a shader sprites run draws plain.
    let mut shading: HashMap<u32, crate::MaterialHandle> = HashMap::new();
    for m in &scene.sprite.sprite_shading {
        if m.sprite as usize >= scene.sprite.sprites.len() {
            return Err(RenderError::InvalidHandle(format!(
                "sprite_shading: sprite {} of {}",
                m.sprite,
                scene.sprite.sprites.len()
            )));
        }
        match scene.sprite_shader(m.material) {
            Some(_) => shading.insert(m.sprite, m.material),
            None => shading.remove(&m.sprite),
        };
    }
    let outlines: HashMap<u32, &crate::TextOutline> = scene
        .sprite
        .text_outlines
        .iter()
        .map(|o| (o.text, o))
        .collect();
    let text_facing: HashMap<u32, &crate::TextFacing> = scene
        .sprite
        .text_facing
        .iter()
        .map(|t| (t.text, t))
        .collect();
    #[inline]
    fn map_get<V>(map: &HashMap<u32, V>, key: u32) -> Option<&V> {
        if map.is_empty() { None } else { map.get(&key) }
    }

    let count = scene.sprite.sprites.len();
    let set = &mut scratch.set;
    set.clear(texture_count);
    set.masks.reserve(count);
    set.bounds.reserve(count);
    set.shared.reserve(count + extra.len());
    // The shared section's instances in submission order (sorted below),
    // and the glowing ones.
    let raw = &mut scratch.raw;
    raw.clear();
    raw.reserve(count + extra.len());
    let glowing = &mut scratch.glowing;
    glowing.clear();
    let mut seq = 0u32;
    let share = |set: &mut SpriteSet,
                 raw: &mut Vec<SpriteInstance>,
                 key: SortKey,
                 owner: Owner,
                 kind: Kind,
                 inst: SpriteInstance| {
        set.shared.push(Shared {
            key,
            owner,
            kind,
            slot: raw.len() as u32,
        });
        raw.push(inst);
    };
    let plain = fx.is_empty()
        && order.is_empty()
        && arrays.is_empty()
        && shadows.is_empty()
        && lines.is_empty()
        && shading.is_empty()
        && scene.sprite.sprite_facing.is_empty()
        && scene.sprite.sprite_layers.is_empty();
    if plain {
        let light_masks = &scene.sprite.sprite_light_masks;
        for (i, s) in scene.sprite.sprites.iter().enumerate() {
            if let Some(t) = s.texture
                && t.index() >= texture_count
            {
                return Err(RenderError::InvalidHandle(format!(
                    "sprite {i}: texture {}",
                    t.index()
                )));
            }
            set.masks.push(1);
            let non_empty = s.size.x != 0.0 && s.size.y != 0.0;
            set.bounds
                .push(non_empty.then(|| (s.position, sprite_radius(s))));
            let inst = sprite_instance(
                s,
                [1.0, 1.0, 1.0, 0.0],
                0.0,
                lit(s.layer, crate::views::layer_of(light_masks, i)),
                false,
            );
            let key = SortKey {
                layer: s.layer,
                order: 0.0,
                source: RunSource::Sprite(SpriteBlend::Alpha, s.texture),
                untonemapped: false,
                seq: take(&mut seq),
            };
            share(set, raw, key, Owner::Sprite(i as u32), Kind::Sprite, inst);
        }
    } else {
        for (i, s) in scene.sprite.sprites.iter().enumerate() {
            if let Some(t) = s.texture
                && t.index() >= texture_count
            {
                return Err(RenderError::InvalidHandle(format!(
                    "sprite {i}: texture {}",
                    t.index()
                )));
            }
            let idx = i as u32;
            set.masks
                .push(crate::views::layer_of(&scene.sprite.sprite_layers, i));
            let non_empty = s.size.x != 0.0 && s.size.y != 0.0;
            let found = map_get(&fx, idx);
            let (flash, glow, blend, tone_mapped) = match found {
                Some(f) => (
                    f.flash,
                    f.glow.max(0.0),
                    f.blend,
                    // Additive light is always the scene's.
                    f.tone_mapped || f.blend == SpriteBlend::Additive,
                ),
                None => ([1.0, 1.0, 1.0, 0.0], 0.0, SpriteBlend::Alpha, true),
            };
            let mut inst = sprite_instance(
                s,
                flash,
                glow,
                lit(
                    s.layer,
                    crate::views::layer_of(&scene.sprite.sprite_light_masks, i),
                ),
                false,
            );
            if let Some(o) = map_get(&lines, idx) {
                outline(&mut inst, o, s.texture.and_then(|t| scene.texture_size(t)));
            }
            let facing = facing_of(&scene.sprite.sprite_facing, i);
            inst.facing = facing_code(facing);
            let faced = facing != SpriteFacing::None;
            // A billboard of its own depth sorts with the transparent meshes
            // (`billboards`); with a key, or untonemapped (its cover pass is
            // the sprite order's), it keeps the layer order.
            let shaded = map_get(&shading, idx).copied();
            let explicit_order = map_get(&order, idx).copied();
            let board = faced && tone_mapped && shaded.is_none() && explicit_order.is_none();
            // Its texture, with the material's hooks when it has one.
            let plain = |blend| match shaded {
                Some(m) => RunSource::Shaded(blend, s.texture, m),
                None => RunSource::Sprite(blend, s.texture),
            };
            // A faced sprite sorts back to front from the eye within its layer.
            let key_order = match explicit_order {
                Some(k) => Order::Fixed(k),
                None if faced => Order::Depth(s.position),
                None => Order::Fixed(0.0),
            };
            let array_entry = map_get(&arrays, idx).copied();
            // Its drop shadow: the same quad and texel alpha in black, projected
            // onto the ground, before every sprite of the layer.
            if let (Some(g), Some(&(opacity, on))) = (ground, map_get(&shadows, idx))
                && opacity > 0.0
            {
                let mut shadow = sprite_instance(s, [1.0, 1.0, 1.0, 0.0], 0.0, 0.0, false);
                shadow.color = [0.0, 0.0, 0.0, opacity * s.color[3]];
                let height = if on.height.is_finite() {
                    on.height
                } else {
                    0.0
                };
                shadow.ground = [g[0], g[1], g[2], g[3] + height];
                let [rise_x, rise_z] = on.slope();
                shadow.fx = [0.0, rise_x, rise_z];
                if faced {
                    shadow.facing = FACING_SUN;
                }
                let source = match array_entry {
                    Some((array, layer)) => {
                        shadow.layer = layer;
                        RunSource::Array(SpriteBlend::Alpha, array)
                    }
                    None => plain(SpriteBlend::Alpha),
                };
                let cells = match on.bend {
                    // Bent over the ground: one instance per cell of the quad.
                    Some(bend) => bent_shadow(shadow, &bend, g[3]).collect(),
                    None => vec![shadow],
                };
                for cell in cells {
                    if board {
                        set.board_shadows.push((Owner::ShadowOf(idx), source, cell));
                    } else {
                        let key = SortKey {
                            layer: s.layer,
                            order: f32::MIN,
                            source,
                            untonemapped: false,
                            seq: take(&mut seq),
                        };
                        share(set, raw, key, Owner::ShadowOf(idx), Kind::Shadow, cell);
                    }
                }
            }
            set.bounds.push(non_empty.then(|| {
                let mut radius = sprite_radius(s);
                if inst.outline[2] > 0.0 {
                    let du = (s.uv_rect[2] - s.uv_rect[0]).abs().max(1e-4);
                    let dv = (s.uv_rect[3] - s.uv_rect[1]).abs().max(1e-4);
                    radius += (s.size.x.abs() / du * inst.outline[0])
                        .max(s.size.y.abs() / dv * inst.outline[1])
                        * inst.outline[2];
                }
                (s.position, radius)
            }));
            let owner = Owner::Sprite(idx);
            let (source, glow_source) = match array_entry {
                Some((array, layer)) => {
                    inst.layer = layer;
                    (
                        RunSource::Array(blend, array),
                        RunSource::Array(SpriteBlend::Additive, array),
                    )
                }
                None => (
                    plain(blend),
                    RunSource::Sprite(SpriteBlend::Additive, s.texture),
                ),
            };
            if glow > 0.0 {
                glowing.push((glow_source, owner, inst));
            }
            if board {
                // (Without a material: its texture or array, plainly.)
                set.boards.push(Board {
                    owner,
                    at: s.position,
                    layer: s.layer,
                    source,
                    inst,
                    glyph: false,
                });
                continue;
            }
            let key = SortKey {
                layer: s.layer,
                order: 0.0,
                source,
                untonemapped: !tone_mapped,
                seq: take(&mut seq),
            };
            match key_order {
                Order::Fixed(order) => {
                    share(
                        set,
                        raw,
                        SortKey { order, ..key },
                        owner,
                        Kind::Sprite,
                        inst,
                    );
                }
                Order::Depth(at) => set.locals.push(Local {
                    key,
                    at,
                    owner,
                    inst,
                }),
            }
        }
    }
    for e in extra {
        let s = &e.sprite;
        let owner = Owner::Layers(e.layers);
        let mut inst = sprite_instance(s, [1.0, 1.0, 1.0, 0.0], e.glow, lit(s.layer, 1), e.soft);
        let array = match e.array {
            Some((array, layer)) => match array_layers(array) {
                None => {
                    set.errors.push((
                        e.layers,
                        RenderError::InvalidHandle(format!(
                            "a 2D particle's texture array {}",
                            array.index()
                        )),
                    ));
                    continue;
                }
                Some(layers) if layer >= layers => {
                    set.errors.push((
                        e.layers,
                        RenderError::InvalidData(format!(
                            "a 2D particle: layer {layer} of a texture array of {layers}"
                        )),
                    ));
                    continue;
                }
                Some(_) => {
                    inst.layer = layer;
                    Some(array)
                }
            },
            None => None,
        };
        let run = |b: SpriteBlend| match array {
            Some(a) => RunSource::Array(b, a),
            None => RunSource::Sprite(b, s.texture),
        };
        if e.glow > 0.0 {
            glowing.push((run(SpriteBlend::Additive), owner, inst));
        }
        let key = SortKey {
            layer: s.layer,
            order: 0.0,
            source: run(e.blend),
            untonemapped: false,
            seq: take(&mut seq),
        };
        share(set, raw, key, owner, Kind::Sprite, inst);
    }
    // The 2D particles simulated in compute: each pass places its ranges
    // (`select`), sorted as the CPU's particles are, after them.
    set.gpu_seq = seq;
    seq += gpu_systems as u32;
    // The sprite meshes, sorted as sprites are; each is a run of its own
    // corners (`mesh_ranges`), not an instance.
    set.mesh_ranges = crate::sprite_mesh::ranges(scene, texture_count)?;
    for (i, m) in scene.sprite.sprite_meshes.iter().enumerate() {
        set.shared.push(Shared {
            key: SortKey {
                layer: m.layer,
                order: if m.key.is_finite() { m.key } else { 0.0 },
                source: RunSource::Mesh(i as u32),
                untonemapped: false,
                seq: take(&mut seq),
            },
            owner: Owner::All,
            kind: Kind::Mesh,
            slot: u32::MAX,
        });
    }
    // The glyph atlas's page sides by tier, for the glyphs' texels.
    let sides = if scene.sprite.texts.is_empty() {
        [1.0; GlyphTier::ALL.len()]
    } else {
        let atlas = scene.ui.glyphs.lock().unwrap_or_else(|e| e.into_inner());
        GlyphTier::ALL.map(|t| atlas.pages(t).1.max(1) as f32)
    };
    for (i, text) in scene.sprite.texts.iter().enumerate() {
        let idx = i as u32;
        // An outline rides on the glyph's flash colour and glow strength
        // (which plain glyphs leave unused).
        let (outline_color, outline) = match map_get(&outlines, idx) {
            Some(o) if o.width > 0.0 => (
                o.color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8),
                o.width.min(1.0),
            ),
            _ => ([255, 255, 255, 0], 0.0),
        };
        let (sin, cos) = text.rotation.sin_cos();
        let rotate = |v: Vec2| Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
        let origin = text.position.truncate();
        // Faced text (`text_facing`) turns as one panel about its pivot:
        // every glyph anchored there, its corner the anchor's offset; a
        // billboard sorting with the transparent meshes.
        let facing = map_get(&text_facing, idx).map_or(SpriteFacing::None, |t| t.facing);
        for g in &text.glyphs {
            let [l, b, r, t] = g.rect;
            if r <= l || t <= b {
                continue;
            }
            let color = g.tier == GlyphTier::Color;
            let corner = Vec2::new(l, b) * text.size;
            let side = sides[g.tier as usize];
            let [ul, ut, ur, ub] = g.uv.map(f32::from);
            let size = [(r - l) * text.size, (t - b) * text.size];
            let source = RunSource::Glyphs(g.tier, g.page);
            let mut inst = SpriteInstance {
                position_rotation: [
                    origin.x + rotate(corner).x,
                    origin.y + rotate(corner).y,
                    text.position.z,
                    text.rotation,
                ],
                size_anchor: [size[0], size[1], 0.0, 0.0],
                // v down, as every sprite's: the shader reads its quad's
                // bottom at v1.
                uv_rect: [ul / side, ut / side, ur / side, ub / side],
                // A colour glyph keeps its colours, at the text's alpha.
                color: if color {
                    [1.0, 1.0, 1.0, text.color[3]]
                } else {
                    text.color
                },
                // An outline rides on the flash colour, which on a colour
                // glyph would flash it to that colour.
                flash: if color {
                    [255, 255, 255, 0]
                } else {
                    outline_color
                },
                fx: [if color { 0.0 } else { outline }, 0.0, 0.0],
                ground: NO_GROUND,
                layer: 0,
                facing: FACING_NONE,
                outline: NO_OUTLINE,
                outline_color: [0; 4],
            };
            if facing == SpriteFacing::None {
                let key = SortKey {
                    layer: text.layer,
                    order: 0.0,
                    source,
                    untonemapped: false,
                    seq: take(&mut seq),
                };
                share(set, raw, key, Owner::All, Kind::Glyph, inst);
            } else if size[0].abs() > 1e-6 && size[1].abs() > 1e-6 {
                inst.position_rotation[0] = origin.x;
                inst.position_rotation[1] = origin.y;
                inst.size_anchor[2] = -corner.x / size[0];
                inst.size_anchor[3] = -corner.y / size[1];
                inst.facing = facing_code(facing);
                set.boards.push(Board {
                    owner: Owner::All,
                    at: text.position,
                    layer: text.layer,
                    source,
                    inst,
                    glyph: true,
                });
            }
        }
    }
    // The shared section into the buffer, sorted (reusing the cached sort
    // permutation across frames when the pre-sort key sequence is unchanged).
    let n = set.shared.len();
    if !set
        .shared
        .is_sorted_by(|a, b| cmp_key(&a.key, &b.key).is_le())
    {
        let hit = n == scratch.prev_keys.len()
            && set
                .shared
                .iter()
                .zip(&scratch.prev_keys)
                .all(|(e, k)| cmp_key(&e.key, k).is_eq());
        if !hit {
            scratch.prev_keys.clear();
            scratch.prev_keys.extend(set.shared.iter().map(|e| e.key));
            scratch.prev_order.clear();
            scratch.prev_order.extend(0..n as u32);
            let keys = &scratch.prev_keys;
            og_core::sort::sort_by(&mut scratch.prev_order, |&a, &b| {
                cmp_key(&keys[a as usize], &keys[b as usize])
            });
        }
        scratch.shared_scratch.clear();
        scratch.shared_scratch.reserve(n);
        for &idx in &scratch.prev_order {
            scratch.shared_scratch.push(set.shared[idx as usize]);
        }
        std::mem::swap(&mut set.shared, &mut scratch.shared_scratch);
    }
    instances.reserve(raw.len() + glowing.len());
    for item in &mut set.shared {
        if item.slot != u32::MAX {
            let at = instances.len() as u32;
            instances.push(raw[item.slot as usize]);
            item.slot = at;
        }
    }
    // The glowing ones by texture or array (additive, so order does not
    // matter; a stable sort keeps the plain textures' order as before).
    if !glowing.is_sorted_by_key(|(source, ..)| *source) {
        og_core::sort::sort_by_key(glowing, |(source, ..)| *source);
    }
    for (source, owner, inst) in glowing.drain(..) {
        set.glow.push((source, owner, instances.len() as u32));
        instances.push(inst);
    }
    Ok(())
}

/// The next submission place.
fn take(seq: &mut u32) -> u32 {
    *seq += 1;
    *seq - 1
}

/// A scene sprite as a pass sees it: left out by its layers, outside the
/// eye's frustum, or drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    Masked,
    Culled,
    Drawn,
}

/// A pass's 2D batch from the frame's shared [`SpriteSet`]: runs over its
/// sorted section and its glowing ones (a run per range of what the pass
/// draws), with the tile layers and the layered strips placed before the
/// sprites of their layer; what depends on the eye (faced sprites keyed by
/// depth, billboards and their shadows, tiles on the CPU) is appended to
/// `instances` for this pass. `array_layers` and `lit` are [`prepare`]'s;
/// `view` culls tile chunks and places their repeats (orthographic
/// cameras), the eye's frustum culls them on every camera. `mask` is the
/// camera's three.js layer mask: a world sprite or 2D particle whose own
/// ([`RenderScene::sprite_layers`], [`ExtraSprite::layers`]) shares no bit
/// with it is left out, with its shadow and glow (`views.rs`). A faced
/// sprite ([`RenderScene::sprite_facing`]) is keyed back to front from
/// `eye` unless it has a key of its own. A sprite whose bounds miss the
/// eye's frustum is left out (its glow too, not its drop shadow). With
/// `seen` (the main camera's cull record), what it made of each sprite and
/// tile layer. Its draws are those a sort of everything it draws by (layer, order,
/// source, tone), ties in submission order, gives.
#[allow(clippy::too_many_arguments)]
pub(crate) fn select(
    set: &SpriteSet,
    scratch: &mut SelectScratch,
    scene: &RenderScene,
    array_layers: impl Fn(TextureArrayHandle) -> Option<u32>,
    gpu: (&[crate::particles_gpu::SpriteSystem], &mut GpuSprites),
    lit: impl Fn(i32, u32) -> f32,
    view: Option<ViewRect>,
    strips: &[LayeredStrip],
    mask: u32,
    eye: &SpriteEye,
    mut seen: Option<&mut crate::CullRecord>,
    instances: &mut Vec<SpriteInstance>,
) -> Result<SpriteFrame, RenderError> {
    if let Some((_, e)) = set.errors.iter().find(|(layers, _)| layers & mask != 0) {
        return Err(e.clone());
    }
    let mut verdict = |i: usize, c: crate::Culled| {
        if let Some(v) = seen.as_deref_mut().and_then(|s| s.sprites.get_mut(i)) {
            *v = c;
        }
    };
    let mut culled = 0u32;
    scratch.seen.clear();
    scratch.seen.reserve(set.masks.len());
    for (i, (&m, bounds)) in set.masks.iter().zip(&set.bounds).enumerate() {
        let s = if m & mask == 0 {
            verdict(i, crate::Culled::Layer);
            Seen::Masked
        } else if let Some((at, radius)) = *bounds {
            if let Some(frustum) = eye.frustum
                && !frustum.intersects_sphere(at, radius)
            {
                verdict(i, crate::Culled::OutsideView);
                culled += 1;
                Seen::Culled
            } else {
                verdict(i, crate::Culled::Drawn);
                Seen::Drawn
            }
        } else {
            verdict(i, crate::Culled::Empty);
            Seen::Drawn
        };
        scratch.seen.push(s);
    }
    let sprites_seen = scratch.seen.as_slice();
    let draws = |owner: Owner| match owner {
        Owner::Sprite(i) => sprites_seen[i as usize] == Seen::Drawn,
        Owner::ShadowOf(i) => sprites_seen[i as usize] != Seen::Masked,
        Owner::Layers(m) => m & mask != 0,
        Owner::All => true,
    };
    // What this pass places itself: faced sprites by their depth, and the
    // 2D particles simulated in compute (`GpuSprites`), sorted.
    enum Placed {
        Local(usize),
        Particles(u32),
    }
    let mut placed: Vec<(SortKey, Placed)> = Vec::new();
    for (k, l) in set.locals.iter().enumerate() {
        if draws(l.owner) {
            let key = SortKey {
                order: -eye.depth(l.at),
                ..l.key
            };
            placed.push((key, Placed::Local(k)));
        }
    }
    let (gpu_systems, gpu_sprites) = gpu;
    let mut gpu_glow: Vec<u32> = Vec::new();
    for (i, g) in gpu_systems.iter().enumerate() {
        if g.layers & mask == 0 {
            continue;
        }
        let k = gpu_sprites.take(i, g, lit(g.layer, 1));
        if let RunSource::Array(_, a) = gpu_sprites.ranges[k as usize].source {
            array_layers(a).ok_or_else(|| {
                RenderError::InvalidHandle(format!("a 2D particle's texture array {}", a.index()))
            })?;
        }
        let key = SortKey {
            layer: g.layer,
            order: 0.0,
            source: RunSource::Particles(k),
            untonemapped: false,
            seq: set.gpu_seq + i as u32,
        };
        placed.push((key, Placed::Particles(k)));
        if g.glow > 0.0 {
            gpu_glow.push(k);
        }
    }
    if !placed.is_sorted_by(|a, b| cmp_key(&a.0, &b.0).is_le()) {
        og_core::sort::sort_by(&mut placed, |a, b| cmp_key(&a.0, &b.0));
    }
    // Tile layers and layered strips, each before the sprites of its layer
    // (tiles first), in submission order within a layer.
    let mut under: Vec<(i32, u8, usize)> = Vec::new();
    for (i, t) in scene.sprite.tile_layers.iter().enumerate() {
        if t.texture.index() >= set.texture_count {
            return Err(RenderError::InvalidHandle(format!(
                "tile layer {i}: texture {}",
                t.texture.index()
            )));
        }
        under.push((t.layer, 0, i));
    }
    for (i, s) in strips.iter().enumerate() {
        under.push((s.layer, 1, i));
    }
    og_core::sort::sort_by_key(&mut under, |u| (u.0, u.1));
    let mut runs: Vec<SpriteRun> = Vec::new();
    let push = |runs: &mut Vec<SpriteRun>,
                source: RunSource,
                tone_mapped: bool,
                first: u32,
                count: u32| {
        if count == 0 {
            return;
        }
        match runs.last_mut() {
            Some(run)
                if run.source == source
                    && run.tone_mapped == tone_mapped
                    && !matches!(
                        source,
                        RunSource::Strip(..) | RunSource::Metaballs(_) | RunSource::EffectMesh(_)
                    )
                    && run.first + run.count == first =>
            {
                run.count += count
            }
            _ => runs.push(SpriteRun {
                source,
                first,
                count,
                tone_mapped,
            }),
        }
    };
    let (mut tiles, mut tile_chunks) = (0u32, 0u32);
    let mut next_under = 0;
    let mut place_under = |below: i32,
                           instances: &mut Vec<SpriteInstance>,
                           runs: &mut Vec<SpriteRun>,
                           next_under: &mut usize| {
        while *next_under < under.len() && under[*next_under].0 <= below {
            let (_, kind, i) = under[*next_under];
            if kind == 0 {
                let layer = &scene.sprite.tile_layers[i];
                let first = instances.len() as u32;
                let gpu_first = gpu_sprites.tiles.as_ref().map_or(0, |t| t.len());
                // Lit as the sprites of its layer are, unless it opts out.
                let (q, c) = tile_instances(
                    layer,
                    view,
                    eye.frustum,
                    if layer.lit {
                        lit(layer.layer, layer.light_mask)
                    } else {
                        0.0
                    },
                    instances,
                    gpu_sprites.tiles.as_mut().map(|t| (i, t)),
                );
                tiles += q;
                tile_chunks += c;
                if let Some(v) = seen.as_deref_mut().and_then(|s| s.tile_layers.get_mut(i)) {
                    *v = if c > 0 {
                        crate::Culled::Drawn
                    } else {
                        crate::Culled::OutsideView
                    };
                }
                if let Some(draws) = &gpu_sprites.tiles {
                    for (k, draw) in draws.iter().enumerate().skip(gpu_first) {
                        push(
                            runs,
                            RunSource::Tiles(k as u32),
                            true,
                            0,
                            layer.chunks[draw.chunk].quads.len() as u32,
                        );
                    }
                } else {
                    push(
                        runs,
                        RunSource::Sprite(SpriteBlend::Alpha, Some(layer.texture)),
                        true,
                        first,
                        q,
                    );
                }
            } else {
                let s = &strips[i];
                push(runs, s.source, true, s.first, s.count);
            }
            *next_under += 1;
        }
    };
    // The shared section and what this pass placed, merged in key order.
    let (mut sprites, mut glyphs) = (0u32, 0u32);
    if placed.is_empty() && under.is_empty() && set.locals.is_empty() {
        for &item in &set.shared {
            if !draws(item.owner) {
                continue;
            }
            match item.kind {
                Kind::Mesh => {
                    let RunSource::Mesh(i) = item.key.source else {
                        unreachable!("a mesh's source")
                    };
                    let (first, count) = set.mesh_ranges[i as usize];
                    push(&mut runs, item.key.source, true, first, count);
                    continue;
                }
                Kind::Sprite => sprites += 1,
                Kind::Glyph => glyphs += 1,
                Kind::Shadow => {}
            }
            push(
                &mut runs,
                item.key.source,
                !item.key.untonemapped,
                item.slot,
                1,
            );
        }
    } else {
        let (mut a, mut b) = (0usize, 0usize);
        loop {
            while a < set.shared.len() && !draws(set.shared[a].owner) {
                a += 1;
            }
            let shared = match (a < set.shared.len(), b < placed.len()) {
                (false, false) => break,
                (true, false) => true,
                (false, true) => false,
                (true, true) => cmp_key(&set.shared[a].key, &placed[b].0).is_lt(),
            };
            if shared {
                let item = set.shared[a];
                a += 1;
                place_under(item.key.layer, instances, &mut runs, &mut next_under);
                match item.kind {
                    Kind::Mesh => {
                        let RunSource::Mesh(i) = item.key.source else {
                            unreachable!("a mesh's source")
                        };
                        let (first, count) = set.mesh_ranges[i as usize];
                        push(&mut runs, item.key.source, true, first, count);
                        continue;
                    }
                    Kind::Sprite => sprites += 1,
                    Kind::Glyph => glyphs += 1,
                    Kind::Shadow => {}
                }
                push(
                    &mut runs,
                    item.key.source,
                    !item.key.untonemapped,
                    item.slot,
                    1,
                );
            } else {
                let (key, what) = &placed[b];
                b += 1;
                place_under(key.layer, instances, &mut runs, &mut next_under);
                match *what {
                    Placed::Particles(p) => {
                        let r = &gpu_sprites.ranges[p as usize];
                        push(&mut runs, key.source, true, r.first, r.count);
                    }
                    Placed::Local(k) => {
                        sprites += 1;
                        let index = instances.len() as u32;
                        instances.push(set.locals[k].inst);
                        push(&mut runs, key.source, !key.untonemapped, index, 1);
                    }
                }
            }
        }
        place_under(i32::MAX, instances, &mut runs, &mut next_under);
    }
    // The billboards' shadows, then the billboards far to near (ties by
    // layer, then as submitted), after the layer runs in the buffer.
    let mut billboard_shadows: Vec<SpriteRun> = Vec::new();
    for &(owner, source, inst) in &set.board_shadows {
        if draws(owner) {
            let index = instances.len() as u32;
            instances.push(inst);
            push(&mut billboard_shadows, source, true, index, 1);
        }
    }
    let mut boards: Vec<(f32, i32, &Board)> = Vec::new();
    for board in &set.boards {
        if draws(board.owner) {
            match board.glyph {
                true => glyphs += 1,
                false => sprites += 1,
            }
            boards.push((eye.depth(board.at), board.layer, board));
        }
    }
    let cmp_board =
        |a: &(f32, i32, &Board), b: &(f32, i32, &Board)| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1));
    if !boards.is_sorted_by(|a, b| cmp_board(a, b).is_le()) {
        og_core::sort::sort_by(&mut boards, cmp_board);
    }
    let mut billboards: Vec<(f32, SpriteRun)> = Vec::with_capacity(boards.len());
    for (depth, _, board) in boards {
        billboards.push((
            depth,
            SpriteRun {
                source: board.source,
                first: instances.len() as u32,
                count: 1,
                tone_mapped: true,
            },
        ));
        instances.push(board.inst);
    }
    // The glow pass: the shared glowing ones this pass draws, a run per
    // range of one source.
    let mut glow_runs: Vec<SpriteRun> = Vec::new();
    for &(source, owner, slot) in &set.glow {
        if !draws(owner) {
            continue;
        }
        match glow_runs.last_mut() {
            Some(run) if run.source == source && run.first + run.count == slot => run.count += 1,
            _ => glow_runs.push(SpriteRun {
                source,
                first: slot,
                count: 1,
                tone_mapped: true,
            }),
        }
    }
    // The glowing 2D particles simulated in compute: their ranges again.
    for k in gpu_glow {
        let r = &gpu_sprites.ranges[k as usize];
        glow_runs.push(SpriteRun {
            source: RunSource::Particles(k),
            first: r.first,
            count: r.count,
            tone_mapped: true,
        });
    }
    let untonemapped = runs.iter().any(|r| !r.tone_mapped);
    Ok(SpriteFrame {
        runs,
        untonemapped,
        glow_runs,
        sprites,
        glyphs,
        tiles,
        tile_chunks,
        culled,
        billboards,
        billboard_shadows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layered effect node (a composed effect's glow or mesh at a sprite
    /// layer) draws in the sprite order: after a backdrop sprite of a
    /// lower layer, before a sprite of its own layer and above.
    #[test]
    fn layered_effect_mesh_sorts_with_sprites_by_layer() {
        let mut scene = RenderScene::new();
        for (layer, z) in [(-40, -3.0), (10, 0.0), (20, 0.0)] {
            scene.sprite.sprites.push(crate::Sprite {
                position: Vec3::new(0.0, 0.0, z),
                size: glam::Vec2::ONE,
                layer,
                ..Default::default()
            });
        }
        let mut scratch = SpriteScratch::default();
        let mut instances = Vec::new();
        prepare(
            &scene,
            0,
            |_| None,
            &[],
            0,
            |_, _| 0.0,
            &mut scratch,
            &mut instances,
        )
        .unwrap();
        let layered = [LayeredStrip {
            layer: 10,
            source: RunSource::EffectMesh(0),
            first: 0,
            count: 1,
        }];
        let mut gpu = GpuSprites::default();
        let frame = select(
            &scratch.set,
            &mut scratch.select,
            &scene,
            |_| None,
            (&[], &mut gpu),
            |_, _| 0.0,
            None,
            &layered,
            u32::MAX,
            &SpriteEye {
                position: Vec3::new(0.0, 0.0, 10.0),
                forward: Some(Vec3::NEG_Z),
                frustum: None,
            },
            None,
            &mut instances,
        )
        .unwrap();
        // The backdrop, the effect node, then the two sprites above it.
        let order: Vec<Option<i32>> = frame
            .runs
            .iter()
            .flat_map(|r| match r.source {
                RunSource::EffectMesh(_) => vec![None],
                _ => (r.first..r.first + r.count)
                    .map(|i| Some(scene.sprite.sprites[i as usize].layer))
                    .collect(),
            })
            .collect();
        assert_eq!(order, [Some(-40), None, Some(10), Some(20)]);
    }

    /// The main camera's cull record says of each tile layer whether a
    /// chunk of it is drawn: one in the view is, one past it is outside.
    #[test]
    fn tile_layers_are_recorded_drawn_or_outside_the_view() {
        let mut scene = RenderScene::new();
        let texture = scene.add_texture(crate::TextureData {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
            color_space: crate::ColorSpace::Srgb,
            mips: crate::Mips::None,
        });
        let chunk = std::sync::Arc::new(crate::TileChunk {
            min: Vec2::ZERO,
            max: Vec2::ONE,
            quads: vec![crate::TileQuad {
                min: Vec2::ZERO,
                size: Vec2::ONE,
                uv: [0.0, 0.0, 1.0, 1.0],
                diagonal: false,
            }],
            animated: Vec::new(),
        });
        for x in [0.0, 100.0] {
            scene.sprite.tile_layers.push(crate::TileLayer {
                texture,
                chunks: std::sync::Arc::new(vec![chunk.clone()]),
                origin: Vec3::new(x, 0.0, 0.0),
                axes: [Vec3::X, Vec3::Y],
                layer: 0,
                color: [1.0; 4],
                repeat: [None, None],
                time: 0.0,
                lit: false,
                light_mask: 1,
            });
        }
        let mut scratch = SpriteScratch::default();
        let mut instances = Vec::new();
        prepare(
            &scene,
            1,
            |_| None,
            &[],
            0,
            |_, _| 0.0,
            &mut scratch,
            &mut instances,
        )
        .unwrap();
        let mut record = crate::CullRecord {
            tile_layers: vec![crate::Culled::Empty; 2],
            ..Default::default()
        };
        select(
            &scratch.set,
            &mut scratch.select,
            &scene,
            |_| None,
            (&[], &mut GpuSprites::default()),
            |_, _| 0.0,
            Some(ViewRect {
                min: Vec2::splat(-5.0),
                max: Vec2::splat(5.0),
            }),
            &[],
            u32::MAX,
            &SpriteEye {
                position: Vec3::new(0.0, 0.0, 10.0),
                forward: Some(Vec3::NEG_Z),
                frustum: None,
            },
            Some(&mut record),
            &mut instances,
        )
        .unwrap();
        assert_eq!(
            record.tile_layers,
            [crate::Culled::Drawn, crate::Culled::OutsideView]
        );
    }

    #[test]
    fn sort_permutation_cache_reuses_order_and_updates_on_key_change() {
        let mut scene = RenderScene::new();
        for (x, layer) in [(1.0, 20), (2.0, -5), (3.0, 10), (4.0, -5)] {
            scene.sprite.sprites.push(crate::Sprite {
                position: Vec3::new(x, 0.0, 0.0),
                size: glam::Vec2::ONE,
                layer,
                ..Default::default()
            });
        }
        let mut scratch = SpriteScratch::default();
        let mut instances = Vec::new();
        // Frame 1: miss -> computes prev_order.
        prepare(
            &scene,
            0,
            |_| None,
            &[],
            0,
            |_, _| 0.0,
            &mut scratch,
            &mut instances,
        )
        .unwrap();
        let xs1: Vec<f32> = instances.iter().map(|i| i.position_rotation[0]).collect();
        assert_eq!(xs1, [2.0, 4.0, 3.0, 1.0]);
        assert_eq!(scratch.prev_order, [1, 3, 2, 0]);

        // Frame 2: move positions only -> same sort keys -> permutation cache hit.
        scene.sprite.sprites[0].position.x = 10.0;
        scene.sprite.sprites[1].position.x = 20.0;
        instances.clear();
        prepare(
            &scene,
            0,
            |_| None,
            &[],
            0,
            |_, _| 0.0,
            &mut scratch,
            &mut instances,
        )
        .unwrap();
        let xs2: Vec<f32> = instances.iter().map(|i| i.position_rotation[0]).collect();
        assert_eq!(xs2, [20.0, 4.0, 3.0, 10.0]);

        // Frame 3: change a layer -> cache miss -> re-sorts.
        scene.sprite.sprites[0].layer = -10;
        instances.clear();
        prepare(
            &scene,
            0,
            |_| None,
            &[],
            0,
            |_, _| 0.0,
            &mut scratch,
            &mut instances,
        )
        .unwrap();
        let xs3: Vec<f32> = instances.iter().map(|i| i.position_rotation[0]).collect();
        assert_eq!(xs3, [10.0, 20.0, 4.0, 3.0]);
        assert_eq!(scratch.prev_order, [0, 1, 3, 2]);
    }
}
