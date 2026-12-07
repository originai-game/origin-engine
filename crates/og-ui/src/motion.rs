//! UI motion on rune-motion: transitions of a record's skin, presence
//! (enter from a `starting:` record, exit to an `exit:` one while the
//! element stays drawn) and layout animation of the arena's boxes.
//!
//! Time is an input: [`Motion::tick_at`] takes the UI tick's time, and
//! nothing here reads a clock. The frame calls `tick_at` first, then
//! applies the frame's changes ([`Motion::enter`], [`Motion::restyle`],
//! [`Motion::exit`]), which start at that time, then lays out and calls
//! [`Motion::relayout`], and paint reads [`Motion::skin`] and
//! [`Motion::box_of`]. Values are sampled once per frame into one skin per
//! moving element; an element with nothing moving costs paint one index.
//! Paint never writes back.
//!
//! Transitions animate what Tailwind's `transition-*` groups name, on the
//! element's `duration-*`, `delay-*` and `ease-*` (a cubic Bézier, or
//! NSH's `ease-spring-[…]`). A change that arrives mid-flight retargets
//! from where the value is, keeping its velocity. Colours move in
//! premultiplied OKLab. `animate-*` keyframes are closed forms of time,
//! applied over the transitioned skin. Under reduced motion every
//! movement (transform, layout) jumps; opacity and colour still fade.

use rune_motion::{
    Anim, AnimExt, Animatable, AnimationStore, Curve, Easing, NodeId, Prop, PropClass, Spring,
    linear_to_oklab, oklab_to_linear, prop,
};
use rune_taffy::BoxLayout;

use crate::arena::Id;
use crate::record::{Record, Rgba, SHADOWS, Shadow, Skin, TEXT_SHADOWS};

/// `transition-colors`: fill, ink, border and outline colours.
pub const COLORS: u8 = 1;
/// `transition-opacity`.
pub const OPACITY: u8 = 2;
/// `transition-transform`: translate, scale, rotate.
pub const TRANSFORM: u8 = 4;
/// `transition-shadow`: box and text shadows, and the backdrop blur.
pub const SHADOW: u8 = 8;
/// Corner radii (in `transition` and `transition-all`).
pub const SHAPE: u8 = 16;
/// `transition-layout` (ours): a box that moves or resizes slides there.
/// Not in `transition-all`.
pub const LAYOUT: u8 = 32;
/// `transition-all` (and CSS's initial `transition-property`).
pub const ALL: u8 = COLORS | OPACITY | TRANSFORM | SHADOW | SHAPE;

/// The curve a transition runs on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease {
    /// `cubic-bezier(x1, y1, x2, y2)`, over `duration`.
    Bezier([f32; 4]),
    /// NSH's `ease-spring-[stiffness,damping,mass]`: it times itself and
    /// `duration` is not read.
    Spring {
        stiffness: f32,
        damping: f32,
        mass: f32,
    },
}

impl Ease {
    /// CSS's `ease`.
    pub const EASE: Ease = Ease::Bezier([0.25, 0.1, 0.25, 1.0]);
}

mod channels;
mod keyframes;
use channels::*;
pub use keyframes::{KeyframeStop, Keyframes, Loop};
use keyframes::{bezier, pose};

/// What a class list asks of motion: `Record::motion`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    /// The groups that transition: [`COLORS`], [`OPACITY`], … [`LAYOUT`].
    pub props: u8,
    /// Seconds.
    pub duration: f32,
    /// Seconds.
    pub delay: f32,
    pub ease: Ease,
    pub animate: Option<Loop>,
    /// The transform's own curve and duration (seconds), over `props`,
    /// `ease` and `duration`: the pack's press feedback (`Press.feedback`),
    /// which the tree gives a control that answers a press, so its squash
    /// releases on the pack's spring while its colours keep their own.
    pub transform: Option<(Ease, f32)>,
}

impl Default for Spec {
    /// Nothing moves.
    fn default() -> Self {
        Spec {
            props: 0,
            duration: 0.0,
            delay: 0.0,
            ease: Ease::EASE,
            animate: None,
            transform: None,
        }
    }
}

impl Spec {
    /// The animation a change runs on, or none when it jumps.
    fn anim(&self) -> Option<Anim> {
        Self::curve(self.ease, self.duration, self.delay)
    }

    /// The animation channel group `group` runs on, or none when it jumps.
    fn anim_of(&self, group: u8) -> Option<Anim> {
        match self.transform {
            Some((ease, duration)) if group == TRANSFORM => Self::curve(ease, duration, self.delay),
            _ if self.props & group != 0 => self.anim(),
            _ => None,
        }
    }

    fn curve(ease: Ease, duration: f32, delay: f32) -> Option<Anim> {
        let delay = delay.max(0.0);
        let curve = match ease {
            Ease::Spring {
                stiffness,
                damping,
                mass,
            } => Curve::Spring(Spring::from_stiffness_damping(stiffness, damping, mass)),
            Ease::Bezier([a, b, c, d]) if duration > 0.0 => Curve::Tween {
                duration,
                easing: Easing::cubic(a, b, c, d),
            },
            // A zero-duration transition with a delay (e.g. stepped pixel trail or
            // stagger) holds its initial state for `delay`, then snaps cleanly.
            Ease::Bezier(_) if delay > 0.0 => Curve::Tween {
                duration: 1e-4,
                easing: Easing::cubic(0.0, 0.0, 1.0, 1.0),
            },
            Ease::Bezier(_) => return None,
        };
        Some(Anim::new(curve).delay(delay))
    }
}

/// An element motion holds state for: one with a track in flight, a
/// keyframe animation, a layout transition, or an exit under way.
#[derive(Clone, Debug)]
struct Live {
    id: Id,
    spec: Spec,
    /// The skin it rests on: its record's.
    base: Skin,
    /// What paint draws this frame.
    shown: Skin,
    /// Channels with a track, and [`FRAME_BIT`].
    tracks: u32,
    /// Its last laid-out box, parent space.
    laid: Option<BoxLayout>,
    /// The box paint draws while its layout moves.
    frame: BoxLayout,
    /// Active GPU inverse FLIP transform `[dx, dy, sx, sy]` (identity `[0, 0, 1, 1]`).
    flip: [f32; 4],
    /// Its keyframes' start, NaN for none playing, or infinity for the
    /// next sample's time: a loop set between ticks starts at the tick
    /// that first shows it, not at the store's last sample, which may be
    /// long past (an idle HUD's damage number then started finished).
    since: f64,
    /// Its keyframes hold a pose away from `base` (a running loop, or a
    /// finished one that stays where it ended).
    posed: bool,
    /// Its keyframes played at the last sample.
    playing: bool,
    exiting: bool,
    /// When its exit logically ends (the store's time): what replaces it
    /// enters then.
    ends: f64,
    /// When its entrance starts after a wait ([`Motion::enter_after`]), so
    /// entering again before it is drawn (a new record) keeps the wait.
    starts: f64,
    /// A one-shot pose over whatever its record plays ([`Motion::cue`]),
    /// and when it started (infinity: at the next sample).
    cue: Option<(Loop, f64)>,
}

/// The UI's motion: what moves, sampled once per frame.
pub struct Motion {
    store: AnimationStore,
    /// Arena id → index in `live`, or [`NONE`].
    slot: Vec<u32>,
    live: Vec<Live>,
    exited: Vec<Id>,
    reduced: bool,
    /// The last tick moved a box or a skin in more than its transform and
    /// opacity ([`Motion::restyled`]).
    restyled: bool,
    /// Pack-authored multi-stop keyframe tracks referenced by `Keyframes::Custom(idx)`.
    custom_keyframes: Vec<Vec<KeyframeStop>>,
}

impl Default for Motion {
    fn default() -> Self {
        Self::new()
    }
}

impl Motion {
    pub fn new() -> Motion {
        Motion {
            store: AnimationStore::new(),
            slot: Vec::new(),
            live: Vec::new(),
            exited: Vec::new(),
            reduced: false,
            restyled: false,
            custom_keyframes: Vec::new(),
        }
    }

    /// Replaces the pack-authored multi-stop keyframe table indexed by `Keyframes::Custom(idx)`.
    pub fn set_keyframes(&mut self, keyframes: Vec<Vec<KeyframeStop>>) {
        self.custom_keyframes = keyframes;
    }

    /// The player's reduced-motion setting: movement jumps, fades stay.
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.reduced = on;
        self.store.set_reduced_motion(on);
    }

    /// Whether anything is still on its way to rest: a transition or layout
    /// move in flight, an exit under way, or keyframes that end playing
    /// (an entrance's pop) or not yet started. A loop that never ends (a
    /// spinner, a shimmer) does not count: a frame of it is as settled as
    /// any other.
    pub fn settling(&self) -> bool {
        self.live.iter().any(|l| {
            l.tracks != 0
                || l.exiting
                || l.cue.is_some()
                || l.spec.animate.is_some_and(|a| {
                    a.iterations.is_some() && (l.playing || l.since == f64::INFINITY)
                })
        })
    }

    /// Whether the last [`Motion::tick_at`] moved a box (a layout
    /// transition) or a skin in more than its transform and opacity: what
    /// it moved is more than a paint's transforms and opacities hold.
    pub fn restyled(&self) -> bool {
        self.restyled
    }

    /// Advances to the UI tick's time `t` (seconds) and samples what moves.
    /// Call it first in the frame. True when anything moved since the last
    /// tick, the tick it lands included: paint again even with nothing
    /// dirty.
    pub fn tick_at(&mut self, t: f64) -> bool {
        self.store.tick_at(t);
        let mut moving = false;
        self.restyled = false;
        let mut i = 0;
        while i < self.live.len() {
            let l = &mut self.live[i];
            let drawn = |l: &Live| match l.tracks & !(FRAME_BIT | FLIP_BIT) != 0 || l.posed {
                true => l.shown,
                false => l.base,
            };
            let (before, framed) = (drawn(l), l.tracks & FRAME_BIT != 0);
            if l.since == f64::INFINITY {
                l.since = t;
            }
            if let Some((_, since)) = l.cue.as_mut().filter(|c| c.1 == f64::INFINITY) {
                *since = t;
            }
            // What moved since the last tick moves this one, landing.
            let was = l.tracks != 0 || l.playing;
            let n = node(l.id);
            let mut bits = l.tracks & !(FRAME_BIT | FLIP_BIT);
            while bits != 0 {
                let ch = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                if !self.store.is_animating(n, PROPS[ch]) {
                    self.store.remove(n, PROPS[ch]);
                    l.tracks &= !(1 << ch);
                }
            }
            if l.tracks & FRAME_BIT != 0 {
                if let Some(r) = self.store.get(n, prop::FRAME) {
                    (l.frame.x, l.frame.y, l.frame.w, l.frame.h) = (r.x, r.y, r.w, r.h);
                }
                if !self.store.is_animating(n, prop::FRAME) {
                    self.store.remove(n, prop::FRAME);
                    l.tracks &= !FRAME_BIT;
                }
            }
            if l.tracks & FLIP_BIT != 0 {
                if let Some(L(v)) = self.store.get(n, FLIP_PROP) {
                    l.flip = [v[0], v[1], v[2].max(1e-3), v[3].max(1e-3)];
                }
                if !self.store.is_animating(n, FLIP_PROP) {
                    self.store.remove(n, FLIP_PROP);
                    l.tracks &= !FLIP_BIT;
                    l.flip = [0.0, 0.0, 1.0, 1.0];
                }
            }
            let playing = self.present(i);
            let l = &self.live[i];
            moving |= was || l.tracks != 0 || playing;
            // A box that slides, or a skin that moved in more than its
            // transform and opacity, is drawn afresh.
            let after = drawn(l);
            self.restyled |= framed
                || l.tracks & FRAME_BIT != 0
                || Skin {
                    transform: after.transform,
                    opacity: after.opacity,
                    ..before
                } != after;
            if l.exiting && l.tracks == 0 && !playing {
                self.exited.push(l.id);
                self.drop_live(i);
            } else if l.tracks == 0 && !l.posed && l.spec.props & LAYOUT == 0 && !playing {
                self.drop_live(i);
            } else {
                i += 1;
            }
        }
        moving
    }

    /// `id` was inserted, resting on `to`. Pass the record its `starting:`
    /// classes give as `from` to have it enter from there; pass none for an
    /// element of the first build, which appears as it is. An element
    /// inserted again while it exits turns back from where it is.
    pub fn enter(&mut self, id: Id, to: &Record, from: Option<&Record>) {
        self.enter_after(id, to, from, 0.0);
    }

    /// [`Motion::enter`], holding its `starting:` record `wait` seconds
    /// first: a screen that replaces one leaving enters once that one has
    /// left ([`Motion::leaves_in`]).
    pub fn enter_after(&mut self, id: Id, to: &Record, from: Option<&Record>, wait: f32) {
        if let Some(i) = self.find(id).filter(|&i| self.live[i].exiting) {
            self.live[i].exiting = false;
            let base = self.live[i].base;
            self.go(id, &to.motion, &base, &to.skin, false);
            return;
        }
        let now = self.store.now();
        let held = self.find(id).map_or(0.0, |i| self.live[i].starts - now);
        let wait = wait.max(held as f32).max(0.0);
        let from = from.map_or(&to.skin, |f| &f.skin);
        let mut spec = to.motion;
        spec.delay += wait;
        if let Some(a) = spec.animate.as_mut() {
            a.delay += wait;
        }
        self.go(id, &spec, from, &to.skin, true);
        if let Some(i) = self.find(id).filter(|_| wait > 0.0) {
            self.live[i].starts = now + wait as f64;
        }
    }

    /// `id`'s record changed from `old` to `new` (a class, a state, the
    /// theme). The new record's transition runs the change, as in CSS.
    pub fn restyle(&mut self, id: Id, old: &Record, new: &Record) {
        // Focus and hover clear when a removed node stops taking input.
        // Their ordinary styles must not retarget its active exit. Only
        // reinsertion (enter_after) can turn a departing node back around.
        if self.exiting(id) {
            return;
        }
        let replay =
            new.motion.animate.map(|a| a.keyframes) != old.motion.animate.map(|a| a.keyframes);
        self.go(id, &new.motion, &old.skin, &new.skin, replay);
    }

    /// `id` was removed while resting on `from`, and `to` is the record
    /// its `exit:` classes give, if they give one. True when it animates
    /// out: keep it in place and drawn (not hit) until
    /// [`Motion::take_exited`] lists it. False: free it now.
    pub fn exit(&mut self, id: Id, from: &Record, to: Option<&Record>) -> bool {
        let Some(to) = to else {
            self.forget(id);
            return false;
        };
        let mut spec = to.motion;
        // An infinite exit loops once: a removed node must eventually
        // leave the retained tree even when its class is a loop.
        if let Some(a) = spec.animate.as_mut()
            && a.iterations.is_none()
        {
            a.iterations = Some(1);
        }
        let replay = spec.animate.is_some();
        self.go(id, &spec, &from.skin, &to.skin, replay);
        match self.find(id) {
            Some(i)
                if self.live[i].tracks & !(FRAME_BIT | FLIP_BIT) != 0 || spec.animate.is_some() =>
            {
                let end = [spec.anim(), spec.anim_of(TRANSFORM)]
                    .into_iter()
                    .flatten()
                    .map(|a| a.delay + a.curve.logical_duration())
                    .fold(0.0f32, f32::max);
                let end = spec.animate.map_or(end, |a| {
                    end.max(a.delay + a.duration * a.iterations.unwrap_or(1) as f32)
                });
                let l = &mut self.live[i];
                l.exiting = true;
                l.ends = self.store.now() + end as f64;
                true
            }
            _ => {
                self.forget(id);
                false
            }
        }
    }

    /// `id` was freed: what moved it stops.
    pub fn forget(&mut self, id: Id) {
        if let Some(i) = self.find(id) {
            self.drop_live(i);
        }
    }

    /// Seconds until `id`'s exit logically ends (a spring's perceptual
    /// duration, a tween's own); 0 when it is not exiting.
    pub fn leaves_in(&self, id: Id) -> f32 {
        self.find(id)
            .filter(|&i| self.live[i].exiting)
            .map_or(0.0, |i| {
                (self.live[i].ends - self.store.now()).max(0.0) as f32
            })
    }

    /// The player's reduced-motion setting.
    pub fn reduced(&self) -> bool {
        self.reduced
    }

    /// Where a change on `spec`'s curve stands `t` seconds in, from 0 to 1
    /// (a spring passes 1 and comes back), and whether it has come to rest:
    /// a number that follows its text (`transition-count`).
    pub fn progress(spec: &Spec, t: f32) -> (f32, bool) {
        let t = (t - spec.delay).max(0.0);
        match spec.ease {
            Ease::Spring {
                stiffness,
                damping,
                mass,
            } => {
                let s = Spring::from_stiffness_damping(stiffness, damping, mass);
                let rest = t >= s.settling_duration(1e-3);
                (
                    if rest {
                        1.0
                    } else {
                        s.sample(0.0, 0.0, 1.0, t).0
                    },
                    rest,
                )
            }
            Ease::Bezier(e) if spec.duration > 0.0 => {
                let x = t / spec.duration;
                (bezier(e, x), x >= 1.0)
            }
            Ease::Bezier(_) => (1.0, true),
        }
    }

    /// Whether `id` is on its way out (drawn, not hit).
    pub fn exiting(&self, id: Id) -> bool {
        self.find(id).is_some_and(|i| self.live[i].exiting)
    }

    /// The elements whose exit settled since the last call: detach and free
    /// them now.
    pub fn take_exited(&mut self) -> std::vec::Drain<'_, Id> {
        self.exited.drain(..)
    }

    /// After layout, each frame: `box_of` answers an element's laid-out
    /// box. A `transition-layout` element whose box moved or resized runs a
    /// GPU inverse FLIP transform (`[dx, dy, sx, sy] -> [0, 0, 1, 1]`) so the
    /// element keeps its final layout box (zero text re-wrapping) and rides
    /// the zero-clone `retable()` fast path.
    pub fn relayout(&mut self, box_of: impl Fn(Id) -> BoxLayout) {
        for i in 0..self.live.len() {
            let l = &mut self.live[i];
            let b = box_of(l.id);
            let Some(was) = l.laid.replace(b) else {
                l.frame = b;
                continue;
            };
            l.frame = b;
            if (was.x, was.y, was.w, was.h) == (b.x, b.y, b.w, b.h) {
                continue;
            }
            let anim = (!self.reduced)
                .then(|| l.spec.anim().filter(|_| l.spec.props & LAYOUT != 0))
                .flatten();
            let n = node(l.id);
            match anim {
                Some(anim) => {
                    let mut dx = (was.x + 0.5 * was.w) - (b.x + 0.5 * b.w);
                    let mut dy = (was.y + 0.5 * was.h) - (b.y + 0.5 * b.h);
                    let mut sx = if b.w > 1e-3 && was.w > 1e-3 {
                        was.w / b.w
                    } else {
                        1.0
                    };
                    let mut sy = if b.h > 1e-3 && was.h > 1e-3 {
                        was.h / b.h
                    } else {
                        1.0
                    };
                    // Fold any in-flight FLIP offset into the new starting delta for continuous retargeting.
                    if l.tracks & FLIP_BIT != 0 {
                        dx += l.flip[0];
                        dy += l.flip[1];
                        sx *= l.flip[2];
                        sy *= l.flip[3];
                    }
                    let start = [dx, dy, sx.clamp(0.05, 20.0), sy.clamp(0.05, 20.0)];
                    l.flip = start;
                    self.store.set(
                        n,
                        FLIP_PROP,
                        L([start[0], start[1], start[2], start[3], 0.0, 0.0, 0.0, 0.0]),
                    );
                    self.store.animate(n, FLIP_PROP, FLIP_IDENTITY, anim);
                    l.tracks |= FLIP_BIT;
                }
                None => {
                    if l.tracks & FLIP_BIT != 0 {
                        self.store.remove(n, FLIP_PROP);
                        l.tracks &= !FLIP_BIT;
                        l.flip = [0.0, 0.0, 1.0, 1.0];
                    }
                    if l.tracks & FRAME_BIT != 0 {
                        self.store.remove(n, prop::FRAME);
                        l.tracks &= !FRAME_BIT;
                    }
                }
            }
        }
    }

    /// The skin paint draws for `id`: its record's `base`, or what moves it.
    pub fn skin<'a>(&'a self, id: Id, base: &'a Skin) -> &'a Skin {
        match self.find(id).map(|i| &self.live[i]) {
            Some(l) if l.tracks & !(FRAME_BIT | FLIP_BIT) != 0 || l.posed => &l.shown,
            _ => base,
        }
    }

    /// The box paint draws for `id` while its layout moves (parent space).
    pub fn box_of(&self, id: Id) -> Option<BoxLayout> {
        let l = &self.live[self.find(id)?];
        (l.tracks & FRAME_BIT != 0).then_some(l.frame)
    }

    /// Active GPU inverse FLIP offset `[dx, dy, sx, sy]` for `id`, or `None` when settled.
    pub fn flip_of(&self, id: Id) -> Option<[f32; 4]> {
        if self.reduced {
            return None;
        }
        let l = &self.live[self.find(id)?];
        (l.tracks & FLIP_BIT != 0).then_some(l.flip)
    }

    fn find(&self, id: Id) -> Option<usize> {
        match self.slot.get(id as usize) {
            Some(&s) if s != NONE => Some(s as usize),
            _ => None,
        }
    }

    fn ensure(&mut self, id: Id, base: &Skin) -> usize {
        if let Some(i) = self.find(id) {
            return i;
        }
        if self.slot.len() <= id as usize {
            self.slot.resize(id as usize + 1, NONE);
        }
        self.slot[id as usize] = self.live.len() as u32;
        self.live.push(Live {
            id,
            spec: Spec::default(),
            base: *base,
            shown: *base,
            tracks: 0,
            laid: None,
            frame: BoxLayout::ZERO,
            flip: [0.0, 0.0, 1.0, 1.0],
            since: f64::NAN,
            posed: false,
            playing: false,
            exiting: false,
            ends: f64::NEG_INFINITY,
            starts: f64::NEG_INFINITY,
            cue: None,
        });
        self.live.len() - 1
    }

    fn drop_live(&mut self, i: usize) {
        let l = self.live.swap_remove(i);
        self.store.remove_node(node(l.id));
        self.slot[l.id as usize] = NONE;
        if let Some(moved) = self.live.get(i) {
            self.slot[moved.id as usize] = i as u32;
        }
    }

    /// Runs `id` from `from` to `to` on `spec`: each channel that differs
    /// (or is already moving) animates if `spec` transitions its group,
    /// else jumps. `replay` restarts its keyframes.
    fn go(&mut self, id: Id, spec: &Spec, from: &Skin, to: &Skin, replay: bool) {
        let n = node(id);
        let mut at = self.find(id);
        for ch in 0..CHANNELS {
            let bit = 1u32 << ch;
            let tracked = at.is_some_and(|i| self.live[i].tracks & bit != 0);
            let (mut a, mut b) = (read(ch, from), read(ch, to));
            if !tracked && a == b {
                continue;
            }
            // When a soft blurred shadow/glow fades in from or out to transparent,
            // seed the invisible end's offset & blur from the visible side so it
            // blooms/dissolves smoothly instead of flashing a 0px-blur hard box.
            if (SHADOW_CH..TEXT_SHADOW_CH + TEXT_SHADOWS).contains(&ch) {
                if !tracked && a.0[7] <= 1e-6 && b.0[7] > 1e-6 && b.0[2] > 0.0 {
                    a.0[0] = b.0[0];
                    a.0[1] = b.0[1];
                    a.0[2] = b.0[2] * 0.65;
                } else if b.0[7] <= 1e-6 && a.0[7] > 1e-6 && a.0[2] > 0.0 {
                    b.0[0] = a.0[0];
                    b.0[1] = a.0[1];
                    b.0[2] = a.0[2];
                }
            } else if ch == OUTLINE_GEOM_CH {
                if !tracked && a.0[0] <= 1e-6 && b.0[0] > 0.0 {
                    a.0[1] = (b.0[1] - 1.0).max(0.0);
                } else if b.0[0] <= 1e-6 && a.0[0] > 0.0 {
                    b.0[1] = a.0[1];
                }
            }
            match spec.anim_of(GROUPS[ch].0) {
                Some(anim) => {
                    if !tracked {
                        self.store.set(n, PROPS[ch], a);
                    }
                    self.store.animate(n, PROPS[ch], b, anim);
                    let i = *at.get_or_insert_with(|| self.ensure(id, to));
                    self.live[i].tracks |= bit;
                }
                None if tracked => {
                    self.store.remove(n, PROPS[ch]);
                    self.live[at.unwrap()].tracks &= !bit;
                }
                None => {}
            }
        }
        let keeps = spec.animate.is_some() || spec.props & LAYOUT != 0;
        if keeps && at.is_none() {
            at = Some(self.ensure(id, to));
        }
        let Some(i) = at else { return };
        let l = &mut self.live[i];
        if spec.props & LAYOUT == 0 {
            if l.tracks & FRAME_BIT != 0 {
                self.store.remove(n, prop::FRAME);
                l.tracks &= !FRAME_BIT;
            }
            if l.tracks & FLIP_BIT != 0 {
                self.store.remove(n, FLIP_PROP);
                l.tracks &= !FLIP_BIT;
                l.flip = [0.0, 0.0, 1.0, 1.0];
            }
        }
        if spec.animate.is_none() {
            l.since = f64::NAN;
            l.posed = false;
        } else if replay {
            l.since = f64::INFINITY;
        }
        l.spec = *spec;
        l.base = *to;
        // Preserve directional border-side mask while a side colour fades out.
        if to.border_side[3] == 0.0 && from.border_side[3] > 0.0 {
            l.base.border_sides = from.border_sides;
            l.base.border_distinct |= from.border_distinct;
        }
        // Preserve inset/ink flags on shadows fading out to transparent so
        // an inset ring/shadow never pops to an outer shadow mid-transition.
        for k in 0..SHADOWS {
            if to.shadows[k].color[3] == 0.0 && from.shadows[k].color[3] > 0.0 {
                l.base.shadows[k].inset = from.shadows[k].inset;
            }
        }
        for k in 0..crate::record::TEXT_SHADOWS {
            if to.text_shadows.layers[k].color[3] == 0.0
                && from.text_shadows.layers[k].color[3] > 0.0
            {
                l.base.text_shadows.ink[k] = from.text_shadows.ink[k];
            }
        }
        self.present(i);
    }

    /// Drops all active transitions, loops, exits, and layout glides
    /// (used on checkpoint restore so stale future timestamps never linger).
    pub fn clear(&mut self) {
        for l in self.live.drain(..) {
            self.store.remove_node(node(l.id));
            if let Some(s) = self.slot.get_mut(l.id as usize) {
                *s = NONE;
            }
        }
        self.exited.clear();
    }

    /// Writes live `i`'s shown skin: its base, its tracks' values, then its
    /// keyframes' pose. True while its keyframes play.
    fn present(&mut self, i: usize) -> bool {
        let now = self.store.now();
        let l = &mut self.live[i];
        let mut s = l.base;
        let n = node(l.id);
        let mut bits = l.tracks & !(FRAME_BIT | FLIP_BIT);
        while bits != 0 {
            let ch = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            if let Some(v) = self.store.get(n, PROPS[ch]) {
                write(ch, &mut s, &v);
            }
        }
        let mut playing = false;
        l.posed = false;
        if let Some(lp) = l.spec.animate.filter(|_| !l.since.is_nan()) {
            let size = l.laid.map_or([0.0; 2], |b| [b.w, b.h]);
            let (run, posed) = pose(
                &lp,
                now - l.since,
                &mut s,
                size,
                self.reduced,
                &self.custom_keyframes,
            );
            playing = run;
            l.posed = posed;
        }
        if let Some((lp, since)) = l.cue {
            let size = l.laid.map_or([0.0; 2], |b| [b.w, b.h]);
            let (run, posed) = pose(
                &lp,
                (now - since).max(0.0),
                &mut s,
                size,
                self.reduced,
                &self.custom_keyframes,
            );
            if run {
                playing = true;
                l.posed |= posed;
            } else {
                l.cue = None;
            }
        }
        l.shown = s;
        l.playing = playing;
        playing
    }

    /// Plays `lp` once on `id`, resting on `base`, over what its record
    /// plays and through its restyles: an attention cue.
    pub fn cue(&mut self, id: Id, lp: Loop, base: &Skin) {
        let i = self.ensure(id, base);
        self.live[i].cue = Some((lp, f64::INFINITY));
        self.present(i);
    }

    /// `id`, which transitions its layout, was put on screen where the
    /// element it replaces was last drawn (`from`, its parent's space):
    /// it slides from there to its own box on its next layout.
    pub fn glide(&mut self, id: Id, from: BoxLayout) {
        if let Some(i) = self
            .find(id)
            .filter(|&i| self.live[i].spec.props & LAYOUT != 0)
        {
            self.live[i].laid = Some(from);
        }
    }
}
