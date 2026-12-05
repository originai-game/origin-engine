//! Timeline tracks evaluated into world and UI state.

use super::*;

/// One-shot voices that ended go; while paused every voice goes (a
/// resume starts the music again at its offset). A `vfx` key's effect
/// stays while it lives, paused or not: og.vfx despawns it at its end
/// (its og.Vfx.despawn).
pub(super) fn drop_ended_voices(
    ctx: &mut SystemContext<'_>,
    r: &Rec,
    run: &mut Run,
    playing: bool,
) -> og_core::Result<()> {
    let mut keep = Vec::new();
    let vfx = ctx.id_by_name(crate::bind::vfx::COMPONENT).ok();
    for (tr, k, v) in std::mem::take(&mut run.voices) {
        let e = Entity::from_bits(v);
        if vfx.is_some_and(|id| ctx.is_alive(e) && ctx.get_bytes(e, id).is_ok()) {
            keep.push((tr, k, v));
            continue;
        }
        let alive = ctx.is_alive(e)
            && ctx.get_bytes(e, r.source.0).is_ok_and(|b| {
                r.source
                    .1
                    .read::<record::AudioSource>(&b)
                    .is_ok_and(|s| s.playing)
            });
        if alive && playing {
            keep.push((tr, k, v));
        } else if ctx.is_alive(e) {
            ctx.despawn(e)?;
        }
    }
    run.voices = keep;
    Ok(())
}

/// The track ids of a nested timeline's tracks: this tag, a hash of where
/// it nests (its parent's track id and the key), then its own track index
/// (below [`NESTED_TRACKS`]). A timeline's own tracks are their indices,
/// as they always were, so the state block of one without nesting is
/// unchanged.
pub(super) const NESTED: u32 = 0x8000_0000;
pub(super) const NESTED_TRACKS: u32 = 0x400;

pub(super) fn nest_id(parent: u32, key: usize) -> u32 {
    let bytes = parent.to_le_bytes().into_iter();
    let h = og_core::hash::hash_bytes32(bytes.chain((key as u32).to_le_bytes()));
    NESTED | (h & !(NESTED | (NESTED_TRACKS - 1)))
}

/// What a tick's evaluation of one timeline leaves its caller.
#[derive(Default)]
pub(super) struct Evaluated {
    /// The nested timelines evaluated, by their base id.
    pub touched: Vec<u32>,
    /// The caption keys showing, each `(track id, key index, caption)`.
    pub captions: Vec<(u32, usize, crate::host::wire::TimelineCaption)>,
    /// The texture a `layer under` video track shows behind the scene now
    /// (its player's; og.Camera.backgroundTexture).
    pub plate: Option<u64>,
}

/// What a tick's evaluation of one timeline is given.
pub(super) struct Step<'a> {
    /// The og.Timeline's entity (a video track without an entity plays on it).
    pub owner: Entity,
    pub t: f32,
    /// Exact double-precision timeline time for long-form video frame alignment.
    pub t64: f64,
    pub playing: bool,
    pub spans: &'a [(f64, f64)],
    pub retro: Option<(f64, f64)>,
    pub dt: f32,
    pub speed: f32,
    /// Optional sub-range loop `[start, end)` in timeline seconds.
    pub loop_range: Option<(f64, f64)>,
    /// Dissolving-out deck: skip camera, shot, caption, transition, event, plate.
    pub suppressed: bool,
    /// Added to each track's index for its id (0 for the timeline itself).
    pub base: u32,
    pub depth: usize,
}

pub(super) fn caption_spans(
    spans: &[og_timeline::captions::CaptionSpan],
) -> Vec<crate::host::wire::TextSpan> {
    spans
        .iter()
        .map(|s| {
            let mut properties = BTreeMap::new();
            if !s.color.is_empty() {
                properties.insert(
                    "color".to_string(),
                    crate::host::wire::OneOf::A(s.color.clone()),
                );
            }
            crate::host::wire::TextSpan {
                name: s.name.clone(),
                position: s.position,
                length: s.length,
                properties,
            }
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn evaluate(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    r: &Rec,
    lt: &mut Loaded,
    run: &mut Run,
    step: &Step<'_>,
    out: &mut Evaluated,
) -> og_core::Result<()> {
    let Step {
        owner,
        t,
        t64: _,
        playing,
        spans,
        retro,
        dt,
        speed,
        loop_range: _,
        suppressed,
        base,
        depth,
    } = *step;
    let duration = lt.timeline.duration;
    let tracks = lt.timeline.tracks.clone();
    for (ti, tr) in tracks.iter().enumerate() {
        let ti32 = base | ti as u32;
        match tr {
            Track::Camera(c) if !suppressed => camera(ctx, engine_id, r, lt, run, c, t)?,
            Track::Shot(keys) if !suppressed => shot(ctx, engine_id, r, lt, run, keys, t)?,
            Track::Vfx(keys) if playing && !suppressed => {
                effects(ctx, engine_id, r, lt, run, (ti32, keys), t, spans)?;
            }
            Track::Video(v) => {
                if let Some(t) = video(ctx, engine_id, r, lt, v, step)?
                    && !suppressed
                {
                    out.plate.get_or_insert(t);
                }
            }
            Track::Fields(f) if !suppressed && f.kind != og_timeline::FieldsKind::Material => {
                fields(ctx, engine_id, &lt.id, f, t)?;
            }
            Track::Timeline(keys) => {
                let Some((ki, until, _)) = eval::nested_at(keys, t, duration, |_| 0.0) else {
                    continue;
                };
                let k = &keys[ki];
                let Some(child) = lt.nested.get(&k.play).cloned() else {
                    continue;
                };
                if depth + 1 > og_timeline::NEST_DEPTH {
                    continue;
                }
                let mut cl = lock(&child);
                let d = cl.timeline.duration;
                let cspans: Vec<(f64, f64)> = spans
                    .iter()
                    .flat_map(|(a, b)| eval::child_spans(k, until, d, *a, *b))
                    .collect();
                let cretro =
                    retro.and_then(|(a, b)| eval::child_spans(k, until, d, a, b).first().copied());
                let cbase = nest_id(ti32, ki);
                out.touched.push(cbase);
                let ct = eval::child_time(k, t, d);
                evaluate(
                    ctx,
                    engine_id,
                    r,
                    &mut cl,
                    run,
                    &Step {
                        owner,
                        t: ct,
                        t64: f64::from(ct),
                        playing,
                        spans: &cspans,
                        retro: cretro,
                        dt,
                        speed: speed * k.speed,
                        loop_range: None,
                        suppressed,
                        base: cbase,
                        depth: depth + 1,
                    },
                    out,
                )?;
            }
            Track::Transform(tt) => {
                let Some(e) = ctx.find(&tt.entity) else {
                    note(
                        engine_id,
                        format!(
                            "timeline {}: no entity '{}' for its transform track",
                            lt.id, tt.entity
                        ),
                    );
                    continue;
                };
                let at = eval::transform_at(tt, t);
                let bytes = ctx.get_bytes(e, r.transform.0)?;
                let mut v = r.transform.1.decode(&bytes);
                if let Some(p) = at.position {
                    v["position"] = jv3(p);
                }
                if let Some(q) = at.quaternion {
                    v["quaternion"] = jq(q);
                }
                if let Some(s) = at.scale {
                    v["scale"] = jv3(s);
                }
                let out = r
                    .transform
                    .1
                    .encode(Some(&bytes), Some(&v))
                    .map_err(invalid)?;
                ctx.set_bytes(e, r.transform.0, &out)?;
            }
            Track::Animation(a) => {
                let Some((ki, ct)) = eval::clip_at(a, t) else {
                    continue;
                };
                let Some(e) = ctx.find(&a.entity) else {
                    note(
                        engine_id,
                        format!(
                            "timeline {}: no entity '{}' for its animation track",
                            lt.id, a.entity
                        ),
                    );
                    continue;
                };
                if !lt.clips.contains_key(&ti) {
                    match model_clips(ctx, engine_id, r, e) {
                        Ok(c) => {
                            lt.clips.insert(ti, c);
                        }
                        Err(m) => {
                            note(
                                engine_id,
                                format!(
                                    "timeline {}: animation track of '{}': {m}",
                                    lt.id, a.entity
                                ),
                            );
                            continue;
                        }
                    }
                }
                let (skeleton, clips) = &lt.clips[&ti];
                let key = &a.keys[ki];
                let Some(&clip) = clips.get(&key.clip) else {
                    note(
                        engine_id,
                        format!(
                            "timeline {}: '{}' has no clip '{}' (its clips: {})",
                            lt.id,
                            a.entity,
                            key.clip,
                            clips.keys().cloned().collect::<Vec<_>>().join(", ")
                        ),
                    );
                    continue;
                };
                if ctx.get_bytes(e, r.skeleton.0).is_err() {
                    let s = r
                        .skeleton
                        .1
                        .encode(None, Some(&json!({ "asset": *skeleton as f64 })))
                        .map_err(invalid)?;
                    ctx.insert_bytes(e, r.skeleton.0, &s)?;
                }
                let changed = run.anim.iter().find(|x| x.0 == ti32).map(|x| x.1) != Some(ki as u32);
                run.anim.retain(|x| x.0 != ti32);
                run.anim.push((ti32, ki as u32));
                // og.anim advances the player by its speed after this
                // system: write the time it lands on `ct` from.
                let eff = if playing { key.speed * speed } else { 0.0 };
                let mut v = match ctx.get_bytes(e, r.player.0) {
                    Ok(b) => r.player.1.decode(&b),
                    Err(_) => json!({}),
                };
                v["clip"] = json!(clip as f64);
                v["speed"] = json!(eff);
                v["loop"] = json!(key.looping);
                v["time"] = json!((ct - dt * eff).max(0.0));
                if changed {
                    v["fade"] = json!(if playing
                        && spans.iter().any(|(a, b)| crossed(key.time, *a, *b))
                    {
                        key.blend_in
                    } else {
                        0.0
                    });
                }
                let base = ctx.get_bytes(e, r.player.0).ok();
                let out = r
                    .player
                    .1
                    .encode(base.as_deref(), Some(&v))
                    .map_err(invalid)?;
                if base.is_some() {
                    ctx.set_bytes(e, r.player.0, &out)?;
                } else {
                    ctx.insert_bytes(e, r.player.0, &out)?;
                }
            }
            Track::Audio(ks) if playing => {
                for (ki, k) in ks.iter().enumerate() {
                    let (handle, seconds) = lt.sounds.get(&k.sound).copied().unwrap_or((0, 0.0));
                    let started = run.voices.iter().any(|v| v.0 == ti32 && v.1 == ki as u32);
                    let fire = spans.iter().any(|(a, b)| crossed(k.time, *a, *b));
                    // Joined mid-sound (a start or a seek past its key): from its offset.
                    let mid = spans.is_empty() || spans.iter().all(|(a, _)| *a > f64::from(k.time));
                    let within = t >= k.time && t < k.time + seconds / k.pitch.max(1e-3);
                    if started || handle == 0 || !(fire || (mid && within)) {
                        continue;
                    }
                    let offset = if fire { 0.0 } else { (t - k.time) * k.pitch };
                    let v = json!({
                        "sound": handle as f64, "bus": k.bus, "volume": k.volume, "playbackRate": k.pitch,
                        "playing": true, "startOffset": offset,
                    });
                    let bytes = r.source.1.encode(None, Some(&v)).map_err(invalid)?;
                    let e = ctx.spawn_bytes(vec![(r.source.0, bytes)])?;
                    run.voices.push((ti32, ki as u32, e.to_bits()));
                }
            }
            Track::Music(ks) => {
                for (ki, k) in ks.iter().enumerate() {
                    let gain = if playing {
                        eval::music_gain(k, t, duration)
                    } else {
                        None
                    };
                    let at = run
                        .voices
                        .iter()
                        .position(|v| v.0 == ti32 && v.1 == ki as u32);
                    match (gain, at) {
                        (Some(g), Some(i)) => {
                            let e = Entity::from_bits(run.voices[i].2);
                            let b = ctx.get_bytes(e, r.source.0)?;
                            let mut v = r.source.1.decode(&b);
                            v["volume"] = json!(g);
                            let out = r.source.1.encode(Some(&b), Some(&v)).map_err(invalid)?;
                            ctx.set_bytes(e, r.source.0, &out)?;
                        }
                        (Some(g), None) => {
                            let Some(&(handle, _)) = lt.sounds.get(&k.sound) else {
                                continue;
                            };
                            let v = json!({
                                "sound": handle as f64, "bus": k.bus, "volume": g, "loop": k.looping,
                                "playing": true, "startOffset": t - k.time,
                            });
                            let bytes = r.source.1.encode(None, Some(&v)).map_err(invalid)?;
                            let e = ctx.spawn_bytes(vec![(r.source.0, bytes)])?;
                            run.voices.push((ti32, ki as u32, e.to_bits()));
                        }
                        (None, Some(i)) => {
                            let (_, _, v) = run.voices.remove(i);
                            let e = Entity::from_bits(v);
                            if ctx.is_alive(e) {
                                ctx.despawn(e)?;
                            }
                        }
                        (None, None) => {}
                    }
                }
            }
            Track::Caption(c) if !suppressed => {
                // The locale the player asked for, so a translated caption
                // shows without a string table of that locale.
                let l = crate::bind::i18n::og_i18n_locale(engine_id);
                let locale = if l.requested.is_empty() {
                    l.active
                } else {
                    l.requested
                };
                if let Some((ki, k)) = eval::caption_at(c, &locale, t) {
                    out.captions.push((
                        ti32,
                        ki,
                        crate::host::wire::TimelineCaption {
                            id: String::new(),
                            text: k.text.clone(),
                            speaker: k.speaker.clone(),
                            spans: caption_spans(&k.spans),
                            position: k.position.clone(),
                        },
                    ));
                }
            }
            Track::Event(ks) if !suppressed => {
                for k in ks {
                    let run_it = spans.iter().any(|(a, b)| crossed(k.time, *a, *b))
                        || (k.retroactive && retro.is_some_and(|(a, b)| crossed(k.time, a, b)));
                    if run_it {
                        let mut parts = k.action.split(':').map(str::to_string);
                        let action = parts.next().unwrap_or_default();
                        if let Some(inbox) = lock(&registry(engine_id)).inbox.clone() {
                            inbox.push(action, parts.collect());
                        }
                    }
                }
            }
            Track::Transition(ks) if !suppressed => {
                if let Some(c) = eval::cover_at(ks, t) {
                    use og_ui_next::cover::{Cover, Side, Wipe};
                    let kind = match c.kind {
                        TransitionKind::Cut | TransitionKind::Fade => Wipe::Fade,
                        TransitionKind::Wipe => Wipe::Wipe,
                        TransitionKind::Dissolve => Wipe::Dissolve,
                        TransitionKind::Iris => Wipe::Iris,
                        TransitionKind::Slide => Wipe::Slide,
                    };
                    let side = [Side::Left, Side::Right, Side::Top, Side::Bottom];
                    let lin = og_core::color::srgb_to_linear;
                    crate::present::ui_next::cover(
                        engine_id,
                        Cover {
                            kind,
                            from: side[(c.from as usize).min(3)],
                            amount: c.amount,
                            revealing: c.revealing,
                            color: [lin(c.color.x), lin(c.color.y), lin(c.color.z), 1.0],
                        },
                    );
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// The scenes the `scene` tracks of `lt`, and of the timelines it nests,
/// have in the world at `t`: each `(track id, key, scene asset id)`, the
/// ids as [`evaluate`] numbers the tracks from `base`.
pub(super) fn scenes_at(
    lt: &Loaded,
    t: f32,
    base: u32,
    depth: usize,
    out: &mut Vec<(u32, u32, String)>,
) {
    for (ti, tr) in lt.timeline.tracks.iter().enumerate() {
        let id = base | ti as u32;
        match tr {
            Track::Scene(keys) => {
                if let Some(k) = eval::scene_at(keys, t) {
                    let scene = og_bundle::runtime::asset_id(&keys[k].scene);
                    out.push((id, k as u32, scene.to_string()));
                }
            }
            Track::Timeline(keys) if depth < og_timeline::NEST_DEPTH => {
                let at = eval::nested_at(keys, t, lt.timeline.duration, |_| 0.0);
                let Some((ki, _, _)) = at else { continue };
                let Some(child) = lt.nested.get(&keys[ki].play) else {
                    continue;
                };
                let cl = lock(child);
                let ct = eval::child_time(&keys[ki], t, cl.timeline.duration);
                scenes_at(&cl, ct, nest_id(id, ki), depth + 1, out);
            }
            _ => {}
        }
    }
}

/// A `vfx` track at time `t`: each key's effect is an og.Vfx the run owns
/// (with its voices) while `t` is inside it. Playback past a key starts
/// it; a start or a seek into one joins it at `t`, its startTick that many
/// ticks back and the ticks before marked run (so its events, shakes and
/// sounds already passed are not sent). It plays on its own clock from
/// there, whatever the timeline's speed; past its window the run lets it
/// go, to end as og.vfx ends it (its particles living out), and a seek
/// away despawns it.
#[allow(clippy::too_many_arguments)]
fn effects(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    r: &Rec,
    lt: &Loaded,
    run: &mut Run,
    (track, keys): (u32, &[og_timeline::VfxKey]),
    t: f32,
    spans: &[(f64, f64)],
) -> og_core::Result<()> {
    let (Some(vfx), Some(parent)) = (&r.vfx, &r.parent) else {
        return Ok(());
    };
    let (Ok(vfx_id), Ok(parent_id)) = (ctx.id_by_name(&vfx.schema), ctx.id_by_name(&parent.schema))
    else {
        return Ok(());
    };
    let tick = ctx.time().tick;
    let rate = ctx.time().rate as f32;
    // No span while playing: this tick seeked.
    let seeked = spans.is_empty();
    for (ki, k) in keys.iter().enumerate() {
        let Some(&(asset, seconds, looping)) = lt.effects.get(&k.effect) else {
            continue;
        };
        let behind = ((t - k.time) * rate).round();
        // Inside it, short of its last tick (where og.vfx ends it).
        let within = t >= k.time && (looping || behind + 1.0 < seconds * rate);
        if let Some(i) = run
            .voices
            .iter()
            .position(|v| v.0 == track && v.1 == ki as u32)
        {
            if within && !seeked {
                continue;
            }
            let (_, _, v) = run.voices.remove(i);
            let e = Entity::from_bits(v);
            if seeked && ctx.is_alive(e) {
                ctx.despawn(e)?;
            }
        }
        let fire = spans.iter().any(|(a, b)| crossed(k.time, *a, *b));
        let joined = seeked || spans.iter().all(|(a, _)| *a > f64::from(k.time));
        if !(within && (fire || joined)) {
            continue;
        }
        let at = if k.at.is_empty() {
            None
        } else {
            match ctx.find(&k.at) {
                Some(e) => Some(e),
                None => {
                    note(
                        engine_id,
                        format!(
                            "timeline {}: no entity '{}' for its vfx key at {} s",
                            lt.id, k.at, k.time
                        ),
                    );
                    continue;
                }
            }
        };
        let behind = behind.max(0.0) as u64;
        let seed = match k.seed {
            0 => (og_core::hash::splitmix64(u64::from(track) << 32 | ki as u64) as u32).max(1),
            s => s,
        };
        let from = tick.saturating_sub(behind);
        let mut v = json!({
            "asset": asset, "seed": seed, "startTick": from, "scale": k.scale, "despawn": true,
        });
        if !fire && behind > 0 {
            // Run through the tick before, its seconds as far.
            v["ran"] = json!(tick - 1);
            v["ranFrom"] = json!(from);
            v["elapsed"] = json!((tick - from) as f64 / f64::from(rate));
        }
        let mut parts = vec![
            (vfx_id, vfx.encode(None, Some(&v)).map_err(invalid)?),
            (
                r.transform.0,
                r.transform
                    .1
                    .encode(
                        None,
                        Some(
                            &json!({ "position": jv3(k.position), "quaternion": jq(k.quaternion) }),
                        ),
                    )
                    .map_err(invalid)?,
            ),
        ];
        if let Some(p) = at {
            let b = parent
                .encode(None, Some(&json!({ "entity": p.to_bits() })))
                .map_err(invalid)?;
            parts.push((parent_id, b));
        }
        let e = ctx.spawn_bytes(parts)?;
        run.voices.push((track, ki as u32, e.to_bits()));
    }
    Ok(())
}

/// The skeleton and clips of the model an entity draws (its og.Model's glTF).
fn model_clips(
    ctx: &SystemContext<'_>,
    engine_id: u32,
    r: &Rec,
    e: Entity,
) -> Result<(u64, BTreeMap<String, u64>), String> {
    let b = ctx.get_bytes(e, r.model.0).map_err(|_| {
        "it has no og.Model; name the glTF with `model \"<path>\"` in the track".to_string()
    })?;
    let asset = r.model.1.read::<record::Model>(&b)?.asset as f64;
    let eng = engine(engine_id)?;
    let path = {
        let a = eng.assets.borrow();
        super::assets::index_of(asset)
            .and_then(|i| a.entries.get(i))
            .map(|x| x.path.clone())
            .ok_or("its og.Model.asset is not a loaded glTF")?
    };
    clip_set(&eng, &path)
}

/// A shot track at time `t`: the key at or before it names
/// og.CameraBrain.solo (its blend and ease the brain's soloBlend and
/// soloEase); a `none` key, and the time before the first key, hand the
/// solo the run found back. Written only when it changes, so a game's own
/// solo set meanwhile stands until the next key.
fn shot(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    r: &Rec,
    lt: &Loaded,
    run: &mut Run,
    keys: &[og_timeline::ShotKey],
    t: f32,
) -> og_core::Result<()> {
    let Some(k) = keys.iter().rev().find(|k| k.time <= t) else {
        return Ok(());
    };
    let want = if k.camera.is_empty() {
        None
    } else {
        match ctx.find(&k.camera) {
            Some(e) => Some(e.to_bits()),
            None => {
                note(
                    engine_id,
                    format!(
                        "timeline {}: no entity '{}' for its shot track (a virtual camera's name)",
                        lt.id, k.camera
                    ),
                );
                None
            }
        }
    };
    let Some(cur) = solo_now(ctx, r)? else {
        return Ok(());
    };
    match (run.solo, want) {
        (None, Some(e)) => {
            run.solo = Some((cur, e));
            set_solo(ctx, r, e, k.blend, k.ease)?;
        }
        (Some((found, wrote)), Some(e)) if wrote != e => {
            run.solo = Some((found, e));
            set_solo(ctx, r, e, k.blend, k.ease)?;
        }
        (Some((found, _)), None) => {
            run.solo = None;
            set_solo(ctx, r, found, k.blend, k.ease)?;
        }
        _ => {}
    }
    Ok(())
}

/// A video track at the step's `t64`: the entity's og.VideoPlayer (the step
/// owner's without a name) plays the key's video from
/// `from + (t − key) · speed`, at the timeline's speed while it plays
/// (paused: the player holds that frame). og.timeline runs right before
/// og.video in the same tick, so og.video advances from the exact time
/// written here and assigns `VideoPlayer.texture` on Tick 1.
fn video(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    r: &Rec,
    lt: &Loaded,
    v: &og_timeline::VideoTrack,
    step: &Step<'_>,
) -> og_core::Result<Option<u64>> {
    let speed = step.playing.then_some(step.speed);
    let Some((ki, vt)) = eval::video_at_f64(v, step.t64) else {
        return Ok(None);
    };
    let (Ok(id), Some(l)) = (ctx.id_by_name(crate::bind::video::PLAYER), &r.video) else {
        return Ok(None);
    };
    let found = if v.entity.is_empty() {
        Some(step.owner)
    } else {
        ctx.find(&v.entity)
    };
    let Some(e) = found else {
        note(
            engine_id,
            format!(
                "timeline {}: no entity '{}' for its video track",
                lt.id, v.entity
            ),
        );
        return Ok(None);
    };
    let key = &v.keys[ki];
    let Some(&handle) = lt.videos.get(&key.video) else {
        return Ok(None);
    };
    let vloop = step.loop_range.map(|(la, lb)| {
        let va = f64::from(key.from) + (la - f64::from(key.time)).max(0.0) * f64::from(key.speed);
        let vb = f64::from(key.from) + (lb - f64::from(key.time)).max(0.0) * f64::from(key.speed);
        (va, vb)
    });
    show(
        ctx,
        (id, l),
        e,
        handle,
        vt,
        speed.is_some(),
        key.speed * speed.unwrap_or(1.0),
        vloop,
    )?;
    // Under the scene: the texture og.video gave the player, or the video's
    // primary texture on Tick 1 before og.video runs later in this tick.
    if v.layer != og_timeline::VideoLayer::Under {
        return Ok(None);
    }
    let mut texture = l
        .read::<record::VideoPlayer>(&ctx.get_bytes(e, id)?)
        .map_err(invalid)?
        .texture;
    if texture == 0
        && let Ok(eng) = engine(engine_id)
        && let Some(info) = crate::bind::video::info_of(&eng, handle)
    {
        texture = info.texture;
    }
    Ok((texture != 0).then_some(texture))
}

/// og.Camera.backgroundTexture after the timelines of a tick: the plate the
/// first of them showing one wants, else 0 where it still names a
/// timeline's own player's texture (`owned`: the plate its track left
/// there). A game's own background texture is left alone.
pub(super) fn plate(
    ctx: &mut SystemContext<'_>,
    r: &Rec,
    want: Option<u64>,
    owned: &std::collections::BTreeSet<u64>,
) -> og_core::Result<()> {
    if !ctx.has_resource_id(r.camera.0)? {
        return Ok(());
    }
    let bytes = ctx.resource_bytes(r.camera.0)?;
    let now = r
        .camera
        .1
        .read::<record::Camera>(&bytes)
        .map_err(invalid)?
        .background_texture;
    let next = match want {
        Some(t) => t,
        None if owned.contains(&now) => 0,
        None => now,
    };
    if next != now {
        let out = r
            .camera
            .1
            .encode(
                Some(&bytes),
                Some(&json!({ "backgroundTexture": next as f64 })),
            )
            .map_err(invalid)?;
        ctx.set_resource_bytes(r.camera.0, &out)?;
    }
    Ok(())
}

/// Sets `e`'s og.VideoPlayer to `video` at `time` and `speed`, playing or
/// holding that frame. Written only when it differs.
#[allow(clippy::too_many_arguments)]
fn show(
    ctx: &mut SystemContext<'_>,
    player: (SchemaId, &crate::host::codec::Layout),
    e: Entity,
    video: u64,
    time: f64,
    playing: bool,
    speed: f32,
    loop_range: Option<(f64, f64)>,
) -> og_core::Result<()> {
    let (id, l) = player;
    let old = ctx.get_bytes(e, id).ok();
    let mut p = match &old {
        Some(b) => l.decode(b),
        None => json!({}),
    };
    p["video"] = json!(video);
    p["time"] = json!(time.max(0.0));
    p["playing"] = json!(playing);
    p["speed"] = json!(speed);
    if let Some((a, b)) = loop_range
        && b > a
    {
        p["loop"] = json!(true);
        p["loopStart"] = json!(a);
        p["loopEnd"] = json!(b);
    } else {
        p["loop"] = json!(false);
        p["loopStart"] = json!(0.0);
        p["loopEnd"] = json!(0.0);
    }
    let out = l.encode(old.as_deref(), Some(&p)).map_err(invalid)?;
    match old {
        Some(b) if b == out => {}
        Some(_) => ctx.set_bytes(e, id, &out)?,
        None => ctx.insert_bytes(e, id, &out)?,
    }
    Ok(())
}

/// A stopped timeline's pre-roll (og.Timeline.preroll) at `t`: its own
/// video tracks' player, the owner's og.VideoPlayer, holds the frame the
/// track shows at `t`, or the first key's first frame when the video
/// starts later, so its decoder has it before the timeline plays. A video
/// track that names an entity is left alone: that player may be showing
/// something else until the timeline takes it.
pub(super) fn preroll(
    ctx: &mut SystemContext<'_>,
    r: &Rec,
    lt: &Loaded,
    owner: Entity,
    t: f32,
) -> og_core::Result<()> {
    let (Ok(id), Some(l)) = (ctx.id_by_name(crate::bind::video::PLAYER), &r.video) else {
        return Ok(());
    };
    for track in &lt.timeline.tracks {
        let Track::Video(v) = track else { continue };
        if !v.entity.is_empty() {
            continue;
        }
        let at = eval::video_at_f64(v, f64::from(t))
            .map(|(k, time)| (&v.keys[k], time))
            .or_else(|| v.keys.first().map(|k| (k, f64::from(k.from))));
        if let Some((key, time)) = at
            && let Some(&handle) = lt.videos.get(&key.video)
        {
            show(ctx, (id, l), owner, handle, time, false, key.speed, None)?;
        }
    }
    Ok(())
}

/// og.CameraBrain.solo now, if the brain is registered.
fn solo_now(ctx: &SystemContext<'_>, r: &Rec) -> og_core::Result<Option<u64>> {
    let Ok(id) = ctx.id_by_name(crate::present::feel::vcam::BRAIN) else {
        return Ok(None);
    };
    if !ctx.has_resource_id(id)? {
        return Ok(None);
    }
    let Some(l) = &r.brain else {
        return Ok(None);
    };
    let v: record::CameraBrain = l.read(&ctx.resource_bytes(id)?).map_err(invalid)?;
    Ok(Some(v.solo))
}

/// Writes og.CameraBrain's solo and its blend (`blend` below 0: the
/// camera's own).
pub(super) fn set_solo(
    ctx: &mut SystemContext<'_>,
    r: &Rec,
    solo: u64,
    blend: f32,
    ease: og_tween::Ease,
) -> og_core::Result<()> {
    let (Ok(id), Some(l)) = (ctx.id_by_name(crate::present::feel::vcam::BRAIN), &r.brain) else {
        return Ok(());
    };
    if !ctx.has_resource_id(id)? {
        return Ok(());
    }
    let bytes = ctx.resource_bytes(id)?;
    let mut v = l.decode(&bytes);
    v["solo"] = json!(solo);
    v["soloBlend"] = json!(blend);
    v["soloEase"] = json!(ease.to_text());
    let out = l.encode(Some(&bytes), Some(&v)).map_err(invalid)?;
    if out != bytes {
        ctx.set_resource_bytes(id, &out)?;
    }
    Ok(())
}

fn camera(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    r: &Rec,
    lt: &Loaded,
    run: &mut Run,
    c: &og_timeline::CameraTrack,
    t: f32,
) -> og_core::Result<()> {
    let at = eval::camera_at(c, t);
    let bytes = ctx.resource_bytes(r.camera.0)?;
    let mut cam = r.camera.1.decode(&bytes);
    let mut row = r.camera.1.read::<record::Camera>(&bytes).map_err(invalid)?;
    if run.camera.is_none() {
        let (p, q) = (row.position, row.quaternion);
        run.camera = Some([p.x, p.y, p.z, q.x, q.y, q.z, q.w, row.fov]);
    }
    let (pos, target) = match &c.mode {
        CameraMode::Keys => (at.position, at.target),
        CameraMode::Rail(name) => {
            let p = lt.paths.get(name).cloned().or_else(|| {
                let reg = registry(engine_id);
                let r = lock(&reg);
                r.named.get(name).and_then(|h| r.path(*h))
            });
            let Some(p) = p else {
                note(
                    engine_id,
                    format!(
                        "timeline {}: the camera's rail '{name}' is neither a path of the timeline nor of a spawned scene",
                        lt.id
                    ),
                );
                return Ok(());
            };
            let s = p.sample(at.at.unwrap_or(0.0));
            (
                Some(s.position),
                Some(at.target.unwrap_or(s.position + s.tangent)),
            )
        }
        CameraMode::Follow(name) => {
            let Some(e) = ctx.find(name) else {
                note(
                    engine_id,
                    format!(
                        "timeline {}: no entity '{name}' for the camera to follow",
                        lt.id
                    ),
                );
                return Ok(());
            };
            let b = ctx.get_bytes(e, r.transform.0)?;
            let p = r
                .transform
                .1
                .read::<record::Transform>(&b)
                .map_err(invalid)?
                .position;
            (
                Some(p + at.position.unwrap_or(Vec3::new(0.0, 2.0, 6.0))),
                Some(p + at.target.unwrap_or(Vec3::new(0.0, 1.0, 0.0))),
            )
        }
    };
    if let Some(p) = pos {
        cam["position"] = jv3(p);
    }
    let eye = pos.unwrap_or(row.position);
    let look = target.map(|target| og_core::facing::camera_look(eye, target, og_core::facing::UP));
    if let Some(q) = look {
        row.quaternion = q;
        cam["quaternion"] = jq(q);
    }
    if let Some(roll) = at.roll {
        // About the view direction, from the look (or the camera it found):
        // never accumulated over ticks.
        let base = look.unwrap_or_else(|| {
            let c = run
                .camera
                .unwrap_or([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 50.0]);
            Quat::from_xyzw(c[3], c[4], c[5], c[6])
        });
        let (s, c) = og_core::math::sin_cos(roll * (std::f32::consts::PI / 360.0));
        row.quaternion = (base * Quat::from_xyzw(0.0, 0.0, s, c)).normalize();
        cam["quaternion"] = jq(row.quaternion);
    }
    if let Some(f) = at.fov {
        row.fov = f;
        cam["fov"] = json!(f);
    }
    // blendIn and blendOut: part way between the camera it took (which it
    // hands back at the end) and its own pose.
    let w = eval::camera_weight(c, t, lt.timeline.duration);
    if w < 1.0
        && let Some(from) = run.camera
    {
        let (p, q) = (
            Vec3::new(from[0], from[1], from[2]),
            Quat::from_xyzw(from[3], from[4], from[5], from[6]),
        );
        cam["position"] = jv3(p.lerp(eye, w));
        cam["quaternion"] = jq(og_core::math::quat_slerp(q, row.quaternion, w).normalize());
        cam["fov"] = json!(from[7] + (row.fov - from[7]) * w);
    }
    let out = r
        .camera
        .1
        .encode(Some(&bytes), Some(&cam))
        .map_err(invalid)?;
    ctx.set_resource_bytes(r.camera.0, &out)?;
    // Focus: og.PostEffects' depth of field while the track owns the camera.
    let on = eval::focus_on_at(c, t);
    let distance = match on {
        Some(name) => match ctx.find(name) {
            Some(e) => {
                let b = ctx.get_bytes(e, r.transform.0)?;
                let focus: record::Transform = r.transform.1.read(&b).map_err(invalid)?;
                Some((focus.position - eye).length())
            }
            None => {
                note(
                    engine_id,
                    format!(
                        "timeline {}: no entity '{name}' for the camera to focus on",
                        lt.id
                    ),
                );
                None
            }
        },
        None => at.focus,
    };
    if distance.is_none() && at.focus_range.is_none() {
        return Ok(());
    }
    let Some(post) = r
        .post
        .as_ref()
        .filter(|_| super::granted(engine_id, "og.PostEffects"))
    else {
        return Ok(());
    };
    let base = ctx.resource_bytes(post.0).ok();
    let defaults;
    let bytes = match &base {
        Some(bytes) => bytes,
        None => {
            defaults = post.1.encode(None, None).map_err(invalid)?;
            &defaults
        }
    };
    let mut pv = post.1.decode(bytes);
    if run.focus.is_none() {
        let p = post.1.read::<record::PostEffects>(bytes).map_err(invalid)?;
        run.focus = Some([
            if p.depth_of_field { 1.0 } else { 0.0 },
            p.dof_focus_distance,
            p.dof_focus_range,
        ]);
    }
    pv["depthOfField"] = json!(true);
    if let Some(d) = distance {
        pv["dofFocusDistance"] = json!(d.max(0.01));
    }
    if let Some(range) = at.focus_range {
        pv["dofFocusRange"] = json!(range);
    }
    let out = post.1.encode(base.as_deref(), Some(&pv)).map_err(invalid)?;
    ctx.set_resource_bytes(post.0, &out)
}

/// The layout of a world read's record (`og.PointLight.intensity`) and the
/// field after it: the longest record name with a layout.
pub(super) fn record_of<'a>(
    layouts: &BTreeMap<String, Layout>,
    path: &'a str,
) -> Option<(&'a str, &'a str)> {
    path.rmatch_indices('.')
        .map(|(i, _)| (&path[..i], &path[i + 1..]))
        .find(|(rec, _)| layouts.contains_key(*rec))
}

/// The engine records a light, visibility or blendshape track may write
/// on its entity, in the order they are tried.
pub(super) fn track_records(kind: og_timeline::FieldsKind) -> &'static [&'static str] {
    use og_timeline::FieldsKind as K;
    match kind {
        K::Light => &[
            "og.DirectionalLight",
            "og.PointLight",
            "og.SpotLight",
            "og.RectLight",
            "og.Light2D",
        ],
        K::Visibility => &[
            "og.Mesh",
            "og.Model",
            "og.Sprite",
            "og.ParticleSystem",
            "og.Decal",
            "og.Lines",
            "og.Points",
            "og.Tilemap",
            "og.Rope",
            "og.Cloth",
            "og.SoftBody",
            "og.Terrain",
            "og.Fluid2D",
            "og.Fluid3D",
        ],
        K::Blendshape => &["og.Blendshapes"],
        K::Post => &["og.PostEffects"],
        K::Property | K::Material => &[],
    }
}

/// A value as the JSON its field's layout encodes: lanes for a vector,
/// colour or quaternion, a bool, an enum's variant, a number.
fn field_json(f: &crate::host::codec::FieldLayout, v: &og_timeline::FieldValue) -> Option<Value> {
    use crate::host::codec::Kind;
    use og_timeline::FieldValue as V;
    let lanes = f.kind.keys();
    Some(match (v, f.kind) {
        (V::Word(w), Kind::Bool) => json!(w == "true"),
        (V::Numbers(n), Kind::Bool) => json!(n.first().is_some_and(|x| *x != 0.0)),
        (V::Word(w), Kind::Enum | Kind::Ease) => json!(w),
        (V::Numbers(n), _) if !lanes.is_empty() => {
            let mut m = serde_json::Map::new();
            for (k, x) in lanes.iter().zip(n) {
                m.insert((*k).to_string(), json!(x));
            }
            Value::Object(m)
        }
        (V::Numbers(n), Kind::U32 | Kind::I32) => json!(n.first()?.round()),
        (V::Numbers(n), Kind::F32 | Kind::F64) => json!(n.first()?),
        _ => return None,
    })
}

/// How a field of `kind` moves between keys.
fn mix_of(kind: crate::host::codec::Kind) -> eval::Mix {
    use crate::host::codec::Kind;
    match kind {
        Kind::Quaternion => eval::Mix::Slerp,
        Kind::F32 | Kind::F64 | Kind::Vector2 | Kind::Vector3 | Kind::Color => eval::Mix::Lerp,
        _ => eval::Mix::Step,
    }
}

/// A property, light, visibility, post or blendshape track at `t`: each
/// field it sets, written into its record on its entity (or the resource).
fn fields(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    id: &str,
    f: &og_timeline::FieldsTrack,
    t: f32,
) -> og_core::Result<()> {
    use og_timeline::FieldsKind as K;
    let Ok(eng) = engine(engine_id) else {
        return Ok(());
    };
    let layouts = eng.state.borrow().layouts.clone();
    let entity = if f.entity.is_empty() {
        None
    } else {
        match ctx.find(&f.entity) {
            Some(e) => Some(e),
            None => {
                note(
                    engine_id,
                    format!(
                        "timeline {id}: no entity '{}' for its {} track",
                        f.entity,
                        f.kind.name()
                    ),
                );
                return Ok(());
            }
        }
    };
    // (record, field) for each field the keys set.
    let mut targets: Vec<(String, String, String)> = Vec::new();
    for name in f.fields() {
        match f.kind {
            K::Property => match record_of(&layouts, name) {
                Some((rec, field)) => targets.push((rec.into(), field.into(), name.into())),
                None => note(
                    engine_id,
                    format!("timeline {id}: '{name}' names no component or resource this game has"),
                ),
            },
            K::Post => targets.push(("og.PostEffects".into(), name.into(), name.into())),
            _ => {
                let Some(e) = entity else { continue };
                let mut any = false;
                for rec in track_records(f.kind) {
                    let Ok(sid) = ctx.id_by_name(rec) else {
                        continue;
                    };
                    if ctx.get_bytes(e, sid).is_ok()
                        && layouts.get(*rec).is_some_and(|l| l.field(name).is_some())
                    {
                        targets.push(((*rec).into(), name.into(), name.into()));
                        any = true;
                        if f.kind == K::Light {
                            break;
                        }
                    }
                }
                if !any && f.kind == K::Blendshape {
                    targets.push(("og.Blendshapes".into(), name.into(), name.into()));
                } else if !any {
                    note(
                        engine_id,
                        format!(
                            "timeline {id}: '{}' has no {} with '{name}' for its {} track",
                            f.entity,
                            track_records(f.kind).join(" or "),
                            f.kind.name()
                        ),
                    );
                }
            }
        }
    }
    // One write per record.
    let mut recs: Vec<&str> = targets.iter().map(|x| x.0.as_str()).collect();
    recs.dedup();
    for rec in recs {
        if !super::granted(engine_id, rec) {
            note(
                engine_id,
                format!(
                    "timeline {id}: {rec} was not registered when the timeline loaded; its {} track writes nothing to it",
                    f.kind.name()
                ),
            );
            continue;
        }
        let Some(layout) = layouts.get(rec) else {
            continue;
        };
        let Ok(sid) = ctx.id_by_name(rec) else {
            continue;
        };
        let resource = layout.kind == crate::host::codec::RecordKind::Resource;
        let base = match (resource, entity) {
            (true, _) => ctx.resource_bytes(sid).ok(),
            (false, Some(e)) => ctx.get_bytes(e, sid).ok(),
            (false, None) => {
                note(
                    engine_id,
                    format!(
                        "timeline {id}: {rec} is a component: name the entity, `track {} \"crate\" {{`",
                        f.kind.name()
                    ),
                );
                continue;
            }
        };
        let mut v = match &base {
            Some(b) => layout.decode(b),
            None => json!({}),
        };
        if f.kind == K::Blendshape {
            v["source"] = json!("component");
        }
        for (_, field, name) in targets.iter().filter(|x| x.0 == rec) {
            let Some((_, fl)) = layout.field(field) else {
                note(
                    engine_id,
                    format!("timeline {id}: {rec} has no field '{field}'"),
                );
                continue;
            };
            let Some(value) = eval::field_at(f, name, t, mix_of(fl.kind)) else {
                continue;
            };
            match field_json(fl, &value) {
                Some(j) => v[field.as_str()] = j,
                None => note(
                    engine_id,
                    format!("timeline {id}: {rec}.{field} cannot take {value:?}"),
                ),
            }
        }
        let out = layout.encode(base.as_deref(), Some(&v)).map_err(invalid)?;
        match (resource, entity, base.is_some()) {
            (true, _, _) => ctx.set_resource_bytes(sid, &out)?,
            (false, Some(e), true) => ctx.set_bytes(e, sid, &out)?,
            (false, Some(e), false) => ctx.insert_bytes(e, sid, &out)?,
            _ => {}
        }
    }
    Ok(())
}
