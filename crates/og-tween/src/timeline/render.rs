//! Playhead stepping and child rendering for [`Timeline`], including
//! bucket-filtered passes for mixed-bucket timelines.

use super::{EPS, Io, Item, Timeline};
use crate::{Buckets, WriteBucket};

impl Timeline {
    fn next_total(&self, dt: f32) -> f64 {
        let td = self.total_duration();
        if !self.paused && dt > 0.0 {
            let dir = if self.reversed { -1.0 } else { 1.0 };
            (self.total + f64::from(dt) * f64::from(self.time_scale) * dir).clamp(0.0, td)
        } else {
            self.total
        }
    }

    /// One run of `og.tween` for a single-bucket top-level timeline: the
    /// playhead moves by `dt` and what changed is rendered. `true` when it
    /// completed in this run.
    pub(crate) fn step(&mut self, io: &mut dyn Io, dt: f32) -> bool {
        self.total = self.next_total(dt);
        let mut completed = false;
        if self.last != Some(self.total) || self.dirty {
            // The first render of a timeline still at 0 (paused, or not
            // yet moved) only writes its from() values.
            let events = !self.quiet && !(self.last.is_none() && self.total == 0.0);
            completed = self.render(io, self.total, events, None);
        }
        self.quiet = false;
        self.dirty = false;
        completed
    }

    /// One bucket pass for a mixed-bucket top-level timeline. `Transform`
    /// captures the tick's target playhead; `Transform` and `Visual` render
    /// only their own leaves; `Custom` renders its leaves, fires calls and
    /// timeline-level events, and commits playhead state.
    pub(crate) fn step_mixed(
        &mut self,
        io: &mut dyn Io,
        dt: f32,
        bucket: WriteBucket,
        buckets: &Buckets,
    ) -> bool {
        let to = match bucket {
            WriteBucket::Transform => {
                let target = self.next_total(dt);
                self.pending_mixed_total = Some(target);
                target
            }
            WriteBucket::Visual => self.pending_mixed_total.unwrap_or(self.total),
            WriteBucket::Custom => self.pending_mixed_total.take().unwrap_or(self.total),
        };
        let mut completed = false;
        if self.last != Some(to) || self.dirty {
            let events = !self.quiet && !(self.last.is_none() && to == 0.0);
            completed = self.render(io, to, events, Some((bucket, buckets)));
        }
        if bucket == WriteBucket::Custom {
            self.quiet = false;
            self.dirty = false;
        }
        completed
    }

    /// Renders playhead `to`, sending callbacks when `events`; `true` when
    /// it reached its end going forward. When `filter` is `Some((bucket, _))`,
    /// only leaves belonging to `bucket` are rendered; `WriteBucket::Custom`
    /// also fires `Item::Call` and timeline-level callbacks and commits state.
    pub(crate) fn render(
        &mut self,
        io: &mut dyn Io,
        to: f64,
        events: bool,
        filter: Option<(WriteBucket, &Buckets)>,
    ) -> bool {
        let commit = filter.is_none_or(|(b, _)| b == WriteBucket::Custom);
        let td = self.total_duration();
        let d = self.duration();
        let prev = self.last;
        let forward = prev.is_none_or(|p| to >= p);
        let entity = self.entity();
        let progress = |t: &Timeline, at: f64| -> f32 {
            if d <= 0.0 || !d.is_finite() {
                return if at > 0.0 { 1.0 } else { 0.0 };
            }
            (t.cycle_at(at).1 / d) as f32
        };
        if commit && events && forward && prev.is_none_or(|p| p <= 0.0) && to > 0.0 {
            io.fire(&self.on.start, entity, 0.0);
        }
        // Across one or more cycle boundaries: finish each crossed cycle, then
        // jump to the next cycle's start without callbacks, as GSAP does.
        if let Some(p) = prev
            && d > 0.0
            && d.is_finite()
        {
            let (k0, _) = self.cycle_at(p);
            let (k1, _) = self.cycle_at(to);
            if k1 != k0 {
                let yoyo = self.yoyo;
                let end_of = |k: i64| if yoyo && k % 2 == 1 { 0.0 } else { d };
                let start_of = |k: i64| if yoyo && k % 2 == 1 { d } else { 0.0 };
                if forward {
                    for k in k0..k1 {
                        self.render_local(io, end_of(k), events, filter);
                        if commit && events {
                            io.fire(&self.on.repeat, entity, progress(self, to));
                        }
                        self.render_local(io, start_of(k + 1), false, filter);
                    }
                } else {
                    for k in (k1..k0).rev() {
                        self.render_local(io, start_of(k + 1), events, filter);
                        self.render_local(io, end_of(k), false, filter);
                    }
                }
            }
        }
        let (_, t) = self.cycle_at(to);
        self.render_local(io, t, events, filter);
        if !commit {
            return false;
        }
        self.last = Some(to);
        self.total = to;
        if events {
            io.fire(&self.on.update, entity, progress(self, to));
        }
        let done = forward
            && td.is_finite()
            && td > 0.0
            && to + EPS >= td
            && prev.is_none_or(|p| p + EPS < td);
        if done && events {
            io.fire(&self.on.complete, entity, 1.0);
        }
        done
    }

    /// Renders every child at local time `t`.
    fn render_local(
        &mut self,
        io: &mut dyn Io,
        t: f64,
        events: bool,
        filter: Option<(WriteBucket, &Buckets)>,
    ) {
        let commit = filter.is_none_or(|(b, _)| b == WriteBucket::Custom);
        let back = self.last_local.is_some_and(|p| t < p);
        let n = self.children.len();
        for j in 0..n {
            let i = if back { n - 1 - j } else { j };
            let child = &mut self.children[i];
            let lt = t - child.start;
            match &mut child.item {
                Item::Call(name) => {
                    if !commit {
                        continue;
                    }
                    let crossed = match child.last {
                        None => lt >= 0.0,
                        Some(p) => (p < 0.0 && lt >= 0.0) || (lt < 0.0 && p >= 0.0),
                    };
                    if events && crossed {
                        io.fire(&Some(name.clone()), 0, 1.0);
                    }
                    // A jump that lands exactly on a call leaves it to fire
                    // when the playhead next moves forward over it.
                    child.last = Some(if !events && lt == 0.0 { -EPS } else { lt });
                }
                Item::Tween(leaf) => {
                    if let Some((bucket, buckets)) = filter
                        && buckets.of(leaf.target.component) != bucket
                    {
                        continue;
                    }
                    if child.last.is_none() && lt < 0.0 && !child.immediate {
                        continue;
                    }
                    let len = f64::from(leaf.length());
                    // Below 0: before its start, its start value.
                    let c = if lt < 0.0 { -1.0 } else { lt.min(len) };
                    if child.last == Some(c) {
                        continue;
                    }
                    if !leaf.started && !io.begin(leaf) {
                        child.last = Some(c);
                        continue;
                    }
                    let value = if c < 0.0 {
                        leaf.start
                    } else {
                        leaf.elapsed = c;
                        leaf.value()
                    };
                    io.write(leaf, &value);
                    if events {
                        let entity = leaf.target.entity;
                        let p = child.last;
                        let progress = if len > 0.0 && len.is_finite() {
                            (c.max(0.0) / len) as f32
                        } else {
                            1.0
                        };
                        let from_start = p.is_none_or(|p| p <= 0.0);
                        if from_start
                            && (c > 0.0 || (len == 0.0 && c >= 0.0 && p.is_none_or(|p| p < 0.0)))
                        {
                            io.fire(&child.on.start, entity, progress);
                        }
                        io.fire(&child.on.update, entity, progress);
                        let cycle = |x: f64| {
                            let len = f64::from(leaf.duration + leaf.repeat_delay);
                            if len > 0.0 {
                                (x.max(0.0) / len).floor() as i64
                            } else {
                                0
                            }
                        };
                        if let Some(p) = p
                            && c < len
                            && c > p
                            && cycle(c) > cycle(p)
                        {
                            io.fire(&child.on.repeat, entity, progress);
                        }
                        if c >= len && p.is_none_or(|p| p < len) {
                            io.fire(&child.on.complete, entity, 1.0);
                        }
                    }
                    child.last = Some(c);
                }
                Item::Timeline(tl) => {
                    if child.last.is_none() && lt < 0.0 {
                        continue;
                    }
                    let c = lt.clamp(0.0, tl.total_duration());
                    if child.last == Some(c) && !tl.dirty {
                        continue;
                    }
                    tl.render(io, c, events, filter);
                    if commit {
                        tl.dirty = false;
                        child.last = Some(c);
                    }
                }
            }
        }
        if commit {
            self.last_local = Some(t);
        }
    }
}
