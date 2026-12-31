//! Graph and player clip playback. On a tick that does not pose the
//! skeleton (`posed` false, og.Skeleton.updateEvery), times, markers and
//! root motion advance as they would and no pose is sampled.

use super::*;

/// A clip leaf's playback over this tick, from `phase0` to `phase1`.
#[allow(clippy::too_many_arguments)]
fn phase_leaf<'a>(
    handle: u64,
    clip: &'a ClipAsset,
    binding: &'a Binding,
    grip: &'a [(u32, Quat)],
    looping: bool,
    before: Phase,
    after: Phase,
    wraps: i32,
    weight: f32,
) -> Leaf<'a> {
    let len = clip.duration;
    let at = |p: Phase| {
        if looping {
            p.frac * len
        } else if p.cycles >= 1 {
            len
        } else {
            p.frac * len
        }
    };
    Leaf {
        handle,
        clip,
        binding,
        grip,
        t0: at(before),
        t1: at(after),
        wraps: if looping { wraps } else { 0 },
        weight,
    }
}

/// Reusable per-entity scratch buffers for parallel graph/player evaluation
/// (zero per-layer `Pose` / `Blend` / `Vec` allocations inside `og_lanes`).
pub(super) struct EvalScratch {
    pub accum: Pose,
    pub layer_blend: Blend,
    pub ref_blend: Blend,
    pub player_blend: Blend,
    pub rest_fallback: Pose,
    pub leaves: Vec<(usize, f32)>,
    pub leaders: Vec<Option<(Phase, Phase, i32)>>,
}

impl Default for EvalScratch {
    fn default() -> Self {
        Self {
            accum: Pose::empty(),
            layer_blend: Blend::new(),
            ref_blend: Blend::new(),
            player_blend: Blend::new(),
            rest_fallback: Pose::empty(),
            leaves: Vec::new(),
            leaders: Vec::new(),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn eval_graph(
    pre: &Prefetched,
    e: Entity,
    skel: &SkeletonAsset,
    graph: &GraphAsset,
    comp: &mut AnimationGraph,
    gs: &mut GraphState,
    root: Option<&RootMotion>,
    mesh: u32,
    dt: f32,
    posed: bool,
    events: &mut Vec<Fired>,
    stance: &mut Stance,
    scratch: &mut EvalScratch,
    shown: &[Trs],
) -> Result<(bool, Trs, Option<f32>)> {
    if gs.asset != comp.asset || gs.layers.len() != graph.layers.len() {
        gs.asset = comp.asset;
        gs.layers = graph.layers.iter().map(LayerState::entry).collect();
        gs.cut |= comp.weight > 0.0;
    }
    let params = comp.params();
    let speed = comp.speed.max(0.0);
    let graph_weight = comp.weight.clamp(0.0, 1.0);
    if posed {
        scratch.accum.set_rest(skel);
    }
    let mut delta = Trs::IDENTITY;
    let mut inertialize_dur: Option<f32> = None;
    // Each sync group's phase this tick (before, after, wraps), set by the
    // first layer whose current state is in it.
    scratch.leaders.clear();
    scratch.leaders.resize(graph.sync_groups.len(), None);
    for (li, layer) in graph.layers.iter().enumerate() {
        let ls = &mut gs.layers[li];
        let fired_trans = ls.transition(layer, &params);
        if fired_trans
            && ls.match_feet
            && let Some(at) = pre.nearest_step(layer.states[ls.state as usize].motion, skel, shown)
        {
            ls.phase.frac = at;
        }
        let use_inert = fired_trans && ls.inertialize && ls.fade_duration > 0.0;
        if use_inert {
            inertialize_dur =
                Some(inertialize_dur.map_or(ls.fade_duration, |prev| prev.max(ls.fade_duration)));
            ls.prev = NONE;
            ls.fade = ls.fade_duration;
            ls.inertialize = false;
        }
        let layer_weight = layer.weight(&params);
        gs.cut |= fired_trans && ls.fade_duration <= 0.0 && graph_weight * layer_weight > 0.0;
        // The cross-fade's progress after this tick.
        let alpha = ls.fade_alpha(dt);
        let base = li == 0;
        let leaf_root = if base { root } else { None };
        scratch.layer_blend.reset(posed);
        scratch.ref_blend.reset(posed);
        let layer_blend = &mut scratch.layer_blend;
        let reference = &mut scratch.ref_blend;
        let leaves = &mut scratch.leaves;
        let mut dom = Dominance::new(events.len());
        let mut run_state = |state: usize,
                             phase: &mut Phase,
                             w: f32,
                             follow: Option<(Phase, Phase, i32)>|
         -> Result<(Phase, i32)> {
            let st = &layer.states[state];
            leaves.clear();
            graph.leaves(st.motion, &params, 1.0, leaves);
            let duration = graph.period(st, &params, leaves, |clip| {
                pre.clip(clip)
                    .map(|c| c.duration)
                    .ok_or_else(|| missing(e, "clip", clip))
            })?;
            let (before, wraps) = match follow {
                // A follower plays at its group leader's phase.
                Some((b, a, k)) => {
                    *phase = a;
                    (b, k)
                }
                None => {
                    let before = *phase;
                    let wraps = if duration > 0.0 {
                        phase.advance(dt * speed * st.speed / duration)
                    } else {
                        0
                    };
                    (before, wraps)
                }
            };
            for &(n, lw) in leaves.iter() {
                let Motion::Clip {
                    clip,
                    looping,
                    mirror,
                    ..
                } = graph.nodes[n].motion
                else {
                    continue;
                };
                let mirrored = if mirror {
                    Some(
                        pre.mirrored(clip)?
                            .ok_or_else(|| missing(e, "clip", clip))?,
                    )
                } else {
                    None
                };
                let c = pre.clip(clip).ok_or_else(|| missing(e, "clip", clip))?;
                let b = pre.binding(clip).ok_or_else(|| missing(e, "clip", clip))?;
                let (c, b): (&ClipAsset, &Binding) = match mirrored {
                    Some(m) => (&m.0, &m.1),
                    None => (c, b),
                };
                // Shift both ends so markers, contact probes and root motion
                // cross the same seam as the sampled pose.
                let (mut start, mut end, mut crossings) = (before, *phase, wraps);
                if st.gait {
                    let offset = pre.gait_offset(st.motion, n);
                    crossings += end.advance(offset) - start.advance(offset);
                }
                let leaf = phase_leaf(
                    clip,
                    c,
                    b,
                    // Added to a pose, it would close twice.
                    match layer.mode {
                        LayerMode::Additive => &[],
                        _ => &pre.grip,
                    },
                    looping,
                    start,
                    end,
                    crossings,
                    lw * w * layer_weight * graph_weight,
                );
                dom.leaf(&leaf, lw * w, state as u32, li as u32, events);
                let d = if base {
                    stance.push(((clip, mirror), leaf.t1, lw * w * layer_weight));
                    leaf.delta(skel, leaf_root)
                } else {
                    Trs::IDENTITY
                };
                layer_blend.push_with(d, lw * w, |p| {
                    leaf.pose_into(skel, leaf_root, mesh, leaf.t1, p)
                });
                if layer.mode == LayerMode::Additive {
                    reference.push_with(Trs::IDENTITY, lw * w, |p| {
                        if let Some(r) = pre.reference(clip, mirror) {
                            p.clone_from(r);
                        } else {
                            *p = leaf.reference(skel, mesh);
                        }
                    });
                }
            }
            Ok((before, wraps))
        };
        let (cur, mut cur_phase) = (ls.state as usize, ls.phase);
        if ls.prev != NONE && alpha < 1.0 {
            let (prev, mut prev_phase) = (ls.prev as usize, ls.prev_phase);
            run_state(prev, &mut prev_phase, 1.0 - alpha, None)?;
            ls.prev_phase = prev_phase;
        }
        let group = layer.states[cur].sync;
        let follow = group.and_then(|g| scratch.leaders[g]);
        let (before, wraps) = run_state(cur, &mut cur_phase, alpha, follow)?;
        if let Some(g) = group
            && scratch.leaders[g].is_none()
        {
            scratch.leaders[g] = Some((before, cur_phase, wraps));
        }
        dom.mark(events);
        ls.phase = cur_phase;
        ls.time += dt * speed;
        ls.settle(alpha);
        if posed {
            if scratch.layer_blend.pose.is_none()
                || (layer.mode == LayerMode::Additive && scratch.ref_blend.pose.is_none())
            {
                scratch.rest_fallback.set_rest(skel);
            }
            let layer_pose = scratch
                .layer_blend
                .pose
                .as_ref()
                .unwrap_or(&scratch.rest_fallback);
            let mask = pre.mask(li);
            match (layer.mode, mask) {
                (LayerMode::Override, None) => scratch.accum.lerp_to(layer_pose, layer_weight),
                (LayerMode::Override, Some(m)) => {
                    scratch.accum.lerp_to_masked(layer_pose, layer_weight, m)
                }
                (LayerMode::Additive, _) => {
                    let r = scratch
                        .ref_blend
                        .pose
                        .as_ref()
                        .unwrap_or(&scratch.rest_fallback);
                    match mask {
                        None => scratch.accum.add(layer_pose, r, layer_weight),
                        Some(m) => scratch.accum.add_masked(layer_pose, r, layer_weight, m),
                    }
                }
            }
        }
        if base {
            delta = Trs::IDENTITY.lerp(&scratch.layer_blend.delta, layer_weight);
        }
    }
    if let Some(l) = gs.layers.first() {
        comp.state = l.state;
        comp.state_time = l.time;
    }
    comp.clear_triggers();
    Ok((posed, delta, inertialize_dur))
}

/// Advances clip time `t` by `d` over a clip of `len`: the new time and the wraps.
fn advance_time(t: f32, d: f32, len: f32, looping: bool) -> (f32, i32) {
    let raw = t + d;
    if looping && len > 0.0 {
        let k = (raw / len).floor();
        let mut t1 = raw - k * len;
        if t1 >= len {
            t1 = 0.0;
        }
        if t1 < 0.0 {
            t1 = 0.0;
        }
        (t1, k as i32)
    } else {
        (raw.clamp(0.0, len.max(0.0)), 0)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn eval_player(
    pre: &Prefetched,
    e: Entity,
    skel: &SkeletonAsset,
    comp: &mut AnimationPlayer,
    ps: &mut PlayerState,
    root: Option<&RootMotion>,
    mesh: u32,
    dt: f32,
    posed: bool,
    step_default: f32,
    events: &mut Vec<Fired>,
    stance: &mut Stance,
    scratch: &mut EvalScratch,
) -> Result<Option<(bool, Trs)>> {
    let seek = comp.time != ps.written;
    // The player's own step, else the art contract's (never written back:
    // the component keeps 0, so a look without one plays smooth again).
    let step_fps = if comp.step_fps > 0.0 {
        comp.step_fps
    } else {
        step_default
    };
    if comp.clip != ps.clip {
        if ps.clip != 0 && comp.fade > 0.0 && pre.clip(ps.clip).is_some() {
            ps.prev_clip = ps.clip;
            ps.prev_time = ps.time;
            ps.prev_speed = ps.speed;
            ps.prev_looping = ps.looping;
            ps.fade = 0.0;
            ps.fade_duration = comp.fade;
        } else {
            ps.prev_clip = 0;
            ps.cut |= comp.weight > 0.0;
        }
        ps.clip = comp.clip;
        ps.time = if seek { comp.time } else { 0.0 };
    } else if seek {
        ps.time = comp.time;
        ps.cut |= !ps.sought && comp.weight > 0.0;
    }
    ps.sought = seek;
    ps.speed = comp.speed;
    ps.looping = comp.looping;
    if ps.clip == 0 {
        ps.prev_clip = 0;
        ps.written = comp.time;
        return Ok(None);
    }
    let clip = pre
        .clip(ps.clip)
        .ok_or_else(|| missing(e, "og.AnimationPlayer.clip", ps.clip))?;
    let alpha = if ps.prev_clip != 0 {
        ps.fade += dt;
        if ps.fade_duration > 0.0 && ps.fade < ps.fade_duration {
            ps.fade / ps.fade_duration
        } else {
            1.0
        }
    } else {
        1.0
    };
    // The player decides `weight` of the pose over what the graph left.
    let wt = comp.weight.clamp(0.0, 1.0);
    for s in stance.iter_mut() {
        s.2 *= 1.0 - wt;
    }
    scratch.player_blend.reset(posed);
    let blend = &mut scratch.player_blend;
    let mut dom = Dominance::new(events.len());
    if ps.prev_clip != 0 && alpha < 1.0 {
        let pc = pre
            .clip(ps.prev_clip)
            .ok_or_else(|| missing(e, "clip", ps.prev_clip))?;
        let b = pre
            .binding(ps.prev_clip)
            .ok_or_else(|| missing(e, "clip", ps.prev_clip))?;
        let (t1, wraps) = advance_time(
            ps.prev_time,
            dt * ps.prev_speed,
            pc.duration,
            ps.prev_looping,
        );
        let leaf = Leaf {
            handle: ps.prev_clip,
            clip: pc,
            binding: b,
            grip: &pre.grip,
            t0: ps.prev_time,
            t1,
            wraps,
            weight: (1.0 - alpha) * comp.weight,
        };
        dom.leaf(&leaf, 1.0 - alpha, 0, 0, events);
        let held = stepped(t1, step_fps, pc.duration, ps.prev_looping);
        stance.push(((ps.prev_clip, false), held, (1.0 - alpha) * wt));
        blend.push_with(leaf.delta(skel, root), 1.0 - alpha, |p| {
            leaf.pose_into(skel, root, mesh, held, p)
        });
        ps.prev_time = t1;
    }
    if alpha >= 1.0 {
        ps.prev_clip = 0;
    }
    let b = pre
        .binding(ps.clip)
        .ok_or_else(|| missing(e, "clip", ps.clip))?;
    let (t1, wraps) = advance_time(ps.time, dt * comp.speed, clip.duration, comp.looping);
    let leaf = Leaf {
        handle: ps.clip,
        clip,
        binding: b,
        grip: &pre.grip,
        t0: ps.time,
        t1,
        wraps,
        weight: alpha * comp.weight,
    };
    dom.leaf(&leaf, alpha, 0, 0, events);
    dom.mark(events);
    let held = stepped(t1, step_fps, clip.duration, comp.looping);
    stance.push(((ps.clip, false), held, alpha * wt));
    blend.push_with(leaf.delta(skel, root), alpha, |p| {
        leaf.pose_into(skel, root, mesh, held, p)
    });
    ps.time = t1;
    ps.written = t1;
    comp.time = t1;
    comp.finished = !comp.looping
        && ((comp.speed >= 0.0 && t1 >= clip.duration) || (comp.speed < 0.0 && t1 <= 0.0));
    Ok(blend
        .pushed()
        .then_some((blend.pose.is_some(), blend.delta)))
}
