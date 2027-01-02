//! Playing a composed effect: what one instance draws at a point of its
//! time ([`Vfx::draws_at`]) and what it cues while its time advances
//! ([`Vfx::cues_timed`]: its events, shakes and sounds), from
//! the effect, the instance's seed and start tick, its time and where the
//! instance stands alone. Nothing here reads a world or a renderer, so a
//! replay, a restore or a seek gives the same answers; the runtime turns
//! the draws into the renderer's systems, meshes, trails, beams, lights
//! and decals with the handles it linked at load, and plays the cues.

use super::{MAX_PARAMS, Vfx, VfxElement, VfxEventKey, VfxFacing, VfxKind};
use glam::{Mat4, Quat, Vec3};
use og_core::hash::splitmix64 as splitmix;
use og_render_data::{EffectFacing, FxLook};

/// An element's random value, 0 to 1, fixed per instance.
pub fn random(seed: u32, element: usize) -> f32 {
    og_core::hash::unit24_of64(splitmix(u64::from(seed) << 16 | element as u64))
}

/// A wind, force, fog or water element at a moment of its life.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VfxFieldNow<'a> {
    pub element: usize,
    /// Into its life.
    pub seconds: f32,
    pub what: &'a super::VfxFieldKind,
    pub strength: f32,
    pub radius: f32,
}

/// A contact, or a beam with one, at a moment of its life.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VfxContactNow<'a> {
    pub element: usize,
    /// Into its life.
    pub seconds: f32,
    pub what: &'a super::VfxContact,
    /// How far it reaches, in the element's frame; `None` meets what the
    /// element moves into.
    pub to: Option<Vec3>,
    /// A beam's, which og.Vfx.beamTarget aims.
    pub beam: bool,
}

/// The renderer id of an instance's element (a system, a trail, a mesh).
pub fn element_id(instance: u64, element: usize) -> u64 {
    splitmix(instance ^ ((element as u64 + 1) << 52)) & !(1 << 63)
}

/// The renderer id of an instance's element for a specific loop pass (`pass == 0`
/// matches [`element_id`] verbatim).
pub fn element_id_pass(instance: u64, element: usize, pass: u64) -> u64 {
    if pass == 0 {
        element_id(instance, element)
    } else {
        splitmix(instance ^ ((element as u64 + 1) << 52) ^ pass.wrapping_mul(0x9e37_79b9_7f4a_7c15))
            & !(1 << 63)
    }
}

fn ticks(seconds: f32, rate: f32) -> u64 {
    (f64::from(seconds) * f64::from(rate)).round().max(0.0) as u64
}

/// The seed of emitter element `i`'s particles in its `pass` round the part that
/// repeats, for an effect playing with `seed`. One without a seed of its `own`
/// draws its own chance; those that share one draw alike.
fn emitter_seed(seed: u32, own: u32, i: usize, pass: u64) -> u64 {
    let place = if own == 0 { (i as u64 + 1) << 40 } else { 0 };
    let round = pass.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    splitmix(u64::from(seed.wrapping_add(own)) ^ place ^ round)
}

fn tinted(c: [f32; 4], t: Vec3) -> [f32; 4] {
    [c[0] * t.x, c[1] * t.y, c[2] * t.z, c[3]]
}

/// `rgb` turned `a` radians about the grey axis: the WGSL library's
/// `hue_rotate`, for the colours drawn without a shader of the effect's
/// own to turn them (trails, beams, lights, decals).
pub fn hue_rotated(rgb: Vec3, a: f32) -> Vec3 {
    if a == 0.0 {
        return rgb;
    }
    let k = Vec3::splat(0.57735);
    let (s, c) = og_core::math::sin_cos(a);
    rgb * c + k.cross(rgb) * s + k * k.dot(rgb) * (1.0 - c)
}

/// `c` tinted, then its hue turned `hue` radians.
fn shaded(c: [f32; 4], t: Vec3, hue: f32) -> [f32; 4] {
    let c = tinted(c, t);
    hue_rotated(Vec3::new(c[0], c[1], c[2]), hue)
        .extend(c[3])
        .to_array()
}

pub(super) fn euler(deg: Vec3) -> Quat {
    let r = deg * (std::f32::consts::PI / 180.0);
    use og_core::math::quat_from_axis_angle as turn;
    turn(Vec3::X, r.x) * turn(Vec3::Y, r.y) * turn(Vec3::Z, r.z)
}

/// Where one instance of an effect stands and how it differs from the
/// next: what [`Vfx::draws_at`] needs beside its time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VfxInstance {
    /// Its identity (the entity's bits): its elements' ids come from it.
    pub id: u64,
    /// What `random` values and emitters pick.
    pub seed: u32,
    /// Its world matrix, its scale applied.
    pub transform: Mat4,
    /// Its size: widths, reaches and jitters scale with it.
    pub scale: f32,
    /// Multiplies the colour of everything it draws (linear).
    pub tint: Vec3,
    /// Radians it turns the hue of everything it draws. Its trails',
    /// beams', lights' and decals' colours come turned; its emitters and
    /// meshes take it as theirs and turn their drawn colour.
    pub hue: f32,
    /// Its params' values and its strength ([`Vfx::values`]).
    pub values: VfxValues,
}

/// What an instance makes of its effect's elements.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VfxValues {
    /// Of its params, in declaration order.
    pub params: [f32; MAX_PARAMS],
    /// Multiplies every element's `amount` (og.Vfx.amount).
    pub amount: f32,
}

impl Default for VfxValues {
    fn default() -> Self {
        VfxValues {
            params: [0.0; MAX_PARAMS],
            amount: 1.0,
        }
    }
}

/// One thing an instance draws at a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VfxDraw {
    /// The element's index in [`Vfx::elements`].
    pub element: usize,
    /// Its renderer id ([`element_id`]).
    pub id: u64,
    pub kind: VfxDrawKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VfxDrawKind {
    /// A particle system of the element's emitter, emitting from
    /// `start_tick` until `stop_tick` (None: left to its own cycle).
    Emitter {
        transform: Mat4,
        start_tick: u64,
        stop_tick: Option<u64>,
        seed: u64,
        /// Its share of the particles born (its `amount`), 0 to 1.
        emission: f32,
        /// Times its tint.
        brightness: f32,
    },
    /// An effect mesh: a `mesh` element with its effect material, or a
    /// `glow` (the glow sphere, additive).
    Mesh {
        transform: Mat4,
        /// Its life, 0 to 1.
        life: f32,
        seed: u64,
        color: [f32; 4],
        look: FxLook,
        facing: EffectFacing,
    },
    /// A trail's head this tick and its style's numbers.
    Trail {
        position: Vec3,
        /// Append head samples while active; afterwards only age existing points.
        sampling: bool,
        /// Seconds a point lasts.
        lifetime: f32,
        min_distance: f32,
        /// At its head, at its tail.
        width: [f32; 2],
        color: [f32; 4],
        tail_color: Option<[f32; 4]>,
        look: FxLook,
    },
    Beam {
        start: Vec3,
        end: Vec3,
        width: f32,
        color: [f32; 4],
        look: FxLook,
        path: og_render_data::BeamPath,
        seed: u64,
    },
    /// A point light.
    Light {
        position: Vec3,
        color: Vec3,
        intensity: f32,
        range: f32,
        exposure_weight: f32,
        cast_shadows: bool,
    },
    /// A decal box (it projects along its -z), with its element's image
    /// and normal map.
    Decal {
        transform: Mat4,
        /// `[u0, v0, u1, v1]` of its textures.
        uv: [f32; 4],
        color: [f32; 4],
        emissive: Vec3,
        exposure_weight: f32,
        normal_scale: f32,
        /// Negative: the surface's own.
        roughness: f32,
        metallic: f32,
        wet: bool,
        angle_fade: f32,
    },
    /// A lit object of the scene with its element's surface.
    Solid {
        transform: Mat4,
        /// How much of it has not dissolved, 0 to 1.
        reveal: f32,
    },
    /// Pieces thrown when the element started ([`super::VfxDebris`]).
    Debris {
        /// Where the element is; its scale is the pieces'.
        transform: Mat4,
        scale: f32,
        seed: u64,
        /// How many of them.
        count: u32,
        /// Seconds of the effect's clock since they were thrown.
        elapsed: f32,
        /// How much of them has not dissolved, 0 to 1.
        reveal: f32,
    },
    /// What a `body` element does to its model now ([`super::VfxBody`]).
    Body {
        /// The layer over the surface: its life, 0 to 1, its seed, how far off
        /// it stands (m).
        life: f32,
        seed: u64,
        color: [f32; 4],
        look: FxLook,
        lift: f32,
        /// Over the holes too.
        whole: bool,
        /// The line's width (pixels at 720p; 0: none) and colour.
        outline: (f32, [f32; 4]),
        /// The share of the model gone, the holes' size (m), their edges'
        /// width (0: dark) and colour.
        hidden: f32,
        grain: f32,
        edge: (f32, [f32; 4]),
    },
    /// What a `flipbook` element shows now: `seconds` into its clip. In a
    /// world og.vfx keeps a sprite for it; one that fills the screen is drawn
    /// from this.
    Flipbook { seconds: f32, color: [f32; 4] },
    /// What a `screen` element does to the picture now
    /// ([`super::VfxScreen`]'s fields).
    Screen {
        position: Vec3,
        flash: f32,
        color: Vec3,
        blur: f32,
        aberration: f32,
        lens: f32,
        brightness: f32,
        contrast: f32,
        saturation: f32,
        invert: f32,
        vignette: f32,
        reach: f32,
    },
}

/// One thing an instance does in the tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VfxCue<'a> {
    /// An `event` or `impact` line's time came.
    Event(&'a VfxEventKey),
    Shake {
        trauma: f32,
    },
    /// The game's time stops for this many of the effect's seconds.
    HitStop {
        seconds: f32,
    },
    /// A `sound` element starts, at the playback rate the seed picked, on
    /// `tick` of the instance's clock (counted from its start).
    Sound {
        element: usize,
        playback_rate: f32,
        tick: u64,
    },
}

impl Vfx {
    /// An instance's params' values: `given` by declaration order, each
    /// past `given`'s length its default (0 past the declared ones).
    pub fn values(&self, given: &[f32]) -> VfxValues {
        let params = std::array::from_fn(|i| match (given.get(i), self.params.get(i)) {
            (Some(v), Some(_)) if v.is_finite() => *v,
            (_, Some(p)) => p.default,
            _ => 0.0,
        });
        VfxValues {
            params,
            ..Default::default()
        }
    }

    /// Whether element `i` is selected and its `when`, if any, is above 0.
    pub fn plays(&self, i: usize, values: &VfxValues) -> bool {
        let el = &self.elements[i];
        !el.muted && el.when.is_none_or(|p| values.params[p] > 0.0)
    }

    /// What element `i`'s `stretch` multiplies its length by with these
    /// values (1 without one).
    pub fn stretch(&self, i: usize, values: &VfxValues) -> f32 {
        self.elements[i]
            .stretch
            .map_or(1.0, |p| values.params[p].max(0.0))
    }

    /// Times emitter `i`'s tint, `elapsed` seconds after the effect began.
    fn brightness(&self, i: usize, seed: u32, elapsed: f64, rate: f32) -> f32 {
        let VfxKind::Emitter { brightness, .. } = &self.elements[i].kind else {
            return 1.0;
        };
        let x = elapsed / self.cycle_seconds(rate);
        let x = if self.looping { x.fract() } else { x.min(1.0) };
        brightness.eval(x as f32, random(seed, i)).max(0.0)
    }

    /// How much there is of element `i`: its `amount` with these values, times
    /// the instance's own.
    pub fn amount(&self, i: usize, values: &VfxValues) -> f32 {
        let own = self.elements[i].amount.map_or(1.0, |p| values.params[p]);
        (own * values.amount).max(0.0)
    }

    /// Its length in ticks, at least one.
    pub fn length_ticks(&self, rate: f32) -> u64 {
        ticks(self.duration, rate).max(1)
    }

    /// Its length in seconds as it plays at tick rate `rate`: whole ticks.
    pub fn cycle_seconds(&self, rate: f32) -> f64 {
        self.length_ticks(rate) as f64 / f64::from(rate)
    }

    /// Playback needs a full tick even when both authored times round to the same tick.
    pub fn sustain_ticks(&self, rate: f32) -> Option<(u64, u64)> {
        let [start, end] = self.sustain?;
        let len = self.length_ticks(rate);
        let begin = ticks(start, rate).min(len);
        Some((begin, ticks(end, rate).min(len).max(begin + 1)))
    }

    /// A release before the first sustain tick stops without an outro.
    pub fn early_release(&self, seconds: f64, rate: f32) -> bool {
        self.sustain
            .is_some_and(|[s0, _]| seconds * f64::from(rate) + 1e-4 < ticks(s0, rate) as f64)
    }

    /// When an instance stops, in its seconds: `stopped` (when it was
    /// told to stop), or a non-looping effect's end if that is sooner;
    /// None for a looping or sustaining effect playing on. For a `sustain`
    /// effect stopped at `s >= sustain[0]`, the outro `[sustain[1], duration]`
    /// plays from `s` so the stop time is `s + (duration - sustain[1])`;
    /// an early stop `s < sustain[0]` stops immediately at `s`.
    pub fn stops_at(&self, stopped: Option<f64>, rate: f32) -> Option<f64> {
        if let Some((_, end)) = self.sustain_ticks(rate) {
            let s = stopped?;
            let s1_sec = end as f64 / f64::from(rate);
            if self.early_release(s, rate) {
                return Some(s);
            }
            let outro = (self.cycle_seconds(rate) - s1_sec).max(0.0);
            return Some(s + outro);
        }
        let end = (!self.looping).then(|| self.cycle_seconds(rate));
        match (stopped, end) {
            (Some(s), Some(e)) => Some(s.min(e)),
            (s, e) => s.or(e),
        }
    }

    /// The tick of its own clock that `elapsed` seconds land on (rounded
    /// up): what its emitters' and trails' clocks read, counted from its
    /// start. Its seconds run at the world's tick rate times its scale, so
    /// at scale 1 this is the world's tick less its start.
    pub fn clock_tick(elapsed: f64, rate: f32) -> u64 {
        (elapsed * f64::from(rate) - 1e-6).ceil().max(0.0) as u64
    }

    /// What an instance cues while its time runs from `prev_elapsed` to
    /// `next_elapsed` seconds (without an external stop).
    pub fn cues_timed(
        &self,
        seed: u32,
        values: &VfxValues,
        prev_elapsed: f64,
        next_elapsed: f64,
        rate: f32,
    ) -> Vec<VfxCue<'_>> {
        self.cues_timed_stopped(seed, values, prev_elapsed, next_elapsed, rate, None)
    }

    /// What an instance cues while its time runs from `prev_elapsed` to
    /// `next_elapsed` seconds, accounting for `stopped` (needed for `sustain`
    /// outro cues when released at `stopped >= sustain[0]`).
    pub fn cues_timed_stopped(
        &self,
        seed: u32,
        values: &VfxValues,
        prev_elapsed: f64,
        next_elapsed: f64,
        rate: f32,
        stopped: Option<f64>,
    ) -> Vec<VfxCue<'_>> {
        let lo = (prev_elapsed * f64::from(rate) - 1e-3).floor() as i64 + 1;
        let hi = (next_elapsed * f64::from(rate) - 1e-3).floor() as i64;
        let lo = lo.max(0);
        if hi < lo {
            return Vec::new();
        }
        let len = self.length_ticks(rate);
        let sustain = self.sustain_ticks(rate);
        let release_t = stopped.map(|s| Self::clock_tick(s, rate));
        let early = stopped.is_some_and(|s| self.early_release(s, rate));
        // Visit occurrences, not declarations: a fast tick can cross several
        // wraps. Ties keep event order followed by element declaration order.
        let mut out = Vec::new();
        for tick in lo as u64..=hi as u64 {
            let local = match sustain {
                Some((begin, end)) => {
                    if let Some(release) = release_t
                        && tick >= release
                    {
                        if early {
                            break;
                        }
                        end.saturating_add(tick - release)
                    } else if tick < begin {
                        tick
                    } else {
                        begin + (tick - begin) % (end - begin)
                    }
                }
                None if self.looping => tick % len,
                None => tick,
            };
            if local > len {
                break;
            }
            let due = |at: f32| {
                let k = ticks(at, rate).min(len);
                local == if self.looping { k % len } else { k }
            };
            for ev in &self.events {
                if due(ev.time) {
                    out.push(VfxCue::Event(ev));
                }
            }
            for (i, el) in self.elements.iter().enumerate() {
                if !due(el.at) || !self.plays(i, values) {
                    continue;
                }
                match &el.kind {
                    VfxKind::Shake { trauma } => out.push(VfxCue::Shake {
                        trauma: (trauma * self.amount(i, values)).min(1.0),
                    }),
                    VfxKind::HitStop => out.push(VfxCue::HitStop {
                        seconds: el.life * self.amount(i, values),
                    }),
                    VfxKind::Sound { pitch, .. } => out.push(VfxCue::Sound {
                        element: i,
                        playback_rate: pitch[0] + (pitch[1] - pitch[0]) * random(seed, i),
                        tick,
                    }),
                    _ => {}
                }
            }
        }
        out
    }

    /// Element `i`, a flipbook without a `life` of its own, lasts as long as
    /// its clip: `seconds`. What loads an effect says so before it plays.
    pub fn set_clip_length(&mut self, i: usize, seconds: f32) {
        let el = &mut self.elements[i];
        if el.life <= 0.0 && matches!(el.kind, VfxKind::Flipbook { .. }) {
            el.life = seconds;
        }
    }

    /// Whether `el` starts before the part that repeats and ends inside it:
    /// it plays once, as what is before that part does.
    fn plays_once(el: &super::VfxElement, end: f32, [s0, s1]: [f32; 2]) -> bool {
        el.at < s0 - 1e-4 && end < s1 - 1e-4
    }

    /// The elements in their life `elapsed` seconds into playback, each with
    /// its seconds in; none once the effect stopped.
    fn running<'a>(
        &'a self,
        values: &'a VfxValues,
        elapsed: f64,
        rate: f32,
        stopped: Option<f64>,
    ) -> impl Iterator<Item = (usize, &'a super::VfxElement, f32)> {
        // Seconds are kept as whole ticks added up: a tick that lands on an
        // edge is on its far side.
        let eps = 1e-3 / rate;
        let over = self.stops_at(stopped, rate).is_some_and(|s| elapsed >= s);
        let edge = f64::from(eps);
        let turned = |t: f64, by: f64| ((t + edge) % by - edge).max(0.0);
        let mut repeated = false;
        let t = match self.sustain_ticks(rate) {
            Some((begin, end)) => {
                let [begin, end] = [begin, end].map(|k| k as f64 / f64::from(rate));
                match stopped {
                    Some(s) if elapsed + edge >= s => end + (elapsed - s).max(0.0),
                    _ if elapsed < begin => elapsed,
                    _ => {
                        repeated = elapsed + edge >= end;
                        begin + turned(elapsed - begin, end - begin)
                    }
                }
            }
            None if self.looping => turned(elapsed, self.cycle_seconds(rate)),
            None => elapsed,
        } as f32;
        let elements = self.elements.iter().enumerate().filter(move |_| !over);
        elements.filter_map(move |(i, el)| {
            let (te, life) = (t - el.at, el.life);
            let once =
                repeated && (self.sustain).is_some_and(|s| Self::plays_once(el, el.at + life, s));
            (te >= -eps && te < life - eps && !once && self.plays(i, values)).then_some((
                i,
                el,
                te.max(0.0),
            ))
        })
    }

    /// Its flipbooks showing `elapsed` seconds into playback, each with its
    /// seconds in ([`Vfx::set_clip_length`] says how long).
    pub fn flipbooks_at<'a>(
        &'a self,
        values: &'a VfxValues,
        elapsed: f64,
        rate: f32,
        stopped: Option<f64>,
    ) -> impl Iterator<Item = (usize, f32)> + 'a {
        self.running(values, elapsed, rate, stopped)
            .filter(|(_, el, _)| matches!(el.kind, VfxKind::Flipbook { .. }))
            .map(|(i, _, te)| (i, te))
    }

    /// Its wind, force, fog and water elements as they are `elapsed` seconds into
    /// playback.
    pub fn fields_at<'a>(
        &'a self,
        seed: u32,
        values: &'a VfxValues,
        elapsed: f64,
        rate: f32,
        stopped: Option<f64>,
    ) -> impl Iterator<Item = VfxFieldNow<'a>> {
        self.running(values, elapsed, rate, stopped)
            .filter_map(move |(element, el, seconds)| {
                let VfxKind::Field(f) = &el.kind else {
                    return None;
                };
                let of = |v: &og_render_data::EffectValue| {
                    v.eval(seconds / el.life, random(seed, element))
                };
                Some(VfxFieldNow {
                    element,
                    seconds,
                    what: &f.what,
                    strength: of(&f.strength) * self.amount(element, values),
                    radius: of(&f.radius).max(0.0),
                })
            })
    }

    /// Its contacts, its beams' included, as they are `elapsed` seconds into
    /// playback.
    pub fn contacts_at<'a>(
        &'a self,
        values: &'a VfxValues,
        elapsed: f64,
        rate: f32,
        stopped: Option<f64>,
    ) -> impl Iterator<Item = VfxContactNow<'a>> {
        self.running(values, elapsed, rate, stopped)
            .filter_map(move |(element, el, seconds)| {
                let (to, beam) = match &el.kind {
                    VfxKind::Beam { to, .. } => (Some(*to * self.stretch(element, values)), true),
                    VfxKind::Contact { to, .. } => (*to, false),
                    _ => return None,
                };
                Some(VfxContactNow {
                    element,
                    seconds,
                    what: el.kind.contact()?,
                    to,
                    beam,
                })
            })
    }

    /// The pace its slow-motion elements run the game's time at `elapsed`
    /// seconds into playback, the slowest of several; None while none plays.
    pub fn pace_at(
        &self,
        seed: u32,
        values: &VfxValues,
        elapsed: f64,
        rate: f32,
        stopped: Option<f64>,
    ) -> Option<f32> {
        let paces = self
            .running(values, elapsed, rate, stopped)
            .filter_map(|(i, el, te)| {
                let VfxKind::SlowMotion { pace } = &el.kind else {
                    return None;
                };
                let pace = pace.eval(te / el.life, random(seed, i));
                let pace = 1.0 + (pace - 1.0) * self.amount(i, values);
                Some(pace.clamp(super::MIN_PACE, og_core::time::MAX_TIME_SCALE))
            });
        paces.reduce(f32::min)
    }

    /// What an instance draws `elapsed` seconds into playback, counted on
    /// its own clock from tick `start`. `stopped` is when it was told to
    /// stop ([`Vfx::stops_at`]): past the stop only its emitters (no
    /// longer emitting) and its trails (their heads held) draw, so their
    /// particles and points live out.
    pub fn draws_at(
        &self,
        at: &VfxInstance,
        elapsed: f64,
        start: u64,
        rate: f32,
        stopped: Option<f64>,
    ) -> Vec<VfxDraw> {
        self.draws_at_with(at, elapsed, start, rate, stopped, |_| at.transform)
    }

    /// As [`Self::draws_at`], with a placement (including instance scale)
    /// per original element index. Placement never changes timing or ids.
    pub fn draws_at_with(
        &self,
        at: &VfxInstance,
        elapsed: f64,
        start: u64,
        rate: f32,
        stopped: Option<f64>,
        mut placement: impl FnMut(usize) -> Mat4,
    ) -> Vec<VfxDraw> {
        if !elapsed.is_finite() || elapsed < 0.0 {
            return Vec::new();
        }
        if let Some(sustain) = self.sustain_ticks(rate) {
            return self.draws_at_sustain(at, elapsed, start, rate, stopped, sustain, placement);
        }
        let len = self.length_ticks(rate);
        let cycle_len = self.cycle_seconds(rate);
        let eps = 1e-4 / f64::from(rate);
        let stop = self.stops_at(stopped, rate);
        let over = stop.is_some_and(|s| elapsed > s + eps);
        // The cycle playing, or the one the stop came in.
        let anchor = if over {
            stop.unwrap_or(elapsed)
        } else {
            elapsed
        };
        let cycle_num = if self.looping {
            ((anchor + eps) / cycle_len).floor().max(0.0) as u64
        } else {
            0
        };
        let t = (elapsed - cycle_num as f64 * cycle_len).max(0.0) as f32;
        let cycle = start + cycle_num * len;
        // Its stop, in the cycle's seconds and on its clock.
        let stop_t = stop.map(|s| (s - cycle_num as f64 * cycle_len) as f32);
        let stop_tick = stop.map(|s| start + Self::clock_tick(s, rate));
        let (seed, scale, tint, hue) = (at.seed, at.scale, at.tint, at.hue);
        let mut out = Vec::new();
        for (i, el) in self.elements.iter().enumerate() {
            if !self.plays(i, &at.values) {
                continue;
            }
            let m = placement(i);
            let amount = self.amount(i, &at.values);
            let long = self.stretch(i, &at.values);
            let rnd = random(seed, i);
            // Looping emitters and trails need pass-aware ids and lifetimes so
            // cycle wraps never wipe living particles or teleport trail ribbons.
            if self.looping {
                match &el.kind {
                    VfxKind::Emitter { seed: s, .. } => {
                        if el.at == 0.0
                            && el.life == 0.0
                            && el.velocity == Vec3::ZERO
                            && el.acceleration == Vec3::ZERO
                        {
                            // Stationary continuous looping emitter: never reset start_tick across wraps.
                            if stop_tick.is_some_and(|st| st <= start) {
                                continue;
                            }
                            out.push(VfxDraw {
                                element: i,
                                id: element_id(at.id, i),
                                kind: VfxDrawKind::Emitter {
                                    transform: m * el.local(),
                                    start_tick: start,
                                    stop_tick,
                                    seed: emitter_seed(seed, *s, i, 0),
                                    emission: amount.min(1.0),
                                    brightness: self.brightness(i, seed, elapsed, rate),
                                },
                            });
                            continue;
                        }
                        // Timed or delayed looping emitter: emit draining previous pass
                        // alongside current pass with distinct pass-tagged ids.
                        let first_pass = cycle_num.saturating_sub(1);
                        for pass in first_pass..=cycle_num {
                            let pass_t = (elapsed - pass as f64 * cycle_len) as f32;
                            let pass_te = pass_t - el.at;
                            if pass_te < 0.0 {
                                continue;
                            }
                            let begin = start + pass * len + ticks(el.at, rate);
                            let own = if el.life > 0.0 {
                                Some(begin + ticks(el.life, rate).max(1))
                            } else if pass < cycle_num {
                                Some(start + (pass + 1) * len)
                            } else {
                                None
                            };
                            let pass_stop = match (own, stop_tick) {
                                (Some(a), Some(b)) => Some(a.min(b)),
                                (a, b) => a.or(b),
                            };
                            if pass_stop.is_some_and(|st| st <= begin) {
                                continue;
                            }
                            let motion_t = match pass_stop {
                                Some(st) => pass_te.min((st - begin) as f32 / rate),
                                None => pass_te,
                            };
                            let pass_seed = emitter_seed(seed, *s, i, pass);
                            out.push(VfxDraw {
                                element: i,
                                id: element_id_pass(at.id, i, pass),
                                kind: VfxDrawKind::Emitter {
                                    transform: m * el.local_at(motion_t),
                                    start_tick: begin,
                                    stop_tick: pass_stop,
                                    seed: pass_seed,
                                    emission: amount.min(1.0),
                                    brightness: self.brightness(i, seed, elapsed, rate),
                                },
                            });
                        }
                        continue;
                    }
                    VfxKind::Trail {
                        width,
                        lifetime,
                        color,
                        tail_color,
                        look,
                        orbit,
                        rise,
                        ..
                    } => {
                        let first_pass = cycle_num.saturating_sub(1);
                        for pass in first_pass..=cycle_num {
                            let pass_t = (elapsed - pass as f64 * cycle_len) as f32;
                            let pass_te = pass_t - el.at;
                            if pass_te < 0.0 {
                                continue;
                            }
                            let pass_stop_t = stop.map(|s| (s - pass as f64 * cycle_len) as f32);
                            if pass_stop_t.is_some_and(|s| s <= el.at) {
                                continue;
                            }
                            let pass_life = if el.life > 0.0 {
                                el.life
                            } else {
                                (cycle_len as f32 - el.at).max(1e-4)
                            };
                            let tc = trail_head(pass_te, pass_life, el.at, pass_stop_t);
                            if pass_te > tc + lifetime {
                                continue;
                            }
                            let trail_local = m * el.local_at(tc);
                            let a = orbit[1] * tc * std::f32::consts::TAU;
                            let (sa, ca) = og_core::math::sin_cos(a);
                            let p = Vec3::new(orbit[0] * ca, rise * tc, orbit[0] * sa);
                            out.push(VfxDraw {
                                element: i,
                                id: element_id_pass(at.id, i, pass),
                                kind: VfxDrawKind::Trail {
                                    position: trail_local.transform_point3(p),
                                    sampling: pass_te <= tc,
                                    lifetime: *lifetime,
                                    min_distance: 0.02 * scale,
                                    width: [width[0] * scale * amount, width[1] * scale * amount],
                                    color: shaded(*color, tint, hue),
                                    tail_color: tail_color.map(|c| shaded(c, tint, hue)),
                                    look: *look,
                                },
                            });
                        }
                        continue;
                    }
                    _ => {}
                }
            }
            let te = t - el.at;
            if te < 0.0 {
                continue;
            }
            if over && !matches!(el.kind, VfxKind::Emitter { .. } | VfxKind::Trail { .. }) {
                continue;
            }
            let local = m * el.local_at(te);
            let life = el.life.max(1e-4);
            let x = (te / life).clamp(0.0, 1.0);
            let alive = within(te, el.life);
            let kind = match &el.kind {
                VfxKind::Emitter { seed: s, .. } => {
                    let begin = cycle + ticks(el.at, rate);
                    let own = (el.life > 0.0).then(|| begin + ticks(el.life, rate).max(1));
                    let stop_tick = match (own, stop_tick) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    };
                    // Stopped before it began: nothing of it lives.
                    if stop_tick.is_some_and(|s| s <= begin) {
                        continue;
                    }
                    VfxDrawKind::Emitter {
                        transform: local,
                        start_tick: begin,
                        stop_tick,
                        // The element's index draws its own stream: emitters
                        // alike but for colour would otherwise throw their
                        // particles to the same places.
                        seed: emitter_seed(seed, *s, i, 0),
                        emission: amount.min(1.0),
                        brightness: self.brightness(i, seed, elapsed, rate),
                    }
                }
                VfxKind::Mesh {
                    size: of,
                    scale: size,
                    spin,
                    color,
                    look,
                    facing,
                    ..
                } if alive => {
                    let k = size.eval(x, rnd) * amount;
                    let s = Mat4::from_scale(*of * Vec3::new(k, k * long, k));
                    // Facing the camera: where it is and how large, its
                    // spin in the camera's frame (the renderer's), no
                    // rotation of its own.
                    let placed = if *facing == VfxFacing::Camera {
                        let at = local.w_axis.truncate();
                        let s = (local.x_axis.truncate().length()
                            + local.y_axis.truncate().length()
                            + local.z_axis.truncate().length())
                            / 3.0;
                        Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(s))
                    } else {
                        local * facing.turn()
                    };
                    VfxDrawKind::Mesh {
                        transform: placed * Mat4::from_quat(euler(*spin * te)) * s,
                        life: x,
                        seed: u64::from(seed) ^ i as u64,
                        color: tinted(*color, tint),
                        look: *look,
                        facing: facing.drawn(),
                    }
                }
                VfxKind::Glow { size, color } if alive => VfxDrawKind::Mesh {
                    transform: local * {
                        let k = size.eval(x, rnd) * amount;
                        Mat4::from_scale(Vec3::new(k, k * long, k))
                    },
                    life: x,
                    seed: u64::from(seed) ^ i as u64,
                    color: tinted(*color, tint),
                    look: FxLook::EMISSIVE,
                    facing: EffectFacing::Fixed,
                },
                VfxKind::Trail {
                    width,
                    lifetime,
                    color,
                    tail_color,
                    look,
                    orbit,
                    rise,
                    ..
                } if te <= trail_head(te, el.life, el.at, stop_t) + lifetime
                    && stop_t.is_none_or(|s| s > el.at) =>
                {
                    let tc = trail_head(te, el.life, el.at, stop_t);
                    let trail_local = m * el.local_at(tc);
                    let a = orbit[1] * tc * std::f32::consts::TAU;
                    let (sa, ca) = og_core::math::sin_cos(a);
                    let p = Vec3::new(orbit[0] * ca, rise * tc, orbit[0] * sa);
                    VfxDrawKind::Trail {
                        position: trail_local.transform_point3(p),
                        sampling: te <= tc,
                        lifetime: *lifetime,
                        min_distance: 0.02 * scale,
                        width: [width[0] * scale * amount, width[1] * scale * amount],
                        color: shaded(*color, tint, hue),
                        tail_color: tail_color.map(|c| shaded(c, tint, hue)),
                        look: *look,
                    }
                }
                VfxKind::Beam {
                    to,
                    width,
                    color,
                    look,
                    path,
                    ..
                } if alive => VfxDrawKind::Beam {
                    start: local.transform_point3(Vec3::ZERO),
                    end: local.transform_point3(*to * long),
                    width: width * scale * amount,
                    color: shaded(*color, tint, hue),
                    look: *look,
                    path: og_render_data::BeamPath {
                        jitter: path.jitter * scale,
                        ..*path
                    },
                    seed: u64::from(seed) ^ i as u64,
                },
                VfxKind::Light {
                    color,
                    intensity,
                    distance,
                    exposure_weight,
                    cast_shadow,
                } if alive => VfxDrawKind::Light {
                    cast_shadows: *cast_shadow,
                    position: local.transform_point3(Vec3::ZERO),
                    color: hue_rotated(Vec3::from_array(*color) * tint, hue),
                    intensity: intensity.eval(x, rnd).max(0.0) * amount,
                    range: distance * scale,
                    exposure_weight: *exposure_weight,
                },
                VfxKind::Decal {
                    uv,
                    size,
                    fade,
                    color,
                    emissive,
                    exposure_weight,
                    normal_scale,
                    roughness,
                    metallic,
                    wet,
                    angle_fade,
                    turn,
                    ..
                } if alive => {
                    let a = if *fade > 0.0 {
                        ((el.life - te) / fade).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let c = shaded(*color, tint, hue);
                    // Its unit box projects along its -z: turned down the
                    // element's -y, y the depth.
                    let turned = (turn[0] + (turn[1] - turn[0]) * rnd).to_radians();
                    VfxDrawKind::Decal {
                        transform: local
                            * Mat4::from_quat(og_core::math::quat_from_axis_angle(
                                Vec3::X,
                                -std::f32::consts::FRAC_PI_2,
                            ))
                            * Mat4::from_quat(og_core::math::quat_from_axis_angle(Vec3::Z, turned))
                            * Mat4::from_scale(Vec3::new(size.x * amount, size.z * amount, size.y)),
                        uv: *uv,
                        color: [c[0], c[1], c[2], c[3] * a],
                        emissive: hue_rotated(Vec3::from_array(*emissive) * tint, hue),
                        exposure_weight: *exposure_weight,
                        normal_scale: *normal_scale,
                        roughness: *roughness,
                        metallic: *metallic,
                        wet: *wet,
                        angle_fade: *angle_fade,
                    }
                }
                VfxKind::Solid { .. }
                | VfxKind::Debris(_)
                | VfxKind::Screen(_)
                | VfxKind::Body(_)
                | VfxKind::Flipbook { .. }
                    if alive =>
                {
                    match of_scene((i, el), te, x, rnd, amount, at, local) {
                        Some(kind) => kind,
                        None => continue,
                    }
                }
                _ => continue,
            };
            out.push(VfxDraw {
                element: i,
                id: element_id(at.id, i),
                kind,
            });
        }
        out
    }

    /// Evaluates draws for a `sustain: Some([s0, s1])` timeline: intro `[0, s0)`,
    /// looping sustain `[s0, s1)` until stopped, then outro `[s1, duration]` from
    /// release (or immediate stop if released before `s0`).
    #[allow(clippy::too_many_arguments)]
    fn draws_at_sustain(
        &self,
        at: &VfxInstance,
        elapsed: f64,
        start: u64,
        rate: f32,
        stopped: Option<f64>,
        (s0_t, s1_t): (u64, u64),
        mut placement: impl FnMut(usize) -> Mat4,
    ) -> Vec<VfxDraw> {
        let [s0, s1] = self.sustain.unwrap();
        let p_t = s1_t - s0_t;
        let s0_sec = s0_t as f64 / f64::from(rate);
        let s1_sec = s1_t as f64 / f64::from(rate);
        let p_sec = p_t as f64 / f64::from(rate);
        let eps = 1e-4 / f64::from(rate);
        let early_stop = stopped.is_some_and(|s| self.early_release(s, rate));
        let final_stop = self.stops_at(stopped, rate);
        let final_stop_tick = final_stop.map(|s| start + Self::clock_tick(s, rate));
        let release_tick = stopped.map(|s| start + Self::clock_tick(s, rate));
        let in_outro = !early_stop && stopped.is_some_and(|s| elapsed + eps >= s);
        let past_final = final_stop.is_some_and(|s| elapsed > s + eps);
        let (seed, scale, tint, hue) = (at.seed, at.scale, at.tint, at.hue);
        let mut out = Vec::new();

        for (i, el) in self.elements.iter().enumerate() {
            if !self.plays(i, &at.values) {
                continue;
            }
            let m = placement(i);
            let at = &VfxInstance {
                transform: m,
                ..*at
            };
            let amount = self.amount(i, &at.values);
            let long = self.stretch(i, &at.values);
            let rnd = random(seed, i);
            let el_end = if el.life > 0.0 {
                el.at + el.life
            } else {
                self.duration
            };

            // 1. Stationary continuous emitter spanning the sustain window: keep constant start_tick across wraps.
            if let VfxKind::Emitter { seed: s, .. } = &el.kind
                && el.at <= s0 + 1e-4
                && (el.life == 0.0 || el_end >= s1 - 1e-4)
                && el.velocity == Vec3::ZERO
                && el.acceleration == Vec3::ZERO
            {
                let te = elapsed as f32 - el.at;
                if te < 0.0 {
                    continue;
                }
                let begin = start + ticks(el.at, rate);
                let elem_stop = if early_stop {
                    release_tick
                } else if el.life == 0.0 || el_end > s1 + 1e-4 {
                    stopped.map(|rel| {
                        let extra = if el.life == 0.0 {
                            (self.cycle_seconds(rate) - s1_sec).max(0.0)
                        } else {
                            (f64::from(el_end) - s1_sec).max(0.0)
                        };
                        let end = start + Self::clock_tick(rel + extra, rate);
                        final_stop_tick.map_or(end, |f| end.min(f))
                    })
                } else {
                    release_tick
                };
                if elem_stop.is_some_and(|st| st <= begin) {
                    continue;
                }
                out.push(VfxDraw {
                    element: i,
                    id: element_id(at.id, i),
                    kind: VfxDrawKind::Emitter {
                        transform: m * el.local(),
                        start_tick: begin,
                        stop_tick: elem_stop,
                        seed: emitter_seed(seed, *s, i, 0),
                        emission: amount.min(1.0),
                        brightness: self.brightness(i, seed, elapsed, rate),
                    },
                });
                continue;
            }

            // 2. Outro-only elements (at >= s1): play only after release >= s0.
            if el.at >= s1 - 1e-4 {
                if !in_outro {
                    continue;
                }
                let rel = stopped.unwrap();
                let outro_t = (s1_sec + (elapsed - rel)) as f32;
                let te = outro_t - el.at;
                if te < 0.0 {
                    continue;
                }
                let rel_tick = release_tick.unwrap();
                let begin = rel_tick + ticks((el.at - s1).max(0.0), rate);
                let stop_t = final_stop.map(|fs| (s1_sec + (fs - rel)) as f32);
                if let Some(kind) = self.eval_single_element(
                    i,
                    el,
                    te,
                    begin,
                    final_stop_tick,
                    stop_t,
                    past_final,
                    at,
                    amount,
                    long,
                    rnd,
                    elapsed,
                    rate,
                ) {
                    out.push(VfxDraw {
                        element: i,
                        id: element_id(at.id, i),
                        kind,
                    });
                }
                continue;
            }

            // 3. Intro-only elements (end <= s0) OR early-stopped playback: single non-looping timeline.
            if early_stop || (el.life > 0.0 && el_end <= s0 + 1e-4) {
                let te = elapsed as f32 - el.at;
                if te < 0.0 {
                    continue;
                }
                let begin = start + ticks(el.at, rate);
                let elem_stop_t = early_stop.then(|| stopped.unwrap() as f32);
                let elem_stop_tick = early_stop.then(|| release_tick.unwrap());
                let over = early_stop && elapsed > stopped.unwrap() + eps;
                if let Some(kind) = self.eval_single_element(
                    i,
                    el,
                    te,
                    begin,
                    elem_stop_tick,
                    elem_stop_t,
                    over,
                    at,
                    amount,
                    long,
                    rnd,
                    elapsed,
                    rate,
                ) {
                    out.push(VfxDraw {
                        element: i,
                        id: element_id(at.id, i),
                        kind,
                    });
                }
                continue;
            }

            // 4. Sustain-window elements (start < s1 and active during [s0, s1)).
            let anchor = stopped.map_or(elapsed, |s| elapsed.min(s));
            let pass_num = if anchor + eps < s0_sec {
                0
            } else {
                ((anchor - s0_sec + eps) / p_sec).floor().max(0.0) as u64
            };
            let once = el.life > 0.0 && Self::plays_once(el, el_end, [s0, s1]);
            match &el.kind {
                VfxKind::Emitter { seed: s, .. } => {
                    let first_pass = pass_num.saturating_sub(1);
                    for pass in (first_pass..=pass_num).filter(|p| !once || *p == 0) {
                        let pass_start_sec = pass as f64 * p_sec;
                        let pass_t = (elapsed - pass_start_sec) as f32;
                        let pass_te = pass_t - el.at;
                        if pass_te < 0.0 {
                            continue;
                        }
                        let begin = start + ticks((pass_start_sec as f32 + el.at).max(0.0), rate);
                        let own = if el.life > 0.0 {
                            Some(begin + ticks(el.life, rate).max(1))
                        } else if pass < pass_num {
                            Some(start + s0_t + (pass + 1) * p_t)
                        } else {
                            None
                        };
                        let pass_stop = match (own, release_tick) {
                            (Some(a), Some(b)) => Some(a.min(b)),
                            (a, b) => a.or(b),
                        };
                        if pass_stop.is_some_and(|st| st <= begin) {
                            continue;
                        }
                        let motion_t = match pass_stop {
                            Some(st) => pass_te.min((st - begin) as f32 / rate),
                            None => pass_te,
                        };
                        let pass_seed = emitter_seed(seed, *s, i, pass);
                        out.push(VfxDraw {
                            element: i,
                            id: element_id_pass(at.id, i, pass),
                            kind: VfxDrawKind::Emitter {
                                transform: m * el.local_at(motion_t),
                                start_tick: begin,
                                stop_tick: pass_stop,
                                seed: pass_seed,
                                emission: amount.min(1.0),
                                brightness: self.brightness(i, seed, elapsed, rate),
                            },
                        });
                    }
                }
                VfxKind::Trail {
                    width,
                    lifetime,
                    color,
                    tail_color,
                    look,
                    orbit,
                    rise,
                    ..
                } => {
                    let first_pass = pass_num.saturating_sub(1);
                    for pass in (first_pass..=pass_num).filter(|p| !once || *p == 0) {
                        let pass_start_sec = pass as f64 * p_sec;
                        let pass_t = (elapsed - pass_start_sec) as f32;
                        let pass_te = pass_t - el.at;
                        if pass_te < 0.0 {
                            continue;
                        }
                        let pass_stop_t = stopped.map(|s| (s - pass_start_sec) as f32);
                        if pass_stop_t.is_some_and(|s| s <= el.at) {
                            continue;
                        }
                        let pass_life = if el.life > 0.0 {
                            el.life
                        } else {
                            (s1_sec as f32 - el.at).max(1e-4)
                        };
                        let tc = trail_head(pass_te, pass_life, el.at, pass_stop_t);
                        if pass_te > tc + lifetime {
                            continue;
                        }
                        let trail_local = m * el.local_at(tc);
                        let a = orbit[1] * tc * std::f32::consts::TAU;
                        let (sa, ca) = og_core::math::sin_cos(a);
                        let p = Vec3::new(orbit[0] * ca, rise * tc, orbit[0] * sa);
                        out.push(VfxDraw {
                            element: i,
                            id: element_id_pass(at.id, i, pass),
                            kind: VfxDrawKind::Trail {
                                position: trail_local.transform_point3(p),
                                sampling: pass_te <= tc,
                                lifetime: *lifetime,
                                min_distance: 0.02 * scale,
                                width: [width[0] * scale * amount, width[1] * scale * amount],
                                color: shaded(*color, tint, hue),
                                tail_color: tail_color.map(|c| shaded(c, tint, hue)),
                                look: *look,
                            },
                        });
                    }
                }
                _ => {
                    // Non-stateful elements (mesh, glow, beam, light, decal) in sustain.
                    if once && pass_num > 0 {
                        continue;
                    }
                    let local_t = if in_outro {
                        if el_end <= s1 + 1e-4 || past_final {
                            continue;
                        }
                        (s1_sec + (elapsed - stopped.unwrap())) as f32
                    } else if elapsed + eps < s0_sec {
                        elapsed as f32
                    } else {
                        (s0_sec + (elapsed - s0_sec) - pass_num as f64 * p_sec) as f32
                    };
                    let te = local_t - el.at;
                    if te < 0.0 {
                        continue;
                    }
                    if let Some(kind) = self.eval_single_element(
                        i,
                        el,
                        te,
                        start,
                        final_stop_tick,
                        None,
                        false,
                        at,
                        amount,
                        long,
                        rnd,
                        elapsed,
                        rate,
                    ) {
                        out.push(VfxDraw {
                            element: i,
                            id: element_id(at.id, i),
                            kind,
                        });
                    }
                }
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_single_element(
        &self,
        i: usize,
        el: &VfxElement,
        te: f32,
        begin: u64,
        stop_tick: Option<u64>,
        stop_t: Option<f32>,
        over: bool,
        at: &VfxInstance,
        amount: f32,
        long: f32,
        rnd: f32,
        elapsed: f64,
        rate: f32,
    ) -> Option<VfxDrawKind> {
        if over && !matches!(el.kind, VfxKind::Emitter { .. } | VfxKind::Trail { .. }) {
            return None;
        }
        let (seed, scale, tint, hue, m) = (at.seed, at.scale, at.tint, at.hue, at.transform);
        let local = m * el.local_at(te);
        let life = el.life.max(1e-4);
        let x = (te / life).clamp(0.0, 1.0);
        let alive = within(te, el.life);
        Some(match &el.kind {
            VfxKind::Emitter { seed: s, .. } => {
                let own = (el.life > 0.0).then(|| begin + ticks(el.life, rate).max(1));
                let stop_tick = match (own, stop_tick) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                if stop_tick.is_some_and(|st| st <= begin) {
                    return None;
                }
                let motion_t = match stop_tick {
                    Some(st) => te.min((st - begin) as f32 / rate),
                    None => te,
                };
                VfxDrawKind::Emitter {
                    transform: m * el.local_at(motion_t),
                    start_tick: begin,
                    stop_tick,
                    seed: emitter_seed(seed, *s, i, 0),
                    emission: amount.min(1.0),
                    brightness: self.brightness(i, seed, elapsed, rate),
                }
            }
            VfxKind::Mesh {
                size: of,
                scale: size,
                spin,
                color,
                look,
                facing,
                ..
            } if alive => {
                let k = size.eval(x, rnd) * amount;
                let s = Mat4::from_scale(*of * Vec3::new(k, k * long, k));
                let placed = if *facing == VfxFacing::Camera {
                    let pos = local.w_axis.truncate();
                    let avg = (local.x_axis.truncate().length()
                        + local.y_axis.truncate().length()
                        + local.z_axis.truncate().length())
                        / 3.0;
                    Mat4::from_translation(pos) * Mat4::from_scale(Vec3::splat(avg))
                } else {
                    local * facing.turn()
                };
                VfxDrawKind::Mesh {
                    transform: placed * Mat4::from_quat(euler(*spin * te)) * s,
                    life: x,
                    seed: u64::from(seed) ^ i as u64,
                    color: tinted(*color, tint),
                    look: *look,
                    facing: facing.drawn(),
                }
            }
            VfxKind::Glow { size, color } if alive => VfxDrawKind::Mesh {
                transform: local * {
                    let k = size.eval(x, rnd) * amount;
                    Mat4::from_scale(Vec3::new(k, k * long, k))
                },
                life: x,
                seed: u64::from(seed) ^ i as u64,
                color: tinted(*color, tint),
                look: FxLook::EMISSIVE,
                facing: EffectFacing::Fixed,
            },
            VfxKind::Trail {
                width,
                lifetime,
                color,
                tail_color,
                look,
                orbit,
                rise,
                ..
            } if te <= trail_head(te, el.life, el.at, stop_t) + lifetime
                && stop_t.is_none_or(|s| s > el.at) =>
            {
                let tc = trail_head(te, el.life, el.at, stop_t);
                let trail_local = m * el.local_at(tc);
                let a = orbit[1] * tc * std::f32::consts::TAU;
                let (sa, ca) = og_core::math::sin_cos(a);
                let p = Vec3::new(orbit[0] * ca, rise * tc, orbit[0] * sa);
                VfxDrawKind::Trail {
                    position: trail_local.transform_point3(p),
                    sampling: te <= tc,
                    lifetime: *lifetime,
                    min_distance: 0.02 * scale,
                    width: [width[0] * scale * amount, width[1] * scale * amount],
                    color: shaded(*color, tint, hue),
                    tail_color: tail_color.map(|c| shaded(c, tint, hue)),
                    look: *look,
                }
            }
            VfxKind::Beam {
                to,
                width,
                color,
                look,
                path,
                ..
            } if alive => VfxDrawKind::Beam {
                start: local.transform_point3(Vec3::ZERO),
                end: local.transform_point3(*to * long),
                width: width * scale * amount,
                color: shaded(*color, tint, hue),
                look: *look,
                path: og_render_data::BeamPath {
                    jitter: path.jitter * scale,
                    ..*path
                },
                seed: u64::from(seed) ^ i as u64,
            },
            VfxKind::Light {
                color,
                intensity,
                distance,
                exposure_weight,
                cast_shadow,
            } if alive => VfxDrawKind::Light {
                cast_shadows: *cast_shadow,
                position: local.transform_point3(Vec3::ZERO),
                color: hue_rotated(Vec3::from_array(*color) * tint, hue),
                intensity: intensity.eval(x, rnd).max(0.0) * amount,
                range: distance * scale,
                exposure_weight: *exposure_weight,
            },
            VfxKind::Decal {
                uv,
                size,
                fade,
                color,
                emissive,
                exposure_weight,
                normal_scale,
                roughness,
                metallic,
                wet,
                angle_fade,
                turn,
                ..
            } if alive => {
                let a = if *fade > 0.0 {
                    ((el.life - te) / fade).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let c = shaded(*color, tint, hue);
                let turned = (turn[0] + (turn[1] - turn[0]) * rnd).to_radians();
                VfxDrawKind::Decal {
                    transform: local
                        * Mat4::from_quat(og_core::math::quat_from_axis_angle(
                            Vec3::X,
                            -std::f32::consts::FRAC_PI_2,
                        ))
                        * Mat4::from_quat(og_core::math::quat_from_axis_angle(Vec3::Z, turned))
                        * Mat4::from_scale(Vec3::new(size.x * amount, size.z * amount, size.y)),
                    uv: *uv,
                    color: [c[0], c[1], c[2], c[3] * a],
                    emissive: hue_rotated(Vec3::from_array(*emissive) * tint, hue),
                    exposure_weight: *exposure_weight,
                    normal_scale: *normal_scale,
                    roughness: *roughness,
                    metallic: *metallic,
                    wet: *wet,
                    angle_fade: *angle_fade,
                }
            }
            VfxKind::Solid { .. }
            | VfxKind::Debris(_)
            | VfxKind::Screen(_)
            | VfxKind::Body(_)
            | VfxKind::Flipbook { .. }
                if alive =>
            {
                return of_scene((i, el), te, x, rnd, amount, at, local);
            }
            _ => return None,
        })
    }
}

/// The draw, `te` seconds (`x` of its life) in, of an element that is an object
/// of the scene, or changes one or the picture.
fn of_scene(
    (i, el): (usize, &VfxElement),
    te: f32,
    x: f32,
    rnd: f32,
    amount: f32,
    at: &VfxInstance,
    local: Mat4,
) -> Option<VfxDrawKind> {
    match &el.kind {
        VfxKind::Solid {
            size,
            scale,
            spin,
            fade,
            ..
        } => {
            let k = scale.eval(x, rnd) * amount;
            // Nothing to light, and no normals, at no size.
            (k > 0.0).then(|| VfxDrawKind::Solid {
                transform: local * Mat4::from_quat(euler(*spin * te)) * Mat4::from_scale(*size * k),
                reveal: if *fade > 0.0 {
                    ((el.life - te) / fade).clamp(0.0, 1.0)
                } else {
                    1.0
                },
            })
        }
        VfxKind::Debris(d) => Some(VfxDrawKind::Debris {
            transform: local,
            scale: at.scale,
            seed: og_core::hash::splitmix64(u64::from(at.seed) ^ ((i as u64) << 32)),
            count: (d.count as f32 * amount.clamp(0.0, 1.0)).round() as u32,
            elapsed: te,
            reveal: if d.fade > 0.0 {
                ((el.life - te) / d.fade).clamp(0.0, 1.0)
            } else {
                1.0
            },
        }),
        VfxKind::Body(b) => {
            let line = b.outline.as_ref();
            let holes = b.dissolve.as_ref();
            let of = |c: [f32; 4]| shaded(c, at.tint, at.hue);
            let color = tinted(b.color, at.tint);
            Some(VfxDrawKind::Body {
                life: x,
                seed: u64::from(at.seed) ^ i as u64,
                color: [color[0], color[1], color[2], color[3] * amount],
                look: b.look,
                lift: b.lift.eval(x, rnd) * at.scale,
                whole: b.whole,
                outline: line.map_or((0.0, [1.0; 4]), |l| {
                    ((l.width.eval(x, rnd) * amount).max(0.0), of(l.color))
                }),
                hidden: holes.map_or(0.0, |d| (d.amount.eval(x, rnd) * amount).clamp(0.0, 1.0)),
                grain: holes.map_or(0.0, |d| d.grain),
                edge: holes.map_or((0.0, [1.0; 4]), |d| (d.edge_width, of(d.edge))),
            })
        }
        VfxKind::Flipbook { color, .. } => {
            let color = shaded(*color, at.tint, at.hue);
            Some(VfxDrawKind::Flipbook {
                seconds: te,
                color: [color[0], color[1], color[2], color[3] * amount.min(1.0)],
            })
        }
        VfxKind::Screen(s) => {
            let v = |v: &og_render_data::EffectValue| v.eval(x, rnd) * amount;
            Some(VfxDrawKind::Screen {
                position: local.w_axis.truncate(),
                flash: v(&s.flash),
                color: hue_rotated(Vec3::from_array(s.color) * at.tint, at.hue),
                blur: v(&s.blur),
                aberration: v(&s.aberration),
                lens: v(&s.lens),
                brightness: v(&s.brightness),
                contrast: v(&s.contrast),
                saturation: v(&s.saturation),
                invert: v(&s.invert),
                vignette: v(&s.vignette),
                reach: s.reach * at.scale,
            })
        }
        _ => None,
    }
}

/// Whether an element `te` seconds in is in its life. At its end it is not: what starts there
/// shows from that tick, and both would show twice as bright.
fn within(te: f32, life: f32) -> bool {
    te < life - 1e-4
}

/// How far into its life a trail's head has gone at `te` seconds into it:
/// to its life's end, or held where the effect stopped (`stop`, in the
/// cycle's seconds).
fn trail_head(te: f32, life: f32, at: f32, stop: Option<f32>) -> f32 {
    let head = te.min(life);
    stop.map_or(head, |s| head.min(s - at))
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_render_data::EffectValue;

    fn inst() -> VfxInstance {
        VfxInstance {
            id: 42,
            seed: 7,
            transform: Mat4::IDENTITY,
            scale: 1.0,
            tint: Vec3::ONE,
            hue: 0.0,
            values: VfxValues::default(),
        }
    }

    fn base_element(kind: VfxKind) -> VfxElement {
        VfxElement {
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
            kind,
        }
    }

    #[test]
    fn fast_forward_preserves_every_cue_in_playback_order() {
        let params = VfxValues::default();
        for sustain in [None, Some([0.0, 0.05])] {
            let fx = Vfx {
                duration: if sustain.is_some() { 0.1 } else { 0.05 },
                looping: sustain.is_none(),
                sustain,
                events: vec![
                    VfxEventKey {
                        time: 0.0,
                        name: "A".into(),
                    },
                    VfxEventKey {
                        time: 2.0 / 60.0,
                        name: "B".into(),
                    },
                ],
                params: Vec::new(),
                elements: vec![base_element(VfxKind::Sound {
                    id: "sfx/pulse".into(),
                    volume: 1.0,
                    pitch: [0.9, 1.1],
                })],
            };
            let fast = fx.cues_timed(7, &params, 0.0, 7.0 / 60.0, 60.0);
            let stepped: Vec<_> = (0..7)
                .flat_map(|k| {
                    fx.cues_timed(
                        7,
                        &params,
                        f64::from(k) / 60.0,
                        f64::from(k + 1) / 60.0,
                        60.0,
                    )
                })
                .collect();
            assert_eq!(fast, stepped);
            let names: Vec<_> = fast
                .iter()
                .filter_map(|cue| match cue {
                    VfxCue::Event(ev) => Some(ev.name.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(names, ["A", "B", "A", "B", "A"]);
        }
    }

    #[test]
    fn looping_continuous_emitter_keeps_constant_start_tick() {
        // A light of the same keys, whose brightness the emitter keeps to.
        let keys = og_render_data::Curve::new(&[(0.0, 1.0), (1.0, 3.0)]);
        let mut light = base_element(VfxKind::Light {
            color: [1.0; 3],
            intensity: EffectValue::Curve(keys.clone()),
            distance: 5.0,
            exposure_weight: 0.0,
            cast_shadow: false,
        });
        light.life = 1.0;
        let vfx = Vfx {
            duration: 1.0,
            looping: true,
            sustain: None,
            events: Vec::new(),
            params: Vec::new(),
            elements: vec![
                base_element(VfxKind::Emitter {
                    id: "fx/sparks".into(),
                    seed: 1,
                    brightness: EffectValue::Curve(keys),
                }),
                light,
            ],
        };
        let d0 = vfx.draws_at(&inst(), 0.5, 100, 60.0, None);
        let d1 = vfx.draws_at(&inst(), 1.25, 100, 60.0, None);
        assert_eq!(d0.len(), 2);
        assert_eq!(d1.len(), 2);
        assert_eq!(d0[0].id, d1[0].id);
        let (
            VfxDrawKind::Emitter { start_tick: s0, .. },
            VfxDrawKind::Emitter { start_tick: s1, .. },
        ) = (d0[0].kind, d1[0].kind)
        else {
            panic!("expected emitter draws");
        };
        assert_eq!(s0, 100);
        assert_eq!(
            s1, 100,
            "continuous looping emitter must not reset start_tick on wrap"
        );
        for (d, now) in [(d0, 2.0), (d1, 1.5)] {
            let (VfxDrawKind::Emitter { brightness, .. }, VfxDrawKind::Light { intensity, .. }) =
                (d[0].kind, d[1].kind)
            else {
                panic!("expected an emitter and a light");
            };
            assert!((brightness - now).abs() < 1e-5, "{brightness} at {now}");
            assert!((intensity - now).abs() < 1e-5, "{intensity} at {now}");
        }
    }

    #[test]
    fn looping_timed_emitter_keeps_previous_pass_alive_across_wrap() {
        let mut el = base_element(VfxKind::Emitter {
            id: "fx/burst".into(),
            seed: 3,
            brightness: EffectValue::Constant(1.0),
        });
        el.at = 0.2;
        el.life = 0.5;
        let vfx = Vfx {
            duration: 1.0,
            looping: true,
            sustain: None,
            events: Vec::new(),
            params: Vec::new(),
            elements: vec![el],
        };
        // Right after wrap (t=0.1 < at=0.2), previous pass (pass 0) must still be emitted so its particles live out.
        let d_gap = vfx.draws_at(&inst(), 1.1, 100, 60.0, None);
        assert_eq!(
            d_gap.len(),
            1,
            "previous pass must not be evicted before particles die"
        );
        assert_eq!(d_gap[0].id, element_id(42, 0));

        // Once new pass starts (t=0.25), both draining pass 0 and active pass 1 exist with distinct ids.
        let d_both = vfx.draws_at(&inst(), 1.25, 100, 60.0, None);
        assert_eq!(
            d_both.len(),
            2,
            "draining pass 0 and new pass 1 should coexist"
        );
        assert_ne!(d_both[0].id, d_both[1].id);
    }

    #[test]
    fn looping_trail_uses_distinct_ids_across_wrap() {
        let mut el = base_element(VfxKind::Trail {
            effect: None,
            width: [0.2, 0.0],
            lifetime: 0.5,
            color: [1.0; 4],
            tail_color: None,
            look: FxLook::EMISSIVE,
            orbit: [1.0, 1.0],
            rise: 0.0,
            ground: 0.0,
        });
        el.life = 0.8;
        let vfx = Vfx {
            duration: 1.0,
            looping: true,
            sustain: None,
            events: Vec::new(),
            params: Vec::new(),
            elements: vec![el],
        };
        let d0 = vfx.draws_at(&inst(), 0.5, 100, 60.0, None);
        let d1 = vfx.draws_at(&inst(), 1.1, 100, 60.0, None);
        assert_eq!(d0.len(), 1);
        assert_eq!(
            d1.len(),
            2,
            "previous trail fades out while new cycle starts a fresh trail"
        );
        assert_ne!(d1[0].id, d1[1].id);
    }

    #[test]
    fn stopped_trail_with_velocity_does_not_drift() {
        let mut el = base_element(VfxKind::Trail {
            effect: None,
            width: [0.2, 0.0],
            lifetime: 0.5,
            color: [1.0; 4],
            tail_color: None,
            look: FxLook::EMISSIVE,
            orbit: [0.0, 0.0],
            rise: 0.0,
            ground: 0.0,
        });
        el.life = 0.5;
        el.velocity = Vec3::new(10.0, 0.0, 0.0);
        el.acceleration = Vec3::new(0.0, -4.0, 0.0);
        let vfx = Vfx {
            duration: 1.0,
            looping: false,
            sustain: None,
            events: Vec::new(),
            params: Vec::new(),
            elements: vec![el],
        };
        let at_end = vfx.draws_at(&inst(), 0.5, 100, 60.0, None);
        let after_end = vfx.draws_at(&inst(), 0.8, 100, 60.0, None);
        let (
            VfxDrawKind::Trail {
                position: p0,
                sampling: true,
                ..
            },
            VfxDrawKind::Trail {
                position: p1,
                sampling: false,
                ..
            },
        ) = (at_end[0].kind, after_end[0].kind)
        else {
            panic!("expected trail draws");
        };
        assert!(
            (p0 - p1).length() < 1e-5,
            "stopped trail drifted from {p0} to {p1}"
        );
    }

    #[test]
    fn elements_that_meet_at_a_beat_are_never_drawn_together() {
        let glow = |at: f32, life: f32| {
            let mut el = base_element(VfxKind::Glow {
                size: og_render_data::EffectValue::Constant(1.0),
                color: [1.0; 4],
            });
            (el.at, el.life) = (at, life);
            el
        };
        let mut vfx = Vfx {
            duration: 1.5,
            looping: false,
            sustain: None,
            events: Vec::new(),
            params: Vec::new(),
            elements: vec![glow(0.0, 0.3), glow(0.3, 1.1 - 0.3), glow(1.1, 0.4)],
        };
        for sustain in [None, Some([0.3, 1.1])] {
            vfx.sustain = sustain;
            for tick in 1..90 {
                let t = f64::from(tick) / 60.0;
                let drawn = vfx.draws_at(&inst(), t, 100, 60.0, None);
                assert_eq!(drawn.len(), 1, "sustain {sustain:?}, tick {tick}");
            }
        }
    }

    #[test]
    fn sustain_plays_intro_loops_sustain_without_wipe_and_releases_into_outro() {
        let mut intro_glow = base_element(VfxKind::Glow {
            size: og_render_data::EffectValue::Constant(1.0),
            color: [1.0; 4],
        });
        intro_glow.at = 0.0;
        intro_glow.life = 0.5;

        let cont_emitter = base_element(VfxKind::Emitter {
            id: "fx/beam".into(),
            seed: 5,
            brightness: EffectValue::Constant(1.0),
        });

        let mut outro_glow = base_element(VfxKind::Glow {
            size: og_render_data::EffectValue::Constant(2.0),
            color: [0.2, 0.4, 1.0, 1.0],
        });
        outro_glow.at = 1.5;
        outro_glow.life = 0.5;

        let vfx = Vfx {
            duration: 2.0,
            looping: false,
            sustain: Some([0.5, 1.5]),
            events: vec![
                VfxEventKey {
                    time: 0.25,
                    name: "intro".into(),
                },
                VfxEventKey {
                    time: 1.0,
                    name: "pulse".into(),
                },
                VfxEventKey {
                    time: 1.75,
                    name: "outro".into(),
                },
            ],
            params: Vec::new(),
            elements: vec![intro_glow, cont_emitter, outro_glow],
        };
        vfx.validate().unwrap();
        assert_eq!(vfx.stops_at(None, 60.0), None);
        assert!((vfx.stops_at(Some(2.7), 60.0).unwrap() - 3.2).abs() < 1e-4);
        assert!((vfx.stops_at(Some(0.2), 60.0).unwrap() - 0.2).abs() < 1e-4);

        // Continuous emitter across 3 sustain wraps keeps constant start_tick = 100.
        for t in [0.25, 0.8, 1.8, 2.8] {
            let draws = vfx.draws_at(&inst(), t, 100, 60.0, None);
            let em = draws
                .iter()
                .find(|d| d.element == 1)
                .expect("emitter active");
            assert!(matches!(
                em.kind,
                VfxDrawKind::Emitter {
                    start_tick: 100,
                    stop_tick: None,
                    ..
                }
            ));
            assert!(
                !draws.iter().any(|d| d.element == 2),
                "outro must not draw while sustaining at t={t}"
            );
        }

        // Step tick-by-tick through intro (0..0.5), 2 sustain wraps (0.5..2.7), release at 2.7, outro (2.7..3.3).
        let mut fired = Vec::new();
        let params = VfxValues::default();
        for k in 0..200 {
            let prev = f64::from(k) / 60.0;
            let next = f64::from(k + 1) / 60.0;
            let stop = (next >= 2.7).then_some(2.7);
            for c in vfx.cues_timed_stopped(7, &params, prev, next, 60.0, stop) {
                if let VfxCue::Event(ev) = c {
                    fired.push(ev.name.as_str());
                }
            }
        }
        assert_eq!(fired, vec!["intro", "pulse", "pulse", "outro"]);

        // Release at 2.7: outro glow draws at t=2.95 (halfway through outro), gone after 3.25.
        let mid_outro = vfx.draws_at(&inst(), 2.95, 100, 60.0, Some(2.7));
        assert!(mid_outro.iter().any(|d| d.element == 2));
        let post_outro = vfx.draws_at(&inst(), 3.25, 100, 60.0, Some(2.7));
        assert!(!post_outro.iter().any(|d| d.element == 2));

        // Early stop at 0.2 (< s0=0.5): never enters outro, never fires sustain/outro events.
        let mut early = Vec::new();
        for k in 0..120 {
            let prev = f64::from(k) / 60.0;
            let next = f64::from(k + 1) / 60.0;
            let stop = (next >= 0.2).then_some(0.2);
            let to = stop.map_or(next, |s| next.min(s));
            if to > prev {
                for c in vfx.cues_timed_stopped(7, &params, prev, to, 60.0, stop) {
                    if let VfxCue::Event(ev) = c {
                        early.push(ev.name.as_str());
                    }
                }
            }
        }
        assert!(
            early.is_empty(),
            "early stop at 0.2 before intro event 0.25 should fire nothing, got {early:?}"
        );
        let after_early = vfx.draws_at(&inst(), 0.6, 100, 60.0, Some(0.2));
        assert!(
            !after_early.iter().any(|d| d.element == 2),
            "early stop must never draw outro"
        );
    }
}
