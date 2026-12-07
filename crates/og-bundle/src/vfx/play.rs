//! Playing a composed effect: what one instance draws at a point of its
//! time ([`Vfx::draws_at`]) and what it cues while its time advances
//! ([`Vfx::cues_timed`]: its events, shakes, sounds and flipbooks), from
//! the effect, the instance's seed and start tick, its time and where the
//! instance stands alone. Nothing here reads a world or a renderer, so a
//! replay, a restore or a seek gives the same answers; the runtime turns
//! the draws into the renderer's systems, meshes, trails, beams, lights
//! and decals with the handles it linked at load, and plays the cues.

use super::{MAX_PARAMS, Vfx, VfxEventKey, VfxKind};
use glam::{Mat4, Quat, Vec3};
use og_core::hash::splitmix64 as splitmix;
use og_render_data::FxLook;

/// An element's random value, 0 to 1, fixed per instance.
pub fn random(seed: u32, element: usize) -> f32 {
    og_core::hash::unit24_of64(splitmix(u64::from(seed) << 16 | element as u64))
}

/// The renderer id of an instance's element (a system, a trail, a mesh).
pub fn element_id(instance: u64, element: usize) -> u64 {
    splitmix(instance ^ ((element as u64 + 1) << 52)) & !(1 << 63)
}

fn ticks(seconds: f32, rate: f32) -> u64 {
    (f64::from(seconds) * f64::from(rate)).round().max(0.0) as u64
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
    /// Its params' values ([`Vfx::values`]).
    pub params: [f32; MAX_PARAMS],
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
        /// Turned to face the camera (`face camera`): `transform`'s
        /// rotation and scale are in the camera's frame
        /// (`og_render_data::EffectMesh::billboard`).
        billboard: bool,
    },
    /// A trail's head this tick and its style's numbers.
    Trail {
        position: Vec3,
        /// Seconds a point lasts.
        lifetime: f32,
        min_distance: f32,
        /// At its head, at its tail.
        width: [f32; 2],
        color: [f32; 4],
    },
    Beam {
        start: Vec3,
        end: Vec3,
        width: f32,
        color: [f32; 4],
        segments: u32,
        jitter: f32,
        seed: u64,
    },
    /// A point light.
    Light {
        position: Vec3,
        color: Vec3,
        intensity: f32,
        range: f32,
    },
    /// A decal box (it projects along its -z), with its element's image
    /// and normal map.
    Decal {
        transform: Mat4,
        /// `[u0, v0, u1, v1]` of its textures.
        uv: [f32; 4],
        color: [f32; 4],
        emissive: Vec3,
        normal_scale: f32,
        /// Negative: the surface's own.
        roughness: f32,
        metallic: f32,
        wet: bool,
        angle_fade: f32,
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
    /// A `sound` element starts, at the playback rate the seed picked, on
    /// `tick` of the instance's clock (counted from its start).
    Sound {
        element: usize,
        playback_rate: f32,
        tick: u64,
    },
    /// A `flipbook` element starts, on `tick` of the instance's clock.
    Flipbook {
        element: usize,
        tick: u64,
    },
}

impl Vfx {
    /// An instance's params' values: `given` by declaration order, each
    /// past `given`'s length its default (0 past the declared ones).
    pub fn values(&self, given: &[f32]) -> [f32; MAX_PARAMS] {
        std::array::from_fn(|i| match (given.get(i), self.params.get(i)) {
            (Some(v), Some(_)) if v.is_finite() => *v,
            (_, Some(p)) => p.default,
            _ => 0.0,
        })
    }

    /// Whether element `i` plays with these values (its `when` above 0).
    pub fn plays(&self, i: usize, values: &[f32; MAX_PARAMS]) -> bool {
        self.elements[i].when.is_none_or(|p| values[p] > 0.0)
    }

    /// What element `i`'s `stretch` multiplies its length by with these
    /// values (1 without one).
    pub fn stretch(&self, i: usize, values: &[f32; MAX_PARAMS]) -> f32 {
        self.elements[i].stretch.map_or(1.0, |p| values[p].max(0.0))
    }

    /// What element `i`'s `amount` multiplies it by with these values.
    pub fn amount(&self, i: usize, values: &[f32; MAX_PARAMS]) -> f32 {
        self.elements[i].amount.map_or(1.0, |p| values[p].max(0.0))
    }

    /// Its length in ticks, at least one.
    pub fn length_ticks(&self, rate: f32) -> u64 {
        ticks(self.duration, rate).max(1)
    }

    /// Its length in seconds as it plays at tick rate `rate`: whole ticks.
    pub fn cycle_seconds(&self, rate: f32) -> f64 {
        self.length_ticks(rate) as f64 / f64::from(rate)
    }

    /// When an instance stops, in its seconds: `stopped` (when it was
    /// told to stop), or a non-looping effect's end if that is sooner;
    /// None for a looping one playing on. From then it starts and cues
    /// nothing, its emitters stop emitting and its trails stop moving,
    /// both living out ([`Vfx::draws_at`]).
    pub fn stops_at(&self, stopped: Option<f64>, rate: f32) -> Option<f64> {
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
    /// `next_elapsed` seconds: what lands on its ticks after the one
    /// `prev_elapsed` reached, up to the one `next_elapsed` reaches (each
    /// tick of its clock once, however its time is scaled).
    pub fn cues_timed(
        &self,
        seed: u32,
        values: &[f32; MAX_PARAMS],
        prev_elapsed: f64,
        next_elapsed: f64,
        rate: f32,
    ) -> Vec<VfxCue<'_>> {
        let lo = (prev_elapsed * f64::from(rate) - 1e-3).floor() as i64 + 1;
        let hi = (next_elapsed * f64::from(rate) - 1e-3).floor() as i64;
        let lo = lo.max(0);
        if hi < lo {
            return Vec::new();
        }
        let len = self.length_ticks(rate);
        let lo = (lo as u64).max((hi as u64).saturating_sub(len));
        self.cues(seed, values, lo..=(hi as u64), rate)
    }

    /// What an instance cues on its ticks `run` (counted from its start):
    /// its events in time order, then its elements' starts in file order,
    /// each with the tick it landed on. An element whose `when` is off with
    /// `values` starts nothing; a shake's trauma comes multiplied by its
    /// `amount` (a sound's volume and a flipbook's size are the caller's,
    /// [`Vfx::amount`]).
    fn cues(
        &self,
        seed: u32,
        values: &[f32; MAX_PARAMS],
        run: std::ops::RangeInclusive<u64>,
        rate: f32,
    ) -> Vec<VfxCue<'_>> {
        let len = self.length_ticks(rate);
        // The last of the ticks run a time lands on (its tick in the
        // cycle; a looping effect's end is its next start).
        let due = |at: f32| -> Option<u64> {
            let k = ticks(at, rate).min(len);
            let k = if self.looping { k % len } else { k };
            run.clone()
                .rev()
                .find(|t| k == if self.looping { t % len } else { *t })
        };
        let mut out = Vec::new();
        for ev in &self.events {
            if due(ev.time).is_some() {
                out.push(VfxCue::Event(ev));
            }
        }
        for (i, el) in self.elements.iter().enumerate() {
            let Some(tick) = due(el.at).filter(|_| self.plays(i, values)) else {
                continue;
            };
            match &el.kind {
                VfxKind::Shake { trauma } => out.push(VfxCue::Shake {
                    trauma: (trauma * self.amount(i, values)).min(1.0),
                }),
                VfxKind::Sound { pitch, .. } => out.push(VfxCue::Sound {
                    element: i,
                    playback_rate: pitch[0] + (pitch[1] - pitch[0]) * random(seed, i),
                    tick,
                }),
                VfxKind::Flipbook { .. } => out.push(VfxCue::Flipbook { element: i, tick }),
                _ => {}
            }
        }
        out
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
        if !elapsed.is_finite() || elapsed < 0.0 {
            return Vec::new();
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
        let (seed, scale, tint, hue, m) = (at.seed, at.scale, at.tint, at.hue, at.transform);
        let mut out = Vec::new();
        for (i, el) in self.elements.iter().enumerate() {
            let te = t - el.at;
            if te < 0.0 || !self.plays(i, &at.params) {
                continue;
            }
            if over && !matches!(el.kind, VfxKind::Emitter { .. } | VfxKind::Trail { .. }) {
                continue;
            }
            let amount = self.amount(i, &at.params);
            let long = self.stretch(i, &at.params);
            let local = m * el.local_at(te);
            let life = el.life.max(1e-4);
            let x = (te / life).clamp(0.0, 1.0);
            let rnd = random(seed, i);
            let alive = te <= el.life;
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
                        seed: splitmix(u64::from(seed.wrapping_add(*s)) ^ (i as u64 + 1) << 40),
                        emission: amount.min(1.0),
                    }
                }
                VfxKind::Mesh {
                    scale: size,
                    spin,
                    color,
                    look,
                    face_camera,
                    ..
                } if alive => {
                    let k = size.eval(x, rnd) * amount;
                    let s = Mat4::from_scale(Vec3::new(k, k * long, k));
                    // Facing the camera: where it is and how large, its
                    // spin in the camera's frame (the renderer's), no
                    // rotation of its own.
                    let placed = if *face_camera {
                        let at = local.w_axis.truncate();
                        let s = (local.x_axis.truncate().length()
                            + local.y_axis.truncate().length()
                            + local.z_axis.truncate().length())
                            / 3.0;
                        Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(s))
                    } else {
                        local
                    };
                    VfxDrawKind::Mesh {
                        transform: placed * Mat4::from_quat(euler(*spin * te)) * s,
                        life: x,
                        seed: u64::from(seed) ^ i as u64,
                        color: tinted(*color, tint),
                        look: *look,
                        billboard: *face_camera,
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
                    billboard: false,
                },
                VfxKind::Trail {
                    width,
                    lifetime,
                    color,
                    orbit,
                    rise,
                    ..
                } if te <= trail_head(te, el.life, el.at, stop_t) + lifetime
                    && stop_t.is_none_or(|s| s > el.at) =>
                {
                    let tc = trail_head(te, el.life, el.at, stop_t);
                    let a = orbit[1] * tc * std::f32::consts::TAU;
                    let (sa, ca) = og_core::math::sin_cos(a);
                    let p = Vec3::new(orbit[0] * ca, rise * tc, orbit[0] * sa);
                    VfxDrawKind::Trail {
                        position: local.transform_point3(p),
                        lifetime: *lifetime,
                        min_distance: 0.02 * scale,
                        width: [width[0] * scale * amount, width[1] * scale * amount],
                        color: shaded(*color, tint, hue),
                    }
                }
                VfxKind::Beam {
                    to,
                    width,
                    color,
                    segments,
                    jitter,
                    ..
                } if alive => VfxDrawKind::Beam {
                    start: local.transform_point3(Vec3::ZERO),
                    end: local.transform_point3(*to * long),
                    width: width * scale * amount,
                    color: shaded(*color, tint, hue),
                    segments: *segments,
                    jitter: jitter * scale,
                    seed: u64::from(seed) ^ i as u64,
                },
                VfxKind::Light {
                    color,
                    intensity,
                    distance,
                } if alive => VfxDrawKind::Light {
                    position: local.transform_point3(Vec3::ZERO),
                    color: hue_rotated(Vec3::from_array(*color) * tint, hue),
                    intensity: intensity.eval(x, rnd).max(0.0) * amount,
                    range: distance * scale,
                },
                VfxKind::Decal {
                    uv,
                    size,
                    fade,
                    color,
                    emissive,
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
                        normal_scale: *normal_scale,
                        roughness: *roughness,
                        metallic: *metallic,
                        wet: *wet,
                        angle_fade: *angle_fade,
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
}

/// How far into its life a trail's head has gone at `te` seconds into it:
/// to its life's end, or held where the effect stopped (`stop`, in the
/// cycle's seconds).
fn trail_head(te: f32, life: f32, at: f32, stop: Option<f32>) -> f32 {
    let head = te.min(life);
    stop.map_or(head, |s| head.min(s - at))
}
