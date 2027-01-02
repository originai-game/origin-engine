//! `<Effect>`: an engine effect drawn in the UI, the
//! `type particles` emitter og.load.emitter loads or the composed effect
//! og.load.vfx loads, the same assets og.ParticleSystem and og.Vfx play
//! in the world. One description and one evaluation, two places it plays:
//! the node asks og-bundle's [`Vfx`] what the effect cues and draws at the
//! UI's tick (`Vfx::cues_timed`, `Vfx::draws_at`, as og.vfx does), steps
//! og-render-data's [`CpuParticles`] for its emitters, and paints into the
//! tree's arena, in painter's order where the node stands and under the
//! clip it is drawn in. A lone emitter is an effect of that one element.
//!
//! The effect's origin is the centre of the node's laid-out box: 1 unit
//! is `unit` CSS px (1 unless given) and +y is up, so `gravity 0 -600 0`
//! falls down the screen. An effect authored for the world, in metres,
//! draws at a HUD's size with `unit` the px a metre should cover. A `box`
//! emitter shape is the node's box (its x and y half extents are the
//! box's); any other shape is born at its element's place. It starts when
//! the node first paints (`delay` seconds later when given) and starts
//! again when `restart`, `seed` or the effective `params` change;
//! its randomness is `seed` and the tick it started, so a replay draws
//! the same.
//!
//! What plays: its emitters (shape, emission, motion and look over life,
//! as a box of its size in the node's ink times its colour, a disc with
//! `round true`, or its `texture`, a `sheet`'s frame, turned by its
//! rotation or along its velocity; a colour past white draws a soft
//! additive halo round the particle), its beams (lightning too), trails
//! and flat rings as lines in their material's colours, its flipbooks (the sheet's first
//! clip, `size` units tall), its glows (a soft additive disc), and what it
//! cues: its sounds, its shakes ([`Tree::take_shakes`]) and its events
//! (the node's `cue` event, the name its key). What needs the scene does
//! not draw: other meshes, lights and decals, the textures of effect
//! materials, and of an emitter
//! wind and force fields, collision, lighting, distortion, meshes, effect
//! materials, texture arrays and sub-emitters ([`EffectSource::undrawn`]
//! names the first for a warning). Under reduced motion nothing draws and
//! nothing shakes; its sounds and events still come.

use super::Tree;
use super::input::Play;
use super::ops::{Event, EventBit, Fired};
use bytemuck::Zeroable;
use og_bundle::vfx::{
    MAX_PARAMS, Vfx, VfxCue, VfxDrawKind, VfxElement, VfxInstance, VfxKind, VfxShape, VfxValues,
};
use og_core::glam::{Mat4, Vec3};
use og_core::math;
use og_draw::paint::{
    GRADIENT_RADIAL, IMAGE_FILL, Paint, PaintBlend, PaintGradient, PaintKind, PaintQuad,
};
use og_env::force::Forces;
use og_render_data::{
    CpuParticles, EffectMaterial, EmitterHandle, EmitterShape, FxLook, ParticleAlign,
    ParticleEmitter, ParticleRender, ParticleSystem, SimulationSpace, TRAIL_POINTS, appearance,
    sheet_frames, trail_newest,
};
use std::sync::Arc;

/// A halo's core and its blur over its particle's width, and its alpha at
/// one stop past white.
const HALO_CORE: f32 = 0.5;
const HALO_BLUR: f32 = 0.45;
const HALO_ALPHA: f32 = 0.45;

/// What an `<Effect>` plays ([`Tree::resolve_effects`]): the effect and,
/// per element, what the host loaded for it.
#[derive(Clone, Debug)]
pub struct EffectSource {
    pub vfx: Arc<Vfx>,
    /// One per element of `vfx`, in its order.
    pub parts: Vec<EffectPart>,
}

/// What one element of an effect draws from or plays in the UI.
#[derive(Clone, Debug)]
pub enum EffectPart {
    /// An `emitter` element's description.
    Emitter(Box<ParticleEmitter>),
    /// A `flipbook` element's sheet.
    Sprite(EffectSprite),
    /// A `sound` element's clip, as [`Play::sound`] names it.
    Sound(u64),
    /// What colours a ring, trail or beam over its life; its textures do
    /// not reach the UI.
    Material(Box<EffectMaterial>),
    /// Nothing loaded: the element needs none (a glow, a shake) or does
    /// not play here.
    None,
}

/// Where an effect paints: the node's ink (already faded by its opacity),
/// the clip it is drawn in and its transform of the paint's transforms.
#[derive(Clone, Copy)]
struct Place {
    ink: [f32; 4],
    clip: [f32; 4],
    xf: u32,
}

/// A flipbook's first clip as the UI draws it.
#[derive(Clone, Debug)]
pub struct EffectSprite {
    /// The sheet's texture, as an image quad names it.
    pub texture: u32,
    /// The clip's frames in play order: each one's region of the texture
    /// (u0, v0, u1, v1) and the seconds it shows.
    pub frames: Vec<([f32; 4], f32)>,
    /// The clip loops while its element lasts.
    pub looped: bool,
    /// A frame's width over its height.
    pub aspect: f32,
}

impl EffectSprite {
    /// Seconds of one pass through the clip.
    fn length(&self) -> f32 {
        self.frames.iter().map(|f| f.1).sum()
    }

    /// The frame showing `t` seconds in.
    fn frame(&self, t: f32) -> Option<[f32; 4]> {
        let length = self.length();
        let mut t = if self.looped && length > 0.0 {
            t.rem_euclid(length)
        } else {
            t
        };
        for (uv, seconds) in &self.frames {
            if t < *seconds {
                return Some(*uv);
            }
            t -= seconds;
        }
        self.frames.last().map(|f| f.0)
    }
}

impl EffectSource {
    /// `emitter` alone: an effect of that one element, at once, where the
    /// node is, left to its own cycle.
    pub fn of(emitter: &ParticleEmitter) -> EffectSource {
        EffectSource {
            vfx: Arc::new(Vfx {
                duration: emitter.duration.max(1.0 / 60.0),
                looping: false,
                sustain: None,
                events: Vec::new(),
                elements: vec![VfxElement {
                    muted: false,
                    at: 0.0,
                    life: 0.0,
                    offset: Vec3::ZERO,
                    rotate: Vec3::ZERO,
                    velocity: Vec3::ZERO,
                    acceleration: Vec3::ZERO,
                    when: None,
                    amount: None,
                    stretch: None,
                    color_source: None,
                    kind: VfxKind::Emitter {
                        id: String::new(),
                        seed: 0,
                        brightness: og_render_data::EffectValue::Constant(1.0),
                    },
                }],
                params: Vec::new(),
            }),
            parts: vec![EffectPart::Emitter(Box::new(emitter.clone()))],
        }
    }

    /// The first thing of the effect the UI does not draw, for the host's
    /// warning: an element's kind, or a line of one of its emitters;
    /// `None` when all of it plays.
    pub fn undrawn(&self) -> Option<&'static str> {
        self.undrawn_all().into_iter().next()
    }

    /// Every element kind or emitter feature in this effect that the UI does
    /// not draw, in deterministic order and deduplicated.
    pub fn undrawn_all(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        let mut push = |label: &'static str| {
            if !out.contains(&label) {
                out.push(label);
            }
        };
        for (el, part) in self.vfx.elements.iter().zip(&self.parts) {
            if el.muted {
                continue;
            }
            match (&el.kind, part) {
                (VfxKind::Mesh { shape, .. }, _) if !matches!(shape, VfxShape::Ring(_)) => {
                    push("mesh");
                }
                (_, EffectPart::Material(m))
                    if m.shader.is_some() || m.main.texture.is_some() || m.erosion.is_some() =>
                {
                    push("effect texture, erosion or shader");
                }
                (VfxKind::Light { .. }, _) => push("light"),
                (VfxKind::Decal { .. }, _) => push("decal"),
                (VfxKind::Solid { .. }, _) => push("solid"),
                (VfxKind::Debris(_), _) => push("debris"),
                (VfxKind::Body(_), _) => push("body"),
                (VfxKind::Flipbook { fill: true, .. }, _) => push("flipbook with fill"),
                (VfxKind::Flipbook { along: Some(_), .. }, _) => push("flipbook with along"),
                (
                    VfxKind::Screen(_)
                    | VfxKind::Field(_)
                    | VfxKind::Contact { .. }
                    | VfxKind::HitStop
                    | VfxKind::SlowMotion { .. },
                    _,
                ) => push(el.kind.name()),
                (_, EffectPart::Emitter(e)) => {
                    for label in undrawn_emitter(e) {
                        push(label);
                    }
                }
                _ => {}
            }
        }
        out
    }
}

/// Every feature of `e` the UI does not draw, in deterministic order.
pub fn undrawn_emitter(e: &ParticleEmitter) -> Vec<&'static str> {
    let checks = [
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
        (e.sheet.directions > 1, "sheet directions"),
        (e.look() == FxLook::Subtract, "look subtract"),
        (
            matches!(
                e.align,
                ParticleAlign::Upright { .. } | ParticleAlign::Facing { .. }
            ),
            "align upright or facing",
        ),
    ];
    checks.iter().filter(|c| c.0).map(|c| c.1).collect()
}

/// Retain the authored props, not their slot indices: a class change or a
/// reload can replace the asset without sending the props again.
#[derive(Debug, Default)]
struct Controls {
    params: Box<str>,
    solo: Box<str>,
    mute: Box<str>,
}

impl Controls {
    fn resolve(&self, vfx: &Vfx) -> Result<VfxValues, String> {
        let mut given = [f32::NAN; MAX_PARAMS];
        let index = |name: &str| {
            vfx.params
                .iter()
                .take(MAX_PARAMS)
                .position(|p| p.name == name)
        };
        if self.params.starts_with('{') {
            let named: std::collections::BTreeMap<String, f32> =
                serde_json::from_str(&self.params).map_err(|e| e.to_string())?;
            for (name, value) in named {
                let i = index(&name).ok_or_else(|| format!("unknown param '{name}'"))?;
                given[i] = value;
            }
        } else {
            // Positional arrays arrive comma-separated; preserve holes.
            for (slot, raw) in given.iter_mut().zip(self.params.split(',')) {
                *slot = raw.trim().parse().unwrap_or(f32::NAN);
            }
        }
        if !self.solo.is_empty() || !self.mute.is_empty() {
            let switches = |raw: &str| -> Result<[bool; MAX_PARAMS], String> {
                let mut selected = [false; MAX_PARAMS];
                if !raw.is_empty() {
                    let names: Vec<String> =
                        serde_json::from_str(raw).map_err(|e| e.to_string())?;
                    for name in names {
                        let i = index(&name)
                            .filter(|i| vfx.elements.iter().any(|e| e.when == Some(*i)))
                            .ok_or_else(|| format!("'{name}' is not a when switch"))?;
                        selected[i] = true;
                    }
                }
                Ok(selected)
            };
            let solo = switches(&self.solo)?;
            let mute = switches(&self.mute)?;
            for i in vfx.elements.iter().filter_map(|e| e.when) {
                if mute[i] || (solo.contains(&true) && !solo[i]) {
                    given[i] = 0.0;
                } else if solo[i] && !given[i].is_finite() {
                    given[i] = 1.0;
                }
            }
        }
        Ok(vfx.values(&given))
    }
}

/// An `<Effect>` node's props and what it is playing.
#[derive(Debug)]
pub(crate) struct Effect {
    /// `effect`: the handle as the game holds it (og.load.emitter's or
    /// og.load.vfx's), NaN none; [`Tree::resolve_effects`] reads what it
    /// names.
    handle: f64,
    /// Explicit effect prop; absence follows the pack, zero suppresses it.
    given: Option<f64>,
    controls: Controls,
    controls_dirty: bool,
    /// Values resolved against the current source for both step and paint.
    params: Option<VfxValues>,
    /// `seed`.
    seed: u32,
    /// `delay`: seconds from the node's first paint (or its restart) to
    /// the effect's start.
    delay: f32,
    /// `restart` as last set: another value starts it again.
    restart: u64,
    /// `unit`: the CSS px one of the effect's units covers.
    unit: f32,
    /// What it plays, the node's own copy; `None` until resolved or for a
    /// handle the host does not know.
    source: Option<EffectSource>,
    /// Its emitters' systems, by element.
    sims: Vec<Option<Sim>>,
    /// Its flipbooks showing: the element and its seconds in.
    sprites: Vec<(usize, f32)>,
    /// Its glows at the last step.
    glows: Vec<Glow>,
    /// Its beams, trails and rings at the last step.
    strokes: Vec<Stroke>,
    /// The tick it started; `None`: at the next step.
    start: Option<u64>,
    /// The tick it was last stepped to.
    stepped: Option<u64>,
    /// No field reaches the UI: what the simulations are stepped with.
    forces: Forces,
}

/// An emitter element's running system.
#[derive(Debug, Default)]
struct Sim {
    sim: CpuParticles,
    /// Its place at the last step, CSS px on screen: where a `space
    /// local` emitter's particles are drawn from.
    centre: [f32; 2],
    /// Times its particles' light.
    brightness: f32,
}

/// A glow element as it stands at a step, on screen.
#[derive(Clone, Copy, Debug)]
struct Glow {
    element: usize,
    at: [f32; 2],
    /// CSS px across.
    size: f32,
    color: [f32; 4],
}

/// A line drawn for a beam, a trail or a ring at a step, on screen.
#[derive(Clone, Debug)]
struct Stroke {
    element: usize,
    points: Vec<[f32; 2]>,
    closed: bool,
    /// CSS px across.
    width: f32,
    color: [f32; 4],
    blend: PaintBlend,
}

/// Points of a trail's or a ring's line in the UI.
const STROKE_POINTS: usize = 24;

/// `color` as `part`'s material has it `life` (0 to 1) into its life.
fn coloured(part: Option<&EffectPart>, color: [f32; 4], life: f32) -> [f32; 4] {
    let Some(EffectPart::Material(m)) = part else {
        return color;
    };
    let light = m.intensity.eval(life, 0.0);
    let ramp = m.ramp.as_ref().map_or([1.0; 4], |r| r.eval(1.0));
    let of = |i: usize| color[i] * m.color[i] * ramp[i];
    [
        of(0) * light,
        of(1) * light,
        of(2) * light,
        of(3) * m.alpha.eval(life, 0.0),
    ]
}

/// How a surface of `look` covers what is under it.
fn blended(look: FxLook) -> PaintBlend {
    match look {
        FxLook::Emissive { opacity, .. } if opacity < 0.5 => PaintBlend::Add,
        FxLook::Multiply => PaintBlend::Multiply,
        _ => PaintBlend::Normal,
    }
}

/// What a step of an effect cued.
#[derive(Debug, Default)]
struct Cues {
    sounds: Vec<Play>,
    shakes: Vec<f32>,
    events: Vec<Box<str>>,
}

impl Default for Effect {
    fn default() -> Self {
        Effect {
            handle: f64::NAN,
            given: None,
            controls: Controls::default(),
            controls_dirty: false,
            params: None,
            seed: 0,
            delay: 0.0,
            restart: 0,
            unit: 1.0,
            source: None,
            sims: Vec::new(),
            sprites: Vec::new(),
            glows: Vec::new(),
            strokes: Vec::new(),
            start: None,
            stepped: None,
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

impl Effect {
    /// A source or playback prop of the node:
    /// whether `name` is one. `effect` is the handle's number (empty or 0:
    /// none); a new one, like a new `restart`, starts it again from
    /// nothing.
    pub(crate) fn set(&mut self, name: &str, value: &str) -> bool {
        match name {
            "effect" => {
                self.given = value.trim().parse::<f64>().ok();
            }
            "params" | "solo" | "mute" => {
                match name {
                    "params" => self.controls.params = value.into(),
                    "solo" => self.controls.solo = value.into(),
                    _ => self.controls.mute = value.into(),
                }
                self.controls_dirty = true;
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
        self.source = None;
        self.again();
        true
    }

    /// Starts again at the next step, from nothing.
    fn again(&mut self) {
        (self.start, self.stepped) = (None, None);
        self.sims.clear();
        self.sprites.clear();
        self.glows.clear();
    }

    /// The handle whose effect it still needs, if any.
    fn wants(&self) -> Option<f64> {
        (self.source.is_none() && !self.handle.is_nan()).then_some(self.handle)
    }

    /// Steps what it plays to `tick` (of `tps` a second) with its node's
    /// box centred at `centre` on screen and `size` across, adding what
    /// the ticks since its last step cued to `cues`: whether anything of
    /// it is still to come or to draw. Stepped again at the same tick it
    /// cues nothing; after ticks it was not stepped on (a hidden node) it
    /// catches up as the engine's systems do.
    fn step(
        &mut self,
        tick: u64,
        tps: u32,
        centre: [f32; 2],
        size: [f32; 2],
        cues: &mut Cues,
    ) -> bool {
        let Effect {
            source: Some(source),
            params: Some(params),
            sims,
            sprites,
            glows,
            strokes,
            start,
            stepped,
            delay,
            seed,
            unit,
            forces,
            ..
        } = self
        else {
            return false;
        };
        let unit = *unit;
        let rate = tps.max(1) as f32;
        let start = *start.get_or_insert_with(|| tick + (*delay * rate).round() as u64);
        if tick < start {
            return true;
        }
        let EffectSource { vfx, parts } = source;
        // The start is part of the seed: each play differs, and a replay's
        // are the same.
        let seed = *seed ^ (start as u32).wrapping_mul(0x9e37_79b9);
        let params = *params;
        let seconds = |ticks: u64| ticks as f64 / f64::from(rate);
        if *stepped != Some(tick) {
            let from = stepped.filter(|s| *s >= start).map_or(0, |s| s - start + 1);
            let cued = vfx.cues_timed(
                seed,
                &params,
                seconds(from),
                seconds(tick - start + 1),
                rate,
            );
            for cue in cued {
                match cue {
                    VfxCue::Event(ev) => cues.events.push(ev.name.as_str().into()),
                    VfxCue::Shake { trauma } => cues.shakes.push(trauma),
                    // The interface's time is not the game's.
                    VfxCue::HitStop { .. } => {}
                    VfxCue::Sound {
                        element,
                        playback_rate,
                        ..
                    } => {
                        if let (Some(EffectPart::Sound(sound)), VfxKind::Sound { volume, .. }) =
                            (parts.get(element), &vfx.elements[element].kind)
                        {
                            cues.sounds.push(Play {
                                sound: *sound,
                                volume: volume * vfx.amount(element, &params),
                                pitch: playback_rate,
                                pan: 0.0,
                                lowpass: 0.0,
                            });
                        }
                    }
                }
            }
            *stepped = Some(tick);
        }
        let elapsed = seconds(tick - start);
        let mut live = vfx.looping || vfx.sustain.is_some() || elapsed < f64::from(vfx.duration);
        sims.resize_with(vfx.elements.len(), || None);
        glows.clear();
        strokes.clear();
        sprites.clear();
        let instance = VfxInstance {
            id: 0,
            seed,
            transform: Mat4::IDENTITY,
            scale: 1.0,
            tint: Vec3::ONE,
            hue: 0.0,
            values: params,
        };
        // The effect's space on screen: the screen over `unit`, +y up.
        let screen = Mat4::from_translation(Vec3::new(centre[0] / unit, -centre[1] / unit, 0.0));
        let place = |m: &Mat4| [centre[0] + m.w_axis.x * unit, centre[1] - m.w_axis.y * unit];
        for draw in vfx.draws_at(&instance, elapsed, start, rate, None) {
            match draw.kind {
                VfxDrawKind::Flipbook { seconds, .. } => {
                    live = true;
                    sprites.push((draw.element, seconds));
                }
                VfxDrawKind::Emitter {
                    transform,
                    start_tick,
                    stop_tick,
                    seed,
                    emission,
                    brightness,
                } => {
                    let Some(EffectPart::Emitter(e)) = parts.get_mut(draw.element) else {
                        continue;
                    };
                    if let EmitterShape::Box { half_extents } = &mut e.shape {
                        (half_extents.x, half_extents.y) =
                            (size[0] / 2.0 / unit, size[1] / 2.0 / unit);
                    }
                    let slot = sims[draw.element].get_or_insert_with(Sim::default);
                    slot.centre = place(&transform);
                    slot.brightness = brightness;
                    let sys = ParticleSystem {
                        start_tick,
                        stop_tick,
                        emission: emission.clamp(0.0, 1.0),
                        ..ParticleSystem::new(0, EmitterHandle(0), screen * transform, seed, tick)
                    };
                    slot.sim
                        .advance(e, &sys, rate, &[], &[], &[], None, None, forces);
                    let emitting = match stop_tick {
                        Some(stop) => tick < stop,
                        None => {
                            e.looping
                                || (tick + 1).saturating_sub(start_tick) as f32 / rate <= e.duration
                        }
                    };
                    live |= emitting || slot.sim.slots.iter().any(|p| p.alive());
                }
                VfxDrawKind::Mesh {
                    transform,
                    life,
                    color,
                    ..
                } if matches!(vfx.elements[draw.element].kind, VfxKind::Glow { .. }) => {
                    // The world's glow sphere fades by its material's
                    // intensity over its life.
                    let fade = EffectMaterial::glow().intensity.eval(life, 0.0);
                    glows.push(Glow {
                        element: draw.element,
                        at: place(&transform),
                        size: transform.x_axis.truncate().length() * unit,
                        color: [color[0], color[1], color[2], color[3] * fade],
                    });
                }
                VfxDrawKind::Mesh {
                    transform,
                    life,
                    color,
                    look,
                    ..
                } => {
                    let VfxKind::Mesh {
                        shape: VfxShape::Ring(ring),
                        ..
                    } = &vfx.elements[draw.element].kind
                    else {
                        continue;
                    };
                    let ring = ring.unwrap_or_default();
                    let closed = ring.length.abs() >= 360.0;
                    let steps = STROKE_POINTS * 2;
                    let middle = (1.0 + ring.inner) * 0.5;
                    let points = (0..steps + usize::from(!closed))
                        .map(|i| {
                            let turn = ring.start + ring.length * i as f32 / steps as f32;
                            let (s, c) = math::sin_cos(turn.to_radians());
                            let at = transform.transform_point3(Vec3::new(c, s, 0.0) * middle);
                            [centre[0] + at.x * unit, centre[1] - at.y * unit]
                        })
                        .collect();
                    let size = transform.x_axis.truncate().length() * unit;
                    strokes.push(Stroke {
                        element: draw.element,
                        points,
                        closed,
                        width: (1.0 - ring.inner).abs() * size,
                        color: coloured(parts.get(draw.element), color, life),
                        blend: blended(look),
                    });
                }
                VfxDrawKind::Beam {
                    start: from,
                    end,
                    width,
                    color,
                    look,
                    path,
                    seed,
                } => {
                    let color = coloured(parts.get(draw.element), color, 0.5);
                    for line in path.lines(from, end, seed, tick, rate) {
                        let points = line.joints.iter();
                        strokes.push(Stroke {
                            element: draw.element,
                            points: points
                                .map(|p| [centre[0] + p.x * unit, centre[1] - p.y * unit])
                                .collect(),
                            closed: false,
                            width: width * line.width * unit,
                            color,
                            blend: blended(look),
                        });
                    }
                }
                VfxDrawKind::Trail {
                    lifetime,
                    width,
                    color,
                    tail_color,
                    look,
                    ..
                } => {
                    // Where its head was, from the effect's own clock.
                    let el = &vfx.elements[draw.element];
                    let begun = f64::from(el.at);
                    let places: Vec<_> = (0..=STROKE_POINTS)
                        .map_while(|k| {
                            let back = lifetime * k as f32 / STROKE_POINTS as f32;
                            let then = elapsed - f64::from(back);
                            (then >= begun || k == 0).then_some(then.max(begun))
                        })
                        .filter_map(|then| {
                            let draws = vfx.draws_at(&instance, then, start, rate, None);
                            draws.into_iter().find_map(|d| match d.kind {
                                VfxDrawKind::Trail {
                                    position, sampling, ..
                                } if d.element == draw.element => sampling
                                    .then_some([
                                        centre[0] + position.x * unit,
                                        centre[1] - position.y * unit,
                                    ])
                                    .or(Some([f32::NAN; 2])),
                                _ => None,
                            })
                        })
                        .collect();
                    let tail = tail_color.unwrap_or(color);
                    for (k, pair) in places.windows(2).enumerate() {
                        if pair.iter().flatten().any(|v| v.is_nan()) || pair[0] == pair[1] {
                            continue;
                        }
                        let f = (k as f32 + 0.5) / STROKE_POINTS as f32;
                        let mix = |i: usize| color[i] + (tail[i] - color[i]) * f;
                        let own = [mix(0), mix(1), mix(2), mix(3) * (1.0 - f * f)];
                        strokes.push(Stroke {
                            element: draw.element,
                            points: pair.to_vec(),
                            closed: false,
                            width: (width[0] + (width[1] - width[0]) * f) * unit,
                            color: coloured(parts.get(draw.element), own, f),
                            blend: blended(look),
                        });
                    }
                }
                _ => {}
            }
        }
        live
    }

    /// Paints what it draws at its last step, its elements in the
    /// effect's order: `ink` the node's ink (already faded by its
    /// opacity), which everything it draws is tinted by, `clip` what it
    /// is drawn in, `xf` its transform of `p.transforms`.
    fn paint(&self, p: &mut Paint, ink: [f32; 4], clip: [f32; 4], xf: u32, tps: u32, at: [f32; 2]) {
        let (Some(EffectSource { vfx, parts }), Some(_), Some(params)) =
            (&self.source, self.stepped, &self.params)
        else {
            return;
        };
        let quad = |rect: [f32; 4], color: [f32; 4], blend: PaintBlend| PaintQuad {
            rect,
            clip,
            color: [
                ink[0] * color[0].clamp(0.0, 1.0),
                ink[1] * color[1].clamp(0.0, 1.0),
                ink[2] * color[2].clamp(0.0, 1.0),
                ink[3] * color[3].clamp(0.0, 1.0),
            ],
            radius: [0.0; 4],
            p: [0.0; 4],
            kind: PaintKind::Solid as u32,
            a: 0,
            b: 0,
            xf,
            uv: [0.0; 4],
            wipe: [0.0; 4],
            mask: 0,
            filter: 0,
            round: 0,
            blend: blend as u32,
            alpha: 0,
        };
        for (i, el) in vfx.elements.iter().enumerate() {
            if let (Some(EffectPart::Emitter(e)), Some(Some(sim))) =
                (parts.get(i), self.sims.get(i))
            {
                sim.paint(e, p, Place { ink, clip, xf }, tps, self.unit);
            }
            for s in self.strokes.iter().filter(|s| s.element == i) {
                let alpha = s.color[3].clamp(0.0, 1.0);
                if s.width <= 0.0 || alpha <= 0.0 || s.points.len() < 2 {
                    continue;
                }
                // Light past white spills past the line, as a particle's does.
                let over = s.color[0].max(s.color[1]).max(s.color[2]) - 1.0;
                let spill = (over > 0.0 && s.blend == PaintBlend::Add)
                    .then_some((3.0, over.min(3.0) * 0.08));
                for (wide, share) in spill.into_iter().chain([(1.0, 1.0)]) {
                    let mut low = [f32::INFINITY; 2];
                    let mut high = [f32::NEG_INFINITY; 2];
                    for at in &s.points {
                        for k in 0..2 {
                            low[k] = low[k].min(at[k]);
                            high[k] = high[k].max(at[k]);
                        }
                    }
                    let first = p.points.len() as u32;
                    let local = s.points.iter().map(|a| [a[0] - low[0], a[1] - low[1]]);
                    p.points.extend(local);
                    let color = [s.color[0], s.color[1], s.color[2], alpha * share];
                    let size = [high[0] - low[0], high[1] - low[1]];
                    p.quads.push(PaintQuad {
                        kind: PaintKind::Line as u32,
                        a: first,
                        b: s.points.len() as u32,
                        p: [s.width * wide, f32::from(u8::from(s.closed)), 0.0, 0.0],
                        ..quad([low[0], low[1], size[0], size[1]], color, s.blend)
                    });
                }
            }
            for g in self.glows.iter().filter(|g| g.element == i) {
                if g.size > 0.0 && g.color[3] > 0.0 {
                    // Outer shadows cut out the source box. A standalone glow
                    // needs its maximum energy at the centre, including under clips.
                    let r = g.size * 0.5;
                    let mut q = quad(
                        [g.at[0] - r, g.at[1] - r, g.size, g.size],
                        g.color,
                        PaintBlend::Add,
                    );
                    q.kind = PaintKind::Gradient as u32;
                    q.a = p.shaped_gradient(
                        PaintGradient {
                            shape: GRADIENT_RADIAL,
                            radii: [r; 2],
                            ..PaintGradient::zeroed()
                        },
                        [(0.0, 1.0), (0.2, 0.8), (0.5, 0.25), (0.8, 0.03), (1.0, 0.0)].map(
                            |(offset, alpha)| {
                                let mut color = q.color;
                                color[3] *= alpha;
                                (offset, color)
                            },
                        ),
                    );
                    q.color = [1.0; 4];
                    p.quads.push(q);
                }
            }
            let (
                VfxKind::Flipbook {
                    size,
                    fill: false,
                    color,
                    look,
                    ..
                },
                Some(EffectPart::Sprite(sprite)),
            ) = (&el.kind, parts.get(i))
            else {
                continue;
            };
            let blend = match look {
                FxLook::Emissive { opacity, .. } if *opacity < 0.5 => PaintBlend::Add,
                _ => PaintBlend::Normal,
            };
            for &(_, t) in self.sprites.iter().filter(|s| s.0 == i) {
                let Some(uv) = sprite.frame(t) else { continue };
                let m = el.local_at(t);
                let h = size * vfx.amount(i, params) * self.unit;
                let w = h * sprite.aspect;
                let (x, y) = (
                    at[0] + m.w_axis.x * self.unit,
                    at[1] - m.w_axis.y * self.unit,
                );
                p.quads.push(PaintQuad {
                    kind: PaintKind::Image as u32,
                    a: sprite.texture,
                    b: IMAGE_FILL,
                    uv,
                    ..quad([x - w * 0.5, y - h * 0.5, w, h], *color, blend)
                });
            }
        }
    }
}

impl Sim {
    /// Paints the living particles into `p`: `ink` the node's ink (already
    /// faded by its opacity), `clip` what it is drawn in, `xf` its
    /// transform of `p.transforms`.
    fn paint(
        &self,
        e: &ParticleEmitter,
        p: &mut Paint,
        Place { ink, clip, xf }: Place,
        tps: u32,
        unit: f32,
    ) {
        let frames = sheet_frames(&e.sheet);
        let texture = e.texture.map(|t| t.to_bits());
        let local = e.space == SimulationSpace::Local;
        let blend = match e.look() {
            FxLook::Emissive { opacity, .. } if opacity < 0.5 => PaintBlend::Add as u32,
            FxLook::Multiply => PaintBlend::Multiply as u32,
            _ => PaintBlend::Normal as u32,
        };
        for (slot, s) in self.sim.slots.iter().enumerate().filter(|(_, s)| s.alive()) {
            let ([w, h], mut color, rotation, frame) = appearance(e, s, frames);
            (color[..3].iter_mut()).for_each(|c| *c *= self.brightness);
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

/// The tree's side of its `<Effect>` nodes: the UI tick they step to,
/// which of them still wait for what they play, and what they cued.
#[derive(Debug, Default)]
pub(crate) struct Clock {
    tick: u64,
    tps: u32,
    /// The player's reduced-motion setting ([`Tree::set_time`]).
    pub(crate) reduced: bool,
    /// The elements whose effect is not resolved yet.
    pub(crate) unresolved: Vec<u32>,
    /// Something of an effect painted last is still to draw: the next
    /// frame paints again.
    pub(crate) live: bool,
    /// The traumas the effects' shakes added since they were last taken.
    shakes: Vec<f32>,
}

impl Tree {
    /// The UI tick the next [`Tree::present`] steps its `<Effect>`s to,
    /// and the ticks a second: the tick's number, never a wall clock.
    pub fn set_tick(&mut self, tick: u64, tps: u32) {
        self.effects.tick = tick;
        self.effects.tps = tps;
    }

    /// Whether an `<Effect>` node waits for what it plays
    /// ([`Tree::resolve_effects`]).
    pub fn wants_effects(&self) -> bool {
        !self.effects.unresolved.is_empty()
    }

    /// Gives each `<Effect>` node that waits for it what it plays:
    /// `effects` answers a handle as the game holds it (og.load.vfx's
    /// effect, or og.load.emitter's emitter as [`EffectSource::of`]),
    /// `None` for one it does not know, which draws nothing. Returns what
    /// each resolved effect has that the UI does not draw
    /// ([`EffectSource::undrawn`]), once per node, for a warning.
    pub fn resolve_effects(
        &mut self,
        effects: &dyn Fn(f64) -> Option<EffectSource>,
    ) -> Vec<&'static str> {
        let mut undrawn = Vec::new();
        for e in std::mem::take(&mut self.effects.unresolved) {
            let Some(p) = self
                .els
                .get_mut(e as usize)
                .filter(|el| !el.dead)
                .and_then(|el| el.effect.as_deref_mut())
            else {
                continue;
            };
            if let Some(found) = p.wants().and_then(effects) {
                undrawn.extend(found.undrawn_all());
                p.controls_dirty = true;
                p.source = Some(found);
                self.paint = true;
            }
        }
        undrawn
    }

    /// What [`Tree::resolve_effects`] answered from changed (an asset
    /// loaded again): every `<Effect>` node reads its own again and
    /// starts from nothing.
    pub fn reload_effects(&mut self) {
        self.effects.unresolved.clear();
        for (e, el) in self.els.iter_mut().enumerate() {
            if let Some(p) = el.effect.as_deref_mut().filter(|_| !el.dead) {
                p.source = None;
                p.again();
                if p.wants().is_some() {
                    self.effects.unresolved.push(e as u32);
                }
            }
        }
        self.paint = true;
    }

    /// The traumas (0 to 1) the effects' `shake` elements added since
    /// this was last called, oldest first: the host shakes its camera by
    /// them, as og.vfx does for an effect in the world.
    pub fn take_shakes(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.effects.shakes)
    }

    /// A prop of `<Effect>` node `e` (ops' setProp): whether `name` is
    /// one of its own.
    pub(crate) fn set_effect(&mut self, e: u32, name: &str, value: &str) -> bool {
        let styled = self.els[e as usize].record.effect;
        let Some(p) = self.els[e as usize].effect.as_deref_mut() else {
            return false;
        };
        if !p.set(name, value) {
            return false;
        }
        p.select(styled);
        if p.wants().is_some() && !self.effects.unresolved.contains(&e) {
            self.effects.unresolved.push(e);
        }
        self.paint = true;
        true
    }

    /// Sets an `<Effect>`'s `delay` directly from a typed `f32` without string parsing.
    pub(crate) fn set_effect_delay(&mut self, e: u32, delay: f32) -> bool {
        let styled = self.els[e as usize].record.effect;
        let Some(p) = self.els[e as usize].effect.as_deref_mut() else {
            return false;
        };
        p.delay = delay.max(0.0);
        p.select(styled);
        if p.wants().is_some() && !self.effects.unresolved.contains(&e) {
            self.effects.unresolved.push(e);
        }
        self.paint = true;
        true
    }

    pub(in crate::tree) fn restyle_effect(&mut self, e: u32) {
        let el = &mut self.els[e as usize];
        if let Some(p) = el.effect.as_deref_mut()
            && p.select(el.record.effect)
        {
            if p.wants().is_some() && !self.effects.unresolved.contains(&e) {
                self.effects.unresolved.push(e);
            }
            self.paint = true;
        }
    }

    /// Steps element `e`'s effect to the tree's tick and paints it, as
    /// the repaint reaches it: `rect` its box on screen, `ink` its ink
    /// faded by its opacity, `clip` and `xf` what it is drawn in. What it
    /// cued joins the tree's sounds, shakes and events. Under reduced
    /// motion it draws nothing and shakes nothing.
    pub(crate) fn paint_effect(
        &mut self,
        e: usize,
        rect: [f32; 4],
        ink: [f32; 4],
        clip: [f32; 4],
        xf: u32,
    ) {
        let el = &mut self.els[e];
        let (js, hears) = (el.js, el.listens & Event::Cue.bit() != 0);
        let Some(p) = el.effect.as_deref_mut() else {
            return;
        };
        // Compare only the final effective values. Intermediate prop order
        // must not restart the timeline or report errors for the old asset.
        if p.controls_dirty
            && let Some(source) = &p.source
        {
            p.controls_dirty = false;
            let params = match p.controls.resolve(&source.vfx) {
                Ok(values) => Some(values),
                Err(reason) => {
                    self.warnings.push(format!("og.ui: <Effect>: {reason}"));
                    None
                }
            };
            if params != p.params {
                p.params = params;
                p.again();
            }
        }
        let clock = &mut self.effects;
        let centre = [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0];
        let mut cues = Cues::default();
        let live = p.step(clock.tick, clock.tps, centre, [rect[2], rect[3]], &mut cues);
        if clock.reduced {
            // Keep ticking for later sounds and events, not decoration alone.
            clock.live |= live
                && p.source.as_ref().is_some_and(|s| {
                    (hears && !s.vfx.events.is_empty())
                        || s.parts
                            .iter()
                            .any(|part| matches!(part, EffectPart::Sound(_)))
                });
        } else {
            clock.live |= live;
            clock.shakes.append(&mut cues.shakes);
            p.paint(&mut self.drawn, ink, clip, xf, clock.tps, centre);
        }
        self.input.plays.append(&mut cues.sounds);
        if hears {
            for name in cues.events {
                self.events.push(Fired {
                    key: name,
                    ..Fired::at(js, Event::Cue, centre[0], centre[1])
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undrawn_all_reports_every_unsupported_element_and_emitter_feature() {
        let em = ParticleEmitter {
            wind: 0.5,
            force_fields: 0.25,
            look: Some(FxLook::Subtract),
            ..Default::default()
        };
        let mk = |kind| VfxElement {
            muted: false,
            at: 0.0,
            life: 0.5,
            offset: Vec3::ZERO,
            rotate: Vec3::ZERO,
            velocity: Vec3::ZERO,
            acceleration: Vec3::ZERO,
            when: None,
            amount: None,
            stretch: None,
            color_source: None,
            kind,
        };
        let mut src = EffectSource {
            vfx: Arc::new(Vfx {
                duration: 1.0,
                looping: false,
                sustain: None,
                events: Vec::new(),
                params: Vec::new(),
                elements: vec![
                    mk(VfxKind::Mesh {
                        shape: og_bundle::vfx::VfxShape::Sphere,
                        effect: "fx/mat".into(),
                        size: Vec3::ONE,
                        scale: og_render_data::EffectValue::Constant(1.0),
                        spin: Vec3::ZERO,
                        color: [1.0; 4],
                        look: FxLook::EMISSIVE,
                        facing: Default::default(),
                    }),
                    mk(VfxKind::Beam {
                        effect: None,
                        to: Vec3::Y,
                        width: 0.2,
                        color: [1.0; 4],
                        look: FxLook::EMISSIVE,
                        path: Default::default(),
                        contact: None,
                    }),
                    mk(VfxKind::Emitter {
                        id: "fx/em".into(),
                        seed: 0,
                        brightness: og_render_data::EffectValue::Constant(1.0),
                    }),
                    mk(VfxKind::Light {
                        color: [1.0; 3],
                        intensity: og_render_data::EffectValue::Constant(1.0),
                        distance: 5.0,
                        exposure_weight: 1.0,
                        cast_shadow: false,
                    }),
                ],
            }),
            parts: vec![
                EffectPart::None,
                EffectPart::None,
                EffectPart::Emitter(Box::new(em)),
                EffectPart::None,
            ],
        };
        assert_eq!(src.undrawn(), Some("mesh"));
        assert_eq!(
            src.undrawn_all(),
            vec!["mesh", "wind", "forceFields", "look subtract", "light"]
        );
        for el in &mut Arc::make_mut(&mut src.vfx).elements[..3] {
            el.muted = true;
        }
        assert_eq!(src.undrawn_all(), ["light"]);
    }
}
