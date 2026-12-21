//! The Presenter's tick: the inputs it keeps while behind the world, and
//! the step that asks for goals, runs batches and draws poses.

use super::*;

/// og.motion at the world's tick: from the probe's tick gate (before the
/// next tick) and before a frame is drawn. Takes the tick's [`Input`] and
/// steps every tick behind it can (generated motion, then authored
/// performance), stopping where a batch it needs has not come back: the
/// world goes on and a later call goes on from there, the results applied
/// at the ticks they were due as soon as they arrive. True: no tick waits
/// for the model; a frame meanwhile draws the poses of the last tick
/// stepped.
pub(crate) fn step(eng: &Engine) -> bool {
    catch_up(eng, false);
    true
}

/// [`step`], then, natively, every batch the ticks behind need waited for,
/// so the Presenter is at the world's tick: before a capture, a
/// presentation hash or a fork check, whose frames then reproduce run to
/// run. On the web, which cannot wait for the GPU, false while it is still
/// behind: ask again.
pub(crate) fn settle(eng: &Engine) -> bool {
    catch_up(eng, true)
}

/// Takes the world's tick and steps the ticks behind in order, each until
/// it needs what has not come (with `wait`, natively, waited for).
pub(crate) fn catch_up(eng: &Engine, wait: bool) -> bool {
    let Ok((tick, dt)) = eng.world_ref().map(|w| (w.time().tick, w.time().dt())) else {
        return true;
    };
    let mut waiting = false;
    {
        let mut rs = eng.render.borrow_mut();
        let rs = &mut *rs;
        let Some(backend) = rs.backend.as_deref() else {
            return true;
        };
        let p = &mut rs.motion;
        // A probe can step before render, and even re-enter a held tick. Check
        // ownership before polling a flight or accepting a loader's answer.
        if let Some(owner) = &p.device
            && backend.compute().is_none_or(|(device, _)| device != *owner)
        {
            if let Model::Ready(r) = std::mem::take(&mut p.model) {
                let queued = outstanding(&r);
                p.resume = Some((r.motion, queued));
            }
            p.unload();
        }
        if let Some(saved) = p.resume.take() {
            p.model = load(p, eng, Some(backend), wait);
            match &mut p.model {
                Model::Ready(r) => (r.motion, r.queued) = saved,
                Model::Failed(_) => p.forget(),
                _ => {
                    p.resume = Some(saved);
                    waiting = true;
                }
            }
        }
    }
    take(eng, tick, dt);
    if waiting {
        return false;
    }
    loop {
        let Some(input) = eng.render.borrow_mut().motion.behind.pop_front() else {
            return true;
        };
        if !step_tick(eng, &input, wait) {
            eng.render.borrow_mut().motion.behind.push_front(input);
            return false;
        }
    }
}

/// The world's tick as [`Input`], once a tick.
pub(crate) fn take(eng: &Engine, tick: u64, dt: f32) {
    if eng.render.borrow().motion.taken_tick == Some(tick) {
        return;
    }
    let mut agents = seen(eng);
    let goals = lock(&shared(eng)).clone();
    // A family agent is drawn by its family's model, never the humanoid one.
    agents.retain(|a| {
        goals
            .agents
            .get(&a.entity)
            .is_none_or(|g| g.family.is_none())
    });
    let families = family::seen(eng, &goals);
    let sys = eng.state.borrow().anim.clone();
    // og.anim's pose where `fallback` may draw it: an agent looking or reacting.
    let poses = sys.map_or_else(BTreeMap::new, |sys| {
        agents
            .iter()
            .filter(|a| {
                goals
                    .agents
                    .get(&a.entity)
                    .is_some_and(|g| g.performance.looking() || g.performance.reacting())
            })
            .filter_map(|a| Some((a.entity, sys.pose(og_ecs::Entity::from_bits(a.entity))?)))
            .collect()
    });
    let camera = crate::host::api::resource_read_typed::<record::Camera>(eng, "og.Camera")
        .ok()
        .map(|c| c.position)
        .filter(|p| p.is_finite());
    let mut rs = eng.render.borrow_mut();
    for a in &mut agents {
        a.snapped = rs.interp.snapped(a.entity, tick);
    }
    let snap_distance = eng.world_ref().map_or(0.0, |w| {
        crate::present::extract::read_resource::<record::RenderSettings>(&w, rs.settings.as_ref())
            .unwrap_or_default()
            .snap_distance
    });
    let p = &mut rs.motion;
    if !p.behind.is_empty() {
        p.late.0 += 1;
        p.late.1 = p.late.1.max(p.behind.len());
    }
    p.behind.push_back(Input {
        tick,
        dt,
        agents,
        goals,
        poses,
        families,
        snap_distance,
        camera,
    });
    p.taken_tick = Some(tick);
}

/// One tick's step from its [`Input`]: false where it stops for a batch
/// that has not landed (or the weights), to go on from there.
pub(crate) fn step_tick(eng: &Engine, input: &Input, wait: bool) -> bool {
    let (tick, dt) = (input.tick, input.dt);
    let (agents, goals) = (&input.agents, &input.goals);
    let now = tick as f64 * f64::from(dt);
    let batch_ticks = if dt > 0.0 {
        (BATCH_SECONDS / dt).ceil() as u64
    } else {
        1
    };
    let due = tick + batch_ticks;
    let (sys, physics_query) = {
        let st = eng.state.borrow();
        let q = st.physics.as_ref().and_then(|ph| ph.tick_query().ok());
        (st.anim.clone(), q)
    };
    let mut rs = eng.render.borrow_mut();
    let rs = &mut *rs;
    let p = &mut rs.motion;
    // A held step goes on where it stopped; anything else is the tick's
    // first call.
    let resume = p.held.take().filter(|_| p.stepped == Some(tick));
    let elapsed = match resume {
        Some(h) => h.elapsed,
        None => {
            // What the tick waits for comes first, before anything of it
            // changes. An agent waits for the weights: the tick the model
            // starts at is then the agent's, never the load's wall time.
            let loadable =
                |m: &Model| matches!(m, Model::Unloaded | Model::Waiting(_) | Model::Loading(_));
            let loaded = !agents.is_empty() && loadable(&p.model);
            if loaded {
                p.model = load(p, eng, rs.backend.as_deref(), false);
                if matches!(p.model, Model::Loading(_)) {
                    if !wait || cfg!(target_arch = "wasm32") {
                        return false;
                    }
                    p.model = load(p, eng, rs.backend.as_deref(), true);
                }
            }
            // The batch runs a slice a tick; its frames are taken at its
            // tick, however soon it landed, and waited for then.
            if !agents.is_empty()
                && let Model::Ready(r) = &mut p.model
            {
                run_flights(r, tick, |_, _| false, false, &mut p.errors);
                if !settle_batches(r, tick, None, wait, &mut p.errors) {
                    return false;
                }
            }
            // The tick before's palettes and node transforms, which display
            // frames until the next tick blend from.
            p.previous = p.stepped.map(|t| (t, std::mem::take(&mut p.palettes)));
            p.previous_nodes = p.stepped.map(|t| (t, std::mem::take(&mut p.nodes)));
            p.stepped = Some(tick);
            p.generated.clear();
            // The family agents, once a tick: their models step on the CPU
            // from the tick's inputs alone, never waiting.
            // An embodied agent is posed by its simulated body, not a model.
            let is_embodied = |a: &&family::FamilySeen| {
                goals
                    .agents
                    .get(&a.entity)
                    .and_then(|g| g.family.as_ref())
                    .is_some_and(|f| !f.policy.is_empty() || !f.body.is_empty())
            };
            let bodies: Vec<family::FamilySeen> = input
                .families
                .iter()
                .filter(|a| is_embodied(a))
                .cloned()
                .collect();
            let mut lines = Vec::new();
            embodied::step(
                eng,
                &mut p.bodies,
                &mut lines,
                &mut p.body_failures,
                (&bodies, goals),
                dt,
            );
            family::step(
                eng,
                &mut p.families,
                &mut p.palettes,
                &mut p.nodes,
                &mut p.generated,
                &mut lines,
                &mut p.family_failures,
                &p.bodies,
                (&input.families, goals, sys.as_ref()),
                (physics_query.as_ref(), input.camera, tick),
                dt,
            );
            for l in lines {
                rs.geo.draw_lines(tick, l);
            }
            // The model loads as soon as the bundle declares it (a game
            // that uses og.motion), before any agent needs it.
            if agents.is_empty() && !p.wanted && !declares(eng) {
                p.agents.clear();
                return true;
            }
            if !loaded && loadable(&p.model) {
                p.model = load(p, eng, rs.backend.as_deref(), false);
            }
            if agents.is_empty() {
                p.agents.clear();
                return true;
            }
            let elapsed = p.clock.map_or(0.0, |c| (now - c).clamp(0.0, 0.25)) as f32;
            p.clock = Some(now);
            elapsed
        }
    };
    let Model::Ready(r) = &mut p.model else {
        fallback(eng, p, agents, goals, sys.as_ref(), &input.poses);
        return true;
    };
    let mut stats = (p.batches, p.last_batch, std::mem::take(&mut p.taken));
    if resume.is_none() {
        step_goals(
            eng,
            &mut p.agents,
            r,
            agents,
            goals,
            sys.as_ref(),
            (elapsed, now, tick, due, input.snap_distance),
            &mut stats,
            &mut p.errors,
        );
    }
    let first = resume.map_or(0, |h| h.agent);
    for (k, a) in agents.iter().enumerate().skip(first) {
        let s = p.agents.get_mut(&a.entity).expect("added above");
        // Resumed: this agent's clock has moved and its frames were taken;
        // the step stopped at its wait.
        let mut waiting = resume.filter(|h| h.agent == k).map(|h| h.tries);
        let mut tries = waiting.unwrap_or(0);
        if waiting.is_none() {
            // Frames played faster or slower than the model's rate are due
            // that much sooner or later: the goals' clocks move with them.
            let warp = s.warp_for(elapsed);
            for g in &mut s.issued {
                g.start += f64::from((1.0 - warp) * elapsed);
            }
            if s.clip.is_none() {
                s.phase += elapsed * RATE * warp;
                if s.prev.is_none() {
                    s.phase = 0.0;
                }
            }
        }
        while tries < 3 {
            if waiting.take().is_none() {
                while s.clip.is_none() && (s.next.is_none() || s.phase >= 1.0) {
                    let Some(f) = s.pending.pop_front().or_else(|| r.motion.pop(s.character))
                    else {
                        break;
                    };
                    if s.prev.is_none() {
                        s.prev = Some(f);
                    } else if s.next.is_none() {
                        s.next = Some(f);
                    } else {
                        s.prev = s.next;
                        s.next = Some(f);
                        s.phase -= 1.0;
                    }
                }
                let starved = match &s.clip {
                    Some(clip) => {
                        (clip.drawn.floor() as usize + 1) >= clip.frames.len()
                            && s.pending.is_empty()
                            && r.motion.queued(s.character) == 0
                    }
                    None => s.prev.is_none() || s.next.is_none() || s.phase >= 1.0,
                };
                // The generated motion is drawn, never a gap: an agent that
                // ran out waits for the batch outstanding. Until its first
                // frames land it shows authored playback or library idle.
                if !(starved && r.awaits(s.character) && s.prev.is_some()) {
                    break;
                }
            }
            if !settle_batches(r, tick, Some(s.character), wait, &mut p.errors) {
                p.held = Some(Held {
                    agent: k,
                    tries,
                    elapsed,
                });
                (p.batches, p.last_batch, p.taken) = stats;
                return false;
            }
            decode(r, &mut stats, tick, Some(s.character));
            start_flights(r, due);
            tries += 1;
        }
        if let Some(prev) = s.prev {
            // Goals before the drawn frame's are done with (ids ascend).
            while s.issued.front().is_some_and(|g| g.id < prev.tag) {
                s.issued.pop_front();
            }
        }
        jump_clip(&mut r.motion, s, goals.agents.get(&a.entity), elapsed);
        s.count_wait();
        if s.clip.is_none() && (s.next.is_none() || s.phase >= 1.0) {
            s.phase = s.phase.min(1.0);
        }
        if let Some(sys) = sys.as_ref()
            && let Some((m, node_mats)) =
                palette(r, a, s, goals, sys, physics_query.as_ref(), elapsed)
        {
            p.palettes.insert(a.entity, m);
            p.nodes.insert(a.entity, node_mats);
            if s.prev.is_none() {
                continue;
            }
            s.shown += 1;
            p.generated.insert(a.entity);
            if r.startup.first_palette_delay_ms.is_none() {
                r.startup.first_palette_delay_ms =
                    r.startup.inference_finished_at.map(|at| now_ms() - at);
            }
        }
    }
    start_flights(r, due);
    (p.batches, p.last_batch, p.taken) = stats;
    fallback(eng, p, agents, goals, sys.as_ref(), &input.poses);
    true
}

/// A tick's first call ([`step`]): the batch due now decoded, every agent
/// added or kept, the model's goals asked for, the next batch started.
#[allow(clippy::too_many_arguments)]
pub(crate) fn step_goals(
    eng: &Engine,
    shown: &mut BTreeMap<u64, Shown>,
    r: &mut Ready,
    agents: &[Seen],
    goals: &Goals,
    sys: Option<&og_anim::AnimationSystem>,
    (elapsed, now, tick, due, snap_distance): (f32, f64, u64, u64, f32),
    stats: &mut Stats,
    errors: &mut Vec<String>,
) {
    decode(r, stats, tick, None);
    shown.retain(|e, _| agents.iter().any(|a| a.entity == *e));
    for a in agents {
        let s = shown.entry(a.entity).or_insert_with(|| {
            let idle = r.library.frames(0);
            let placed = Goal::placed(
                idle,
                [a.position.x, a.position.z],
                facing::heading(a.rotation),
            );
            let mut recent = [placed.targets[0]; 4];
            for (k, t) in placed.targets.iter().take(4).enumerate() {
                recent[k] = *t;
            }
            Shown::new(r.motion.add(recent), a)
        });
        if s.skeleton != a.skeleton || s.rig != a.settings.rig {
            s.skeleton = a.skeleton;
            s.rig = a.settings.rig;
            s.failure = None;
            s.retarget = None;
            s.target = sys.and_then(|sys| {
                match crate::bind::anim::humanoid_of(eng, sys, a.skeleton, a.settings.rig, "agent")
                {
                    Ok(target) => Some(target),
                    Err(error) => {
                        s.failure = Some(error.clone());
                        errors.push(format!("agent {}: {error}", a.entity));
                        None
                    }
                }
            });
            let legs = s.target.as_ref().map_or(Vec::new(), |(t, m)| {
                let rest = t.model_space(&t.rest_pose());
                [(14usize, 0usize), (18, 2)]
                    .iter()
                    .filter(|(b, _)| (0..3).all(|k| m.nodes[b + k] != NONE))
                    .map(|&(b, contact)| Leg {
                        chain: [m.nodes[b], m.nodes[b + 1], m.nodes[b + 2]],
                        contact,
                        rest: rest[m.nodes[b + 2] as usize].translation.y,
                    })
                    .collect()
            });
            s.planter = Planter::new(legs);
        }
        s.moved(&mut r.motion, a, elapsed, snap_distance);
        let serial = goals.agents.get(&a.entity).map_or(0, |g| g.serial);
        // At least the agent's lookahead, and enough to cover two batches'
        // latency (sliced across frames, 0.5 to 0.6 s for 16 agents): one
        // batch runs at a time, so a goal asked for while another is on its
        // way waits for it, then for its own.
        let ahead = a.settings.lookahead.max(2.0 * BATCH_SECONDS);
        // On the CPU each agent's generation is its own batch: one playing
        // faster than the model's rate asks that much sooner.
        let lookahead = match r.compute {
            Compute::Cpu(_) => (ahead * RATE * s.warp.max(1.0)).ceil() as usize,
            Compute::Gpu { .. } => (ahead * RATE) as usize,
        };
        // A non-driven agent (moved by game code or a character controller)
        // has no simulation goal transition to bump `serial`, so a switch
        // between standing and moving (or walk and run) trims stale queued
        // frames to one batch's latency and cancels any stale in-flight goal.
        if !a.settings.drive && s.clip.is_none() {
            let (_, _, want_pose, _, _) = predict(goals, a, s, r.motion.context(s.character), 0.0);
            let stale = s
                .issued
                .back()
                .is_some_and(|i| i.pose != want_pose && (is_gait(i.pose) || is_gait(want_pose)));
            if stale {
                let keep = ((BATCH_SECONDS * RATE).ceil() as usize).saturating_sub(s.pending.len());
                let mut recent: Vec<Pose> = s
                    .prev
                    .iter()
                    .chain(&s.next)
                    .chain(&s.pending)
                    .map(|f| f.pose)
                    .collect();
                if recent.is_empty() {
                    let placed = Goal::placed(
                        r.library.frames(0),
                        [a.position.x, a.position.z],
                        facing::heading(a.rotation),
                    );
                    recent.extend(placed.targets.into_iter().take(4));
                }
                let last_tag = r
                    .motion
                    .trim(s.character, keep, &recent)
                    .or_else(|| s.pending.back().map(|f| f.tag))
                    .or_else(|| s.next.map(|f| f.tag))
                    .or_else(|| s.prev.map(|f| f.tag));
                match last_tag {
                    Some(tag) => s.issued.retain(|i| i.id <= tag),
                    None => s.issued.clear(),
                }
                s.requested = None;
            }
        }
        if serial != s.serial
            || (r.motion.goals(s.character) == 0 && s.ahead(&r.motion) < lookahead.max(1))
        {
            let queued = s.ahead(&r.motion) as f32 / (RATE * s.warp);
            let (at, h, pose, seconds, velocity) =
                predict(goals, a, s, r.motion.context(s.character), queued);
            // A walk or run is reached in passing, at the simulation's
            // velocity there, and keeps time by its distance; forced short,
            // the model crawled into a run. A pose (jump, crouch, wave) is
            // reached standing and has no distance to keep time by: its
            // length is the segment's.
            let frames = r.library.frames(pose);
            let mut goal = if is_gait(pose) {
                Goal::travelling(frames, [at.x, at.z], h, [velocity.x, velocity.z])
            } else {
                Goal::placed(frames, [at.x, at.z], h)
            };
            if !is_gait(pose) {
                goal.token_counts = token_counts(seconds);
            }
            if serial != s.serial {
                s.serial = serial;
                s.reconcile_request(&mut r.motion, &goal);
            }
            if r.motion.goals(s.character) != 0 || s.ahead(&r.motion) >= lookahead.max(1) {
                continue;
            }
            s.requested = Some(goal.clone());
            goal.tag = s.next_id;
            s.issued.push_back(Issued {
                id: s.next_id,
                pose,
                start: now + f64::from(queued),
            });
            s.next_id += 1;
            r.motion.push(s.character, goal);
        }
    }
    start_flights(r, due);
}
