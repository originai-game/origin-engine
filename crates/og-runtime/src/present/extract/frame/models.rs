//! The frame's models and meshes.

use super::*;
use crate::present::extract::kept;

/// Baked lighting, then the models: a fractured destructible's by its
/// chunks, the rest at their level of detail, posed, as crowds, as
/// impostors or as their parts.
pub(super) fn models(
    world: &World,
    rs: &mut RenderState,
    h: &mut Hierarchy,
    b: &Begun,
    keys: &mut Vec<(u64, u32)>,
) {
    let settings = b.settings.as_ref();
    // The models fading in (`crate::present::reveal`): what appeared in
    // the world this tick left, unless the tick's own step saw it already,
    // and the frame's place among the ticks.
    crate::present::reveal::step(rs, world);
    let tick = world.time().tick as f64;
    let display = rs.interp.display;
    rs.reveal.frame(
        tick - h.frame_alpha().map_or(0.0, |a| 1.0 - f64::from(a)),
        display,
    );
    // Baked lighting (RenderSettings.bakedLighting, on by default).
    let baked = settings.is_none_or(|s| s.baked_lighting);
    super::baked::apply(world, &mut rs.scene, &mut rs.baked, baked);
    // The HLOD proxies lit by their models' bake draw with its pages too.
    if baked {
        let lit = rs.hlod.lit.values().flat_map(|l| l.meshes.iter().cloned());
        rs.scene.lighting.baked.meshes.extend(lit);
    }
    // The models' parts and their lightmapped ones, lent to the rows until
    // the end of this read: a row borrows its model's parts and copies them
    // only to change them (a variant's materials), where every
    // row copied them each frame. Nothing below reads either through `rs`.
    let models = std::mem::take(&mut rs.models);
    let lightmapped_parts = std::mem::take(&mut rs.baked.overrides);
    let layouts = &rs.draw;
    // Models: posed by og-anim when the entity has a Skeleton.
    let posed = super::fx::skeletons(world, rs.draw.fx.skeleton.as_ref(), &mut rs.fx);
    super::fx::lip_syncs(world, rs.draw.fx.lip_sync.as_ref(), &mut rs.fx);
    rs.fx.layers.rows.clear();
    // GPU crowds (og.CrowdAnimation): the world's time of this frame,
    // between ticks on a frame drawn between them.
    let crowds = super::fx::crowds(world, rs);
    #[cfg(not(feature = "publish"))]
    let led = crate::bind::town::led(world);
    let crowd_time = |alpha: Option<f32>| {
        let t = world.time();
        let ticks = match alpha {
            Some(a) => t.tick as f64 - 1.0 + f64::from(a),
            None => t.tick as f64,
        };
        ticks / f64::from(t.rate)
    };
    // Each model's own tint and flash ride in its instances' records
    // (kestrel-stair #11: a glTF's materials are shared by every instance),
    // with its shadow flags (on unless the model says otherwise). A hidden
    // model draws nothing (meridian-loop #14). The rows are read in place
    // by offset, the fields resolved once a frame: decoding each row to
    // JSON was about a third of scene extraction.
    // Each with its inputs, as the kept list compares them
    // (`crate::present::extract::kept`).
    type Row<'a> = (std::borrow::Cow<'a, Parts>, kept::RowIn);
    let model_rows = layouts
        .model
        .as_ref()
        .map(|layout| column_rows(world, layout));
    // The streaming groups whose models are hidden until they are resident.
    let mut waiting = std::collections::BTreeSet::new();
    let model_parts: Vec<Row<'_>> = match (&layouts.model, &model_rows) {
        (Some(layout), Some(rows)) => {
            let slot = |key| FieldSlot::of(layout, key);
            let (visible, lod_bias, asset) = (slot("visible"), slot("lodBias"), slot("asset"));
            let (flash, flash_color, tint) = (slot("flash"), slot("flashColor"), slot("tint"));
            let (cast, receive) = (slot("castShadow"), slot("receiveShadow"));
            let hair = slot("hair");
            let is_static = slot("static");
            let variant = slot("variant");
            let sway = slot("sway");
            let seam = slot("seam");
            let fx_models = &rs.fx.models;
            let waiting = &mut waiting;
            rows.iter()
                .filter_map(|(e, v)| {
                    let num = |s: &FieldSlot, d: f32| v.num(s).map_or(d, |x| x as f32);
                    let on = |s: &FieldSlot, d: bool| v.flag(s).unwrap_or(d);
                    let rgb = |s: &FieldSlot| {
                        let lane = |l| v.lane(s, l).map_or(1.0, |x| x as f32);
                        Vec3::new(lane("r"), lane("g"), lane("b"))
                    };
                    let asset = v.num(&asset).unwrap_or(0.0) as u64;
                    if !on(&visible, true) {
                        if posed.contains(&e)
                            && let Some(info) = fx_models.get(&asset)
                            && let Some(skin) = rs.fx.skins.get_mut(&info.id)
                            && !skin.deformation.morphs.is_empty()
                            && !crate::world::stream::model_hidden(
                                &rs.decoded,
                                fx_models,
                                asset,
                                waiting,
                            )
                        {
                            let (meshes, _) = super::fx::ensure_skinned_meshes(
                                &mut rs.scene,
                                info,
                                skin,
                                info.prim_mesh.len(),
                            );
                            rs.scene
                                .objects
                                .prepare_morphs
                                .extend(meshes.iter().flatten().copied());
                        }
                        return None;
                    }
                    let bias = num(&lod_bias, 1.0).max(0.0);
                    // Texture readiness is presentation only. Never expose
                    // a streamed model's untextured stand-in while its
                    // entities and colliders are already live in the world.
                    if crate::world::stream::model_hidden(&rs.decoded, fx_models, asset, waiting) {
                        return None;
                    }
                    let look = super::fx::ModelLook {
                        fx: og_render::InstanceFx {
                            flash: num(&flash, 0.0),
                            flash_color: rgb(&flash_color),
                            tint: rgb(&tint),
                            outline: 0,
                            reveal: 1.0,
                            fade_out: false,
                            grain: 0.0,
                            sightlines: 0,
                            seam: 0,
                            join: 0,
                            worn: 0,
                            lit: 0,
                        },
                        cast: on(&cast, true),
                        receive: on(&receive, true),
                        hair: on(&hair, true),
                    };
                    let row_static = on(&is_static, false);
                    let seam = v
                        .text(&seam)
                        .and_then(|s| crate::host::wire::SeamMode::parse(&s).ok())
                        .unwrap_or_default();
                    // A static model with a bake draws its lightmapped parts.
                    let lightmapped = (baked && row_static)
                        .then(|| lightmapped_parts.get(&e))
                        .flatten();
                    // A lightmapped model keeps still: its light was baked where it stands.
                    let sway = match lightmapped {
                        Some(_) => 0.0,
                        None => rs.sway.of(asset, num(&sway, -1.0), rs.fx.natural),
                    };
                    let source = lightmapped.or_else(|| models.get(&asset))?;
                    let mut parts = std::borrow::Cow::Borrowed(source);
                    // KHR_materials_variants: the variant's material on every
                    // part (the parts the model's own; -1 keeps the glTF's).
                    let v = v.num(&variant).unwrap_or(-1.0);
                    if v >= 0.0
                        && let Some(mats) = fx_models
                            .get(&asset)
                            .and_then(|i| i.part_variants.get(v as usize))
                            .filter(|m| m.len() == parts.len())
                    {
                        for (p, &m) in parts.to_mut().iter_mut().zip(mats) {
                            p.1 = m;
                        }
                    }
                    let row = kept::RowIn {
                        entity: e,
                        asset,
                        source: source.as_ptr() as usize,
                        variant: v.to_bits(),
                        look,
                        seam,
                        bias,
                        sway,
                        matrix: Mat4::IDENTITY,
                        posed: false,
                        crowd: false,
                        worn: false,
                        is_static: row_static,
                    };
                    Some((parts, row))
                })
                .collect()
        }
        _ => Vec::new(),
    };
    drop(model_rows);
    // Said once a group, outside the simulation: a model that never draws
    // says why.
    crate::world::stream::say_waiting(&mut rs.waiting_groups, waiting);
    // Levels of detail: per entity, the coarsest level whose error stays
    // under a pixel at its distance (og_render::lod), kept near a boundary
    // by the level it drew last; each part draws the coarsest of its own
    // levels whose error does, seen from where it stands
    // (`ModelLods::part_errors`, `ModelLods::places`).
    // `RenderOptions.debugView lod` colours each part by that level.
    let settings_bias = settings.map_or(1.0, |s| s.lod_bias.max(0.0));
    let debug_lod = super::geometry::current_view(rs) == "lod"
        || rs.scene.frame.debug == og_render::DebugView::Lod;
    // The clustered instances' levels are picked by the renderer, with the
    // settings' bias (a model's own lodBias applies to the others only).
    rs.scene.objects.lod_bias = settings_bias;
    if debug_lod {
        rs.scene.frame.debug = og_render::DebugView::Lod;
    }
    let view_height = match rs.backend.as_ref().map(|b| b.size()) {
        Some((_, ht)) if ht > 0 => ht as f32,
        _ => super::fx::viewport(rs).1,
    };
    let model_lods = std::mem::take(&mut rs.model_lods);
    let last_drawn = std::mem::take(&mut rs.lod_drawn);
    let mut last_parts = std::mem::take(&mut rs.lod_parts);
    let mut parts_drawn: IdMap<u64, Vec<u8>> = IdMap::new();
    // A level cross-fade's length in ticks, and how far one started at a
    // frame time is at this frame's (as an HLOD node's, `hlod.rs`).
    let mut lod_fades = std::mem::take(&mut rs.lod_fades);
    lod_fades.retain(|e, _| last_drawn.contains_key(e));
    let mut last_part_fades = std::mem::take(&mut rs.lod_part_fades);
    let mut part_fades: IdMap<u64, Vec<(u32, u8, f64)>> = IdMap::new();
    let now = rs.reveal.now();
    let lod_ticks =
        f64::from(crate::present::reveal::SECONDS) / f64::from(world.time().dt().max(1e-6));
    let lod_progress = |at: f64| ((now - at) / lod_ticks).clamp(0.0, 1.0) as f32;
    // A cross-fade to `level`: the level it fades out from and when it
    // started, with how far it is. `turned`: the level drawn last, when it
    // was another; `kept`: the fade under way. A turn back during a fade
    // reverses it from where it is.
    let fade_to = |turned: Option<u8>, kept: Option<(u8, f64)>, level: u8| {
        let fade = match (turned, kept) {
            (Some(p), Some((from, start))) if from == level => {
                (p, now - f64::from(1.0 - lod_progress(start)) * lod_ticks)
            }
            (Some(p), _) => (p, now),
            (None, Some(f)) => f,
            (None, None) => return None,
        };
        let t = lod_progress(fade.1);
        (t < 1.0).then_some((fade, t))
    };
    let mut drawn = IdMap::new();
    // The row's parts: the model's level each sees and whether it jumped
    // there (empty: the row's own), and the ones cross-fading (the part,
    // the level of its own it fades out from, how far).
    let mut seen: Vec<(u8, bool)> = Vec::new();
    let mut part_fading: Vec<(u32, u8, f32)> = Vec::new();
    // The meshlet path draws the level picked here too (one per model, with
    // hysteresis), so both paths draw the same picture.
    rs.scene.objects.instance_levels.clear();
    rs.scene.objects.debris.clear();
    rs.scene.objects.impostors.clear();
    // A fractured destructible's model is drawn by its chunks (og.Chunk):
    // each its node of the model at its own transform, with the model's look.
    let fractured: IdMap<u64, crate::bind::destruction::Drawn> =
        if crate::engine::engine(layouts.engine).is_ok_and(|e| {
            e.modules
                .destruction
                .enabled
                .load(std::sync::atomic::Ordering::Relaxed)
        }) {
            crate::bind::destruction::drawn(layouts.engine)
        } else {
            Vec::new()
        }
        .into_iter()
        .map(|d| (d.entity, d))
        .collect();
    let (chunked, model_parts): (Vec<_>, Vec<_>) = model_parts
        .into_iter()
        .partition(|m| fractured.contains_key(&m.1.entity));
    // Partition static models before dynamic models (stably preserving ECS
    // order within each half) so dynamic spawns/despawns never shift static
    // prefix indices and static/dynamic props never share shadow batches.
    let (mut static_parts, dynamic_parts): (Vec<_>, Vec<_>) =
        model_parts.into_iter().partition(|m| m.1.is_static);
    let static_row_count = static_parts.len();
    static_parts.extend(dynamic_parts);
    let model_parts = static_parts;
    // The rows' drawn places and paths, then the rows against the last
    // frame's (`crate::present::extract::kept`).
    let (parts_of, rows): (Vec<_>, Vec<_>) = model_parts
        .into_iter()
        .map(|(parts, mut r)| {
            r.matrix = h.world_of(r.entity);
            r.posed = posed.contains(&r.entity);
            r.crowd = crowds.contains_key(&r.entity);
            r.worn = !r.is_static && weathered::of(&rs.worn_named, h, r.entity) != 0;
            (parts, r)
        })
        .unzip();
    // The rows still fading in carry how much of them is drawn.
    let mut rows = rows;
    let dt = rs.scene.frame.frame_dt_s;
    let drawn_models = rows.iter().map(|r| (r.entity, r.asset));
    crate::present::reveal::textures(rs, world, &models, drawn_models, dt);
    if rs.reveal.fading() {
        for r in &mut rows {
            r.look.fx.reveal = rs.reveal.entity(r.entity, r.asset);
        }
    }
    // What blends into the ground, and how far up.
    let (scene, loaded) = (&rs.scene, &rs.terrain.loaded);
    (rs.seams).frame((world, h), (&rs.draw, loaded), rs.reveal.now(), b.zero);
    let on = crate::present::seam::On { scene, loaded };
    (rs.seams).models((world, &rs.draw), on, h, &model_lods, &parts_of, &mut rows);
    let glow = crate::present::windows::light(
        (world, &rs.draw),
        &rs.baked,
        h,
        &rs.fx.models,
        &mut rows,
        &mut rs.windows,
    );
    // The exposure a look or a game sets is not the windows': they are as
    // bright under any.
    let shown = settings.map_or(1.0, |s| s.exposure).max(1e-3);
    rs.scene.atmosphere.window_light = glow / shown;
    let view = kept::ModelsView::of(rs, view_height, settings_bias, debug_lod, baked);
    let mut build = std::mem::take(&mut rs.kept_models).begin(view, rows);
    // HLOD (`crate::present::hlod`): the proxies of this frame, and the
    // models they stand in for; the last frame's when nothing changed.
    let hlod_inputs = crate::present::hlod::inputs(world, rs, h);
    let hlod_from = (rs.scene.objects.instances.len(), keys.len());
    let settled = rs.hlod.settled;
    let replaced = if build.copy_hlod(&mut rs.scene, keys, &hlod_inputs, settled) {
        std::mem::take(&mut rs.hlod.replaced)
    } else {
        // A row with a variant's materials holds its own copy of its parts.
        let rows = || {
            let plain = |(parts, r): (&std::borrow::Cow<'_, Parts>, &kept::RowIn)| {
                r.look.fx.flash == 0.0
                    && r.look.fx.tint == Vec3::ONE
                    && matches!(parts, std::borrow::Cow::Borrowed(_))
            };
            let rows = parts_of.iter().zip(build.rows()).map(|row| {
                let (asset, plain) = (row.1.asset, plain(row));
                (row.1.entity, crate::present::hlod::Row { asset, plain })
            });
            rows.collect()
        };
        let view = crate::present::hlod::View {
            models: &models,
            rows: &rows,
            view_height,
            bias: settings_bias,
            debug: debug_lod,
            baked,
        };
        crate::present::hlod::draw(world, rs, h, &view, keys)
    };
    build.hlod_drawn(hlod_inputs, hlod_from, &rs.scene, keys);
    // The models cross-fading with a proxy (`crate::present::hlod`): how
    // much of each is drawn, and whether it is the side fading out. Empty
    // when the proxies were copied (a frame with a fade never is).
    let crossing = std::mem::take(&mut rs.hlod.crossing);
    let total_rows = parts_of.len();
    let mut static_end = rs.scene.objects.instances.len();
    for (i, parts) in parts_of.into_iter().enumerate() {
        if i == static_row_count {
            static_end = rs.scene.objects.instances.len();
        }
        let r = build.rows()[i];
        let (e, asset, bias, sway, m) = (r.entity, r.asset, r.bias, r.sway, r.matrix);
        let mut look = r.look;
        let is_replaced = replaced.contains_key(&e);
        let crossed = crossing.get(&e).copied();
        if let Some((reveal, fade_out)) = crossed {
            look.fx.reveal = look.fx.reveal.min(reveal);
            look.fx.fade_out = fade_out;
        }
        build.start(&rs.scene, keys);
        if let Some(level) = crossed
            .is_none()
            .then(|| build.copy_row(i, is_replaced, &mut rs.scene, keys))
            .flatten()
        {
            if let Some(level) = level {
                drawn.insert(e, level);
                if let Some(p) = last_parts.remove(&e) {
                    parts_drawn.insert(e, p);
                }
            }
            continue;
        }
        if is_replaced {
            build.built(true, u8::MAX, false, true);
            continue;
        }
        let has_lod = model_lods.contains_key(&asset);
        seen.clear();
        let mut parts_settled = true;
        let (level, settled, jump) = if r.crowd {
            (0, true, false)
        } else {
            match model_lods.get(&asset) {
                Some(l) => {
                    let scale = m
                        .x_axis
                        .truncate()
                        .length_squared()
                        .max(m.y_axis.truncate().length_squared())
                        .max(m.z_axis.truncate().length_squared())
                        .sqrt();
                    let camera = &rs.scene.frame.camera;
                    let centre = m.transform_point3(l.center);
                    let per_unit = og_render::lod::pixels_per_unit(
                        camera,
                        centre,
                        l.radius * scale,
                        view_height,
                    );
                    let previous = last_drawn.get(&e).map(|&x| x as usize);
                    let errors = l.errors();
                    let bias = bias * settings_bias;
                    let level = og_render::lod::select(&errors, per_unit * scale, bias, previous);
                    // A jump into a close-up can put the outgoing mesh a whole
                    // pixel beyond the LOD budget in one frame. Start the new
                    // view at its own detail instead of drawing both meshes
                    // and dithering the coarse silhouette across the close-up.
                    let jumped =
                        |errors: &[f32], old: Option<usize>, level: usize, per_unit: f32| {
                            old.is_some_and(|old| {
                                old > level
                                    && errors.get(old).is_none_or(|error| {
                                        error * per_unit * scale * bias
                                            > 2.0 * og_render::lod::LOD_PIXEL_ERROR
                                    })
                            })
                        };
                    // Each part turns at its own errors, seen from its own
                    // distance: never nearer than the model's nearest
                    // point or farther than its farthest (the sphere's far
                    // side: a negative radius). A model resting at its
                    // impostor draws no part.
                    let card = l.impostor_level() == Some(level)
                        && previous == Some(level)
                        && !lod_fades.contains_key(&e)
                        && !posed.contains(&e);
                    if !card {
                        let far = og_render::lod::pixels_per_unit(
                            camera,
                            centre,
                            -l.radius * scale,
                            view_height,
                        );
                        let mine = last_parts.get(&e);
                        let eye = m.inverse().transform_point3(camera.position);
                        for k in 0..l.parts.len() {
                            let own = l.part_errors(k);
                            if own.len() < 2 {
                                seen.push((0, false));
                                continue;
                            }
                            let before = mine.and_then(|p| p.get(k)).map(|&x| x as usize);
                            let per_unit = l.places.get(k).map_or(per_unit, |&[lo, hi]| {
                                og_render::lod::pixels_per_unit(
                                    camera,
                                    m.transform_point3(eye.clamp(lo, hi)),
                                    0.0,
                                    view_height,
                                )
                                .clamp(far, per_unit)
                            });
                            let level = og_render::lod::select(own, per_unit * scale, bias, before);
                            parts_settled &= before == Some(level);
                            seen.push((level as u8, jumped(own, before, level, per_unit)));
                        }
                    }
                    (
                        level,
                        previous == Some(level),
                        jumped(&errors, previous, level, per_unit),
                    )
                }
                None => (0, true, false),
            }
        };
        // Where a part's level turns, the level it leaves and the one it
        // takes are both drawn for a fade's length, dithered against each
        // other (common.wgsl `dither_cut`): the new one draws a share of
        // the pixels, the old one exactly the others, as an HLOD proxy and
        // its models do; a model and its impostor likewise, the model as
        // a whole. A model fading in, cross-fading with a proxy, posed or
        // in a crowd switches at once, as every model does in a camera cut's
        // frame, and a part after a jump or while its model fades with its
        // impostor.
        let fades = look.fx.reveal >= 1.0
            && !rs.scene.frame.camera_cut
            && crossed.is_none()
            && !posed.contains(&e)
            && !r.crowd
            && !debug_lod;
        let card = model_lods.get(&asset).and_then(|l| l.impostor_level());
        // The side of the model a level draws: its impostor's, or 0.
        let side = |level: usize| match card {
            Some(c) if c == level => c as u8,
            _ => 0,
        };
        let fading = (fades && !jump)
            .then(|| {
                let turned = last_drawn
                    .get(&e)
                    .map(|&p| side(p as usize))
                    .filter(|&p| p != side(level));
                let (fade, t) = fade_to(turned, lod_fades.get(&e).copied(), side(level))?;
                lod_fades.insert(e, fade);
                Some((fade.0 as usize, t))
            })
            .flatten();
        if fading.is_none() {
            lod_fades.remove(&e);
        }
        part_fading.clear();
        let kept = last_part_fades.remove(&e);
        if fades && fading.is_none() && (kept.is_some() || !parts_settled) {
            let mine = last_parts.get(&e);
            let old = kept.unwrap_or_default();
            let mut next = Vec::new();
            for (k, &(own, jumped)) in seen.iter().enumerate() {
                if jumped {
                    continue;
                }
                let turned = mine
                    .and_then(|p| p.get(k))
                    .copied()
                    .filter(|&was| was != own);
                let kept = old
                    .iter()
                    .find(|f| f.0 as usize == k)
                    .map(|&(_, from, start)| (from, start));
                if let Some(((from, start), t)) = fade_to(turned, kept, own) {
                    next.push((k as u32, from, start));
                    part_fading.push((k as u32, from, t));
                }
            }
            if !next.is_empty() {
                part_fades.insert(e, next);
            }
        }
        // The parts' hysteresis.
        if !seen.is_empty() {
            let mut levels = last_parts.remove(&e).unwrap_or_default();
            levels.clear();
            levels.extend(seen.iter().map(|s| s.0));
            parts_drawn.insert(e, levels);
        }
        // Copied by the next frame when its level held here (the
        // hysteresis then keeps it), nothing animates it and it is not
        // cross-fading.
        let copyable = settled
            && parts_settled
            && !r.posed
            && !r.crowd
            && crossed.is_none()
            && fading.is_none()
            && part_fading.is_empty();
        if copyable && build.copy_row_at_level(i, level as u8, &mut rs.scene, keys) {
            drawn.insert(e, level as u8);
            continue;
        }
        build.built(false, level as u8, has_lod, copyable);
        drawn.insert(e, level as u8);
        if debug_lod {
            look.fx.flash = 0.8;
            look.fx.flash_color = og_render::lod::debug_color(level);
        }
        // The sides drawn: its own, and the one it fades out from.
        let mut levels = [(level, look); 2];
        let mut level_count = 1usize;
        if let Some((from, t)) = fading {
            levels[0].1.fx.reveal = t;
            let mut out = look;
            out.fx.reveal = 1.0 - t;
            out.fx.fade_out = true;
            levels[1] = (from, out);
            level_count = 2;
        }
        // A swaying model's parts bend on the meshlet path, each mesh
        // with its foliage (a trunk's when it was made without).
        if sway > 0.0 {
            for &(mesh, _, _) in parts.iter() {
                rs.sway.trunk(&mut rs.scene, mesh);
            }
        }
        for &(level, look) in &levels[..level_count] {
            // At its impostor's level a model at rest is one card
            // (og-render's `impostor`), drawn with the scattered copies'
            // passes.
            if let Some(l) = model_lods.get(&asset)
                && let Some((impostor, _)) = l.impostor
                && l.impostor_level() == Some(level)
                && !posed.contains(&e)
            {
                // Prefer the seasonal part on mixed models. Evergreens still
                // need the crown that shades their mesh levels.
                let mut leaves = parts.iter().filter_map(|&(mesh, material, _)| {
                    let f = rs.scene.mesh_foliage(mesh)?;
                    Some(((mesh, material), f))
                });
                let flowers = leaves.clone().find(|(_, f)| f.season.bloom > 0.0);
                let foliage = leaves
                    .clone()
                    .find(|(_, f)| f.season.season > 0.0 && f.season.bloom <= 0.0)
                    .or_else(|| leaves.find(|(_, f)| f.leaves && f.extinction > 0.0));
                let foliage = [foliage, flowers].map(|f| f.map(|(part, _)| part));
                rs.scene.objects.impostors.push(og_render::ImpostorDraw {
                    impostor,
                    transform: m,
                    cast_shadows: look.cast,
                    sway,
                    top: rs.sway.models.get(&asset).map_or(0.0, |m| m.top),
                    reveal: look.fx.reveal,
                    fade_out: look.fx.fade_out,
                    foliage,
                });
                continue;
            }
            // One of a crowd og.anim poses for now (og.ResidentLook's near
            // people) keeps the height, the build and the shade it has there.
            let (mut body, mut own_look) = (m, look);
            if posed.contains(&e)
                && let Some(c) = crowds.get(&e).filter(|c| c.made.is_none())
            {
                body *= Mat4::from_scale(c.own.scale);
                own_look.fx.tint *= c.own.tint;
            }
            if posed.contains(&e)
                && super::fx::posed_model(
                    world,
                    rs,
                    e,
                    asset,
                    body,
                    h.blend_alpha(e),
                    &parts,
                    own_look,
                    keys,
                )
            {
                #[cfg(not(feature = "publish"))]
                if crowds.contains_key(&e) && !led.contains(&e) {
                    rs.notes.push(format!(
                        "og.CrowdAnimation on {} is not drawn: the entity has an og.Skeleton, so og.anim poses it (its rest pose without a player or graph); remove og.Skeleton to draw the crowd clip, or og.CrowdAnimation to keep og.anim",
                        og_ecs::Entity::from_bits(e),
                    ));
                }
                continue;
            }
            if !posed.contains(&e)
                && let Some(crowd) = crowds.get(&e)
            {
                let seconds = crowd_time(h.blend_alpha(e));
                // One dealt a body is drawn as it, not as og.Model's.
                let body = crowd
                    .made
                    .as_ref()
                    .map(|(_, m, d)| m.bodies[d.body].model.asset);
                let own = body.and_then(|b| Some((b, models.get(&b)?)));
                let (asset, parts) = own.map_or((asset, &*parts), |(b, p)| (b, p));
                let lods = model_lods.get(&asset);
                let every = super::fx::makeup::Models {
                    parts: &models,
                    lods: &model_lods,
                };
                if rs.reveal.waits(asset) {
                    continue;
                }
                // A crowd draws whole: its cards read the look's flash word as is.
                let mut look = look;
                look.fx.reveal = 1.0;
                if super::fx::crowd_model(
                    rs, e, asset, m, seconds, crowd, parts, lods, look, every, keys,
                ) {
                    rs.fx.drawn_poses.insert(e, ("crowd", h.blend_alpha(e)));
                    continue;
                }
            }
            if posed.contains(&e) || crowds.contains_key(&e) {
                rs.fx.drawn_poses.insert(e, ("bind", None));
            }
            let part_levels = model_lods.get(&asset).map(|l| &l.parts);
            // Drawn without a pose: a part whose node the glTF hides at
            // rest (KHR_node_visibility, a `.vox` frame after 0) is not
            // drawn, when the parts are the model's own (not a bake's).
            let shown = rs
                .fx
                .models
                .get(&asset)
                .map(|i| &i.part_shown)
                .filter(|s| s.len() == parts.len());
            let part_rooms: &[u32] = rs.fx.models.get(&asset).map_or(&[], |i| &i.part_rooms);
            let bald = match rs.fx.models.get(&asset) {
                Some(i) if !look.hair => i.first_coat.min(parts.len()),
                _ => parts.len(),
            };
            for (k, &(mesh, material, local)) in parts[..bald].iter().enumerate() {
                if shown.is_some_and(|s| !s[k]) || rs.scene.absent(mesh) {
                    continue;
                }
                // The part's own level (`ModelLods::part_errors`), and
                // while it cross-fades the one it leaves: each draws its
                // share of the pixels.
                let own = seen.get(k).map_or(0, |s| s.0 as usize);
                let mut look = look;
                if debug_lod {
                    look.fx.flash_color = og_render::lod::debug_color(own);
                }
                let mut draws = [(own, look); 2];
                let mut draw_count = 1usize;
                if let Some(&(_, from, t)) = part_fading.iter().find(|f| f.0 as usize == k) {
                    draws[0].1.fx.reveal = t;
                    let mut out = look;
                    out.fx.reveal = 1.0 - t;
                    out.fx.fade_out = true;
                    draws[1] = (from as usize, out);
                    draw_count = 2;
                }
                for &(own, look) in &draws[..draw_count] {
                    let material = model_lods
                        .get(&asset)
                        .map_or(material, |l| l.material(k, own, material));
                    // One the meshlet path draws keeps level 0's mesh and is
                    // told the level (`RenderScene::instance_levels`): its
                    // clusters hold every level, the same as the part's
                    // meshes, and its fade in or across levels is dithered
                    // there as anywhere (`InstanceFx::reveal`).
                    let meshlet = !r.worn && rs.scene.meshlet_drawable(mesh, material);
                    if meshlet {
                        let at = rs.scene.objects.instances.len();
                        rs.scene.objects.instance_levels.resize(at + 1, u8::MAX);
                        rs.scene.objects.instance_levels[at] = own as u8;
                    }
                    let mesh = match (own, part_levels.and_then(|l| l.get(k))) {
                        (0, _) | (_, None) => mesh,
                        _ if meshlet => mesh,
                        (l, Some(p)) => {
                            let level = p[l - 1].0;
                            rs.geo.make_level(&mut rs.scene, level);
                            level
                        }
                    };
                    rs.scene.objects.instances.push(og_render::Instance {
                        mesh,
                        material,
                        transform: m * local,
                        material_layer: None,
                        fx: og_render::InstanceFx {
                            lit: match part_rooms.get(k) {
                                Some(&rooms) if rooms > 0 => look.fx.lit,
                                _ => 0,
                            },
                            ..look.fx
                        },
                        cast_shadows: look.cast,
                        receive_shadows: look.receive,
                        sway,
                    });
                    keys.push((e, k as u32));
                }
            }
        }
    }
    if static_row_count == total_rows {
        static_end = rs.scene.objects.instances.len();
    }
    rs.scene.objects.static_count = static_end;
    rs.kept_models = build.finish(&rs.scene, keys);
    // Fractured destructibles follow intact models so flying chunks and debris
    // never shift the kept-model prefix.
    for (parts, r) in chunked {
        let (e, asset, look) = (r.entity, r.asset, r.look);
        let nodes = rs
            .fx
            .models
            .get(&asset)
            .map(|i| i.part_nodes.clone())
            .unwrap_or_default();
        for &(chunk, node, centre, outline) in &fractured[&e].chunks {
            let w = h.world_of(chunk) * Mat4::from_translation(-centre);
            for (k, &(mesh, material, local)) in parts.iter().enumerate() {
                if nodes.get(k) != Some(&(node as usize)) {
                    continue;
                }
                if rs.scene.meshlet_drawable(mesh, material) {
                    let at = rs.scene.objects.instances.len();
                    rs.scene.objects.instance_levels.resize(at + 1, u8::MAX);
                    rs.scene.objects.instance_levels[at] = 0;
                }
                rs.scene.objects.instances.push(og_render::Instance {
                    mesh,
                    material,
                    transform: w * local,
                    material_layer: None,
                    fx: og_render::InstanceFx { outline, ..look.fx },
                    cast_shadows: look.cast,
                    receive_shadows: look.receive,
                    sway: 0.0,
                });
                keys.push((chunk, k as u32));
            }
        }
        // Its fine pieces: instances the renderer's debris layer moves,
        // given where each broke off (og_render::DebrisPiece).
        for d in &fractured[&e].debris {
            let (position, rotation, scale) = d.pose;
            let body = Mat4::from_scale_rotation_translation(scale, rotation, position);
            let mut drawn_by = Vec::new();
            for (k, &(mesh, material, local)) in parts.iter().enumerate() {
                if nodes.get(k) != Some(&(d.node as usize)) {
                    continue;
                }
                let to_mesh = Mat4::from_translation(-d.centre) * local;
                if rs.scene.meshlet_drawable(mesh, material) {
                    let at = rs.scene.objects.instances.len();
                    rs.scene.objects.instance_levels.resize(at + 1, u8::MAX);
                    rs.scene.objects.instance_levels[at] = 0;
                }
                drawn_by.push((rs.scene.objects.instances.len() as u32, to_mesh));
                rs.scene.objects.instances.push(og_render::Instance {
                    mesh,
                    material,
                    transform: body * to_mesh,
                    material_layer: None,
                    fx: look.fx,
                    cast_shadows: look.cast,
                    receive_shadows: look.receive,
                    sway: 0.0,
                });
                // Keyed by the piece, so its previous transform is its own.
                keys.push((d.id, k as u32));
            }
            let piece = og_render::DebrisPiece {
                id: d.id,
                tick: d.tick,
                clock: None,
                position,
                rotation,
                scale,
                velocity: d.velocity,
                angular_velocity: d.angular,
                points: d.points.clone(),
                friction: 0.6,
                restitution: 0.15,
                reach: DEBRIS_REACH,
                instances: drawn_by,
            };
            // Its node's materials in the cook's order: the cut faces' last.
            let materials: Vec<_> = parts
                .iter()
                .enumerate()
                .filter(|(k, _)| nodes.get(*k) == Some(&(d.node as usize)))
                .map(|(_, p)| p.1)
                .collect();
            throw_chips(rs, &piece, &materials, &look, keys);
            rs.scene.objects.debris.push(piece);
        }
        // The grit its broken joints shed.
        let drawn = &fractured[&e];
        let mortar = rs
            .fx
            .model_materials
            .get(&asset)
            .and_then(|m| m.get(drawn.mortar as usize))
            .copied();
        for c in &drawn.crumbs {
            // The clay: the cut faces of the piece on the joint's first side.
            let inner = parts
                .iter()
                .enumerate()
                .rev()
                .find(|(k, _)| nodes.get(*k) == Some(&(c.node as usize)))
                .map(|(_, p)| p.1);
            if let Some(inner) = inner {
                throw_crumb(rs, c, inner, mortar, &look, keys);
            }
        }
    }
    rs.hlod.replaced = replaced;
    rs.model_lods = model_lods;
    rs.lod_drawn = drawn;
    rs.lod_parts = parts_drawn;
    rs.lod_fades = lod_fades;
    rs.lod_part_fades = part_fades;
    rs.models = models;
    rs.baked.overrides = lightmapped_parts;
}

/// og.Mesh rows.
pub(super) fn meshes(
    world: &World,
    rs: &mut RenderState,
    h: &mut Hierarchy,
    keys: &mut Vec<(u64, u32)>,
) {
    let mesh_rows = rs
        .draw
        .mesh
        .as_ref()
        .map(|m| mesh_rows(world, m))
        .unwrap_or_default();
    let RenderState {
        geometries,
        materials,
        scene,
        draw,
        seams,
        terrain,
        ..
    } = rs;
    let rock = |r: &MeshRow| (geometries.get(r.geometry)).is_some_and(|&g| scene.mesh_joins(g));
    seams.meshes((world, draw), &mesh_rows, rock);
    // Meshes.
    {
        scene.objects.instances.reserve(mesh_rows.len());
        keys.reserve(mesh_rows.len());
        for (i, r) in mesh_rows.into_iter().enumerate() {
            if !r.visible {
                continue;
            }
            // A destroyed geometry or material draws nothing: its slot may
            // hold another's by now.
            let (Some(&g), Some(&m)) = (geometries.get(r.geometry), materials.get(r.material))
            else {
                continue;
            };
            if !scene.contains_mesh(g) || !scene.contains_material(m) {
                continue;
            }
            let e = r.entity;
            let w = h.world_of(e);
            let on = crate::present::seam::On {
                scene,
                loaded: &terrain.loaded,
            };
            let (seam, join) = seams.mesh(i, r.seam, (on, h), (g, m), &w);
            // A flashing mesh's flash rides in its instance's record, as
            // og.Model's does: one draw with its unflashed twins (row 85).
            scene.objects.instances.push(og_render::Instance {
                mesh: g,
                material: m,
                transform: w,
                material_layer: u32::try_from(r.layer).ok(),
                fx: og_render::InstanceFx {
                    flash: r.flash,
                    flash_color: r.flash_color,
                    seam,
                    join,
                    ..og_render::InstanceFx::NONE
                },
                cast_shadows: r.cast
                    && (scene.standard_material(m))
                        .is_some_and(og_render::StandardMaterial::is_solid),
                receive_shadows: r.receive,
                sway: 0.0,
            });
            keys.push((e, 0));
        }
    }
}
