//! GSAP-shaped timelines (`og.tween.timeline`): tweens, calls, labels and
//! nested timelines placed at times of the timeline's own clock.
//!
//! A timeline is rendered from its playhead, never accumulated: every run
//! of `og.tween` moves the playhead (by scaled time, its `timeScale`, and
//! backwards while reversed) and writes each child's value at that time, so
//! a seek, a reverse or a restore reaches the values a straight play does.
//! Children render in order (in reverse order while the playhead moves
//! back), a child is written only when its own time changed, and a child
//! the playhead has never reached is left alone, as GSAP's are.
//!
//! Callbacks are names: crossing a call, or a tween or timeline starting,
//! updating, completing or repeating, sends `og.TweenEvent` with the name
//! (no closure runs in the tick). A seek jumps without sending them.

mod render;
mod stagger;

pub use stagger::{Stagger, StaggerFrom};

use crate::{Buckets, Leaf, TweenVec};

/// GSAP's `onStart`, `onUpdate`, `onComplete` and `onRepeat`, as the names
/// of the `og.TweenEvent`s they send.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Callbacks {
    pub start: Option<String>,
    pub update: Option<String>,
    pub complete: Option<String>,
    pub repeat: Option<String>,
}

impl Callbacks {
    pub(crate) fn names(&self) -> [&Option<String>; 4] {
        [&self.start, &self.update, &self.complete, &self.repeat]
    }
}

/// What a child is (`Leaf` is stored inline to keep tween children allocation-free).
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A tween of one target (its delay folded into the child's start).
    Tween(Leaf),
    /// `.call(name)`: sends `og.TweenEvent` `name` when the playhead
    /// crosses it, either way.
    Call(String),
    /// A nested timeline (keyframes, or `.add` of a timeline or a group).
    Timeline(Box<Timeline>),
}

/// A child placed at `start` seconds of its timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct Child {
    pub start: f64,
    pub item: Item,
    /// A tween's callbacks (a nested timeline carries its own).
    pub on: Callbacks,
    /// `from` and `fromTo`: the start value is written on the timeline's
    /// first render, before the child's time (GSAP's immediateRender).
    pub immediate: bool,
    /// The child's own time last rendered: `None` never, below 0 before
    /// its start.
    pub(crate) last: Option<f64>,
}

impl Child {
    pub fn new(start: f64, item: Item) -> Child {
        Child {
            start,
            item,
            on: Callbacks::default(),
            immediate: false,
            last: None,
        }
    }

    /// Seconds it lasts on its timeline (infinite for a tween or timeline
    /// that repeats forever).
    pub fn length(&self) -> f64 {
        match &self.item {
            Item::Tween(l) => f64::from(l.length()),
            Item::Call(_) => 0.0,
            Item::Timeline(t) => t.total_duration(),
        }
    }

    pub(crate) fn visit_leaves(&self, f: &mut impl FnMut(&Leaf)) {
        match &self.item {
            Item::Tween(l) => f(l),
            Item::Call(_) => {}
            Item::Timeline(t) => t.visit_leaves(f),
        }
    }

    pub(crate) fn visit_leaves_mut(&mut self, f: &mut impl FnMut(&mut Leaf)) {
        match &mut self.item {
            Item::Tween(l) => f(l),
            Item::Call(_) => {}
            Item::Timeline(t) => t.visit_leaves_mut(f),
        }
    }

    pub(crate) fn first_entity(&self) -> Option<u64> {
        match &self.item {
            Item::Tween(l) => Some(l.target.entity),
            Item::Call(_) => None,
            Item::Timeline(t) => t.first_entity(),
        }
    }
}

/// Where a child goes: seconds, or GSAP's position text (`"<"`, `">"`,
/// `"+=1"`, `"-=0.5"`, `"intro"`, `"intro+=0.2"`, `"<50%"`).
#[derive(Clone, Debug, PartialEq)]
pub enum Position {
    At(f64),
    Text(String),
}

/// What a render reads, writes and sends.
pub(crate) trait Io {
    /// Captures a tween's start and end on its first render; `false` when
    /// its target is gone.
    fn begin(&mut self, leaf: &mut Leaf) -> bool;
    fn write(&mut self, leaf: &Leaf, value: &TweenVec);
    /// An `og.TweenEvent` named `name` (empty names send nothing).
    fn fire(&mut self, name: &Option<String>, entity: u64, progress: f32);
}

/// A timeline: its children and labels, its repeat, and its playhead.
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub children: Vec<Child>,
    pub labels: Vec<(String, f64)>,
    /// Extra cycles: 0 once, -1 forever.
    pub repeat: i32,
    pub yoyo: bool,
    pub repeat_delay: f32,
    /// Playback rate of a top-level timeline (a nested one plays at its
    /// parent's pace).
    pub time_scale: f32,
    pub paused: bool,
    pub reversed: bool,
    /// Removed when it completes, instead of staying to be reversed,
    /// restarted or extended. Defaults to `true`.
    pub auto_kill: bool,
    pub on: Callbacks,
    /// The playhead over every cycle.
    pub(crate) total: f64,
    /// The playhead last rendered (`None`: never).
    pub(crate) last: Option<f64>,
    /// The local time last rendered.
    pub(crate) last_local: Option<f64>,
    /// The next render jumps without sending callbacks (a seek).
    pub(crate) quiet: bool,
    /// Something was added since the last render.
    pub(crate) dirty: bool,
    /// The span of what was added last (`"<"` and `">"`).
    pub(crate) recent: Option<(f64, f64)>,
    /// Cached first leaf target entity (avoids per-tick recursive tree walks).
    pub(crate) primary_entity: u64,
    /// Ephemeral intra-tick target playhead shared across mixed-bucket passes.
    pub(crate) pending_mixed_total: Option<f64>,
}

impl Default for Timeline {
    fn default() -> Self {
        Timeline {
            children: Vec::new(),
            labels: Vec::new(),
            repeat: 0,
            yoyo: false,
            repeat_delay: 0.0,
            time_scale: 1.0,
            paused: false,
            reversed: false,
            auto_kill: true,
            on: Callbacks::default(),
            total: 0.0,
            last: None,
            last_local: None,
            quiet: false,
            dirty: false,
            recent: None,
            primary_entity: 0,
            pending_mixed_total: None,
        }
    }
}

/// Within a microsecond: a playhead that reaches an end by a sum of tick
/// lengths still counts as there.
const EPS: f64 = 1e-6;

impl Timeline {
    /// One cycle: where the last child ends (0 when empty).
    pub fn duration(&self) -> f64 {
        self.children
            .iter()
            .map(|c| c.start + c.length())
            .fold(0.0, f64::max)
    }

    /// Every cycle and the holds between them; infinite when it repeats
    /// forever or holds a child that does.
    pub fn total_duration(&self) -> f64 {
        let d = self.duration();
        if self.repeat < 0 && d > 0.0 {
            return f64::INFINITY;
        }
        let r = f64::from(self.repeat.max(0));
        d * (r + 1.0) + f64::from(self.repeat_delay) * r
    }

    /// The playhead over every cycle, in seconds.
    pub fn total_time(&self) -> f64 {
        self.total
    }

    /// The cycle and the local time (yoyo applied) of playhead `total`.
    fn cycle_at(&self, total: f64) -> (i64, f64) {
        let d = self.duration();
        if d <= 0.0 || !d.is_finite() {
            return (0, total.min(d.max(0.0)));
        }
        let cycle = d + f64::from(self.repeat_delay);
        let td = self.total_duration();
        let (k, t) = if td.is_finite() && total + EPS >= td {
            (i64::from(self.repeat.max(0)), d)
        } else {
            let k = (total / cycle).floor().max(0.0);
            (k as i64, (total - k * cycle).min(d))
        };
        if self.yoyo && k % 2 == 1 {
            (k, d - t)
        } else {
            (k, t)
        }
    }

    /// The local time of the playhead (within its cycle).
    pub fn time(&self) -> f64 {
        self.cycle_at(self.total).1
    }

    /// How far through its cycle the playhead is, 0 to 1.
    pub fn progress(&self) -> f64 {
        let d = self.duration();
        if d <= 0.0 || !d.is_finite() {
            return if self.total > 0.0 { 1.0 } else { 0.0 };
        }
        self.time() / d
    }

    /// Moves the playhead to `p` of its current cycle, without callbacks.
    pub fn set_progress(&mut self, p: f64) {
        let d = self.duration();
        if !d.is_finite() {
            return;
        }
        let p = p.clamp(0.0, 1.0);
        let (k, _) = self.cycle_at(self.total);
        let t = if self.yoyo && k % 2 == 1 { 1.0 - p } else { p } * d;
        self.seek_total(k as f64 * (d + f64::from(self.repeat_delay)) + t);
    }

    /// Moves the playhead to `total` (clamped to the timeline), without
    /// callbacks; the next run of `og.tween` renders it.
    pub fn seek_total(&mut self, total: f64) {
        self.total = total.clamp(0.0, self.total_duration());
        self.quiet = true;
        self.dirty = true;
    }

    /// Whether it plays: not paused, and not held at the end it moves
    /// towards.
    pub fn is_active(&self) -> bool {
        !self.paused
            && if self.reversed {
                self.total > 0.0
            } else {
                self.total + EPS < self.total_duration()
            }
    }

    /// Back to its start as if never played (a timeline nested by `.add`
    /// plays from its start on its new parent's clock).
    pub fn rewind(&mut self) {
        self.total = 0.0;
        self.last = None;
        self.last_local = None;
        self.paused = false;
        self.reversed = false;
        self.quiet = false;
        self.dirty = true;
        for c in &mut self.children {
            c.last = None;
            if let Item::Timeline(t) = &mut c.item {
                t.rewind();
            }
        }
    }

    /// The time `position` names, for something lasting `inserting`
    /// seconds. A label it names that does not exist is added at the end,
    /// as GSAP does.
    pub fn resolve(&mut self, position: Option<&Position>, inserting: f64) -> Result<f64, String> {
        let end = self.duration();
        let text = match position {
            None => return Ok(end),
            Some(Position::At(t)) => {
                if !t.is_finite() {
                    return Err(format!("position {t} is not a finite time"));
                }
                return Ok(t.max(0.0));
            }
            Some(Position::Text(s)) => s.trim().to_string(),
        };
        let amount = |s: &str, whole: f64| -> Result<f64, String> {
            let s = s.trim();
            let (n, pct) = match s.strip_suffix('%') {
                Some(n) => (n, true),
                None => (s, false),
            };
            let v: f64 = n
                .trim()
                .parse()
                .ok()
                .filter(|v: &f64| v.is_finite())
                .ok_or_else(|| {
                    format!("position \"{text}\": '{s}' is not a number of seconds or a percentage")
                })?;
            Ok(if pct { v / 100.0 * whole } else { v })
        };
        // An offset after a base: `+=n`, `-=n` (percentages of what is
        // inserted), or after `<` and `>` a signed number (percentages of
        // the recent child).
        let offset = |rest: &str, signed_whole: f64| -> Result<f64, String> {
            let rest = rest.trim();
            if rest.is_empty() {
                Ok(0.0)
            } else if let Some(r) = rest.strip_prefix("+=") {
                amount(r, inserting)
            } else if let Some(r) = rest.strip_prefix("-=") {
                Ok(-amount(r, inserting)?)
            } else {
                amount(rest, signed_whole)
            }
        };
        let at = if let Some(rest) = text.strip_prefix('<') {
            let (start, stop) = self.recent.unwrap_or((0.0, 0.0));
            start + offset(rest, stop - start)?
        } else if let Some(rest) = text.strip_prefix('>') {
            let (start, stop) = self.recent.unwrap_or((end, end));
            stop + offset(rest, stop - start)?
        } else if text.starts_with("+=") || text.starts_with("-=") {
            end + offset(&text, 0.0)?
        } else if let Ok(t) = text.parse::<f64>() {
            if !t.is_finite() {
                return Err(format!("position \"{text}\" is not a finite time"));
            }
            t
        } else {
            let (name, rest) = match text.find("+=").or_else(|| text.find("-=")) {
                Some(i) => (text[..i].trim(), &text[i..]),
                None => (text.as_str(), ""),
            };
            if name.is_empty() {
                return Err(format!(
                    "position \"{text}\" is seconds, \"<\", \">\", \"+=n\", \"-=n\", a label or \"label+=n\""
                ));
            }
            let base = match self.labels.iter().find(|(n, _)| n == name) {
                Some((_, t)) => *t,
                None => {
                    self.labels.push((name.to_string(), end));
                    end
                }
            };
            base + offset(rest, 0.0)?
        };
        Ok(at.max(0.0))
    }

    /// Adds children (one call's: a tween's staggered targets, its
    /// keyframes); they become the recent span.
    pub fn insert(&mut self, children: Vec<Child>) {
        if children.is_empty() {
            return;
        }
        let start = children
            .iter()
            .map(|c| c.start)
            .fold(f64::INFINITY, f64::min);
        let stop = children
            .iter()
            .map(|c| c.start + c.length())
            .fold(f64::NEG_INFINITY, f64::max);
        self.recent = Some((start, stop));
        self.children.extend(children);
        self.refresh_primary_entity();
        self.dirty = true;
    }

    /// Adds or moves label `name` to `at`.
    pub fn add_label(&mut self, name: &str, at: f64) {
        match self.labels.iter_mut().find(|(n, _)| n == name) {
            Some(l) => l.1 = at,
            None => self.labels.push((name.to_string(), at)),
        }
    }

    pub(crate) fn visit_leaves(&self, f: &mut impl FnMut(&Leaf)) {
        for c in &self.children {
            c.visit_leaves(f);
        }
    }

    pub(crate) fn visit_leaves_mut(&mut self, f: &mut impl FnMut(&mut Leaf)) {
        for c in &mut self.children {
            c.visit_leaves_mut(f);
        }
    }

    fn first_entity(&self) -> Option<u64> {
        for c in &self.children {
            if let Some(e) = c.first_entity() {
                return Some(e);
            }
        }
        None
    }

    /// Recomputes and caches the primary target entity (and nested timelines' caches).
    pub(crate) fn refresh_primary_entity(&mut self) {
        for c in &mut self.children {
            if let Item::Timeline(nested) = &mut c.item {
                nested.refresh_primary_entity();
            }
        }
        self.primary_entity = self.first_entity().unwrap_or(0);
    }

    /// Returns `true` when this timeline contains at least one tween leaf and
    /// every leaf's target entity is dead.
    pub(crate) fn all_targets_dead(&self, mut is_alive: impl FnMut(u64) -> bool) -> bool {
        let mut any_leaf = false;
        let mut any_alive = false;
        self.visit_leaves(&mut |leaf| {
            any_leaf = true;
            if is_alive(leaf.target.entity) {
                any_alive = true;
            }
        });
        any_leaf && !any_alive
    }

    /// Bitmask of write buckets referenced by leaves in this timeline.
    pub(crate) fn bucket_mask(&self, buckets: &Buckets) -> u8 {
        let mut mask = 0u8;
        self.visit_leaves(&mut |leaf| {
            mask |= buckets.of(leaf.target.component).bit();
        });
        mask
    }

    /// Drops every tween of `entity` (nested ones too); how many.
    pub(crate) fn drop_entity(&mut self, entity: u64) -> u32 {
        let mut n = 0;
        self.children.retain_mut(|c| match &mut c.item {
            Item::Tween(l) if l.target.entity == entity => {
                n += 1;
                false
            }
            Item::Timeline(t) => {
                n += t.drop_entity(entity);
                true
            }
            _ => true,
        });
        if n > 0 {
            self.refresh_primary_entity();
        }
        n
    }

    /// The entity of the first tween (the time group a top-level timeline
    /// runs in). O(1) via cached `primary_entity`.
    pub(crate) fn entity(&self) -> u64 {
        self.primary_entity
    }
}
