//! Per-tick tween execution across the three write-bucketed systems.

use crate::buckets::{Buckets, NodeBucket, WriteBucket};
use crate::leaf::{Lane, Leaf, TweenVec, quat_mul, quat_normalize};
use crate::state::{State, lock};
use crate::{Group, GroupKind, Node, TweenCompleted, TweenEvent, timeline};
use og_core::{Error, ErrorKind, Result, Str64};
use og_ecs::{Entity, SchemaId, SystemContext};
use std::sync::Mutex;

/// Captures a leaf's start and end from its target's current value (its
/// first write); `Ok(false)` when the target is gone.
fn begin_leaf(ctx: &SystemContext<'_>, leaf: &mut Leaf, buf: &mut Vec<u8>) -> Result<bool> {
    if !target_bytes_into(ctx, leaf, buf)? {
        return Ok(false);
    }
    let Some(current) = leaf.target.read(buf) else {
        return Ok(false);
    };
    leaf.start = match &leaf.from {
        Some(f) => leaf.widen(f),
        None => current,
    };
    let to = leaf.widen(&leaf.to);
    leaf.end = if leaf.relative {
        if leaf.target.lane == Lane::Quat && leaf.start.len == 4 && to.len == 4 {
            let s = quat_normalize(leaf.start.lanes);
            let d = quat_normalize(to.lanes);
            TweenVec {
                lanes: quat_mul(d, s),
                len: 4,
            }
        } else {
            let n = leaf.start.len.min(to.len).min(4) as usize;
            let mut lanes = [0.0; 4];
            for i in 0..n {
                lanes[i] = leaf.start.lanes[i] + to.lanes[i];
            }
            TweenVec {
                lanes,
                len: n as u8,
            }
        }
    } else {
        to
    };
    leaf.started = true;
    Ok(true)
}

fn target_bytes_into(ctx: &SystemContext<'_>, leaf: &Leaf, buf: &mut Vec<u8>) -> Result<bool> {
    let e = Entity::from_bits(leaf.target.entity);
    let id = SchemaId::from_index(leaf.target.component);
    if !ctx.is_alive(e) {
        return Ok(false);
    }
    match ctx.get_bytes_into(e, id, buf) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == ErrorKind::Access => Err(e),
        Err(_) => Ok(false),
    }
}

/// Writes `value` into a leaf's target; `Ok(false)` when it is gone.
fn write_leaf(
    ctx: &SystemContext<'_>,
    leaf: &Leaf,
    value: &TweenVec,
    buf: &mut Vec<u8>,
) -> Result<bool> {
    if !target_bytes_into(ctx, leaf, buf)? {
        return Ok(false);
    }
    leaf.target.write(buf, value);
    let e = Entity::from_bits(leaf.target.entity);
    ctx.set_bytes(e, SchemaId::from_index(leaf.target.component), buf)?;
    Ok(true)
}

/// Advances a leaf by `dt` and writes its value; `Ok(true)` when it has
/// ended. Clears `alive` when its target is gone.
fn step_leaf(
    ctx: &SystemContext<'_>,
    leaf: &mut Leaf,
    dt: f32,
    alive: &mut bool,
    buf: &mut Vec<u8>,
) -> Result<bool> {
    leaf.elapsed += f64::from(dt);
    // A tween with an explicit `from` holds it through its delay (a preset's
    // impact shows on the tick it starts, even inside a hit stop); one
    // without waits untouched, taking the field's value when it starts.
    let waiting = leaf.elapsed + 1e-6 < f64::from(leaf.delay);
    if waiting && leaf.from.is_none() {
        return Ok(false);
    }
    if !leaf.started && !begin_leaf(ctx, leaf, buf)? {
        *alive = false;
        return Ok(false);
    }
    let value = if waiting { leaf.start } else { leaf.value() };
    if !write_leaf(ctx, leaf, &value, buf)? {
        *alive = false;
        return Ok(false);
    }
    Ok(!waiting && leaf.at_end())
}

/// A timeline's reads, writes and callbacks in one run of `og.tween`.
struct WorldIo<'a, 'b> {
    ctx: &'a SystemContext<'b>,
    tween: u64,
    tag: u32,
    events: &'a mut Vec<TweenEvent>,
    buf: &'a mut Vec<u8>,
    error: Option<Error>,
}

impl timeline::Io for WorldIo<'_, '_> {
    fn begin(&mut self, leaf: &mut Leaf) -> bool {
        match begin_leaf(self.ctx, leaf, self.buf) {
            Ok(ok) => ok,
            Err(e) => {
                self.error.get_or_insert(e);
                false
            }
        }
    }

    fn write(&mut self, leaf: &Leaf, value: &TweenVec) {
        if let Err(e) = write_leaf(self.ctx, leaf, value, self.buf) {
            self.error.get_or_insert(e);
        }
    }

    fn fire(&mut self, name: &Option<String>, entity: u64, progress: f32) {
        let Some(name) = name.as_deref().filter(|n| !n.is_empty()) else {
            return;
        };
        // Names are checked when they are given (at most 63 bytes).
        let name = Str64::new(name).unwrap_or_default();
        self.events.push(TweenEvent {
            tween: self.tween,
            entity,
            name,
            progress,
            tag: self.tag,
        });
    }
}

/// Advances a single-bucket group; `Ok(true)` when its last run ended.
fn step_group(
    ctx: &SystemContext<'_>,
    g: &mut Group,
    dt: f32,
    alive: &mut bool,
    buf: &mut Vec<u8>,
) -> Result<bool> {
    let done = match g.kind {
        GroupKind::Parallel => {
            let mut all = true;
            for c in g.children.iter_mut() {
                if c.ended() {
                    continue;
                }
                all &= step_leaf(ctx, c, dt, alive, buf)?;
                if !*alive {
                    return Ok(false);
                }
            }
            all
        }
        GroupKind::Sequence => {
            let mut left = dt;
            while let Some(c) = g.children.get_mut(g.current as usize) {
                if !step_leaf(ctx, c, left, alive, buf)? || !*alive {
                    break;
                }
                left = (c.elapsed - f64::from(c.length())).max(0.0) as f32;
                g.current += 1;
                if left <= 0.0 {
                    break;
                }
            }
            g.current as usize >= g.children.len()
        }
    };
    finish_group_run(g, done)
}

/// Advances one bucket pass of a mixed-bucket group; only the final
/// (`WriteBucket::Custom`) pass commits completion or loop resets.
fn step_group_mixed(
    ctx: &SystemContext<'_>,
    g: &mut Group,
    dt: f32,
    bucket: WriteBucket,
    buckets: &Buckets,
    alive: &mut bool,
    buf: &mut Vec<u8>,
) -> Result<bool> {
    if bucket == WriteBucket::Transform {
        g.aborted = false;
        if g.kind == GroupKind::Sequence {
            g.carry_dt += dt;
        }
    }
    if g.aborted {
        if bucket == WriteBucket::Custom {
            *alive = false;
            g.aborted = false;
            g.carry_dt = 0.0;
        }
        return Ok(false);
    }
    match g.kind {
        GroupKind::Parallel => {
            for c in g.children.iter_mut() {
                if buckets.of(c.target.component) != bucket || c.ended() {
                    continue;
                }
                let mut child_alive = true;
                step_leaf(ctx, c, dt, &mut child_alive, buf)?;
                if !child_alive {
                    g.aborted = true;
                    break;
                }
            }
            if bucket != WriteBucket::Custom {
                return Ok(false);
            }
            if g.aborted {
                *alive = false;
                g.aborted = false;
                return Ok(false);
            }
            let all = g.children.iter().all(Leaf::ended);
            finish_group_run(g, all)
        }
        GroupKind::Sequence => {
            let mut left = g.carry_dt;
            while left > 0.0
                && let Some(c) = g.children.get_mut(g.current as usize)
            {
                if buckets.of(c.target.component) != bucket {
                    break;
                }
                let mut child_alive = true;
                let ended = step_leaf(ctx, c, left, &mut child_alive, buf)?;
                if !child_alive {
                    g.aborted = true;
                    break;
                }
                if !ended {
                    left = 0.0;
                    break;
                }
                left = (c.elapsed - f64::from(c.length())).max(0.0) as f32;
                g.current += 1;
            }
            g.carry_dt = left;
            if bucket != WriteBucket::Custom {
                return Ok(false);
            }
            if g.aborted {
                *alive = false;
                g.aborted = false;
                g.carry_dt = 0.0;
                return Ok(false);
            }
            let done = g.current as usize >= g.children.len();
            if done {
                g.carry_dt = 0.0;
            }
            finish_group_run(g, done)
        }
    }
}

fn finish_group_run(g: &mut Group, done: bool) -> Result<bool> {
    if done && (g.loops < 0 || (g.runs as i32) < g.loops) {
        // Again over the same spans: each child keeps the start and end it
        // resolved in the first run.
        g.runs += 1;
        for c in &mut g.children {
            c.elapsed = 0.0;
        }
        g.current = 0;
        return Ok(false);
    }
    Ok(done)
}

fn node_has_pending_grant(node: &Node, buckets: &Buckets) -> bool {
    if buckets.pending.is_empty() {
        return false;
    }
    let mut pending = false;
    node.visit_leaves(&mut |l| {
        if buckets.is_pending(l.target.component) {
            pending = true;
        }
    });
    pending
}

pub(crate) fn run(
    ctx: &mut SystemContext<'_>,
    shared: &Mutex<State>,
    buckets: &Mutex<Buckets>,
    bucket: WriteBucket,
) -> Result<()> {
    let mut st = lock(shared);
    if st.running.is_empty() {
        return Ok(());
    }
    let buckets = buckets.lock().unwrap_or_else(|e| e.into_inner());
    let scaled = ctx.scaled_dt();
    let raw = ctx.time().dt();
    let groups = ctx.time_groups();
    let mut ended: Vec<u64> = Vec::new();
    let mut completed: Vec<TweenCompleted> = Vec::new();
    let mut events: Vec<TweenEvent> = Vec::new();
    let mut scratch_bytes: Vec<u8> = Vec::new();
    for (&handle, r) in st.running.iter_mut() {
        if node_has_pending_grant(&r.node, &buckets) {
            continue;
        }
        let node_bucket = r.node.bucket(&buckets);
        let mixed = match node_bucket {
            NodeBucket::Single(b) if b == bucket => false,
            NodeBucket::Single(_) => continue,
            NodeBucket::Mixed => true,
        };
        let entity = r.node.entity();
        // A scaled tween also runs at its target's time group's pace.
        let dt = if r.unscaled {
            raw
        } else {
            ctx.group_dt(groups.as_ref(), Entity::from_bits(entity), scaled)
        };
        let mut alive = true;
        let done = match &mut r.node {
            Node::Leaf(l) => step_leaf(ctx, l, dt, &mut alive, &mut scratch_bytes)?,
            Node::Group(g) => {
                if mixed {
                    step_group_mixed(ctx, g, dt, bucket, &buckets, &mut alive, &mut scratch_bytes)?
                } else {
                    step_group(ctx, g, dt, &mut alive, &mut scratch_bytes)?
                }
            }
            Node::Timeline(t) => {
                let commit = !mixed || bucket == WriteBucket::Custom;
                if commit && t.all_targets_dead(|e| ctx.is_alive(Entity::from_bits(e))) {
                    alive = false;
                    false
                } else {
                    let mut io = WorldIo {
                        ctx,
                        tween: handle,
                        tag: r.tag,
                        events: &mut events,
                        buf: &mut scratch_bytes,
                        error: None,
                    };
                    let done = if mixed {
                        t.step_mixed(&mut io, dt, bucket, &buckets)
                    } else {
                        t.step(&mut io, dt)
                    };
                    if let Some(e) = io.error {
                        return Err(e);
                    }
                    if commit && t.all_targets_dead(|e| ctx.is_alive(Entity::from_bits(e))) {
                        alive = false;
                        false
                    } else if commit && done && !t.auto_kill {
                        // A timeline with `auto_kill == false` stays when it
                        // completes (to be reversed, restarted or extended).
                        completed.push(TweenCompleted {
                            tween: handle,
                            entity,
                            tag: r.tag,
                        });
                        continue;
                    } else {
                        done
                    }
                }
            }
        };
        if !alive {
            ended.push(handle);
        } else if done {
            ended.push(handle);
            completed.push(TweenCompleted {
                tween: handle,
                entity,
                tag: r.tag,
            });
        }
    }
    for h in ended {
        st.running.remove(&h);
    }
    drop(buckets);
    drop(st);
    for e in events {
        ctx.send(e)?;
    }
    for c in completed {
        ctx.send(c)?;
    }
    Ok(())
}
