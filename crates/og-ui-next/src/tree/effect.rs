//! `<Particles>` (docs/ui.md §3.3): an engine particle emitter,
//! the `type particles` asset og.load.emitter loads and og.ParticleSystem
//! runs in the world, drawn in the UI. One simulation, two places it
//! draws: the node steps og-render-data's [`CpuParticles`] on the UI's
//! tick and paints each living particle as a quad of the tree's arena, in
//! painter's order where the node stands and under the clip it is drawn in.
//! A composed effect (og.load.vfx) plays here as its emitters, each a
//! layer at its time and place in the effect ([`EmitterLayer`]): the host
//! reads them off the effect, so the UI and the world play one asset.
//!
//! The emitter sits at the centre of the node's laid-out box: 1 unit is
//! `unit` CSS px (1 unless given) and +y is up, so `gravity 0 -600 0`
//! falls down the screen. An emitter authored for the world, in metres,
//! draws at a HUD's size with `unit` the px a metre should cover. A
//! `box` shape is the node's box (its x and y half extents are the box's;
//! particles are born over all of it); any other shape is born at its
//! centre. It starts when the node first paints (`delay` seconds later
//! when given) and starts again when `restart` changes; its randomness is
//! `seed` and the tick it started, so a replay draws the same.
//!
//! What draws: the emitter's shape, emission, motion and look over life,
//! as a box of its size in the node's ink times its colour (a disc with
//! `round true`), or its `texture` (a `sheet`'s frame) tinted by it,
//! turned by its rotation or along its velocity (`align velocity`). A
//! colour past white (the world's bloom) draws a soft additive halo round
//! the particle. What
//! needs the scene does not: wind and force fields, collision, lighting,
//! distortion, meshes, effect materials, texture arrays, glow and
//! sub-emitters; `Additive` and `Multiply` particle blend modes draw
//! through the UI painter's blend pipelines while `Subtractive` falls back
//! to alpha ([`Particles::undrawn`] names the first undrawn line for a
//! warning).

use super::Tree;
use og_core::glam::{Mat4, Vec3};
use og_core::math;
use og_draw::paint::{IMAGE_FILL, Paint, PaintBlend, PaintKind, PaintQuad};
use og_env::force::Forces;
use og_render_data::{
    CpuParticles, EmitterHandle, EmitterShape, FxLook, ParticleAlign, ParticleEmitter,
    ParticleRender, ParticleSystem, SimulationSpace, TRAIL_POINTS, appearance, sheet_frames,
    trail_newest,
};

/// A halo's core and its blur over its particle's width, and its alpha at
/// one stop past white.
const HALO_CORE: f32 = 0.5;
const HALO_BLUR: f32 = 0.45;
const HALO_ALPHA: f32 = 0.45;

/// A `<Particles>` node's props and its running system.
#[derive(Debug)]
pub(crate) struct Particles {
    /// `emitter`: the handle as the game holds it (og.load.emitter's), NaN
    /// none; [`Tree::resolve_emitters`] reads its description.
    handle: f64,
    /// Explicit emitter prop; absence follows the pack, zero suppresses it.
    given: Option<f64>,
    /// `seed`.
    seed: u32,
    /// `delay`: seconds from the node's first paint (or its restart) to
    /// the emission's start.
    delay: f32,
    /// `restart` as last set: another value starts it again.
    restart: u64,
    /// `unit`: the CSS px one of the emitter's units covers.
    unit: f32,
    /// What it plays, the node's own copy: one emitter, or a composed
    /// effect's emitters each at its time and place; `None` until resolved
    /// or for a handle the host does not know.
    layers: Option<Vec<Layer>>,
    /// The tick it started; `None`: at the next step.
    start: Option<u64>,
    /// No field reaches the UI: what the simulation is stepped with.
    forces: Forces,
}

/// One emitter of what a `<Particles>` plays ([`Tree::resolve_emitters`]):
/// a lone emitter is one of these at time 0 where the node is; a composed
/// effect is one for each of its emitter elements.
#[derive(Clone, Debug)]
pub struct EmitterLayer {
    /// A `box` shape's x and y are written over with the node's box.
    pub emitter: ParticleEmitter,
    /// Seconds after the node starts that it starts.
    pub at: f32,
    /// Seconds it emits for (its particles live out after); `None` leaves
    /// it to the emitter's own cycle.
    pub life: Option<f32>,
    /// Where it sits from the node's centre, in the emitter's units with
    /// +y up, and how that moves: units a second, units a second².
    pub offset: [f32; 2],
    pub velocity: [f32; 2],
    pub acceleration: [f32; 2],
    /// Its own share of the node's randomness.
    pub seed: u32,
    /// Its share of the particles born, 0 to 1.
    pub emission: f32,
}

impl EmitterLayer {
    /// `emitter` alone: at once, where the node is, all of it.
    pub fn of(emitter: &ParticleEmitter) -> EmitterLayer {
        EmitterLayer {
            emitter: emitter.clone(),
            at: 0.0,
            life: None,
            offset: [0.0; 2],
            velocity: [0.0; 2],
            acceleration: [0.0; 2],
            seed: 0,
            emission: 1.0,
        }
    }
}

/// A layer and its running system.
#[derive(Debug)]
struct Layer {
    desc: EmitterLayer,
    sim: CpuParticles,
    /// Its place at the last step, CSS px on screen: where a `space
    /// local` emitter's particles are drawn from.
    centre: [f32; 2],
}

impl Default for Particles {
    fn default() -> Self {
        Particles {
            handle: f64::NAN,
            given: None,
            seed: 0,
            delay: 0.0,
            restart: 0,
            unit: 1.0,
            layers: None,
            start: None,
            forces: Forces::default(),
        }
    }
}

/// FNV-1a of a prop's text: `restart` compares by it.
fn key(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

impl Particles {
    /// A prop of the node (`emitter`, `seed`, `delay`, `restart`, `unit`): whether
    /// `name` is one. `emitter` is the handle's number (empty or 0: none);
    /// a new one, like a new `restart`, starts it again from nothing.
    pub(crate) fn set(&mut self, name: &str, value: &str) -> bool {
        match name {
            "emitter" => {
                self.given = value.trim().parse::<f64>().ok();
            }
            "seed" => {
                let seed = value.trim().parse::<f64>().unwrap_or(0.0) as u32;
                if seed != self.seed {
                    self.seed = seed;
                    self.again();
                }
            }
            "delay" => self.delay = value.trim().parse::<f32>().unwrap_or(0.0).max(0.0),
            "unit" => {
                self.unit = value
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|u| u.is_finite() && *u > 0.0)
                    .unwrap_or(1.0);
            }
            "restart" => {
                let k = key(value);
                if k != self.restart {
                    self.restart = k;
                    self.again();
                }
            }
            _ => return false,
        }
        true
    }

    fn select(&mut self, styled: Option<u64>) -> bool {
        let handle = self
            .given
            .or(styled.map(|h| h as f64))
            .filter(|h| h.is_finite() && *h != 0.0)
            .unwrap_or(f64::NAN);
        if handle.to_bits() == self.handle.to_bits() {
            return false;
        }
        self.handle = handle;
        self.layers = None;
        self.again();
        true
    }

    /// Starts again at the next step, from no particles.
    fn again(&mut self) {
        self.start = None;
        for layer in self.layers.iter_mut().flatten() {
            layer.sim.last_tick = None;
        }
    }

    /// The handle whose description it still needs, if any.
    fn wants(&self) -> Option<f64> {
        (self.layers.is_none() && !self.handle.is_nan()).then_some(self.handle)
    }

    /// The first line of `e` the UI does not draw, for the host's warning;
    /// `None` when all of it draws.
    pub(crate) fn undrawn(e: &ParticleEmitter) -> Option<&'static str> {
        let checks: [(bool, &'static str); 13] = [
            (!matches!(e.render, ParticleRender::Billboard), "render"),
            (
                matches!(
                    e.shape,
                    EmitterShape::Mesh { .. } | EmitterShape::Spline { .. }
                ),
                "shape mesh or spline",
            ),
            (e.wind != 0.0, "wind"),
            (e.force_fields != 0.0, "forceFields"),
            (e.collision.is_some(), "collision"),
            (
                matches!(e.look(), FxLook::Distortion { .. }),
                "look distortion",
            ),
            (!e.sub_emitters.is_empty(), "subEmitter"),
            (!e.events.is_empty(), "events"),
            (e.effect.is_some(), "effect"),
            (e.array.is_some(), "array"),
            (e.sheet.blend, "sheet blend"),
            (e.look() == FxLook::Subtract, "look subtract"),
            (
                matches!(
                    e.align,
                    ParticleAlign::Upright { .. } | ParticleAlign::Facing { .. }
                ),
                "align upright or facing",
            ),
        ];
        checks.iter().find(|c| c.0).map(|c| c.1)
    }

    /// Steps what it plays to `tick` (of `tps` a second) with its node's
    /// box centred at `centre` on screen and `size` across: whether
    /// anything of it is still to draw (a particle living, or emission to
    /// come). Stepped again at the same tick it does nothing; after ticks
    /// it was not stepped on (a hidden node) it catches up as the engine's
    /// systems do.
    fn step(&mut self, tick: u64, tps: u32, centre: [f32; 2], size: [f32; 2]) -> bool {
        let Particles {
            layers: Some(layers),
            start,
            delay,
            seed,
            unit,
            forces,
            ..
        } = self
        else {
            return false;
        };
        let rate = tps.max(1) as f32;
        let start = *start.get_or_insert_with(|| tick + (*delay * rate).round() as u64);
        if tick < start {
            return true;
        }
        let mut live = false;
        for (k, layer) in layers.iter_mut().enumerate() {
            let seed = *seed
                ^ layer
                    .desc
                    .seed
                    .wrapping_mul(0x9e37_79b9)
                    .wrapping_add((k as u32).wrapping_mul(0x85eb_ca6b));
            live |= layer.step(start, tick, rate, centre, size, *unit, seed, forces);
        }
        live
    }

    /// Paints the living particles of every layer, in the layers' order.
    fn paint(&self, p: &mut Paint, ink: [f32; 4], clip: [f32; 4], xf: u32, tps: u32) {
        for layer in self.layers.iter().flatten() {
            layer.paint(p, ink, clip, xf, tps, self.unit);
        }
    }
}

impl Layer {
    /// [`Particles::step`] for one layer, the node started at `start`.
    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        start: u64,
        tick: u64,
        rate: f32,
        centre: [f32; 2],
        size: [f32; 2],
        unit: f32,
        seed: u32,
        forces: &Forces,
    ) -> bool {
        let d = &mut self.desc;
        if let EmitterShape::Box { half_extents } = &mut d.emitter.shape {
            (half_extents.x, half_extents.y) = (size[0] / 2.0 / unit, size[1] / 2.0 / unit);
        }
        let begin = start + (d.at.max(0.0) * rate).round() as u64;
        if tick < begin {
            self.centre = centre;
            return true;
        }
        // Where it sits now: the effect moves its elements over time.
        let t = (tick - begin) as f32 / rate;
        let at = |i: usize| d.offset[i] + d.velocity[i] * t + 0.5 * d.acceleration[i] * t * t;
        let (ox, oy) = (at(0), at(1));
        self.centre = [centre[0] + ox * unit, centre[1] - oy * unit];
        let stop = d
            .life
            .map(|life| begin + ((life * rate).round() as u64).max(1));
        let sys = ParticleSystem {
            start_tick: begin,
            stop_tick: stop,
            emission: d.emission.clamp(0.0, 1.0),
            ..ParticleSystem::new(
                0,
                EmitterHandle(0),
                // The simulation runs in the emitter's units: the screen
                // over `unit`, +y up.
                Mat4::from_translation(Vec3::new(
                    centre[0] / unit + ox,
                    -centre[1] / unit + oy,
                    0.0,
                )),
                // The start is part of the seed: each play differs, and a
                // replay's are the same.
                u64::from(seed) | begin << 32,
                tick,
            )
        };
        let e = &d.emitter;
        self.sim
            .advance(e, &sys, rate, &[], &[], &[], None, None, forces);
        let elapsed = (tick + 1 - begin) as f32 / rate;
        let emitting = match stop {
            Some(stop) => tick < stop,
            None => e.looping || elapsed <= e.duration,
        };
        emitting || self.sim.slots.iter().any(|p| p.alive())
    }

    /// Paints the living particles into `p`: `ink` the node's ink (already
    /// faded by its opacity), `clip` what it is drawn in, `xf` its
    /// transform of `p.transforms`.
    fn paint(&self, p: &mut Paint, ink: [f32; 4], clip: [f32; 4], xf: u32, tps: u32, unit: f32) {
        let e = &self.desc.emitter;
        let frames = sheet_frames(&e.sheet);
        let texture = e.texture.map(|t| t.to_bits());
        let local = e.space == SimulationSpace::Local;
        let blend = match e.look() {
            FxLook::Emissive { opacity, .. } if opacity < 0.5 => PaintBlend::Add as u32,
            FxLook::Multiply => PaintBlend::Multiply as u32,
            _ => PaintBlend::Normal as u32,
        };
        for (slot, s) in self.sim.slots.iter().enumerate().filter(|(_, s)| s.alive()) {
            let ([w, h], color, rotation, frame) = appearance(e, s, frames);
            let alpha = ink[3] * color[3].clamp(0.0, 1.0);
            let (mut h, mut turn) = (h, -rotation);
            if let ParticleAlign::Velocity { stretch } = e.align {
                // Its height along the way it flies on screen (y down).
                let (vx, vy) = (s.vel_life[0], -s.vel_life[1]);
                h += (vx * vx + vy * vy).sqrt() * stretch.abs();
                turn = math::atan2(-vx, vy);
            }
            let (w, h) = (w * unit, h * unit);
            if w <= 0.0 || h <= 0.0 || alpha <= 0.0 {
                continue;
            }
            // Where it is on screen: the world of a system here is the
            // screen with +y up.
            let (mut x, mut y) = (s.pos_age[0] * unit, -s.pos_age[1] * unit);
            if local {
                (x, y) = (x + self.centre[0], y + self.centre[1]);
            }
            // Light past white has nowhere to go in the UI's image: it
            // spills into a halo round the particle instead (the world's
            // bloom, drawn here).
            let over = (color[0].max(color[1]).max(color[2]) - 1.0).clamp(0.0, 3.0);
            let color = [
                ink[0] * color[0].clamp(0.0, 1.0),
                ink[1] * color[1].clamp(0.0, 1.0),
                ink[2] * color[2].clamp(0.0, 1.0),
                alpha,
            ];
            let mut quad = PaintQuad {
                rect: [x - (0.5 + e.pivot[0]) * w, y - (0.5 - e.pivot[1]) * h, w, h],
                clip,
                color,
                radius: [0.0; 4],
                p: [0.0; 4],
                kind: PaintKind::Solid as u32,
                a: 0,
                b: 0,
                xf: if turn == 0.0 {
                    xf
                } else {
                    turned(p, xf, [x, y], turn)
                },
                uv: [0.0; 4],
                wipe: [0.0; 4],
                mask: 0,
                filter: 0,
                round: 0,
                blend,
                alpha: 0,
            };
            match texture {
                Some(bits) => {
                    quad.kind = PaintKind::Image as u32;
                    (quad.a, quad.b) = (bits, IMAGE_FILL);
                    quad.uv = frame_uv(e.sheet.columns, e.sheet.rows, frame);
                }
                None if e.round => quad.radius = [w.min(h) / 2.0; 4],
                None => {}
            }
            if over > 0.0 && (texture.is_some() || e.round) {
                // A soft round glow about the particle, never a copy of its
                // drawing: a core of the particle's width blurred past it.
                let core = w.min(h) * HALO_CORE;
                p.quads.push(PaintQuad {
                    rect: [x - core * 0.5, y - core * 0.5, core, core],
                    color: [color[0], color[1], color[2], color[3] * over * HALO_ALPHA],
                    radius: [core / 2.0; 4],
                    p: [0.0, 0.0, w.min(h) * HALO_BLUR, 0.0],
                    kind: PaintKind::Shadow as u32,
                    a: 0,
                    b: 0,
                    uv: [0.0; 4],
                    blend: PaintBlend::Add as u32,
                    ..quad
                });
            }
            if let Some(trail) = e.trail {
                let interval = trail.interval(tps.max(1) as f32);
                let (newest, age) = trail_newest(self.sim.time, interval);
                let path = &self.sim.trail[slot * TRAIL_POINTS..(slot + 1) * TRAIL_POINTS];
                let mut from = [x, y];
                let mut fade = 1.0;
                for k in 0..TRAIL_POINTS {
                    let at = path[(newest + TRAIL_POINTS - k) % TRAIL_POINTS];
                    let to = [
                        at[0] * unit + if local { self.centre[0] } else { 0.0 },
                        -at[1] * unit + if local { self.centre[1] } else { 0.0 },
                    ];
                    let next = (1.0 - (age + k as f32 * interval) / trail.lifetime).max(0.0);
                    let strength = (fade + next) * 0.5;
                    let [dx, dy] = [to[0] - from[0], to[1] - from[1]];
                    let length = (dx * dx + dy * dy).sqrt();
                    let width = w * trail.width * strength;
                    if length > 0.0 && width > 0.0 {
                        let mid = [(from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5];
                        let xf = turned(p, xf, mid, math::atan2(dy, dx));
                        p.quads.push(PaintQuad {
                            rect: [mid[0] - length * 0.5, mid[1] - width * 0.5, length, width],
                            color: [color[0], color[1], color[2], color[3] * strength],
                            radius: [width * 0.5; 4],
                            kind: PaintKind::Solid as u32,
                            a: 0,
                            b: 0,
                            uv: [0.0; 4],
                            xf,
                            ..quad
                        });
                    }
                    from = to;
                    fade = next;
                }
                if !trail.head {
                    continue;
                }
            }
            p.quads.push(quad);
        }
    }
}

/// Frame `frame` of a sheet `columns` by `rows`, left to right and top to
/// bottom, as an image quad's region (u0, v0, u1, v1).
fn frame_uv(columns: u32, rows: u32, frame: u32) -> [f32; 4] {
    let (c, r) = (columns.max(1), rows.max(1));
    let (x, y) = (frame % c, (frame / c).min(r - 1));
    let (w, h) = (1.0 / c as f32, 1.0 / r as f32);
    [
        x as f32 * w,
        y as f32 * h,
        (x + 1) as f32 * w,
        (y + 1) as f32 * h,
    ]
}

/// The transform `parent` of `p.transforms` with a turn of `angle`
/// (radians, clockwise on screen) about `at` under it: its index.
fn turned(p: &mut Paint, parent: u32, at: [f32; 2], angle: f32) -> u32 {
    if p.transforms.is_empty() {
        p.transforms.push(og_draw::paint::IDENTITY);
    }
    let (sin, cos) = math::sin_cos(angle);
    let (a, b, c, d) = (cos, sin, -sin, cos);
    let e = at[0] - (a * at[0] + c * at[1]);
    let f = at[1] - (b * at[0] + d * at[1]);
    let [pa, pb, pc, pd, pe, pf, _, _] = p.transforms[parent as usize];
    p.transforms.push([
        pa * a + pc * b,
        pb * a + pd * b,
        pa * c + pc * d,
        pb * c + pd * d,
        pa * e + pc * f + pe,
        pb * e + pd * f + pf,
        0.0,
        0.0,
    ]);
    p.transforms.len() as u32 - 1
}

/// The tree's side of its `<Particles>` nodes: the UI tick they step to
/// and which of them still wait for their emitter's description.
#[derive(Debug, Default)]
pub(crate) struct Clock {
    tick: u64,
    tps: u32,
    /// The player's reduced-motion setting ([`Tree::set_time`]).
    pub(crate) reduced: bool,
    /// The elements whose emitter is not resolved yet.
    pub(crate) unresolved: Vec<u32>,
    /// Something of a system painted last is still to draw: the next
    /// frame paints again.
    pub(crate) live: bool,
}

impl Tree {
    /// The UI tick the next [`Tree::present`] steps its `<Particles>` to,
    /// and the ticks a second: the tick's number, never a wall clock.
    pub fn set_tick(&mut self, tick: u64, tps: u32) {
        self.particles.tick = tick;
        self.particles.tps = tps;
    }

    /// Whether a `<Particles>` node waits for its emitter's description
    /// ([`Tree::resolve_emitters`]).
    pub fn wants_emitters(&self) -> bool {
        !self.particles.unresolved.is_empty()
    }

    /// Gives each `<Particles>` node that waits for it what it plays:
    /// `emitters` answers a handle as the game holds it (og.load.emitter's
    /// one emitter, og.load.vfx's emitters each at its time and place),
    /// `None` for one it does not know, which draws nothing. Returns each
    /// line a resolved emitter has that the UI does not draw
    /// ([`Particles::undrawn`]), once per node, for a warning.
    pub fn resolve_emitters(
        &mut self,
        emitters: &dyn Fn(f64) -> Option<Vec<EmitterLayer>>,
    ) -> Vec<&'static str> {
        let mut undrawn = Vec::new();
        for e in std::mem::take(&mut self.particles.unresolved) {
            let Some(p) = self
                .els
                .get_mut(e as usize)
                .filter(|el| !el.dead)
                .and_then(|el| el.particles.as_deref_mut())
            else {
                continue;
            };
            if let Some(found) = p.wants().and_then(emitters) {
                undrawn.extend(found.iter().find_map(|l| Particles::undrawn(&l.emitter)));
                p.layers = Some(
                    found
                        .into_iter()
                        .map(|desc| Layer {
                            desc,
                            sim: CpuParticles::default(),
                            centre: [0.0; 2],
                        })
                        .collect(),
                );
                self.paint = true;
            }
        }
        undrawn
    }

    /// The emitters [`Tree::resolve_emitters`] answered from changed (an
    /// asset loaded again): every `<Particles>` node reads its own again
    /// and starts from nothing.
    pub fn reload_emitters(&mut self) {
        self.particles.unresolved.clear();
        for (e, el) in self.els.iter_mut().enumerate() {
            if let Some(p) = el.particles.as_deref_mut().filter(|_| !el.dead) {
                p.layers = None;
                p.again();
                if p.wants().is_some() {
                    self.particles.unresolved.push(e as u32);
                }
            }
        }
        self.paint = true;
    }

    /// A prop of `<Particles>` node `e` (ops' setProp): whether `name` is
    /// one of its own.
    pub(crate) fn set_particles(&mut self, e: u32, name: &str, value: &str) -> bool {
        let styled = self.els[e as usize].record.emitter;
        let Some(p) = self.els[e as usize].particles.as_deref_mut() else {
            return false;
        };
        if !p.set(name, value) {
            return false;
        }
        p.select(styled);
        if p.wants().is_some() && !self.particles.unresolved.contains(&e) {
            self.particles.unresolved.push(e);
        }
        self.paint = true;
        true
    }

    pub(in crate::tree) fn restyle_emitter(&mut self, e: u32) {
        let el = &mut self.els[e as usize];
        if let Some(p) = el.particles.as_deref_mut()
            && p.select(el.record.emitter)
        {
            if p.wants().is_some() && !self.particles.unresolved.contains(&e) {
                self.particles.unresolved.push(e);
            }
            self.paint = true;
        }
    }

    /// Steps element `e`'s system to the tree's tick and paints it, as the
    /// repaint reaches it: `rect` its box on screen, `ink` its ink faded
    /// by its opacity, `clip` and `xf` what it is drawn in. Under reduced
    /// motion it draws nothing, and what would have started then never
    /// plays late.
    pub(crate) fn paint_particles(
        &mut self,
        e: usize,
        rect: [f32; 4],
        ink: [f32; 4],
        clip: [f32; 4],
        xf: u32,
    ) {
        let Some(p) = self.els[e].particles.as_deref_mut() else {
            return;
        };
        let clock = &mut self.particles;
        if clock.reduced {
            p.start.get_or_insert(clock.tick);
            return;
        }
        let centre = [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0];
        clock.live |= p.step(clock.tick, clock.tps, centre, [rect[2], rect[3]]);
        p.paint(&mut self.drawn, ink, clip, xf, clock.tps);
    }
}
