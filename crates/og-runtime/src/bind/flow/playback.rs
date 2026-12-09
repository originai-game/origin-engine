use super::*;

/// Registers og.flow on a world that names its records
/// (`crate::engine::lazy`): its system, just before og.timeline.
pub(crate) fn enable(world: &mut World, mount: crate::engine::Mount<'_>) -> og_core::Result<()> {
    if world.systems().contains(&SYSTEM) || RECORDS.iter().any(|r| world.id_by_name(r).is_err()) {
        // The last of og.flow's records to register schedules it.
        return Ok(());
    }
    // og.VideoPlayer is registered first (crate::engine::lazy's NEEDS).
    let engine_id = mount.id;
    let st = mount.modules.flow.clone();
    let mut writes: Vec<String> = RECORDS.iter().map(|s| s.to_string()).collect();
    writes.extend([TIMELINE.to_string(), PLAYER.to_string(), AUDIO.to_string()]);
    world.add_system(
        SystemDesc {
            name: SYSTEM.into(),
            writes,
            queries: vec![
                QueryDesc {
                    write: vec![FLOW.into()],
                    ..QueryDesc::default()
                },
                QueryDesc {
                    write: vec![DECK.into()],
                    ..QueryDesc::default()
                },
            ],
            ..Default::default()
        },
        move |ctx| system(ctx, engine_id, &st),
    )?;
    world.move_system_before(SYSTEM, crate::bind::timeline::TIMELINE_SYSTEM)
}

fn system(ctx: &mut SystemContext<'_>, engine_id: u32, st: &ModuleState) -> og_core::Result<()> {
    let Ok(eng) = engine(engine_id) else {
        return Ok(());
    };
    let r = Recs {
        flow: rec(ctx, &eng, FLOW)?,
        deck: rec(ctx, &eng, DECK)?,
        timeline: rec(ctx, &eng, TIMELINE)?,
        player: rec(ctx, &eng, PLAYER)?,
        audio: rec(ctx, &eng, AUDIO)?,
    };
    let (ops, gestures) = {
        let mut rt = lock(st);
        (
            std::mem::take(&mut rt.saved.ops),
            std::mem::take(&mut rt.saved.gestures),
        )
    };
    let mut flows: Vec<Entity> = Vec::new();
    for a in ctx.query_with(&QueryDesc {
        write: vec![FLOW.into()],
        ..QueryDesc::default()
    })? {
        flows.extend_from_slice(a.entities());
    }
    let mut decks: Decks = Vec::new();
    let mut ids: Vec<Entity> = Vec::new();
    for a in ctx.query_with(&QueryDesc {
        write: vec![DECK.into()],
        ..QueryDesc::default()
    })? {
        ids.extend_from_slice(a.entities());
    }
    for e in ids {
        let d: record::FlowDeck = r.deck.1.read(&ctx.get_bytes(e, r.deck.0)?).map_err(bad)?;
        decks.push((e, d));
    }
    decks.sort_by_key(|(e, _)| e.to_bits());
    flows.sort_by_key(|e| e.to_bits());
    let mut views = BTreeMap::new();
    let mut suppressed = BTreeSet::new();
    for f in flows {
        let key = f.to_bits();
        let mine: Decks = decks
            .iter()
            .filter(|(_, d)| d.flow == key)
            .cloned()
            .collect();
        let mine_ops: Vec<Op> = ops
            .iter()
            .filter(|(k, _)| *k == key)
            .map(|(_, o)| o.clone())
            .collect();
        let mine_gestures: Vec<FlowGestureDesc> = gestures
            .iter()
            .filter(|(k, _)| *k == key)
            .map(|(_, g)| g.clone())
            .collect();
        if let Some((shown, sup)) = tick(ctx, &eng, st, &r, f, mine, &mine_ops, &mine_gestures)? {
            if let Some(p) = sup {
                suppressed.insert(p);
            }
            views.insert(key, shown);
        }
    }
    crate::bind::timeline::set_suppressed(engine_id, suppressed);
    lock(st).views = views;
    Ok(())
}

/// What a deck's og.Timeline and og.VideoPlayer showed last tick: its
/// time, whether it played, and the player's texture.
fn deck_state(ctx: &SystemContext<'_>, r: &Recs, e: Entity) -> og_core::Result<(f32, bool, u64)> {
    let t: record::Timeline = r
        .timeline
        .1
        .read(&ctx.get_bytes(e, r.timeline.0)?)
        .map_err(bad)?;
    let p: record::VideoPlayer = r
        .player
        .1
        .read(&ctx.get_bytes(e, r.player.0)?)
        .map_err(bad)?;
    Ok((t.time, t.playing, p.texture))
}

/// Puts node `id`'s segment on `deck`: playing from 0, or in pre-roll
/// (og.Timeline.preroll), where og.timeline has the deck's player hold the
/// segment's first frame and shows nothing of it.
#[allow(clippy::too_many_arguments)]
fn load_deck(
    ctx: &mut SystemContext<'_>,
    r: &Recs,
    deck: Entity,
    id: u32,
    node: &Node,
    playing: bool,
    speed: f32,
    preroll: bool,
) -> og_core::Result<()> {
    patch(
        ctx,
        &r.timeline,
        deck,
        json!({
            "asset": node.timeline as f64,
            "time": 0.0,
            "playing": playing,
            "loop": false,
            "loopStart": 0.0,
            "loopEnd": 0.0,
            "speed": speed,
            "preroll": preroll,
        }),
    )?;
    patch(ctx, &r.audio, deck, json!({ "volume": 1.0 }))?;
    patch(ctx, &r.deck, deck, json!({ "node": id }))
}

/// Lets go of a deck: no segment, its player and audio stopped.
fn free_deck(ctx: &mut SystemContext<'_>, r: &Recs, deck: Entity) -> og_core::Result<()> {
    patch(
        ctx,
        &r.timeline,
        deck,
        json!({
            "asset": 0.0,
            "time": 0.0,
            "playing": false,
            "loop": false,
            "loopStart": 0.0,
            "loopEnd": 0.0,
            "preroll": false,
        }),
    )?;
    patch(
        ctx,
        &r.player,
        deck,
        json!({ "video": 0.0, "playing": false }),
    )?;
    patch(
        ctx,
        &r.audio,
        deck,
        json!({ "playing": false, "volume": 1.0 }),
    )?;
    patch(ctx, &r.deck, deck, json!({ "node": 0 }))
}

/// Records captions newly shown on `deck` into the flow's transcript backlog
/// directly from `timeline` at time `t` (deterministic across save/restore).
fn record_captions(
    eng: &Engine,
    st: &ModuleState,
    flow_key: u64,
    deck_bits: u64,
    timeline: u64,
    node_title: &str,
    t: f32,
) -> bool {
    let caps = crate::bind::timeline::captions_at(eng.id, timeline, deck_bits, t);
    let speaking = !caps.is_empty();
    let mut rt = lock(st);
    let h = rt.saved.history.entry(flow_key).or_default();
    let mut cur_ids = BTreeSet::new();
    for cap in caps {
        cur_ids.insert(cap.id.clone());
        if !h.last_caption_ids.contains(&cap.id) {
            h.push(
                node_title.to_string(),
                cap.speaker,
                cap.text,
                cap.spans,
                false,
            );
        }
    }
    h.last_caption_ids = cur_ids;
    speaking
}

#[allow(clippy::too_many_arguments)]
fn tick(
    ctx: &mut SystemContext<'_>,
    eng: &Engine,
    st: &ModuleState,
    r: &Recs,
    f: Entity,
    mut decks: Decks,
    ops: &[Op],
    gestures: &[FlowGestureDesc],
) -> og_core::Result<Option<(Shown, Option<u64>)>> {
    let key = f.to_bits();
    let fb = ctx.get_bytes(f, r.flow.0)?;
    let mut flow: record::Flow = r.flow.1.read(&fb).map_err(bad)?;
    if flow.speed <= 0.0 {
        flow.speed = 1.0;
    }
    if flow.qte.len() != QTE_CHOICES {
        flow.qte.resize(QTE_CHOICES, 0);
    }
    if flow.qte_state.len() != QTE_CHOICES {
        flow.qte_state.resize(QTE_CHOICES, 0);
    }
    let conv = flow.conversation;
    let dialogue = crate::bind::story::dialogue_of(eng.id, conv);
    let Some(prep) = dialogue
        .as_ref()
        .and_then(|d| lock(st).flows.get(d).cloned())
    else {
        warn(
            eng,
            st,
            format!(
                "flow {key}: its dialogue {} is not prepared (og.flow.load it in setup, in every process that restores a flow)",
                dialogue.as_deref().unwrap_or("(its conversation is gone)")
            ),
        );
        return Ok(None);
    };
    let dt = ctx.time().dt();
    let half = dt * 0.5;
    let current = |flow: &record::Flow| Entity::from_bits(flow.current);
    let mut advancing = flow.node != 0 && deck_state(ctx, r, current(&flow))?.1;
    let shows =
        |ctx: &SystemContext<'_>, flow: &record::Flow, advancing: bool| -> og_core::Result<f32> {
            let t = deck_state(ctx, r, current(flow))?.0;
            Ok(if advancing { t + dt * flow.speed } else { t })
        };
    let mut advance: Option<Option<String>> = None;
    let mut jump_to: Option<FlowJumpDesc> = None;
    let mut inspect_ids: Vec<String> = Vec::new();
    let mut music_cmds: Vec<FlowMusicDesc> = Vec::new();
    for op in ops {
        match op.clone() {
            Op::Advance(o) => advance = Some(o),
            Op::Choose(i) if flow.window == 1 => flow.pending = i as i32,
            Op::Choose(_) => {}
            Op::Play | Op::Pause => {
                flow.paused = *op == Op::Pause;
                advancing &= !flow.paused;
                if !flow.ended && flow.node != 0 {
                    // A held segment stays stopped at its hold.
                    let playing = json!({
                        "playing": !flow.paused && !flow.held,
                        "preroll": false,
                    });
                    patch(ctx, &r.timeline, current(&flow), playing.clone())?;
                    if let Some(p) = previous(&flow) {
                        patch(ctx, &r.timeline, p, playing)?;
                    }
                }
            }
            Op::SetSpeed(sp) => {
                flow.speed = sp.clamp(0.25, 4.0);
                if !flow.ended && flow.node != 0 {
                    patch(
                        ctx,
                        &r.timeline,
                        current(&flow),
                        json!({ "speed": flow.speed }),
                    )?;
                }
            }
            Op::Seek(target_time) => {
                if let Some(node) = prep.nodes.get(&flow.node).filter(|_| !flow.ended) {
                    let to = target_time.clamp(0.0, node.cut);
                    let was_held = flow.held;
                    flow.held = node.hold.is_some_and(|h| to + half >= h);
                    if flow.looping
                        && !node
                            .loop_region
                            .is_some_and(|(a, b)| to + half >= a && to < b)
                    {
                        flow.looping = false;
                        patch(
                            ctx,
                            &r.timeline,
                            current(&flow),
                            json!({ "loop": false, "loopStart": 0.0, "loopEnd": 0.0 }),
                        )?;
                    }
                    let mut p = json!({ "time": to });
                    if was_held && !flow.held && !flow.paused {
                        p["playing"] = json!(true);
                    } else if flow.held {
                        p["playing"] = json!(false);
                    }
                    patch(ctx, &r.timeline, current(&flow), p)?;
                    advancing = false;
                }
            }
            Op::Skip => {
                // Skip is ignored while a playable segment is held at flow.hold.
                if !flow.held
                    && let Some(node) = prep.nodes.get(&flow.node).filter(|_| !flow.ended)
                {
                    let t = shows(ctx, &flow, advancing)?;
                    let choosing =
                        og_story_view(eng.id, conv).is_some_and(|v| !seen(v.choices).is_empty());
                    let to = if choosing && t + half < node.open {
                        node.open
                    } else {
                        node.cut
                    };
                    if flow.looping {
                        flow.looping = false;
                        patch(
                            ctx,
                            &r.timeline,
                            current(&flow),
                            json!({ "loop": false, "loopStart": 0.0, "loopEnd": 0.0 }),
                        )?;
                    }
                    patch(ctx, &r.timeline, current(&flow), json!({ "time": to }))?;
                    advancing = false;
                }
            }
            Op::Inspect(id) => inspect_ids.push(id),
            Op::SetMusic(m) => music_cmds.push(m),
            Op::Jump(j) => jump_to = Some(j),
            Op::Stop => {
                og_story_stop(eng.id, conv);
                despawn_music(ctx, st, key)?;
                lock(st).saved.remove_flow(key);
                for (d, _) in &decks {
                    ctx.despawn(*d)?;
                }
                ctx.despawn(f)?;
                return Ok(None);
            }
        }
    }

    // Apply explicit music commands queued before segment cuts.
    for mc in music_cmds {
        apply_music_cmd(ctx, eng, st, r, key, &mc, flow.paused, dt)?;
    }

    // Process inspect hotspots without cutting.
    if !inspect_ids.is_empty()
        && !flow.ended
        && let Some(node) = prep.nodes.get(&flow.node)
    {
        let t = shows(ctx, &flow, advancing)?;
        let active = og_timeline::eval::hotspots_at(&node.hotspots, t);
        for id in inspect_ids {
            if active
                .iter()
                .any(|h| h.kind == HotspotKind::Inspect && h.id == id)
            {
                let mark = format!("{}:{id}", node.title);
                lock(st)
                    .saved
                    .inspected
                    .entry(key)
                    .or_default()
                    .insert(mark);
                send(
                    ctx,
                    eng,
                    INSPECTED,
                    json!({
                        "flow": key as f64,
                        "node": node.title,
                        "hotspot": id,
                    }),
                )?;
            }
        }
    }

    // The dissolve runs out: the deck it showed under lets go.
    if flow.dissolve_left > 0 && !flow.paused {
        flow.dissolve_left -= 1;
    }
    if flow.dissolve_left == 0
        && let Some(p) = previous(&flow)
    {
        free_deck(ctx, r, p)?;
        flow.previous = 0;
        flow.dissolve = 0;
        patch(ctx, &r.audio, current(&flow), json!({ "volume": 1.0 }))?;
    }

    let mut live_handoff = false;

    // Begins node `title`'s segment on a deck (a warm one if it holds it),
    // then runs the node to its choices (or on to its next hold).
    let mut begin = |ctx: &mut SystemContext<'_>,
                     flow: &mut record::Flow,
                     decks: &mut Decks,
                     title: &str|
     -> og_core::Result<()> {
        let id = node_id(title);
        let Some(node) = prep.nodes.get(&id) else {
            warn(
                eng,
                st,
                format!("flow {key}: node '{title}' holds without a segment"),
            );
            return Ok(());
        };
        let cur = current(flow);
        let prev = previous(flow);
        let prev_node = prep.nodes.get(&flow.node);
        let prev_was_footage = prev_node.is_some_and(|n| !n.under && n.first.is_some());
        let reuse_paused_open =
            flow.node == 0 && decks.iter().any(|(d, k)| *d == cur && k.node == id);
        let target = if reuse_paused_open || flow.decks <= 1 {
            cur
        } else {
            decks
                .iter()
                .find(|(d, k)| *d != cur && k.node == id)
                .or_else(|| decks.iter().find(|(d, _)| *d != cur && Some(*d) != prev))
                .or_else(|| decks.iter().find(|(d, _)| *d != cur))
                .map_or(cur, |(d, _)| *d)
        };
        // A dissolve still running ends at this cut.
        if let Some(p) = prev {
            if p != target {
                free_deck(ctx, r, p)?;
            }
            flow.previous = 0;
            flow.dissolve = 0;
            flow.dissolve_left = 0;
        }
        if target != cur && decks.iter().any(|(d, _)| *d == cur) {
            let ticks = if node.dissolve > 0.0 && flow.node != 0 && dt > 0.0 {
                (node.dissolve / dt).ceil() as u32
            } else {
                0
            };
            if ticks > 0 {
                // Keep `deck.node` intact on `cur` so `picture(previous)` and
                // `dump_flow` know what node is dissolving out.
                flow.previous = cur.to_bits();
                flow.dissolve = ticks;
                flow.dissolve_left = ticks;
            } else if node.live && node.first.is_none() && prev_was_footage && flow.node != 0 {
                // 1-tick footage -> live handoff: keep `cur` paused on its last
                // frame (muted) while `target`'s live scene queues for next
                // `before_tick`, eliminating the 1-frame black void.
                patch(ctx, &r.timeline, cur, json!({ "playing": false }))?;
                patch(
                    ctx,
                    &r.audio,
                    cur,
                    json!({ "playing": false, "volume": 0.0 }),
                )?;
                flow.previous = cur.to_bits();
                flow.dissolve = 1;
                flow.dissolve_left = 1;
                live_handoff = true;
            } else {
                free_deck(ctx, r, cur)?;
            }
        }
        // Treat a deck as warm when switching to a different pre-warmed deck, or
        // when unpausing an opening preview loaded at `flow.node == 0`. Self-loops
        // on `decks: 1` (`flow.node != 0 && target == cur`) always reload from t = 0.
        let warm = reuse_paused_open
            || (target != cur && decks.iter().any(|(d, k)| *d == target && k.node == id));
        if warm {
            patch(
                ctx,
                &r.timeline,
                target,
                json!({
                    "playing": !flow.paused,
                    "speed": flow.speed,
                    "loop": false,
                    "loopStart": 0.0,
                    "loopEnd": 0.0,
                    "preroll": false,
                }),
            )?;
            patch(ctx, &r.audio, target, json!({ "volume": 1.0 }))?;
        } else {
            load_deck(ctx, r, target, id, node, !flow.paused, flow.speed, false)?;
        }
        for (d, k) in decks.iter_mut() {
            if *d == target {
                k.node = id;
            } else if *d == cur && target != cur && flow.previous != cur.to_bits() {
                k.node = 0;
            }
        }
        flow.current = target.to_bits();
        flow.node = id;
        flow.pending = -1;
        flow.window = 0;
        flow.held = false;
        flow.looping = false;
        flow.ended = false;
        // A cut: the camera the new segment places is drawn where it is,
        // never blended from the last one's.
        eng.render.borrow_mut().interp.snap_camera(ctx.time().tick);
        flow.qte = vec![0; QTE_CHOICES];
        flow.qte_state = vec![0; QTE_CHOICES];
        send(
            ctx,
            eng,
            SEGMENT,
            json!({ "flow": key as f64, "node": node.title, "segment": node.segment }),
        )?;
        if !node.chapter.is_empty() {
            flow.chapter = id;
            send(
                ctx,
                eng,
                CHAPTER,
                json!({ "flow": key as f64, "node": node.title, "chapter": node.chapter }),
            )?;
        }
        if let Some(ref mh) = node.music {
            let desc = FlowMusicDesc {
                sound: mh.sound.clone(),
                volume: if mh.sound.is_empty() { 0.0 } else { mh.volume },
                fade: mh.fade,
                duck: mh.duck,
            };
            apply_music_cmd(ctx, eng, st, r, key, &desc, flow.paused, dt)?;
        }
        if let Err(e) = og_story_advance(eng.id, conv) {
            warn(eng, st, format!("flow {key}: node '{title}': {e}"));
        }
        skip_lines(eng, st, f, conv);
        Ok(())
    };

    // Handle explicit branch jump (`og.flow.jump`) before regular playback.
    if let Some(j) = jump_to {
        if let Err(e) = crate::bind::story::set_vars(eng.id, &j.vars.to_json()) {
            warn(eng, st, format!("flow {key}: jump vars: {e}"));
        }
        match crate::bind::story::jump_conv(eng.id, conv, &j.node) {
            Ok(()) => {
                if let Some(p) = previous(&flow) {
                    free_deck(ctx, r, p)?;
                    flow.previous = 0;
                    flow.dissolve = 0;
                    flow.dissolve_left = 0;
                }
                let target_node = og_story_view(eng.id, conv)
                    .filter(|v| v.held)
                    .map(|v| v.node)
                    .unwrap_or_else(|| j.node.clone());
                begin(ctx, &mut flow, &mut decks, &target_node)?;
                advancing = false;
            }
            Err(e) => warn(eng, st, format!("flow {key}: jump '{}': {e}", j.node)),
        }
    } else if !flow.ended {
        let view = og_story_view(eng.id, conv);
        if flow.node == 0 {
            match &view {
                Some(v) if v.held => {
                    if flow.paused {
                        // Paused start: show the opening frame on the deck
                        // without firing FlowSegment/FlowChapter or advancing
                        // the conversation until `og.flow.play` unpauses it.
                        let id = node_id(&v.node);
                        if let Some(node) = prep.nodes.get(&id) {
                            let cur = current(&flow);
                            let loaded_already =
                                decks.iter().any(|(d, k)| *d == cur && k.node == id);
                            if !loaded_already {
                                load_deck(ctx, r, cur, id, node, false, flow.speed, false)?;
                                // A timeline loaded paused evaluates nothing
                                // until a play or a seek: seek it to its start
                                // so its video track hands the deck's player
                                // the footage and the opening frame shows.
                                crate::bind::timeline::queue_seek(eng.id, cur.to_bits(), 0.0);
                                for (d, k) in decks.iter_mut() {
                                    if *d == cur {
                                        k.node = id;
                                    }
                                }
                            }
                        }
                    } else {
                        begin(ctx, &mut flow, &mut decks, &v.node)?;
                        advancing = false;
                    }
                }
                _ => flow.ended = true,
            }
        } else if let Some(node) = prep.nodes.get(&flow.node) {
            let mut t = shows(ctx, &flow, advancing)?;
            // A playable segment stops at its hold, its time written there.
            if let Some(h) = node.hold
                && !flow.held
                && !flow.paused
                && t + half >= h
            {
                flow.held = true;
                patch(
                    ctx,
                    &r.timeline,
                    current(&flow),
                    json!({ "time": h, "playing": false }),
                )?;
                advancing = false;
                t = h;
            }
            let choosing = view
                .as_ref()
                .is_some_and(|v| v.choices.iter().any(|c| !outcome(c)));
            let prev_window = flow.window;
            flow.window = if !choosing || t + half < node.open {
                0
            } else if flow.held || flow.looping || t + half < node.lock {
                1
            } else {
                2
            };
            // Idle choice loop (`flow.loopStart`..`flow.loopEnd`): loop the
            // choice beat seamlessly while waiting for the player to decide.
            if let Some((ls, le)) = node.loop_region {
                if !flow.paused
                    && !flow.held
                    && flow.window == 1
                    && flow.pending < 0
                    && t + half >= ls
                {
                    if !flow.looping {
                        flow.looping = true;
                        patch(
                            ctx,
                            &r.timeline,
                            current(&flow),
                            json!({ "loop": true, "loopStart": ls, "loopEnd": le }),
                        )?;
                    }
                } else if flow.looping && (flow.pending >= 0 || flow.window != 1) {
                    flow.looping = false;
                    patch(
                        ctx,
                        &r.timeline,
                        current(&flow),
                        json!({ "loop": false, "loopStart": 0.0, "loopEnd": 0.0 }),
                    )?;
                }
            }
            if flow.window == 1
                && !flow.paused
                && let Some(v) = &view
            {
                qte_tick(ctx, eng, st, f, &mut flow, node, v, gestures, t, dt)?;
            } else if prev_window == 1
                && flow.window == 2
                && let Some(v) = &view
            {
                qte_timeout(ctx, eng, f, &mut flow, node, v)?;
            }
            // Release idle loop if a QTE completed and populated `flow.pending`.
            if flow.looping && flow.pending >= 0 {
                flow.looping = false;
                patch(
                    ctx,
                    &r.timeline,
                    current(&flow),
                    json!({ "loop": false, "loopStart": 0.0, "loopEnd": 0.0 }),
                )?;
            }
            // Immediate choice: selecting a `#immediate` choice in an open
            // window cuts on this tick without waiting for `flow.cut`.
            let immediate_chosen = !flow.paused
                && flow.window == 1
                && u32::try_from(flow.pending).ok().is_some_and(|idx| {
                    view.as_ref()
                        .and_then(|v| v.choices.iter().find(|c| c.index == idx))
                        .and_then(|c| node.choice_meta(c))
                        .is_some_and(|m| m.immediate)
                });
            let timed =
                !flow.paused && !flow.looping && node.hold.is_none() && t + half >= node.cut;
            // A choice the player takes while held cuts at once (unless paused).
            let chosen_held = !flow.paused && flow.held && flow.pending >= 0;
            if timed || chosen_held || immediate_chosen || advance.is_some() {
                let title = node.title.clone();
                if let Some(v) = view.as_ref().filter(|v| !v.choices.is_empty()) {
                    let by_outcome = advance
                        .clone()
                        .flatten()
                        .and_then(|o| node.outcomes.iter().find(|(_, n)| *n == o).map(|(i, _)| *i));
                    let pending = u32::try_from(flow.pending).ok().filter(|i| {
                        v.choices
                            .iter()
                            .any(|c| c.index == *i && c.enabled && !outcome(c))
                    });
                    let taken = by_outcome.or(pending);
                    if let Some(i) = taken.or_else(|| default_choice(&v.choices)) {
                        // Record player choice in transcript backlog (skip hidden #outcome).
                        if let Some(chosen_view) =
                            v.choices.iter().find(|c| c.index == i && !outcome(c))
                        {
                            lock(st).saved.history.entry(key).or_default().push(
                                title.clone(),
                                String::new(),
                                chosen_view.text.clone(),
                                chosen_view.spans.clone(),
                                true,
                            );
                        }
                        send(
                            ctx,
                            eng,
                            CHOICE,
                            json!({
                                "flow": key as f64,
                                "node": title,
                                "index": i,
                                "timedOut": taken.is_none() && advance.is_none(),
                            }),
                        )?;
                        if let Err(e) = og_story_choose(eng.id, conv, i) {
                            warn(eng, st, format!("flow {key}: node '{title}': {e}"));
                        }
                    }
                }
                skip_lines(eng, st, f, conv);
                match og_story_view(eng.id, conv) {
                    Some(v) if v.held => {
                        begin(ctx, &mut flow, &mut decks, &v.node)?;
                        advancing = false;
                    }
                    Some(v) if !v.ended => {
                        warn(
                            eng,
                            st,
                            format!(
                                "flow {key}: after '{title}' the conversation shows choices outside a flow node: give that node an `og-flow` segment"
                            ),
                        );
                        flow.ended = true;
                    }
                    _ => {
                        flow.ended = true;
                        flow.window = 0;
                        flow.looping = false;
                        send(
                            ctx,
                            eng,
                            ENDED,
                            json!({ "flow": key as f64, "node": title, "ending": node.ending }),
                        )?;
                    }
                }
            }
        }
    }

    // Audio crossfade during dissolve (and suppress previous deck's secondary tracks).
    let mix = if flow.dissolve_left > 0 && flow.dissolve > 0 {
        1.0 - flow.dissolve_left as f32 / flow.dissolve as f32
    } else {
        1.0
    };
    let suppressed_prev = if let Some(p) = previous(&flow) {
        if !live_handoff {
            patch(ctx, &r.audio, current(&flow), json!({ "volume": mix }))?;
            patch(ctx, &r.audio, p, json!({ "volume": (1.0 - mix).max(0.0) }))?;
        }
        Some(p.to_bits())
    } else {
        None
    };

    // Record active captions from the current deck and step persistent BGM ducking.
    let speaking = if flow.node != 0
        && !flow.ended
        && let Some(active_node) = prep.nodes.get(&flow.node)
    {
        let active_t = shows(ctx, &flow, advancing)?;
        record_captions(
            eng,
            st,
            key,
            flow.current,
            active_node.timeline,
            &active_node.title,
            active_t,
        )
    } else {
        false
    };
    step_music(ctx, st, r, key, speaking, flow.paused, dt)?;

    // Warm the segments the current node may lead to on the other decks.
    if flow.decks > 1
        && !flow.ended
        && let Some(node) = prep.nodes.get(&flow.node)
    {
        let t = shows(ctx, &flow, advancing)?;
        let view = og_story_view(eng.id, conv);
        let mut want: Vec<u32> = Vec::new();
        match &view {
            Some(v) if v.held => want.push(node_id(&v.node)),
            Some(v) if !v.choices.is_empty() => {
                // A playable segment's outcomes are known from its start.
                if t + half >= node.open || node.hold.is_some() {
                    let mut order: Vec<u32> =
                        u32::try_from(flow.pending).ok().into_iter().collect();
                    order.extend(default_choice(&v.choices));
                    order.extend(v.choices.iter().filter(|c| c.enabled).map(|c| c.index));
                    for idx in order {
                        if let Some(c) = v.choices.iter().find(|c| c.index == idx)
                            && let Some(meta) = node.choice_meta(c)
                        {
                            want.extend(&meta.to);
                        } else if let Some(meta) = node.choice_by_index(idx) {
                            want.extend(&meta.to);
                        }
                    }
                }
            }
            _ => want.extend(&node.next),
        }
        let mut seen_ids = BTreeSet::new();
        want.retain(|w| seen_ids.insert(*w));
        want.truncate((flow.decks - 1) as usize);
        let cur = current(&flow);
        let prev = previous(&flow);
        let spare = |d: &Entity| *d != cur && Some(*d) != prev;
        let wanted: BTreeSet<u32> = want.iter().copied().collect();
        for w in want {
            if decks.iter().any(|(d, k)| spare(d) && k.node == w) {
                continue;
            }
            // A deck holding nothing the node may lead to.
            let free = decks
                .iter()
                .position(|(d, k)| spare(d) && !wanted.contains(&k.node));
            let (Some(i), Some(n)) = (free, prep.nodes.get(&w)) else {
                break;
            };
            load_deck(ctx, r, decks[i].0, w, n, false, 1.0, true)?;
            decks[i].1.node = w;
        }
    }

    // A spare deck holding a segment the flow can no longer cut to lets go.
    let reach: BTreeSet<u32> = match prep.nodes.get(&flow.node) {
        Some(node) if !flow.ended => node
            .choices_list
            .iter()
            .flat_map(|c| c.to.iter())
            .chain(&node.next)
            .copied()
            .collect(),
        _ => BTreeSet::new(),
    };
    let cur = current(&flow);
    let prev = previous(&flow);
    for (d, k) in decks.iter_mut() {
        if *d != cur && Some(*d) != prev && k.node != 0 && !reach.contains(&k.node) {
            free_deck(ctx, r, *d)?;
            k.node = 0;
        }
    }

    let out = r
        .flow
        .1
        .encode(Some(&fb), Some(&flow_json(&flow)))
        .map_err(bad)?;
    if out != fb {
        ctx.set_bytes(f, r.flow.0, &out)?;
    }
    // Opening paused preview: if flow.node == 0 && paused, use deck's loaded node for picture.
    let preview_node_id = if flow.node == 0 && flow.paused {
        decks
            .iter()
            .find(|(d, _)| *d == cur)
            .map(|(_, k)| k.node)
            .unwrap_or(0)
    } else {
        flow.node
    };
    let node = prep.nodes.get(&preview_node_id);
    let time = shows(ctx, &flow, advancing)?;
    // (over_tex, has_over, under_tex, under, alpha)
    let picture = |deck: Entity| -> og_core::Result<(u64, bool, u64, bool, bool)> {
        let held = r
            .deck
            .1
            .read::<record::FlowDeck>(&ctx.get_bytes(deck, r.deck.0)?)
            .map_err(bad)?;
        let Some(n) = prep.nodes.get(&held.node) else {
            return Ok((0, false, 0, false, false));
        };
        if n.first.is_none() {
            return Ok((0, false, 0, n.under, false));
        }
        let tex = deck_state(ctx, r, deck)?.2;
        if n.under {
            Ok((0, false, tex, true, n.video_alpha))
        } else {
            Ok((tex, true, 0, false, n.video_alpha))
        }
    };
    let (texture, has_picture, under_texture, under, alpha) = picture(current(&flow))?;
    let (previous_texture, prev_has_picture, prev_under_texture, prev_under, prev_alpha) =
        match previous(&flow) {
            Some(p) => picture(p)?,
            None => (0, false, 0, false, false),
        };
    let inspected_set = lock(st).saved.inspected.get(&key).cloned();
    let (hotspots, qtes) = match prep.nodes.get(&flow.node) {
        Some(n) if !flow.ended => {
            let choices = if flow.window > 0 {
                og_story_view(eng.id, conv)
                    .map(|v| seen(v.choices))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            offers(n, &flow, &choices, inspected_set.as_ref(), time, dt)
        }
        _ => (Vec::new(), Vec::new()),
    };
    let active_node = prep.nodes.get(&flow.node);
    Ok(Some((
        Shown {
            conversation: conv,
            dialogue: dialogue.unwrap_or_default(),
            deck: flow.current,
            previous_deck: flow.previous,
            has_picture,
            prev_has_picture,
            under,
            prev_under,
            under_texture,
            prev_under_texture,
            alpha,
            prev_alpha,
            live_handoff,
            node: active_node.map(|n| n.title.clone()).unwrap_or_default(),
            segment: active_node.map(|n| n.segment.clone()).unwrap_or_default(),
            texture,
            time,
            open: active_node.map_or(0.0, |n| n.open),
            lock: active_node.map_or(0.0, |n| n.lock),
            cut: active_node.map_or(0.0, |n| n.cut),
            speed: flow.speed,
            video_width: node.map_or(0, |n| n.video_width),
            video_height: node.map_or(0, |n| n.video_height),
            dt,
            window: flow.window,
            pending: flow.pending,
            paused: flow.paused,
            looping: flow.looping,
            chapter: prep
                .nodes
                .get(&flow.chapter)
                .map(|n| n.chapter.clone())
                .unwrap_or_default(),
            ending: if flow.ended {
                active_node.map(|n| n.ending.clone()).unwrap_or_default()
            } else {
                String::new()
            },
            ended: flow.ended,
            held: flow.held,
            outcomes: active_node
                .map(|n| n.outcomes.iter().map(|(_, o)| o.clone()).collect())
                .unwrap_or_default(),
            hotspots,
            qtes,
            previous: previous_texture,
            mix,
            ahead: match active_node {
                Some(n) if !flow.ended => ahead(&prep, n, time),
                _ => Vec::new(),
            },
        },
        suppressed_prev,
    )))
}
