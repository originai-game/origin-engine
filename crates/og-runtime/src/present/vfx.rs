//! Composed effects in a frame: every playing og.Vfx expanded into the
//! renderer's particle systems, effect meshes, trails, beams, lights and
//! decals from (asset, seed, startTick, the tick) alone
//! (og_bundle::vfx's `Vfx::draws`), with the handles `crate::bind::vfx`
//! linked at load. Nothing extraction makes is world state.

use crate::bind::vfx::{Link, UNSET, index, lock};
use crate::host::codec::{Rec, Slot};
use crate::present::extract::{Hierarchy, RenderState};
use glam::{Mat4, Vec3};
use og_bundle::vfx::{VfxDrawKind, VfxInstance};
use og_ecs::World;
use og_render::{
    Beam, ColorCurve, Curve, Decal, EffectMesh, LightDesc, LightKind, ParticleSystem, RibbonUv,
    Trail, TrailStyle,
};

/// A playing og.Vfx expanded for the frame: its asset, start, look, layers,
/// time scale and draws, and the particle slots its emitters hold.
///
/// Its emitters and trails are placed at the tick (the simulation and the
/// history step from there) and drawn where the entity is drawn: `drawn`
/// holds, by draw, an emitter's drawn transform in its tick transform's
/// frame or a trail's drawn head less its tick head (as a translation),
/// and `behind` how far before the tick the frame is; empty and 0 at the
/// tick. Every part of one og.Vfx is drawn at the entity's one alpha.
struct Playing<'a> {
    l: &'a crate::bind::vfx::Loaded,
    start: u64,
    cycle_num: u64,
    t_in_cycle: f32,
    time_scale: f32,
    layers: u32,
    /// og.Vfx.layer when og.Vfx.layered: its nodes in the 2D sprite order.
    layer: Option<i32>,
    tint: Vec3,
    emission: f32,
    hue: f32,
    draws: Vec<og_bundle::vfx::VfxDraw>,
    drawn: Vec<Mat4>,
    behind: f32,
    slots: u64,
}

/// Which of the playing effects draw: all of them within
/// RenderSettings.maxVfx and maxVfxParticles; past either, the oldest
/// one-shot effects are left out first, then the oldest looping ones
/// (the same start: the later in the scene's order first kept).
fn kept(playing: &[Playing], q: &og_render::RenderQuality) -> Vec<bool> {
    let mut kept = vec![true; playing.len()];
    let (mut count, mut slots) = (playing.len(), playing.iter().map(|p| p.slots).sum::<u64>());
    let mut order: Vec<usize> = (0..playing.len()).collect();
    order.sort_by_key(|&k| (playing[k].l.vfx.looping, playing[k].start, k));
    for k in order {
        if count <= q.max_vfx as usize && slots <= u64::from(q.max_vfx_particles) {
            break;
        }
        kept[k] = false;
        count -= 1;
        slots -= playing[k].slots;
    }
    kept
}

/// Resolves stable `(start_tick, stop_tick)` for one composed VFX emitter so
/// dynamic `og.TimeGroup` scale changes and `0.0` hitstops never restart the
/// emitter, while looping cycles cleanly restart on each new `cycle_num`.
#[allow(clippy::too_many_arguments)]
fn resolve_vfx_emitter_ticks(
    table: &mut og_core::IdMap<u64, (u64, u64, Option<u64>)>,
    id: u64,
    vfx_start: u64,
    cycle_num: u64,
    t_in_cycle: f32,
    el_at: f32,
    el_life: f32,
    tick: u64,
    rate: f32,
    time_scale: f32,
) -> (u64, Option<u64>) {
    let te = (t_in_cycle - el_at).max(0.0);
    let cycle_key = (vfx_start << 20) ^ cycle_num;
    let eps = 1e-4 / rate.max(1.0);
    let stopped = el_life > 0.0 && te + eps >= el_life;
    let (start_tick, stop_tick) = match table.get(&id).copied() {
        Some((ck, st, sp)) if ck == cycle_key => {
            let sp = if stopped { sp.or(Some(tick)) } else { sp };
            (st, sp)
        }
        _ => {
            let st = if cycle_num == 0 && el_at == 0.0 {
                vfx_start
            } else if time_scale > 0.0 {
                let ago = ((f64::from(te) / f64::from(time_scale)) * f64::from(rate))
                    .round()
                    .max(0.0) as u64;
                tick.saturating_sub(ago)
            } else {
                tick
            };
            let sp = if stopped {
                if time_scale > 0.0 {
                    let dur = ((f64::from(el_life) / f64::from(time_scale)) * f64::from(rate))
                        .round()
                        .max(1.0) as u64;
                    Some((st + dur).min(tick))
                } else {
                    Some(tick)
                }
            } else {
                None
            };
            (st, sp)
        }
    };
    table.insert(id, (cycle_key, start_tick, stop_tick));
    (start_tick, stop_tick)
}

/// Collects playing `og.Vfx` instances directly from packed columns.
/// When `separate_sim_transforms` is true and display interpolation is active,
/// simulation-state elements (`Emitter`, `Trail`) evaluate against the
/// uninterpolated tick transform, with where the frame draws them beside
/// ([`Playing::drawn`]), while single-frame visuals use the blended world
/// transform.
fn collect_playing<'a>(
    world: &World,
    rs: &RenderState,
    h: &mut Hierarchy,
    loaded: &'a [std::sync::Arc<crate::bind::vfx::Loaded>],
    tick: u64,
    rate: f32,
    separate_sim_transforms: bool,
) -> Vec<Playing<'a>> {
    let Some(layout) = rs.draw.fx.vfx.as_ref() else {
        return Vec::new();
    };
    let rows = crate::present::extract::column_rows(world, layout);
    if rows.is_empty() {
        return Vec::new();
    }
    let groups = world.time_groups();
    let asset_s = Slot::of(layout, "asset");
    let seed_s = Slot::of(layout, "seed");
    let start_s = Slot::of(layout, "startTick");
    let scale_s = Slot::of(layout, "scale");
    let tint_s = Slot::of(layout, "tint");
    let emission_s = Slot::of(layout, "emission");
    let hue_s = Slot::of(layout, "hue");
    let params_s = Slot::of(layout, "params");
    let layers_s = Slot::of(layout, "layers");
    let layered_s = Slot::of(layout, "layered");
    let layer_s = Slot::of(layout, "layer");
    let ran_s = Slot::of(layout, "ran");
    let elapsed_s = Slot::of(layout, "elapsed");
    let interpolated = separate_sim_transforms && h.frame_alpha().is_some();
    let mut params_buf = Vec::new();
    let mut playing = Vec::new();
    for (e, v) in crate::present::fx::sorted_column_rows(&rows) {
        let asset = v.uint(&asset_s).unwrap_or(0);
        let Some(l) = index(asset).and_then(|i| loaded.get(i)) else {
            continue;
        };
        let start = v.uint(&start_s).unwrap_or(UNSET);
        if start == UNSET || tick < start {
            continue;
        }
        let time_scale = groups
            .as_ref()
            .map_or(1.0, |g| world.group_scale(g, og_ecs::Entity::from_bits(e)))
            .max(0.0);
        let ran = v.uint(&ran_s).unwrap_or(UNSET);
        let elapsed_now = if ran != UNSET && ran >= start {
            let stored = v.num(&elapsed_s).map_or(0.0, |x| x as f32).max(0.0);
            let extra = tick.saturating_sub(ran + 1);
            (f64::from(stored) + (extra as f64 * f64::from(time_scale)) / f64::from(rate)) as f32
        } else {
            (((tick - start) as f64 * f64::from(time_scale)) / f64::from(rate)) as f32
        };
        let seed = v.uint(&seed_s).map_or(0, |x| x as u32);
        let scale = v.num(&scale_s).map_or(1.0, |x| x as f32).max(0.0);
        let layers = v.uint(&layers_s).map_or(1, |x| x as u32);
        let layer = v
            .flag(&layered_s)
            .unwrap_or(false)
            .then(|| v.int(&layer_s).map_or(0, |x| x as i32));
        let tint = Vec3::new(
            v.lane(&tint_s, "r").map_or(1.0, |x| x as f32),
            v.lane(&tint_s, "g").map_or(1.0, |x| x as f32),
            v.lane(&tint_s, "b").map_or(1.0, |x| x as f32),
        );
        let emission = v.num(&emission_s).map_or(1.0, |x| x as f32);
        let hue = v.num(&hue_s).map_or(0.0, |x| x as f32);
        let hue = if hue.is_finite() { hue } else { 0.0 };
        v.list_f32(&params_s, &mut params_buf);
        let params = l.vfx.values(&params_buf);
        let scale_m = Mat4::from_scale(Vec3::splat(scale));
        // The entity's one alpha for every part (none: drawn at the tick).
        let alpha = if interpolated { h.blend_alpha(e) } else { None };
        let mut drawn = Vec::new();
        let (cycle_num, t_in_cycle, draws) = if alpha.is_some() && l.has_sim_elements {
            let tick_inst = VfxInstance {
                id: e,
                seed,
                transform: h.tick_world_of(e) * scale_m,
                scale,
                tint,
                hue,
                params,
            };
            let drawn_inst = VfxInstance {
                id: e,
                seed,
                transform: h.world_of(e) * scale_m,
                scale,
                tint,
                hue,
                params,
            };
            let (cycle_num, t_in_cycle, tick_draws) =
                l.vfx.draws_at(&tick_inst, elapsed_now, start, rate);
            let (_, _, drawn_draws) = l.vfx.draws_at(&drawn_inst, elapsed_now, start, rate);
            let mut merged = Vec::with_capacity(tick_draws.len());
            for (td, dd) in tick_draws.into_iter().zip(drawn_draws) {
                match (td.kind, dd.kind) {
                    (
                        VfxDrawKind::Emitter { transform: at, .. },
                        VfxDrawKind::Emitter { transform: to, .. },
                    ) => {
                        drawn.push(crate::present::fx::relative(at, to));
                        merged.push(td);
                    }
                    (
                        VfxDrawKind::Trail { position: at, .. },
                        VfxDrawKind::Trail { position: to, .. },
                    ) => {
                        drawn.push(Mat4::from_translation(to - at));
                        merged.push(td);
                    }
                    _ => {
                        drawn.push(Mat4::IDENTITY);
                        merged.push(dd);
                    }
                }
            }
            (cycle_num, t_in_cycle, merged)
        } else {
            let world_m = if alpha.is_some() {
                h.world_of(e)
            } else {
                h.tick_world_of(e)
            };
            let instance = VfxInstance {
                id: e,
                seed,
                transform: world_m * scale_m,
                scale,
                tint,
                hue,
                params,
            };
            l.vfx.draws_at(&instance, elapsed_now, start, rate)
        };
        if draws.is_empty() {
            continue;
        }
        let slots = draws
            .iter()
            .map(|d| match &l.links[d.element] {
                Link::Emitter(_, handle) if matches!(d.kind, VfxDrawKind::Emitter { .. }) => rs
                    .scene
                    .emitter(*handle)
                    .map_or(0, |m| u64::from(m.max_particles)),
                _ => 0,
            })
            .sum();
        playing.push(Playing {
            l,
            start,
            cycle_num,
            t_in_cycle,
            time_scale,
            layers,
            layer,
            tint,
            emission,
            hue,
            draws,
            behind: if drawn.is_empty() {
                0.0
            } else {
                alpha.map_or(0.0, |a| (1.0 - a).clamp(0.0, 1.0))
            },
            drawn,
            slots,
        });
    }
    playing
}

/// Lightweight tick-start extraction of composed VFX emitters only, using the
/// live world `rate` (never stale `scene.frame.tick_rate` before frame 1).
pub(crate) fn extract_particles(
    world: &World,
    rs: &mut RenderState,
    h: &mut Hierarchy,
    tick: u64,
    rate: f32,
    out: &mut Vec<ParticleSystem>,
) {
    let Some(registry) = rs.effects.vfx.clone() else {
        return;
    };
    let loaded = lock(&registry).clone();
    if loaded.iter().all(|l| !l.has_emitters) {
        return;
    }
    let rate = rate.max(1.0);
    let playing = collect_playing(world, rs, h, &loaded, tick, rate, false);
    if playing.is_empty() {
        rs.fx.vfx_emitters.clear();
        return;
    }
    let kept = kept(&playing, &rs.scene.frame.quality);
    let mut air: Option<og_env::air::Air> = None;
    let mut live_ids = Vec::new();
    for (p, _) in playing.into_iter().zip(kept).filter(|(_, k)| *k) {
        if !p.l.has_emitters {
            continue;
        }
        let Playing {
            l,
            start,
            cycle_num,
            t_in_cycle,
            time_scale,
            layer,
            tint,
            emission,
            hue,
            draws,
            ..
        } = p;
        for d in draws {
            if let (
                VfxDrawKind::Emitter {
                    transform,
                    seed,
                    emission: amount,
                    ..
                },
                Link::Emitter(index, handle),
            ) = (d.kind, &l.links[d.element])
            {
                if !crate::present::fx::emitter_ready(
                    &mut rs.scene,
                    &rs.fx,
                    &rs.texture_arrays,
                    *index,
                    *handle,
                ) {
                    continue;
                }
                let el = &l.vfx.elements[d.element];
                let (start_tick, stop_tick) = resolve_vfx_emitter_ticks(
                    &mut rs.fx.vfx_emitters,
                    d.id,
                    start,
                    cycle_num,
                    t_in_cycle,
                    el.at,
                    el.life,
                    tick,
                    rate,
                    time_scale,
                );
                live_ids.push(d.id);
                let air = air.get_or_insert_with(|| rs.draw.atmo.air(world, h));
                out.push(ParticleSystem {
                    stop_tick,
                    start_tick,
                    time_scale,
                    air: air.at(transform.w_axis.truncate()),
                    tint,
                    emission: (emission * amount).clamp(0.0, 1.0),
                    hue,
                    layer,
                    ..ParticleSystem::new(d.id, *handle, transform, seed, tick)
                });
            }
        }
    }
    rs.fx.vfx_emitters.retain(|id, _| live_ids.contains(id));
}

/// Every playing og.Vfx expanded into the scene's systems, meshes, trails,
/// beams, lights and decals for the frame at `tick`. A `frame`'s
/// extraction also counts the effects drawn and left out (`kept`).
pub(crate) fn extract(
    world: &World,
    rs: &mut RenderState,
    h: &mut Hierarchy,
    tick: u64,
    frame: bool,
) {
    let Some(registry) = rs.effects.vfx.clone() else {
        return;
    };
    let loaded = lock(&registry).clone();
    let rate = rs.scene.frame.tick_rate.max(1.0);
    let playing = collect_playing(world, rs, h, &loaded, tick, rate, true);
    if playing.is_empty() {
        rs.fx.vfx_emitters.clear();
        if frame {
            rs.vfx_drawn = 0;
            rs.vfx_dropped = 0;
        }
        return;
    }
    let kept = kept(&playing, &rs.scene.frame.quality);
    if frame {
        rs.vfx_drawn = kept.iter().filter(|k| **k).count() as u32;
        rs.vfx_dropped = playing.len() as u32 - rs.vfx_drawn;
    }
    let mut air: Option<og_env::air::Air> = None;
    let mut live_ids = Vec::new();
    for (p, _) in playing.into_iter().zip(kept).filter(|(_, k)| *k) {
        let Playing {
            l,
            start,
            cycle_num,
            t_in_cycle,
            time_scale,
            layers,
            layer,
            tint,
            emission,
            hue,
            draws,
            drawn,
            behind,
            ..
        } = p;
        for (k, d) in draws.into_iter().enumerate() {
            let id = d.id;
            let moved = drawn.get(k).copied().unwrap_or(Mat4::IDENTITY);
            // A layered effect draws only what has a 2D draw (og.vfx.spawn
            // refuses the rest; an og.Vfx written directly leaves it out).
            if layer.is_some()
                && !layered_draw(
                    &l.vfx.elements[d.element].kind,
                    &rs.scene,
                    &l.links[d.element],
                )
            {
                continue;
            }
            match (d.kind, &l.links[d.element]) {
                (
                    VfxDrawKind::Emitter {
                        transform,
                        seed,
                        emission: amount,
                        ..
                    },
                    Link::Emitter(index, handle),
                ) => {
                    if !crate::present::fx::emitter_ready(
                        &mut rs.scene,
                        &rs.fx,
                        &rs.texture_arrays,
                        *index,
                        *handle,
                    ) {
                        continue;
                    }
                    let el = &l.vfx.elements[d.element];
                    let (start_tick, stop_tick) = resolve_vfx_emitter_ticks(
                        &mut rs.fx.vfx_emitters,
                        id,
                        start,
                        cycle_num,
                        t_in_cycle,
                        el.at,
                        el.life,
                        tick,
                        rate,
                        time_scale,
                    );
                    live_ids.push(id);
                    if layers != 1 {
                        rs.scene
                            .effects
                            .particle_layers
                            .resize(rs.scene.effects.particles.len(), 1);
                        rs.scene.effects.particle_layers.push(layers);
                    }
                    // The frame's air, read once for the first emitter it carries.
                    let air = air.get_or_insert_with(|| rs.draw.atmo.air(world, h));
                    rs.scene.effects.particles.push(ParticleSystem {
                        stop_tick,
                        start_tick,
                        time_scale,
                        drawn: moved,
                        behind,
                        air: air.at(transform.w_axis.truncate()),
                        tint,
                        emission: (emission * amount).clamp(0.0, 1.0),
                        hue,
                        layer,
                        ..ParticleSystem::new(id, *handle, transform, seed, tick)
                    });
                }
                (
                    VfxDrawKind::Mesh {
                        transform,
                        life,
                        seed,
                        color,
                        look,
                        billboard,
                    },
                    Link::Mesh(mesh, material),
                ) => {
                    rs.scene.effects.effect_meshes.push(EffectMesh {
                        id,
                        mesh: *mesh,
                        material: *material,
                        transform,
                        life,
                        seed,
                        color,
                        look,
                        layers,
                        hue,
                        billboard,
                        layer,
                    });
                }
                (
                    VfxDrawKind::Trail {
                        position,
                        lifetime,
                        min_distance,
                        width,
                        color,
                    },
                    Link::Effect(effect),
                ) => {
                    let style = TrailStyle {
                        lifetime,
                        min_distance,
                        width: Curve::linear(width[0], width[1]),
                        color: ColorCurve::constant(color),
                        uv: RibbonUv::Stretch,
                        effect: *effect,
                        ..Default::default()
                    };
                    let handle = rs.fx.trail_style(&mut rs.scene, id, style);
                    if let Some(layer) = layer {
                        rs.scene.effects.trail_layers.push((id, layer));
                    }
                    rs.scene.effects.trails.push(Trail {
                        id,
                        style: handle,
                        position,
                        drawn: moved.w_axis.truncate(),
                        tick,
                    });
                }
                (
                    VfxDrawKind::Beam {
                        start,
                        end,
                        width,
                        color,
                        segments,
                        jitter,
                        seed,
                    },
                    Link::Effect(effect),
                ) => {
                    rs.scene.effects.beams.push(Beam {
                        start,
                        end,
                        width,
                        color,
                        segments,
                        jitter,
                        seed,
                        effect: *effect,
                        ..Default::default()
                    });
                }
                (
                    VfxDrawKind::Light {
                        position,
                        color,
                        intensity,
                        range,
                    },
                    _,
                ) => {
                    rs.scene.lighting.lights.push(LightDesc {
                        kind: LightKind::Point,
                        position,
                        color,
                        intensity,
                        range,
                        radius: 0.0,
                        cast_shadows: false,
                        mobility: og_render::LightMobility::Movable,
                    });
                }
                (
                    VfxDrawKind::Decal {
                        transform,
                        uv,
                        color,
                        emissive,
                        normal_scale,
                        roughness,
                        metallic,
                        wet,
                        angle_fade,
                    },
                    Link::Decal { texture, normal },
                ) => {
                    rs.scene.effects.decals.push(Decal {
                        transform,
                        texture: *texture,
                        normal_map: *normal,
                        uv_rect: uv,
                        color,
                        emissive,
                        roughness,
                        metallic,
                        wet,
                        angle_fade_degrees: angle_fade,
                        normal_scale,
                    });
                }
                _ => {}
            }
        }
    }
    rs.fx.vfx_emitters.retain(|id, _| live_ids.contains(id));
}

/// Whether element `kind`, linked as `link`, has a draw in the 2D sprite
/// order (a layered og.Vfx's): glows, meshes, trails, sprite-mode
/// emitters, and what draws nothing or draws as a sprite of its own
/// (flipbooks, sounds, shakes). Beams, lights, decals and billboard or
/// mesh emitters have none.
pub(crate) fn layered_draw(
    kind: &og_bundle::vfx::VfxKind,
    scene: &og_render::RenderScene,
    link: &Link,
) -> bool {
    use og_bundle::vfx::VfxKind;
    match kind {
        VfxKind::Emitter { .. } => matches!(
            link,
            Link::Emitter(_, h) if scene
                .emitter(*h)
                .is_some_and(|e| matches!(e.render, og_render::ParticleRender::Sprite { .. }))
        ),
        VfxKind::Beam { .. } | VfxKind::Light { .. } | VfxKind::Decal { .. } => false,
        VfxKind::Mesh { .. }
        | VfxKind::Glow { .. }
        | VfxKind::Trail { .. }
        | VfxKind::Flipbook { .. }
        | VfxKind::Sound { .. }
        | VfxKind::Shake { .. } => true,
    }
}
