//! Composed effects in a frame: every playing og.Vfx expanded into the
//! renderer's particle systems, effect meshes, trails, beams, lights and
//! decals from (asset, seed, startTick, its seconds) alone
//! (og_bundle::vfx's `Vfx::draws_at`), with the handles `crate::bind::vfx`
//! linked at load. Nothing extraction makes is world state.
//!
//! Everything in one og.Vfx runs on its clock: its seconds (og.Vfx.elapsed,
//! the global time scale times its og.TimeGroup's), counted in ticks of the
//! world's rate from its start ([`og_bundle::vfx::Vfx::clock_tick`]). Its
//! emitters and trails step on that clock at scale 1, so a slowed effect
//! steps them more seldom and a paused one holds them, and a frame between
//! two of its ticks draws them `behind` its latest.

use crate::bind::vfx::{Link, UNSET, index, lock};
use crate::host::codec::{Layout, Rec, Slot};
use crate::present::extract::Touch;
use crate::present::extract::{Hierarchy, RenderState, inputs};
use glam::{Mat4, Vec3};
use og_bundle::vfx::{Vfx, VfxDraw, VfxDrawKind, VfxInstance};
use og_core::IdMap;
use og_ecs::World;
use og_render::{
    Beam, ColorCurve, Curve, Decal, EffectMesh, LightDesc, LightKind, ParticleSystem, RibbonUv,
    TrailStyle,
};
use std::sync::Arc;

mod debris;
mod sweep;
pub(crate) use debris::Thrown;
use sweep::Edge;
pub(crate) use sweep::Sweeps;

/// The instances an effect changed this frame, and how.
type Touched = Vec<(u32, Touch)>;

#[cfg(not(feature = "publish"))]
#[derive(serde::Serialize)]
pub(crate) struct Limited {
    entity: u64,
    asset: String,
    priority: i32,
    significance: u8,
    slots: u64,
    share: f32,
    limit: &'static str,
}

/// A playing og.Vfx's layers as the last frame drew them (the render
/// dump's `vfx.effects`): the share of its particles kept (0: left out
/// past RenderSettings.maxVfx or maxVfxParticles) and each element.
#[cfg(not(feature = "publish"))]
#[derive(serde::Serialize)]
pub(crate) struct Layers {
    pub entity: u64,
    pub asset: String,
    pub elapsed: f32,
    pub share: f32,
    pub layers: Vec<Layer>,
}

/// One element of a playing og.Vfx in the last frame: `enabled` by its
/// `when` and og.vfx.select, `active` in its time window (it made a draw),
/// `drawn` when the renderer was handed something for it (an emitter whose
/// assets are loaded, a trail with a span, a beam with an end), and the
/// particle system it ran as (`system`, the dump joins its counts). A cue
/// (a shake, a hit stop, a sound) plays outside the frame's draws: `active`
/// and `drawn` are null.
#[cfg(not(feature = "publish"))]
#[derive(serde::Serialize)]
pub(crate) struct Layer {
    pub index: usize,
    pub kind: &'static str,
    pub enabled: bool,
    pub active: Option<bool>,
    pub drawn: Option<bool>,
    pub system: Option<u64>,
}

/// A playing og.Vfx expanded for the frame: its asset, start, clock, look,
/// layers and draws, and the particle slots its emitters hold.
///
/// Its emitters and trails are placed at the tick (the simulation and the
/// history step from there) and drawn where the entity is drawn: `drawn`
/// holds, by draw, an emitter's drawn transform in its tick transform's
/// frame or a trail's drawn head less its tick head (as a translation),
/// and `alpha_behind` how far before the world's tick the frame is; empty
/// and 0 at the tick. Every part of one og.Vfx is drawn at the entity's
/// one alpha.
struct Playing<'a> {
    /// Its og.Vfx's entity.
    entity: u64,
    l: &'a crate::bind::vfx::Loaded,
    start: u64,
    /// Its clock's tick (its start plus [`Vfx::clock_tick`]): what its
    /// emitters and trails step to.
    clock: u64,
    /// How far its seconds are short of `clock`, in its ticks (0 to 1).
    lag: f32,
    /// Its seconds per world second (the global scale times its group's).
    scale: f32,
    /// Effect-local elapsed seconds on its TimeGroup clock.
    elapsed: f32,
    priority: i32,
    significance: u8,
    edge: Edge,
    anchored_edges: IdMap<usize, Edge>,
    beam_target: u64,
    /// Where og.Vfx.particleTarget is at the tick, which its particles step with.
    particle_target: Option<Vec3>,
    /// og.Vfx.source.
    source: u64,
    /// og.Vfx.body.
    body: u64,
    layers: u32,
    /// og.Vfx.layer when og.Vfx.layered: its nodes in the 2D sprite order.
    layer: Option<i32>,
    tint: Vec3,
    emission: f32,
    hue: f32,
    /// og.Vfx.screen.
    screen: f32,
    draws: Vec<og_bundle::vfx::VfxDraw>,
    drawn: Vec<Mat4>,
    alpha_behind: f32,
    slots: u64,
    /// Its og.Vfx.params as the asset reads them (`when`).
    #[cfg_attr(feature = "publish", allow(dead_code))]
    values: og_bundle::vfx::VfxValues,
}

impl Playing<'_> {
    /// How far before its clock's tick a frame draws its emitters, in its
    /// ticks: its lag, and the frame's place before the world's tick at
    /// its scale.
    fn behind(&self) -> f32 {
        (self.lag + self.alpha_behind * self.scale).clamp(0.0, 1.0)
    }
}

/// How far an effect of scale 1 is taken to reach where the game does not say (m).
const USUAL_RADIUS: f32 = 1.5;

// Use the model LOD projection, normalized to view height. Broad bands
// keep small camera movements from continually evicting adjacent effects.
fn significance(cam: &og_render::Camera, center: Vec3, radius: f32) -> u8 {
    let depth = (center - cam.position).dot((cam.target - cam.position).normalize_or_zero());
    if depth + radius < cam.near || depth - radius > cam.far {
        return 0;
    }
    let fraction = 2.0 * radius * og_render::lod::pixels_per_unit(cam, center, radius, 1.0);
    match fraction {
        f if f < 0.02 => 1,
        f if f < 0.1 => 2,
        _ => 3,
    }
}

#[test]
fn effect_significance_respects_projection() {
    let cam = og_render::Camera {
        position: Vec3::ZERO,
        target: Vec3::NEG_Z,
        ..Default::default()
    };
    assert_eq!(significance(&cam, Vec3::Z * 3.0, 1.0), 0);
    assert_eq!(significance(&cam, Vec3::NEG_Z * 3.0, 1.0), 3);
    assert_eq!(significance(&cam, Vec3::NEG_Z * 300.0, 1.0), 1);
    let ortho = og_render::Camera::orthographic_2d(glam::Vec2::ZERO, 10.0);
    for z in [-80.0, 80.0] {
        assert_eq!(significance(&ortho, Vec3::Z * z, 0.25), 2);
    }
}

/// Which of the playing effects draw, and what share of their particles:
/// all of them within RenderSettings.maxVfx and maxVfxParticles; past
/// either, lower priority goes first, then one-shots before loops, then
/// smaller projected size bands and older starts (ties: later in scene order first
/// kept), down to the last, which is thinned to the particle budget rather
/// than left out. 0 is left out.
fn kept(
    playing: &[Playing],
    q: &og_render::RenderQuality,
    mut report: impl FnMut(&Playing, f32, &'static str),
) -> Vec<f32> {
    let mut kept = vec![1.0; playing.len()];
    // One of flipbooks alone costs its sprites, which og.vfx keeps.
    let counts = |p: &Playing| {
        let sprite = |d: &og_bundle::vfx::VfxDraw| matches!(d.kind, VfxDrawKind::Flipbook { .. });
        !p.draws.iter().all(sprite)
    };
    let mut count = playing.iter().filter(|p| counts(p)).count();
    let mut slots = playing.iter().map(|p| p.slots).sum::<u64>();
    let budget = u64::from(q.max_vfx_particles);
    if count <= q.max_vfx as usize && slots <= budget {
        return kept;
    }
    let mut order: Vec<usize> = (0..playing.len())
        .filter(|&k| counts(&playing[k]))
        .collect();
    order.sort_by_key(|&k| {
        (
            playing[k].priority,
            playing[k].l.vfx.looping || playing[k].l.vfx.sustain.is_some(),
            playing[k].significance,
            playing[k].start,
            k,
        )
    });
    for k in order {
        let fits = count <= q.max_vfx as usize && slots <= budget;
        if fits || (count == 1 && q.max_vfx > 0) {
            break;
        }
        let reason = match (count > q.max_vfx as usize, slots > budget) {
            (true, true) => "maxVfx+maxVfxParticles",
            (true, false) => "maxVfx",
            _ => "maxVfxParticles",
        };
        report(&playing[k], 0.0, reason);
        kept[k] = 0.0;
        count -= 1;
        slots -= playing[k].slots;
    }
    if count > 0 && slots > budget {
        // One effect alone over the budget: thinned to it.
        let share = budget as f32 / slots as f32;
        for (p, k) in playing.iter().zip(&mut kept).filter(|(_, k)| **k > 0.0) {
            report(p, share, "maxVfxParticles");
            *k = share;
        }
    }
    kept
}

enum Poses<'a> {
    Tick(&'a IdMap<u64, Mat4>),
    Frame(&'a mut Hierarchy),
}

/// Collects playing `og.Vfx` instances directly from packed columns.
/// When drawing a frame and display interpolation is active,
/// simulation-state elements (`Emitter`, `Trail`) evaluate against the
/// uninterpolated tick transform, with where the frame draws them beside
/// ([`Playing::drawn`]), while single-frame visuals use the blended world
/// transform.
fn collect_playing<'a>(
    world: &World,
    rs: &RenderState,
    mut poses: Poses<'_>,
    loaded: &'a [std::sync::Arc<crate::bind::vfx::Loaded>],
    tick: u64,
    rate: f32,
) -> Vec<Playing<'a>> {
    let Some(layout) = rs.draw.fx.vfx.as_ref() else {
        return Vec::new();
    };
    let rows = crate::present::extract::column_rows(world, layout);
    if rows.is_empty() {
        return Vec::new();
    }
    let groups = world.time_groups();
    let time = world.time_scale();
    let pause_s = Slot::of(layout, "pauseOnHitStop");
    let asset_s = Slot::of(layout, "asset");
    let seed_s = Slot::of(layout, "seed");
    let start_s = Slot::of(layout, "startTick");
    let scale_s = Slot::of(layout, "scale");
    let tint_s = Slot::of(layout, "tint");
    let amount_s = Slot::of(layout, "amount");
    let emission_s = Slot::of(layout, "emission");
    let hue_s = Slot::of(layout, "hue");
    let screen_s = Slot::of(layout, "screen");
    let params_s = Slot::of(layout, "params");
    let priority_s = Slot::of(layout, "priority");
    let radius_s = Slot::of(layout, "significanceRadius");
    let axis_s = Slot::of(layout, "trailAxis");
    let edge_s = Slot::of(layout, "trailTarget");
    let target_s = Slot::of(layout, "beamTarget");
    let sought_s = Slot::of(layout, "particleTarget");
    let source_s = Slot::of(layout, "source");
    let body_s = Slot::of(layout, "body");
    let layers_s = Slot::of(layout, "layers");
    let layered_s = Slot::of(layout, "layered");
    let layer_s = Slot::of(layout, "layer");
    let ran_s = Slot::of(layout, "ran");
    let ran_from_s = Slot::of(layout, "ranFrom");
    let elapsed_s = Slot::of(layout, "elapsed");
    let stopped_s = Slot::of(layout, "stoppedAt");
    let ended_s = Slot::of(layout, "ended");
    let drawing = matches!(poses, Poses::Frame(_));
    let scene = inputs(&rs.scene, &rs.backend, &rs.pending_frame);
    let interpolated = matches!(&poses, Poses::Frame(h) if h.frame_alpha().is_some());
    // Resolve from the current world, never a cache of pre-restore ids.
    static PART: std::sync::LazyLock<Layout> = std::sync::LazyLock::new(|| {
        Layout::from_decl(
            og_api::host::RECORDS
                .iter()
                .find(|d| d.schema == crate::bind::vfx::PART)
                .unwrap(),
        )
        .unwrap()
    });
    let owner_s = Slot::of(&PART, "anchorFor");
    let element_s = Slot::of(&PART, "element");
    let mut anchors: IdMap<u64, IdMap<usize, u64>> = IdMap::new();
    for (socket, part) in crate::present::extract::column_rows(world, &PART).iter() {
        if let Some(owner) = part.uint(&owner_s).filter(|o| *o != 0) {
            let i = part.uint(&element_s).unwrap_or(0) as usize;
            anchors.entry(owner).or_default().insert(i, socket);
        }
    }
    let mut params_buf = Vec::new();
    let rows = crate::present::fx::sorted_column_rows(&rows);
    let mut playing = Vec::with_capacity(rows.len());
    for (e, v) in rows {
        let asset = v.uint(&asset_s).unwrap_or(0);
        let Some(l) = index(asset).and_then(|i| loaded.get(i)) else {
            continue;
        };
        let start = v.uint(&start_s).unwrap_or(UNSET);
        if start == UNSET || tick < start {
            continue;
        }
        let ran = v.uint(&ran_s).unwrap_or(UNSET);
        let current = ran != UNSET && v.uint(&ran_from_s).unwrap_or(UNSET) == start;
        if current && v.flag(&ended_s).unwrap_or(false) {
            continue;
        }
        let time_scale = world.effect_pace(
            &time,
            groups.as_ref(),
            og_ecs::Entity::from_bits(e),
            v.flag(&pause_s) == Some(true),
        );
        let per_tick = f64::from(time_scale) / f64::from(rate);
        let (elapsed_now, stopped) = if current {
            let stored = v.num(&elapsed_s).unwrap_or(0.0).max(0.0);
            let extra = tick.saturating_sub(ran + 1);
            let stopped = v.num(&stopped_s).filter(|s| *s >= 0.0);
            (stored + extra as f64 * per_tick, stopped)
        } else {
            ((tick - start) as f64 * per_tick, None)
        };
        let k = Vfx::clock_tick(elapsed_now, rate);
        let lag = (k as f64 - elapsed_now * f64::from(rate)).clamp(0.0, 1.0) as f32;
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
        let mut values = l.vfx.values(&params_buf);
        values.amount = v.num(&amount_s).map_or(1.0, |x| x as f32);
        let scale_m = Mat4::from_scale(Vec3::splat(scale));
        // The entity's one alpha for every part (none: drawn at the tick).
        let alpha = match &mut poses {
            Poses::Frame(h) if interpolated => h.blend_alpha(e),
            _ => None,
        };
        let mut matrix = |id, drawn| match &mut poses {
            Poses::Tick(frames) => {
                world.matrix_world_with_frames(og_ecs::Entity::from_bits(id), frames)
            }
            Poses::Frame(h) if drawn => h.world_of(id),
            Poses::Frame(h) => h.tick_world_of(id),
        };
        let at_tick = matrix(e, false);
        let local = crate::present::fx::col_vec3(&v, &axis_s, Vec3::ZERO);
        let target = v.uint(&edge_s).unwrap_or(0);
        let edge = if layer.is_some() {
            Edge::Camera
        } else if target != 0 {
            if world.is_alive(og_ecs::Entity::from_bits(target)) {
                let transform = matrix(target, interpolated);
                Edge::Socket(transform.w_axis.truncate())
            } else {
                Edge::Missing
            }
        } else if local != Vec3::ZERO {
            let transform = if interpolated {
                matrix(e, true)
            } else {
                at_tick
            };
            Edge::Axis(transform.transform_vector3(local).normalize_or_zero())
        } else {
            Edge::Camera
        };
        let sockets = anchors.get(&e);
        let mut anchored_edges = IdMap::new();
        let mut evaluate = |frame: bool| {
            let instance = VfxInstance {
                id: e,
                seed,
                transform: (if frame { matrix(e, true) } else { at_tick }) * scale_m,
                scale,
                tint,
                hue,
                values,
            };
            l.vfx
                .draws_at_with(&instance, elapsed_now, start, rate, stopped, |i| {
                    let Some(&socket) = sockets.and_then(|s| s.get(&i)) else {
                        return instance.transform;
                    };
                    let m = matrix(socket, frame);
                    if matches!(edge, Edge::Axis(_))
                        && matches!(
                            l.vfx.elements[i].kind,
                            og_bundle::vfx::VfxKind::Trail { .. }
                        )
                    {
                        anchored_edges.insert(
                            i,
                            Edge::Axis(m.transform_vector3(local).normalize_or_zero()),
                        );
                    }
                    m * scale_m
                })
        };
        let mut drawn = Vec::new();
        let mut draws = if alpha.is_some() && l.has_sim_elements {
            let tick_draws = evaluate(false);
            let drawn_draws = evaluate(true);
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
            merged
        } else {
            evaluate(alpha.is_some())
        };
        if draws.is_empty() {
            continue;
        }
        // Flash reduction resamples lights, never emission or trail poses.
        if drawing && rs.display.settings.reduce_flashing {
            let instance = VfxInstance {
                id: e,
                seed,
                transform: Mat4::IDENTITY,
                scale,
                tint,
                hue,
                values,
            };
            steady(&mut draws, |ago| {
                (l.vfx).draws_at(&instance, elapsed_now - ago, start, rate, stopped)
            });
        }
        for (i, el) in l.vfx.elements.iter().enumerate() {
            if let og_bundle::vfx::VfxKind::Trail { ground, .. } = &el.kind
                && *ground > 0.0
                && layer.is_none()
            {
                anchored_edges.insert(i, Edge::Ground(*ground * scale));
            }
        }
        let slots = draws
            .iter()
            .map(|d| match &l.links[d.element] {
                Link::Emitter(_, handle) if matches!(d.kind, VfxDrawKind::Emitter { .. }) => scene
                    .emitter(*handle)
                    .map_or(0, |m| u64::from(m.max_particles)),
                _ => 0,
            })
            .sum();
        playing.push(Playing {
            entity: e,
            l,
            start,
            clock: start + k,
            lag,
            scale: time_scale,
            elapsed: elapsed_now as f32,
            priority: v.int(&priority_s).unwrap_or(0) as i32,
            significance: significance(
                &scene.frame.camera,
                at_tick.w_axis.truncate(),
                match v.num(&radius_s) {
                    Some(r) if r > 0.0 => r as f32,
                    _ => USUAL_RADIUS * scale,
                },
            ),
            beam_target: v.uint(&target_s).unwrap_or(0),
            particle_target: (v.uint(&sought_s))
                .filter(|&t| t != 0 && world.is_alive(og_ecs::Entity::from_bits(t)))
                .map(|t| matrix(t, false).w_axis.truncate()),
            source: v.uint(&source_s).unwrap_or(0),
            body: v.uint(&body_s).unwrap_or(0),
            edge,
            anchored_edges,
            layers,
            layer,
            tint,
            emission,
            hue,
            screen: v.num(&screen_s).map_or(1.0, |x| x as f32).max(0.0),
            draws,
            alpha_behind: if drawn.is_empty() {
                0.0
            } else {
                alpha.map_or(0.0, |a| (1.0 - a).clamp(0.0, 1.0))
            },
            drawn,
            slots,
            values,
        });
    }
    playing
}

/// DisplaySettings.reduceFlashing: the most times a second a light may flash or
/// a bolt jump, which WCAG 2.2 puts at three.
const FLASHES: f32 = 3.0;

/// Gives each light of `draws` its mean over the last flash's length, so that
/// it swells and sinks where it flickered. `then` has the effect's draws some
/// seconds ago.
fn steady(draws: &mut [VfxDraw], then: impl Fn(f64) -> Vec<VfxDraw>) {
    const SAMPLES: usize = 8;
    let light = |d: &VfxDraw| match d.kind {
        VfxDrawKind::Light { intensity, .. } => Some(intensity),
        _ => None,
    };
    if !draws.iter().any(|d| light(d).is_some()) {
        return;
    }
    let step = 1.0 / f64::from(FLASHES) / SAMPLES as f64;
    let before: Vec<_> = (1..SAMPLES).map(|k| then(k as f64 * step)).collect();
    for d in draws {
        let element = d.element;
        if let VfxDrawKind::Light { intensity, .. } = &mut d.kind {
            let past = before.iter().flatten().filter(|b| b.element == element);
            *intensity = (*intensity + past.filter_map(light).sum::<f32>()) / SAMPLES as f32;
        }
    }
}

/// The ticks of its clock an effect's emitter `id` skipped since its
/// history's last (an effect faster than the world's tick steps more than
/// one a tick), so each joins the history as a tick of its own; none
/// after a restart or a gap longer than a history keeps.
fn skipped(rs: &RenderState, id: u64, start_tick: u64, clock: u64) -> std::ops::Range<u64> {
    let last = rs
        .particle_history
        .get(&id)
        .and_then(|h| h.ticks().last())
        .filter(|t| t.start_tick == start_tick && t.tick >= start_tick && t.tick < clock);
    match last {
        Some(t) if clock - t.tick <= 1024 => t.tick + 1..clock,
        _ => clock..clock,
    }
}

/// `target` in the frame of an emitter at `transform`; the emitter's own place
/// without one, or where its scale of zero leaves it no frame.
fn sought_from(target: Option<Vec3>, transform: Mat4) -> Vec3 {
    target
        .filter(|_| transform.determinant() != 0.0)
        .map_or(Vec3::ZERO, |t| transform.inverse().transform_point3(t))
}

/// Lightweight tick-start extraction of composed VFX emitters only, using the
/// live world `rate` (never stale `scene.frame.tick_rate` before frame 1):
/// each on its effect's clock, with the clock's ticks it skipped since.
pub(crate) fn extract_particles(
    world: &World,
    rs: &mut RenderState,
    frames: &IdMap<u64, Mat4>,
    tick: u64,
    rate: f32,
    out: &mut Vec<ParticleSystem>,
) {
    let Some(registry) = rs.effects.vfx.clone() else {
        return;
    };
    let loaded = lock(&registry).clone();
    if loaded.iter().all(|l| !l.has_sim_elements) {
        return;
    }
    let rate = rate.max(1.0);
    let playing = collect_playing(world, rs, Poses::Tick(frames), &loaded, tick, rate);
    let physics = rs.draw.atmo.physics.clone();
    rs.sweeps.record(&playing, rate, |p, at, reach| {
        let own = crate::bind::vfx::contact::lineage(p.source, p.entity, |e| world.parent_of(e));
        // From a hand's breadth over it: what lies on the ground is not under it.
        let way = (at + Vec3::Y * 0.1, at - Vec3::Y * reach);
        let physics = physics.as_ref()?;
        let on = crate::bind::vfx::contact::meet(physics, way, 0.0, 0, &own).ok()??;
        Some((on.point, on.normal.try_normalize()?))
    });
    if playing.is_empty() {
        return;
    }
    let scene = inputs(&rs.scene, &rs.backend, &rs.pending_frame);
    let kept = kept(&playing, &scene.frame.quality, |_, _, _| {});
    let mut air = None;
    for (p, share) in playing.into_iter().zip(kept).filter(|(_, k)| *k > 0.0) {
        if !p.l.has_emitters {
            continue;
        }
        for d in &p.draws {
            if let (
                VfxDrawKind::Emitter {
                    transform,
                    seed,
                    emission: amount,
                    brightness,
                    start_tick,
                    stop_tick,
                },
                Link::Emitter(index, handle),
            ) = (d.kind, &p.l.links[d.element])
            {
                // tick_state already checked every array on a submitted frame.
                if rs.pending_frame.is_none()
                    && !crate::present::fx::emitter_ready(
                        &mut rs.scene,
                        &rs.fx,
                        &rs.texture_arrays,
                        *index,
                        *handle,
                    )
                {
                    continue;
                }
                let air = air.get_or_insert_with(|| {
                    Arc::new(rs.draw.atmo.air(world, |e| {
                        world.matrix_world_with_frames(og_ecs::Entity::from_bits(e), frames)
                    }))
                });
                let sys = ParticleSystem {
                    id: d.id,
                    emitter: *handle,
                    transform,
                    drawn: Mat4::IDENTITY,
                    behind: 0.0,
                    seed,
                    tick: p.clock,
                    time_scale: 1.0,
                    stop_tick,
                    start_tick,
                    air: air.clone(),
                    target: sought_from(p.particle_target, transform),
                    tint: p.tint * brightness,
                    opacity: 1.0,
                    emission: (p.emission * amount * share).clamp(0.0, 1.0),
                    hue: p.hue,
                    layer: p.layer,
                };
                for t in skipped(rs, d.id, start_tick, p.clock) {
                    out.push(ParticleSystem {
                        tick: t,
                        ..sys.clone()
                    });
                }
                out.push(sys);
            }
        }
    }
}

/// Every playing og.Vfx expanded into the scene's systems, meshes, trails,
/// beams, lights, decals and solids (scene instances, each keyed in `keys`)
/// for the frame at `tick`, and into what they do to the picture. A
/// `frame`'s extraction also counts the effects drawn, thinned and left out
/// (`kept`).
pub(crate) fn extract(
    world: &World,
    rs: &mut RenderState,
    h: &mut Hierarchy,
    (keys, touched): (&mut Vec<(u64, u32)>, &mut Touched),
    tick: u64,
    frame: bool,
) {
    let Some(registry) = rs.effects.vfx.clone() else {
        return;
    };
    let loaded = lock(&registry).clone();
    let rate = rs.scene.frame.tick_rate.max(1.0);
    let playing = collect_playing(world, rs, Poses::Frame(h), &loaded, tick, rate);
    let reaches = crate::bind::vfx::contact::reaches(world);
    #[cfg(not(feature = "publish"))]
    if frame {
        rs.vfx_limits.clear();
        rs.vfx_layers.clear();
    }
    if playing.is_empty() {
        rs.thrown = Default::default();
        if frame {
            rs.vfx_drawn = 0;
            rs.vfx_dropped = 0;
            rs.vfx_thinned = 0;
        }
        return;
    }
    #[cfg(feature = "publish")]
    let report = |_: &Playing, _, _| {};
    #[cfg(not(feature = "publish"))]
    let report = |p: &Playing, share, limit| {
        if frame {
            rs.vfx_limits.push(Limited {
                entity: p.entity,
                asset: p.l.id.clone(),
                priority: p.priority,
                significance: p.significance,
                slots: p.slots,
                share,
                limit,
            });
        }
    };
    let kept = kept(&playing, &rs.scene.frame.quality, report);
    if frame {
        rs.vfx_drawn = kept.iter().filter(|k| **k > 0.0).count() as u32;
        rs.vfx_dropped = playing.len() as u32 - rs.vfx_drawn;
        rs.vfx_thinned = kept.iter().filter(|k| **k > 0.0 && **k < 1.0).count() as u32;
    }
    let mut air = None;
    let mut picture = Picture::default();
    let bodies = Bodies::new(world, rs, keys.len());
    // Every body dissolves before one is dressed, whose layer is cut alike;
    // and past the budget too: a body half gone does not come back whole.
    for p in &playing {
        for d in &p.draws {
            let VfxDrawKind::Body { hidden, grain, .. } = d.kind else {
                continue;
            };
            if hidden > 0.0
                && p.layer.is_none()
                && let Some(body) = bodies.of(world, h, p)
            {
                bodies.dissolve(rs, h, (keys, touched), body, (hidden, grain));
            }
        }
    }
    for (p, share) in playing.into_iter().zip(kept) {
        #[cfg(not(feature = "publish"))]
        let mut record = frame.then(|| Layers {
            entity: p.entity,
            asset: p.l.id.clone(),
            elapsed: p.elapsed,
            share,
            layers: p
                .l
                .vfx
                .elements
                .iter()
                .enumerate()
                .map(|(index, el)| {
                    let cue = matches!(
                        el.kind,
                        og_bundle::vfx::VfxKind::Shake { .. }
                            | og_bundle::vfx::VfxKind::HitStop
                            | og_bundle::vfx::VfxKind::SlowMotion { .. }
                            | og_bundle::vfx::VfxKind::Field(_)
                            | og_bundle::vfx::VfxKind::Contact { .. }
                            | og_bundle::vfx::VfxKind::Sound { .. }
                    );
                    Layer {
                        index,
                        kind: el.kind.name(),
                        enabled: p.l.vfx.plays(index, &p.values),
                        active: (!cue).then(|| p.draws.iter().any(|d| d.element == index)),
                        drawn: (!cue).then_some(false),
                        system: None,
                    }
                })
                .collect(),
        });
        if share <= 0.0 {
            #[cfg(not(feature = "publish"))]
            rs.vfx_layers.extend(record);
            continue;
        }
        let behind = p.behind();
        let body = (p.draws.iter())
            .any(|d| matches!(d.kind, VfxDrawKind::Body { .. }))
            .then(|| bodies.of(world, h, &p))
            .flatten();
        let Playing {
            entity,
            l,
            clock,
            edge,
            anchored_edges,
            beam_target,
            particle_target,
            elapsed,
            layers,
            layer,
            tint,
            emission,
            hue,
            screen,
            draws,
            drawn,
            scale,
            ..
        } = p;
        let made = |s: &og_render::RenderScene| {
            let fx = &s.effects;
            fx.particles.len()
                + fx.ribbons.len()
                + fx.effect_meshes.len()
                + fx.trails.len()
                + fx.beams.len()
                + fx.decals.len()
                + s.lighting.lights.len()
                + s.objects.instances.len()
        };
        let before = made(&rs.scene);
        // Whether the draw before made anything (its arm may `continue`).
        #[cfg(not(feature = "publish"))]
        let settle = |record: &mut Option<Layers>, last: Option<(usize, bool, u64, usize)>, now| {
            if let Some((element, emitter, id, made_before)) = last
                && now > made_before
                && let Some(layer) = record.as_mut().and_then(|r| r.layers.get_mut(element))
            {
                layer.drawn = Some(true);
                if emitter {
                    layer.system = Some(id);
                }
            }
        };
        #[cfg(not(feature = "publish"))]
        let mut last = None;
        for (k, d) in draws.into_iter().enumerate() {
            let id = d.id;
            #[cfg(not(feature = "publish"))]
            {
                settle(&mut record, last, made(&rs.scene));
                last = Some((
                    d.element,
                    matches!(d.kind, VfxDrawKind::Emitter { .. }),
                    id,
                    made(&rs.scene),
                ));
            }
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
                        brightness,
                        start_tick,
                        stop_tick,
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
                    if layers != 1 {
                        rs.scene
                            .effects
                            .particle_layers
                            .resize(rs.scene.effects.particles.len(), 1);
                        rs.scene.effects.particle_layers.push(layers);
                    }
                    // The frame's air, read once for the first emitter it carries.
                    let air = air.get_or_insert_with(|| {
                        Arc::new(rs.draw.atmo.air(world, |e| h.world_of(e)))
                    });
                    let at = rs.scene.effects.particles.len() as u32;
                    rs.ids.particles.push((at, entity));
                    rs.scene.effects.particles.push(ParticleSystem {
                        stop_tick,
                        start_tick,
                        drawn: moved,
                        behind,
                        air: air.clone(),
                        target: sought_from(particle_target, transform),
                        tint: tint * brightness,
                        emission: (emission * amount * share).clamp(0.0, 1.0),
                        hue,
                        layer,
                        ..ParticleSystem::new(id, *handle, transform, seed, clock)
                    });
                }
                (
                    VfxDrawKind::Mesh {
                        transform,
                        life,
                        seed,
                        color,
                        look,
                        facing,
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
                        facing,
                        layer,
                        time: Some(elapsed),
                        dress: None,
                    });
                }
                (
                    VfxDrawKind::Trail {
                        sampling,
                        position,
                        lifetime,
                        min_distance,
                        width,
                        color,
                        tail_color,
                        look,
                    },
                    Link::Effect(effect),
                ) => {
                    let style = TrailStyle {
                        lifetime,
                        min_distance,
                        width: Curve::linear(width[0], width[1]),
                        color: match tail_color {
                            Some(tc) => ColorCurve::new(&[(0.0, color), (1.0, tc)]),
                            None => ColorCurve::constant(color),
                        },
                        uv: RibbonUv::Stretch,
                        look,
                        effect: *effect,
                        ..Default::default()
                    };
                    let cut = rs.interp.cut_of(world, entity);
                    let edge = anchored_edges.get(&d.element).copied().unwrap_or(edge);
                    if matches!(edge, Edge::Ground(_)) {
                        let id = rs.fx.trail_id(id, cut);
                        let head = sampling.then(|| position + moved.w_axis.truncate());
                        let mark = rs.sweeps.mark(id, clock, rate, head, &style);
                        rs.scene.effects.ribbons.extend(mark);
                        continue;
                    }
                    if !matches!(edge, Edge::Camera) {
                        let tip = position + moved.w_axis.truncate();
                        let Some(axis) = edge.span(tip) else { continue };
                        let id = rs.fx.trail_id(id, cut);
                        let head = sampling.then_some((tip, axis));
                        if let Some(ribbon) = rs.sweeps.ribbon(id, clock, rate, head, edge, &style)
                        {
                            rs.scene.effects.ribbons.push(ribbon);
                        }
                        continue;
                    }
                    rs.fx.trail(
                        &mut rs.scene,
                        (id, cut, sampling),
                        style,
                        layer,
                        (position, moved.w_axis.truncate()),
                        (clock, tick),
                    );
                }
                (
                    VfxDrawKind::Beam {
                        start,
                        end,
                        width,
                        color,
                        look,
                        path,
                        seed,
                    },
                    Link::Effect(effect),
                ) => {
                    let mut path = path;
                    if rs.display.settings.reduce_flashing {
                        path.jitter_rate = path.jitter_rate.min(FLASHES);
                    }
                    let Some(end) = crate::present::fx::beam_end(world, h, beam_target, end) else {
                        continue;
                    };
                    let end = match reaches.get(&(entity, d.element)) {
                        Some(&reach) => start.lerp(end, reach),
                        None => end,
                    };
                    rs.scene.effects.beams.push(Beam {
                        start,
                        end,
                        width,
                        color,
                        look,
                        path,
                        seed,
                        effect: *effect,
                        layer,
                        ..Default::default()
                    });
                }
                (
                    VfxDrawKind::Light {
                        position,
                        color,
                        intensity,
                        range,
                        exposure_weight,
                        cast_shadows,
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
                        cast_shadows,
                        sheltered: false,
                        exposure_weight,
                        mobility: og_render::LightMobility::Movable,
                    });
                }
                (
                    VfxDrawKind::Decal {
                        transform,
                        uv,
                        color,
                        emissive,
                        exposure_weight,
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
                        exposure_weight,
                        roughness,
                        metallic,
                        wet,
                        angle_fade_degrees: angle_fade,
                        normal_scale,
                    });
                }
                (
                    VfxDrawKind::Solid { transform, reveal },
                    Link::Solid {
                        meshes, material, ..
                    },
                ) => {
                    rs.scene.objects.instances.push(og_render::Instance {
                        mesh: meshes[0].0,
                        material: *material,
                        transform,
                        material_layer: None,
                        fx: og_render::InstanceFx {
                            reveal,
                            tint: tint.clamp(Vec3::ZERO, Vec3::ONE),
                            ..og_render::InstanceFx::NONE
                        },
                        cast_shadows: true,
                        receive_shadows: true,
                        sway: 0.0,
                    });
                    keys.push((id, 0));
                }
                (kind @ VfxDrawKind::Debris { .. }, link @ Link::Solid { .. }) => {
                    let og_bundle::vfx::VfxKind::Debris(what) = &l.vfx.elements[d.element].kind
                    else {
                        continue;
                    };
                    let on = debris::Throw {
                        id,
                        what,
                        link,
                        share,
                        tint: tint.clamp(Vec3::ZERO, Vec3::ONE),
                        // Drawn between ticks, as far before the last.
                        late: h.frame_alpha().map_or(0.0, |a| (1.0 - a) * scale / rate),
                    };
                    debris::throw(rs, &kind, &on, keys);
                }
                (kind @ VfxDrawKind::Body { .. }, Link::Effect(effect)) => {
                    let Some(body) = body else { continue };
                    #[cfg(not(feature = "publish"))]
                    if let Some(layer) = record.as_mut().and_then(|r| r.layers.get_mut(d.element)) {
                        layer.drawn = Some(matches!(
                            kind,
                            VfxDrawKind::Body { hidden, .. } if hidden > 0.0
                        ));
                    }
                    let on = Dress {
                        id,
                        effect: *effect,
                        hue,
                        layers,
                        elapsed,
                    };
                    bodies.dress(rs, h, (keys, touched), body, &kind, &on);
                }
                (kind @ VfxDrawKind::Screen { .. }, _) => {
                    picture.add(&kind, &rs.scene.frame.camera, screen);
                    #[cfg(not(feature = "publish"))]
                    seen(&mut record, d.element);
                }
                (VfxDrawKind::Flipbook { seconds, color }, link) => {
                    #[cfg(not(feature = "publish"))]
                    seen(&mut record, d.element);
                    let el = &l.vfx.elements[d.element];
                    if let og_bundle::vfx::VfxKind::Flipbook { fill: true, .. } = &el.kind {
                        fill(rs, link, seconds, color, screen);
                    }
                }
                _ => {}
            }
        }
        #[cfg(not(feature = "publish"))]
        {
            settle(&mut record, last, made(&rs.scene));
            rs.vfx_layers.extend(record);
        }
        // What it drew: the renderer's, with no cull of its own.
        if made(&rs.scene) > before {
            rs.ids.vfx.push((entity, layers));
        }
    }
    rs.thrown.settle();
    let (width, height) = crate::present::fx::viewport(rs);
    if rs.display.settings.reduce_flashing {
        picture.calm();
    }
    picture.apply(&mut rs.scene, width / height);
}

/// Notes in the frame's record that `element` was drawn.
#[cfg(not(feature = "publish"))]
fn seen(record: &mut Option<Layers>, element: usize) {
    if let Some(layer) = record.as_mut().and_then(|r| r.layers.get_mut(element)) {
        layer.drawn = Some(true);
    }
}

/// Lays a flipbook element's drawing over the whole picture, under the HUD:
/// as large as covers it, cropped alike on both sides.
fn fill(rs: &mut RenderState, link: &Link, seconds: f32, color: [f32; 4], strength: f32) {
    let Link::Flipbook {
        texture,
        aspect,
        uvs,
        ..
    } = link
    else {
        return;
    };
    let frame = crate::bind::vfx::flipbook_frame(link, seconds) as usize;
    let image = crate::world::assets::index_of(*texture).and_then(|i| rs.textures.get(i));
    let (Some(image), Some(&uv)) = (image.copied(), uvs.get(frame)) else {
        return;
    };
    let most = match rs.display.settings.reduce_flashing {
        true => crate::present::fx::CALM,
        false => 1.0,
    };
    let (w, h) = crate::present::fx::viewport(rs);
    let height = h.max(w / aspect.max(1e-3));
    rs.fills.push(og_render::Sprite {
        texture: Some(image),
        position: Vec3::new(w * 0.5, h * 0.5, 0.0),
        size: glam::Vec2::new(height * aspect, height),
        color: [
            color[0],
            color[1],
            color[2],
            (color[3] * strength).min(most),
        ],
        uv_rect: uv,
        layer: i32::MIN,
        ..Default::default()
    });
}

/// The models of the frame that `body` elements change.
struct Bodies {
    /// How many of the scene's instances are models' and meshes'.
    rigid: usize,
    /// The components that draw a model or a mesh.
    kinds: Vec<og_ecs::SchemaId>,
}

/// What a `body` element's layers draw with beside their own looks.
struct Dress {
    id: u64,
    effect: Option<og_render::EffectMaterialHandle>,
    hue: f32,
    layers: u32,
    elapsed: f32,
}

impl Bodies {
    fn new(world: &World, rs: &RenderState, rigid: usize) -> Self {
        let kinds = [&rs.draw.model, &rs.draw.mesh].into_iter().flatten();
        Bodies {
            rigid,
            kinds: kinds
                .filter_map(|l| world.id_by_name(&l.schema).ok())
                .collect(),
        }
    }

    /// The entity whose model `p` is on: og.Vfx.body, else its own or the
    /// nearest above it.
    fn of(&self, world: &World, h: &Hierarchy, p: &Playing) -> Option<u64> {
        if p.body != 0 {
            return Some(p.body);
        }
        let draws = |e: u64| {
            let e = og_ecs::Entity::from_bits(e);
            self.kinds.iter().any(|&id| world.get_bytes(e, id).is_ok())
        };
        h.nearest(p.entity, |e| draws(e).then_some(e))
    }

    /// `body`'s instances and those of the models under it: the scene's, and
    /// the skinned ones, by their place in either list.
    fn drawn(
        &self,
        rs: &RenderState,
        h: &Hierarchy,
        keys: &[(u64, u32)],
        body: u64,
    ) -> (Vec<usize>, Vec<usize>) {
        let of = |e: u64| h.descends(e, body);
        let rigid = keys[..self.rigid].iter().map(|k| k.0).enumerate();
        let skinned = (rs.scene.objects.skinned_keys.iter().map(|k| k.0)).enumerate();
        (
            rigid.filter(|&(_, e)| of(e)).map(|(i, _)| i).collect(),
            skinned.filter(|&(_, e)| of(e)).map(|(i, _)| i).collect(),
        )
    }

    /// Opens holes in `body`: `hidden` of it, about `grain` metres each.
    fn dissolve(
        &self,
        rs: &mut RenderState,
        h: &Hierarchy,
        (keys, touched): (&[(u64, u32)], &mut Touched),
        body: u64,
        (hidden, grain): (f32, f32),
    ) {
        let (rigid, skinned) = self.drawn(rs, h, keys, body);
        let open = |fx: &mut og_render::InstanceFx| {
            // Of two at once the further gone shows.
            if 1.0 - hidden < fx.reveal {
                fx.reveal = 1.0 - hidden;
                fx.fade_out = false;
                fx.grain = grain;
            }
        };
        for i in rigid {
            open(&mut rs.scene.objects.instances[i].fx);
            Self::touch(rs, touched, i);
        }
        for i in skinned {
            open(&mut rs.scene.objects.skinned_instances[i].fx);
        }
    }

    /// Instance `i` draws at its full detail, which what lies on it has, and
    /// is told apart from the last frame's by its holes.
    fn touch(rs: &mut RenderState, touched: &mut Touched, i: usize) {
        let objects = &mut rs.scene.objects;
        if let Some(level) = objects.instance_levels.get_mut(i)
            && *level != u8::MAX
        {
            *level = 0;
        }
        let fx = objects.instances[i].fx;
        let bits = (fx.reveal.to_bits() ^ fx.grain.to_bits().rotate_left(7)) | 1;
        touched.push((i as u32, (0, 0, bits)));
    }

    /// Lays `kind`'s layer, hole edges and outline on `body`.
    fn dress(
        &self,
        rs: &mut RenderState,
        h: &Hierarchy,
        (keys, touched): (&[(u64, u32)], &mut Touched),
        body: u64,
        kind: &VfxDrawKind,
        on: &Dress,
    ) {
        let VfxDrawKind::Body {
            life,
            seed,
            color,
            look,
            lift,
            whole,
            outline,
            edge,
            ..
        } = *kind
        else {
            return;
        };
        let bare = og_render::EffectDress::default();
        let layer = on.effect.map(|m| {
            let dress = og_render::EffectDress {
                lift,
                whole,
                ..bare
            };
            (m, color, look, on.hue, dress)
        });
        let plain = rs.effects.plain;
        let edges = plain.filter(|_| edge.0 > 0.0).map(|m| {
            let dress = og_render::EffectDress {
                edge: edge.0,
                ..bare
            };
            (m, edge.1, og_render::FxLook::SOLID, 0.0, dress)
        });
        let line = plain.filter(|_| outline.0 > 0.0).map(|m| {
            let dress = og_render::EffectDress {
                outline: outline.0,
                ..bare
            };
            (m, outline.1, og_render::FxLook::SOLID, 0.0, dress)
        });
        let layers: Vec<_> = [layer, edges, line].into_iter().flatten().collect();
        if layers.is_empty() {
            return;
        }
        let (rigid, skinned) = self.drawn(rs, h, keys, body);
        for &i in &rigid {
            Self::touch(rs, touched, i);
        }
        let objects = &rs.scene.objects;
        let rigid = rigid.into_iter().map(|i| {
            let s = &objects.instances[i];
            (s.mesh, s.material, s.transform, s.fx, None)
        });
        let skinned = skinned.into_iter().map(|i| {
            let s = &objects.skinned_instances[i];
            (s.mesh, s.material, s.transform, s.fx, Some(i as u32))
        });
        let mut made = Vec::new();
        for (mesh, material, transform, fx, pose) in rigid.chain(skinned) {
            if !rs.scene.dressable(mesh, material) {
                continue;
            }
            for &(material, color, look, hue, dress) in &layers {
                // Whole, it has no edges.
                if dress.edge > 0.0 && fx.grain <= 0.0 {
                    continue;
                }
                made.push(EffectMesh {
                    id: on.id,
                    mesh,
                    material,
                    transform,
                    life,
                    seed,
                    color,
                    look,
                    layers: on.layers,
                    hue,
                    facing: Default::default(),
                    layer: None,
                    time: Some(on.elapsed),
                    dress: Some(og_render::EffectDress {
                        pose,
                        hidden: 1.0 - fx.reveal,
                        grain: fx.grain,
                        ..dress
                    }),
                });
            }
        }
        rs.scene.effects.effect_meshes.extend(made);
    }
}

/// What the frame's `screen` elements do to the picture together: the
/// strongest of each, wherever it comes from.
#[derive(Default)]
struct Picture {
    flash: (f32, Vec3),
    /// With the place in the world it is about.
    blur: (f32, Vec3),
    lens: (f32, Vec3),
    aberration: f32,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    invert: f32,
    vignette: f32,
}

impl Picture {
    fn add(&mut self, kind: &VfxDrawKind, camera: &og_render::Camera, strength: f32) {
        let VfxDrawKind::Screen {
            position,
            flash,
            color,
            blur,
            aberration,
            lens,
            brightness,
            contrast,
            saturation,
            invert,
            vignette,
            reach,
        } = *kind
        else {
            return;
        };
        let near = if reach > 0.0 {
            (1.0 - position.distance(camera.position) / reach).max(0.0)
        } else {
            1.0
        };
        let k = strength * near;
        let stronger = |a: f32, b: f32| if b.abs() > a.abs() { b } else { a };
        let placed = |a: (f32, Vec3), b: (f32, Vec3)| if b.0.abs() > a.0.abs() { b } else { a };
        self.flash = placed(self.flash, ((flash * k).min(1.0), color));
        self.blur = placed(self.blur, (blur * k, position));
        self.lens = placed(self.lens, ((lens * k).clamp(-1.0, 1.0), position));
        self.aberration = stronger(self.aberration, aberration * k);
        self.brightness = stronger(self.brightness, brightness * k);
        self.contrast = stronger(self.contrast, contrast * k);
        self.saturation = stronger(self.saturation, saturation * k);
        self.invert = stronger(self.invert, (invert * k).min(1.0));
        self.vignette = stronger(self.vignette, (vignette * k).min(1.0));
    }

    /// DisplaySettings.reduceFlashing: no jump of the whole picture is a flash.
    fn calm(&mut self) {
        let most = crate::present::fx::CALM;
        self.flash.0 = self.flash.0.min(most);
        self.brightness = self.brightness.clamp(-most, most);
        self.contrast = self.contrast.clamp(-most, most);
        self.invert = 0.0;
    }

    /// Onto the game's own post effects: its colours are added to the
    /// game's grade, and the rest shows where it is stronger than the
    /// game's.
    fn apply(&self, scene: &mut og_render::RenderScene, aspect: f32) {
        let camera = &scene.frame.camera;
        // Behind the eye there is no place on the screen: its middle.
        let centre = |p: Vec3| {
            let view =
                glam::camera::rh::view::look_at_mat4(camera.position, camera.target, camera.up);
            let clip = camera
                .projection
                .matrix(aspect, camera.near.max(0.01), camera.far)
                * view
                * p.extend(1.0);
            if clip.w <= 1e-3 {
                return glam::Vec2::splat(0.5);
            }
            let at = glam::Vec2::new(0.5 + 0.5 * clip.x / clip.w, 0.5 - 0.5 * clip.y / clip.w);
            at.clamp(glam::Vec2::splat(-0.5), glam::Vec2::splat(1.5))
        };
        let (blur_at, lens_at) = (centre(self.blur.1), centre(self.lens.1));
        let post = &mut scene.look.post;
        if self.flash.0 > post.flash.map_or(0.0, |f| f.amount) {
            post.flash = Some(og_render::ScreenFlash {
                color: self.flash.1,
                amount: self.flash.0,
            });
        }
        if self.blur.0 > post.screen_blur.map_or(0.0, |b| b.strength) {
            post.screen_blur = Some(og_render::ScreenBlur {
                strength: self.blur.0,
                center: blur_at,
                ..Default::default()
            });
        }
        if self.lens.0.abs() > post.lens_distortion.map_or(0.0, |l| l.amount.abs()) {
            post.lens_distortion = Some(og_render::LensDistortion {
                amount: self.lens.0,
                center: lens_at,
            });
        }
        if self.aberration > post.chromatic_aberration.map_or(0.0, |a| a.intensity) {
            post.chromatic_aberration = Some(og_render::ChromaticAberration {
                intensity: self.aberration,
            });
        }
        if self.vignette > post.vignette.map_or(0.0, |v| v.intensity) {
            post.vignette = Some(og_render::Vignette {
                intensity: self.vignette,
                ..post.vignette.unwrap_or_default()
            });
        }
        let graded = [self.brightness, self.contrast, self.saturation, self.invert];
        if graded.iter().any(|v| *v != 0.0) {
            let own = post.color_adjust.unwrap_or_default();
            let add = |a: f32, b: f32, low: f32| (a + b).clamp(low, 1.0);
            post.color_adjust = Some(og_render::ColorAdjust {
                brightness: add(own.brightness, self.brightness, -1.0),
                // At 1 the tones have no spread left to give.
                contrast: add(own.contrast, self.contrast, -1.0).min(0.98),
                saturation: add(own.saturation, self.saturation, -1.0),
                invert: own.invert.max(self.invert),
                ..own
            });
        }
    }
}

/// Whether element `kind`, linked as `link`, has a draw in the 2D sprite
/// order (a layered og.Vfx's): glows, meshes, trails, sprite-mode
/// emitters, what draws nothing or draws as a sprite of its own
/// (flipbooks, sounds, shakes), and what is done to the whole picture (screens).
/// Lights, decals, solids, debris, bodies and billboard or mesh emitters have none.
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
        VfxKind::Light { .. }
        | VfxKind::Decal { .. }
        | VfxKind::Solid { .. }
        | VfxKind::Debris(_)
        | VfxKind::Body(_) => false,
        // Wind and force act in a 2D world too; fog needs a perspective camera,
        // and an og.WaterLine takes no og.WaterStir.
        VfxKind::Field(f) => {
            use og_bundle::vfx::VfxFieldKind::{Fog, Water};
            !matches!(f.what, Fog { .. } | Water { .. })
        }
        VfxKind::Beam { .. }
        | VfxKind::Mesh { .. }
        | VfxKind::Glow { .. }
        | VfxKind::Trail { .. }
        | VfxKind::Flipbook { .. }
        | VfxKind::Contact { .. }
        | VfxKind::Screen(_)
        | VfxKind::Sound { .. }
        | VfxKind::Shake { .. }
        | VfxKind::HitStop
        | VfxKind::SlowMotion { .. } => true,
    }
}
