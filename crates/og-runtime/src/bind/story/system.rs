//! The og.story system: the tick's conversations, shots, voices and the
//! staging of a line's speaker (its face, whom it looks at).

use super::*;

/// The og.story system, mounted on every world before the game's systems.
/// It does nothing until og.Story is registered; then each tick it runs the
/// choice timers, counts the events objectives count, settles barks, sets
/// the line's shot and its speaker's face and look, starts and stops voices
/// (og.AudioSource on AudioBus.voice, at the speaker when it has a place),
/// sends the events the story queued since the last run and writes
/// og.Story's counters.
pub(crate) fn mount(world: &mut World, mount: crate::engine::Mount<'_>) -> Result<(), String> {
    let engine_id = mount.id;
    world
        .add_system(
            SystemDesc::new(SYSTEM).write::<og_audio::AudioSource>(),
            move |ctx| {
                let Ok(story_id) = ctx.id_by_name(STORY) else {
                    return Ok(());
                };
                let Ok(eng) = engine(engine_id) else {
                    return Ok(());
                };
                let time = ctx.time();
                let tick = time.tick as u32;
                let layout = |name: &str| eng.state.borrow().layouts.get(name).cloned();
                // The world as a story reads it.
                let read = |e: Option<u64>, path: &str| -> Option<Val> {
                    // og.play's facts: the entity's own over the global ones.
                    if let Some(key) = fact_key(path) {
                        return crate::bind::play::get_fact_for_story(&eng, e.unwrap_or(0), key);
                    }
                    if let Some(f) = path.strip_prefix("og.Time.") {
                        return match f {
                            "tick" => Some(Val::Num(time.tick as f64)),
                            "dt" => Some(Val::Num(time.seconds(1))),
                            "elapsed" => Some(Val::Num(time.elapsed())),
                            _ => None,
                        };
                    }
                    let st = eng.state.borrow();
                    let (rec, fields) = record_of(&st.layouts, path)?;
                    let l = st.layouts.get(rec)?;
                    let id = ctx.id_by_name(rec).ok()?;
                    let bytes = match e {
                        Some(e) => ctx.get_bytes(Entity::from_bits(e), id).ok()?,
                        None => ctx.resource_bytes(id).ok()?,
                    };
                    walk(&l.decode(&bytes), fields)
                };
                // Events objectives count, as they were sent.
                let counted = with(engine_id, |rt| Story::counted_events(&rt.lib));
                let mut seen_events: Vec<(String, Value)> = Vec::new();
                for name in &counted {
                    let (Ok(id), Some(l)) = (ctx.id_by_name(name), layout(name)) else {
                        continue;
                    };
                    for b in ctx.events_bytes(id).unwrap_or_default() {
                        seen_events.push((name.clone(), l.decode(&b)));
                    }
                }
                let alive = |e: u64| ctx.is_alive(Entity::from_bits(e));
                let (starts, stops) = with(engine_id, |rt| {
                    let Rt {
                        lib, story, voices, ..
                    } = rt;
                    let s = story.get_or_insert_with(fresh);
                    s.tick(lib, tick);
                    for (name, ev) in &seen_events {
                        let with_event =
                            |e: Option<u64>, path: &str| match path.strip_prefix("event.") {
                                Some(f) => walk(ev, f),
                                None => read(e, path),
                            };
                        s.count_event(lib, name, &with_event);
                    }
                    s.run_barks(lib, tick, &read, &alive);
                    voice_plan(s, voices, tick)
                });
                shot(ctx, &eng, engine_id)?;
                stage_actors(ctx, &eng, engine_id)?;
                // Voices: stop the ones whose line moved on or ended, start
                // the new lines' (each its own entity with an AudioSource on
                // the voice bus; a child of its speaker, and spatial, when
                // the speaker is an entity with a place).
                for e in stops {
                    let e = Entity::from_bits(e);
                    if ctx.is_alive(e) {
                        ctx.despawn(e)?;
                    }
                }
                let source = ctx.id_by_name("og.AudioSource")?;
                let bad = |e: String| og_core::Error::new(og_core::ErrorKind::Invalid, e);
                let mut spawned = Vec::new();
                if let Some(l) = layout("og.AudioSource") {
                    let placed = with(engine_id, |rt| {
                        rt.granted.contains(TRANSFORM) && rt.granted.contains(PARENT)
                    });
                    let place = match (ctx.id_by_name(TRANSFORM), ctx.id_by_name(PARENT)) {
                        (Ok(t), Ok(p)) if placed => layout(TRANSFORM)
                            .zip(layout(PARENT))
                            .map(|(tl, pl)| (t, tl, p, pl)),
                        _ => None,
                    };
                    for start in starts {
                        let VoiceStart {
                            key,
                            seq,
                            sound,
                            speaker,
                        } = start;
                        let at = place.as_ref().filter(|(t, ..)| {
                            let e = Entity::from_bits(speaker);
                            speaker != 0 && ctx.is_alive(e) && ctx.get_bytes(e, *t).is_ok()
                        });
                        let voice = json!({
                            "sound": sound, "bus": "voice", "spatial": at.is_some(),
                        });
                        let mut parts = vec![(source, l.encode(None, Some(&voice)).map_err(bad)?)];
                        if let Some((t, tl, p, pl)) = at {
                            parts.push((*t, tl.encode(None, None).map_err(bad)?));
                            parts.push((
                                *p,
                                pl.encode(None, Some(&json!({ "entity": speaker })))
                                    .map_err(bad)?,
                            ));
                        }
                        let e = ctx.spawn_bytes(parts)?;
                        spawned.push((key, seq, e.to_bits()));
                    }
                }
                let (events, counters, warnings) = with(engine_id, |rt| {
                    let s = rt.story.get_or_insert_with(fresh);
                    for (key, seq, e) in spawned {
                        started(s, &key, seq, e, tick);
                    }
                    let counters = json!({
                        "lines": s.seq,
                        "conversations": s.convs.values().filter(|c| c.wait != Wait::Ended).count(),
                        "activeQuests": s.quests.iter().filter(|q| q.status == "active").count(),
                    });
                    (
                        std::mem::take(&mut s.events),
                        counters,
                        std::mem::take(&mut s.warnings),
                    )
                });
                for e in &events {
                    let (name, v) = event_json(e);
                    if let Some(l) = layout(name) {
                        ctx.send_bytes(
                            ctx.id_by_name(name)?,
                            &l.encode(None, Some(&v)).map_err(bad)?,
                        )?;
                    }
                }
                // The counters only: what the game set (shotBlend) stays.
                if let Some(l) = layout(STORY) {
                    let now = ctx.resource_bytes(story_id)?;
                    let next = l.encode(Some(&now), Some(&counters)).map_err(bad)?;
                    if next != now {
                        ctx.set_resource_bytes(story_id, &next)?;
                    }
                }
                log(&eng, warnings);
                Ok(())
            },
        )
        .map_err(|e| e.reason().to_string())
}

/// A line's shot (R10): the newest running conversation's current line's
/// shot is og.CameraBrain.solo while it shows. The solo the brain had when
/// the story took it is kept (Story.camera) and handed back when no line
/// has a shot, unless the game set another meanwhile, which is then the
/// one handed back (and a solo the game sets while the story holds it is
/// replaced at the next line's shot only). The brain blends to it over
/// og.Story.shotBlend seconds; 0 leaves the blend to the camera's own.
pub(super) fn shot(
    ctx: &mut SystemContext<'_>,
    eng: &crate::engine::Engine,
    engine_id: u32,
) -> og_core::Result<()> {
    if !with(engine_id, |rt| rt.granted.contains(BRAIN)) {
        return Ok(());
    }
    let (Ok(bid), Ok(vid)) = (ctx.id_by_name(BRAIN), ctx.id_by_name(VCAM)) else {
        return Ok(());
    };
    let layouts = {
        let st = eng.state.borrow();
        (
            st.layouts.get(BRAIN).cloned(),
            st.layouts.get(VCAM).cloned(),
        )
    };
    let (Some(bl), Some(vl)) = layouts else {
        return Ok(());
    };
    if !ctx.has_resource_id(bid)? {
        return Ok(());
    }
    let (wanted, held) = with(engine_id, |rt| {
        let s = rt.story.as_ref();
        let wanted = s.and_then(|s| {
            let (id, shot) = s.shot()?;
            Some((shot.to_string(), s.convs.get(&id)?.cast.clone()))
        });
        (wanted, s.and_then(|s| s.camera))
    });
    let bad = |e: String| og_core::Error::new(og_core::ErrorKind::Invalid, e);
    let is_vcam = |e: Entity| ctx.is_alive(e) && ctx.get_bytes(e, vid).is_ok();
    // A name: that entity; a cast role: its entity's own virtual camera,
    // else the first (in query order) that looks at it.
    let want = match &wanted {
        None => None,
        Some((shot, cast)) => {
            let found = match cast.get(shot.as_str()) {
                Some(&bits) => {
                    let actor = Entity::from_bits(bits);
                    if is_vcam(actor) {
                        Some(actor)
                    } else {
                        let q = QueryDesc {
                            read: vec![VCAM.into()],
                            ..QueryDesc::default()
                        };
                        let mut hit = None;
                        'all: for a in ctx.query_with(&q)? {
                            for &e in a.entities() {
                                let v: record::VirtualCamera =
                                    vl.read(&ctx.get_bytes(e, vid)?).map_err(bad)?;
                                if v.look_at == bits {
                                    hit = Some(e);
                                    break 'all;
                                }
                            }
                        }
                        hit
                    }
                }
                None => ctx.find(shot).filter(|e| is_vcam(*e)),
            };
            if found.is_none() {
                let first = with(engine_id, |rt| rt.unresolved.insert(shot.clone()));
                if first {
                    log(
                        eng,
                        vec![format!(
                            "a line's shot '{shot}' names no virtual camera: no entity of that name with an og.VirtualCamera, and no cast role whose entity has one or is one's lookAt; the line shows without a shot"
                        )],
                    );
                }
            }
            found.map(Entity::to_bits)
        }
    };
    let bytes = ctx.resource_bytes(bid)?;
    let mut brain = bl.decode(&bytes);
    let cur = bl.read::<record::CameraBrain>(&bytes).map_err(bad)?.solo;
    let (camera, write) = match (held, want) {
        (None, None) => return Ok(()),
        (None, Some(e)) => (Some((cur, e)), Some(e)),
        (Some((found, wrote)), Some(e)) => {
            let found = if cur == wrote { found } else { cur };
            (Some((found, e)), (cur != e).then_some(e))
        }
        (Some((found, wrote)), None) => (None, (cur == wrote).then_some(found)),
    };
    if let Some(solo) = write {
        let blend = match (ctx.id_by_name(STORY), eng.state.borrow().layouts.get(STORY)) {
            (Ok(id), Some(l)) => {
                l.read::<record::Story>(&ctx.resource_bytes(id)?)
                    .map_err(bad)?
                    .shot_blend
            }
            _ => 0.0,
        };
        brain["solo"] = json!(solo);
        brain["soloBlend"] = json!(if blend > 0.0 { blend } else { -1.0 });
        let next = bl.encode(Some(&bytes), Some(&brain)).map_err(bad)?;
        ctx.set_resource_bytes(bid, &next)?;
    }
    with(engine_id, |rt| {
        if let Some(s) = rt.story.as_mut() {
            s.camera = camera;
        }
    });
    Ok(())
}

/// A line's staging on its speaker. The newest running conversation's
/// current line holds its expression (the line's, else the speaker's own) as
/// a morph target of that name on the speaker's cast entity: weight 1 in its
/// og.Blendshapes (game-written ones, of its og.Skeleton's rig, any of its
/// 128 targets) while the line shows, 0 again when it moves on; Story.faces keeps what
/// is held, so a restored story lets go of it. And it turns the speaker's
/// og.LookAt to whom it speaks to: the cast entity that spoke before it,
/// else the first other one, at its world position.
pub(super) fn stage_actors(
    ctx: &mut SystemContext<'_>,
    eng: &crate::engine::Engine,
    engine_id: u32,
) -> og_core::Result<()> {
    let (faces, looks) = with(engine_id, |rt| {
        (
            rt.granted.contains(SKELETON) && rt.granted.contains(BLENDSHAPES),
            rt.granted.contains(LOOK_AT),
        )
    });
    if !faces && !looks {
        return Ok(());
    }
    // The line staged: its speaker's entity, expression and listeners, the
    // likeliest first.
    let (line, held) = with(engine_id, |rt| {
        let Rt { lib, story, .. } = rt;
        let Some(s) = story.as_ref() else {
            return (None, BTreeMap::new());
        };
        let line = s
            .convs
            .values()
            .rev()
            .find(|c| c.wait != Wait::Ended)
            .and_then(|c| {
                let l = c.history.last()?;
                let speaker = *c.cast.get(&l.speaker)?;
                let expression = if l.expression.is_empty() {
                    lib.dialogues
                        .get(&c.dialogue)
                        .and_then(|d| d.speaker(&l.speaker))
                        .map_or_else(String::new, |sp| sp.expression.clone())
                } else {
                    l.expression.clone()
                };
                let listeners: Vec<u64> = c
                    .history
                    .iter()
                    .rev()
                    .filter_map(|h| c.cast.get(&h.speaker))
                    .chain(c.cast.values())
                    .copied()
                    .filter(|e| *e != speaker)
                    .collect();
                Some((speaker, expression, listeners))
            });
        (line, s.faces.clone())
    });
    let bad = |e: String| og_core::Error::new(og_core::ErrorKind::Invalid, e);
    let layout = |name: &str| eng.state.borrow().layouts.get(name).cloned();
    if faces
        && let (Ok(sid), Ok(bid)) = (ctx.id_by_name(SKELETON), ctx.id_by_name(BLENDSHAPES))
        && let (Some(sl), Some(bl)) = (layout(SKELETON), layout(BLENDSHAPES))
    {
        // The weight of `expression`'s target on `e`; false where it has none.
        let set = |e: u64, expression: &str, weight: f32| -> og_core::Result<bool> {
            let entity = Entity::from_bits(e);
            if !ctx.is_alive(entity) {
                return Ok(false);
            }
            let (Ok(rig), Ok(bytes)) = (ctx.get_bytes(entity, sid), ctx.get_bytes(entity, bid))
            else {
                return Ok(false);
            };
            let rig: record::Skeleton = sl.read(&rig).map_err(bad)?;
            let shapes: record::Blendshapes = bl.read(&bytes).map_err(bad)?;
            if shapes.source != crate::host::wire::BlendshapeSource::Component {
                return Ok(false);
            }
            let Some(target) = crate::bind::anim::morph_index(eng, rig.asset, expression)
                .map(|i| i as usize)
                .filter(|i| *i < 64)
            else {
                return Ok(false);
            };
            let mut field = Map::new();
            if target < 8 {
                field.insert(format!("w{target}"), json!(weight));
            } else {
                // Targets 8 to 127 are the list's: as long as its last one set.
                let mut list = bl.decode(&bytes)["influences"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                if list.len() <= target - 8 {
                    list.resize(target - 7, json!(0.0));
                }
                list[target - 8] = json!(weight);
                field.insert("influences".into(), Value::Array(list));
            }
            let next = bl
                .encode(Some(&bytes), Some(&Value::Object(field)))
                .map_err(bad)?;
            ctx.set_bytes(entity, bid, &next)?;
            Ok(true)
        };
        let want = line
            .as_ref()
            .filter(|(_, expression, _)| !expression.is_empty())
            .map(|(e, expression, _)| (*e, expression.as_str()));
        let mut now = held.clone();
        for (e, expression) in &held {
            if want != Some((*e, expression.as_str())) {
                set(*e, expression, 0.0)?;
                now.remove(e);
            }
        }
        if let Some((e, expression)) = want
            && !now.contains_key(&e)
            && set(e, expression, 1.0)?
        {
            now.insert(e, expression.to_string());
        }
        if now != held {
            with(engine_id, |rt| {
                if let Some(s) = rt.story.as_mut() {
                    s.faces = now;
                }
            });
        }
    }
    if looks
        && let Some((speaker, _, listeners)) = &line
        && let (Ok(lid), Some(ll)) = (ctx.id_by_name(LOOK_AT), layout(LOOK_AT))
        && let Ok(tid) = ctx.id_by_name(TRANSFORM)
    {
        let me = Entity::from_bits(*speaker);
        let listener = listeners
            .iter()
            .map(|e| Entity::from_bits(*e))
            .find(|e| ctx.is_alive(*e) && ctx.components_of(*e).is_ok_and(|c| c.contains(&tid)));
        // The speaker's own og.LookAt, and every one on another entity
        // that turns the speaker's skeleton.
        let mut aims = Vec::new();
        let all = og_ecs::QueryDesc {
            read: vec![LOOK_AT.to_string()],
            ..Default::default()
        };
        if let Ok(found) = ctx.query_with(&all) {
            for arch in found {
                aims.extend(arch.entities().iter().copied());
            }
        }
        if let Some(listener) = listener
            && ctx.is_alive(me)
        {
            let to = ctx.matrix_world(listener)?.w_axis.truncate();
            let mine = ctx.matrix_world(me)?;
            for aim in aims {
                let Ok(bytes) = ctx.get_bytes(aim, lid) else {
                    continue;
                };
                let look: record::LookAt = ll.read(&bytes).map_err(bad)?;
                if aim != me && look.skeleton != *speaker {
                    continue;
                }
                let mut at = to;
                if look.space == crate::host::wire::IkSpace::Model {
                    // A speaker scaled to nothing has no model space to aim in.
                    if mine.determinant().abs() < 1e-12 {
                        continue;
                    }
                    at = mine.inverse().transform_point3(at);
                }
                let target = json!({ "target": { "x": at.x, "y": at.y, "z": at.z } });
                let next = ll.encode(Some(&bytes), Some(&target)).map_err(bad)?;
                if next != bytes {
                    ctx.set_bytes(aim, lid, &next)?;
                }
            }
        }
    }
    Ok(())
}

/// A voice a line or bark should have now: its seq, clip, length, the tick
/// it started and the entity that speaks it (0: none).
pub(super) struct VoiceWant {
    seq: u32,
    clip: String,
    ticks: u32,
    start: Option<u32>,
    speaker: u64,
}

/// The voice each speaking line or bark should have now: `c<conversation>`
/// for a conversation's current line (spoken by its speaker's cast entity),
/// `b<entity>` for a bark.
pub(super) fn voice_wants(s: &Story) -> BTreeMap<String, VoiceWant> {
    let mut want = BTreeMap::new();
    for (id, c) in &s.convs {
        if c.wait == Wait::Ended {
            continue;
        }
        if let Some(l) = c.history.last().filter(|l| !l.voice.is_empty()) {
            want.insert(
                format!("c{id}"),
                VoiceWant {
                    seq: l.seq,
                    clip: l.voice.clone(),
                    ticks: l.voice_ticks,
                    start: l.voice_start,
                    speaker: c.cast.get(&l.speaker).copied().unwrap_or(0),
                },
            );
        }
    }
    for (e, b) in &s.barks {
        if !b.voice.is_empty() {
            want.insert(
                format!("b{e}"),
                VoiceWant {
                    seq: b.seq,
                    clip: b.voice.clone(),
                    ticks: b.voice_ticks,
                    start: b.voice_start,
                    speaker: *e,
                },
            );
        }
    }
    want
}

/// A voice to start: the line or bark it is for (`key`, `seq`), its sound
/// and the entity that speaks it (0: none).
pub(super) struct VoiceStart {
    key: String,
    seq: u32,
    sound: u64,
    speaker: u64,
}

/// Which voices to start, and which voice entities to despawn (their line
/// moved on, ended or played out).
pub(super) fn voice_plan(
    s: &mut Story,
    handles: &BTreeMap<String, u64>,
    tick: u32,
) -> (Vec<VoiceStart>, Vec<u64>) {
    let want = voice_wants(s);
    let mut stops = Vec::new();
    s.voices.retain(|k, (seq, e)| {
        let keep = want.get(k).is_some_and(|w| {
            w.seq == *seq && w.start.is_some_and(|t| t.saturating_add(w.ticks) > tick)
        });
        if !keep {
            stops.push(*e);
        }
        keep
    });
    let starts = want
        .into_iter()
        .filter(|(k, w)| w.start.is_none() && w.ticks > 0 && !s.voices.contains_key(k))
        .filter_map(|(key, w)| {
            handles.get(&w.clip).map(|&sound| VoiceStart {
                key,
                seq: w.seq,
                sound,
                speaker: w.speaker,
            })
        })
        .collect();
    (starts, stops)
}

/// A voice started at `tick` on entity `e`: the line or bark it is for
/// times its end from now.
pub(super) fn started(s: &mut Story, key: &str, seq: u32, e: u64, tick: u32) {
    s.voices.insert(key.to_string(), (seq, e));
    let rest = &key[1..];
    if key.starts_with('c') {
        if let Some(l) = rest
            .parse::<u32>()
            .ok()
            .and_then(|id| s.convs.get_mut(&id))
            .and_then(|c| c.history.last_mut())
            .filter(|l| l.seq == seq)
        {
            l.voice_start = Some(tick);
        }
    } else if let Some(b) = rest
        .parse::<u64>()
        .ok()
        .and_then(|e| s.barks.get_mut(&e))
        .filter(|b| b.seq == seq)
    {
        b.voice_start = Some(tick);
    }
}
