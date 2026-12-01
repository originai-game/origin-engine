use super::*;

/// Applies last tick's og.MediaIntent to the players they name: a
/// video's playing, time and loop, and its sound's (or a sound's own)
/// volume, playing and loop.
fn apply_media(
    ctx: &mut SystemContext<'_>,
    layouts: &MediaLayouts,
    audio: &(SchemaId, Layout),
) -> og_core::Result<Vec<Entity>> {
    let bad = |e: String| og_core::Error::new(og_core::ErrorKind::Invalid, e);
    let mut named = Vec::new();
    let Some(intent) = &layouts.intent else {
        return Ok(named);
    };
    let Ok(id) = ctx.id_by_name(MEDIA_INTENT) else {
        return Ok(named);
    };
    let player = ctx.id_by_name(PLAYER).ok();
    for bytes in ctx.events_bytes(id)? {
        let i: record::MediaIntent = intent.read(&bytes).map_err(bad)?;
        let e = Entity::from_bits(i.player);
        let (playing, repeat, seek) = (i.playing, i.repeat, i.seek);
        let gain = f64::from(i.gain);
        named.push(e);
        let is_video = match player {
            Some(p) => match ctx.get_bytes(e, p) {
                Ok(b) => {
                    let mut v = layouts.player.decode(&b);
                    if playing >= 0 {
                        v["playing"] = json!(playing == 1);
                    }
                    if repeat >= 0 {
                        v["loop"] = json!(repeat == 1);
                    }
                    if seek >= 0.0 {
                        v["time"] = json!(seek);
                    }
                    let out = layouts.player.encode(Some(&b), Some(&v)).map_err(bad)?;
                    ctx.set_bytes(e, p, &out)?;
                    true
                }
                Err(_) => false,
            },
            None => false,
        };
        let Ok(ab) = ctx.get_bytes(e, audio.0) else {
            continue;
        };
        let mut s = audio.1.decode(&ab);
        if gain >= 0.0 {
            s["volume"] = json!(gain);
        }
        // A video's sound follows the picture (the loop below); a sound
        // of its own plays as asked.
        if !is_video {
            if playing >= 0 {
                s["playing"] = json!(playing == 1);
            }
            if repeat >= 0 {
                s["loop"] = json!(repeat == 1);
            }
        }
        let out = audio.1.encode(Some(&ab), Some(&s)).map_err(bad)?;
        ctx.set_bytes(e, audio.0, &out)?;
    }
    Ok(named)
}

/// The layouts og.video decodes.
struct MediaLayouts {
    player: Layout,
    intent: Option<Layout>,
}

fn record(
    world: &World,
    layouts: &BTreeMap<String, Layout>,
    name: &str,
) -> Result<(SchemaId, Layout), String> {
    let id = world.id_by_name(name).map_err(|e| e.reason().to_string())?;
    let layout = layouts
        .get(name)
        .cloned()
        .ok_or_else(|| format!("{name} has no layout"))?;
    Ok((id, layout))
}

/// Schedules `og.video` here (after og.timeline, before og.audio).
/// og.VideoPlayer is lazy (crate::engine::lazy): registered, and granted to this
/// system, when a game first names it, so a world without footage keeps
/// its type table and hash; until then the system has nothing to play.
pub(crate) fn install(
    world: &mut World,
    mount: crate::engine::Mount<'_>,
    layouts: &BTreeMap<String, Layout>,
) -> Result<(), String> {
    let engine_id = mount.id;
    let player = layouts
        .get(PLAYER)
        .cloned()
        .ok_or_else(|| format!("{PLAYER} has no layout"))?;
    let audio = record(world, layouts, AUDIO)?;
    let shared = mount.modules.video.clips.clone();
    let player = MediaLayouts {
        player,
        intent: layouts.get(MEDIA_INTENT).cloned(),
    };
    world
        .add_system(
            SystemDesc {
                name: VIDEO_SYSTEM.into(),
                writes: vec![AUDIO.into()],
                ..Default::default()
            },
            move |ctx| run(ctx, engine_id, &shared, &player, &audio),
        )
        .map_err(|e| e.reason().to_string())
}

/// The frame shown at `time` (a hair of slack, so a sum of ticks that lands
/// a rounding short of a frame's start shows that frame).
fn frame_at(time: f64, c: &Clip) -> u32 {
    ((time * f64::from(c.fps) + 1e-6).floor().max(0.0) as u32).min(c.frames.saturating_sub(1))
}

/// Picks the localized audio track matching `locale` (exact BCP-47 tag first,
/// then primary language subtag), falling back to the base track.
fn sound_for_locale(c: &Clip, locale: &str) -> u64 {
    if c.locale_sounds.is_empty() || locale.is_empty() {
        return c.sound;
    }
    if let Some((_, h)) = c
        .locale_sounds
        .iter()
        .find(|(tag, _)| tag.eq_ignore_ascii_case(locale))
    {
        return *h;
    }
    if let Some(lang) = locale.split(['-', '_']).next()
        && let Some((_, h)) = c.locale_sounds.iter().find(|(tag, _)| {
            tag.split(['-', '_'])
                .next()
                .is_some_and(|l| l.eq_ignore_ascii_case(lang))
        })
    {
        return *h;
    }
    c.sound
}

fn stop_audio(
    ctx: &mut SystemContext<'_>,
    e: Entity,
    audio: &(SchemaId, Layout),
    bad: &impl Fn(String) -> og_core::Error,
) -> og_core::Result<()> {
    let Ok(ab) = ctx.get_bytes(e, audio.0) else {
        return Ok(());
    };
    let mut s = audio.1.decode(&ab);
    if s["playing"].as_bool() == Some(true) {
        s["playing"] = json!(false);
        let out = audio.1.encode(Some(&ab), Some(&s)).map_err(bad)?;
        ctx.set_bytes(e, audio.0, &out)?;
    }
    Ok(())
}

fn run(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    shared: &Mutex<IdMap<u64, Clip>>,
    layouts: &MediaLayouts,
    audio: &(SchemaId, Layout),
) -> og_core::Result<()> {
    let bad = |e: String| og_core::Error::new(og_core::ErrorKind::Invalid, e);
    apply_media(ctx, layouts, audio)?;
    let Ok(id) = ctx.id_by_name(PLAYER) else {
        return Ok(());
    };
    let player = &(id, layouts.player.clone());
    // The tick's step as og.audio counts it (a whole number of ticks a
    // second): a player's time advances by speed / rate, the one step the
    // tick rate gives, so its playhead moves with its sound's.
    let rate = ctx.time().rate;
    let mut entities: Vec<Entity> = Vec::new();
    let players = QueryDesc {
        write: vec![PLAYER.into()],
        ..QueryDesc::default()
    };
    for a in ctx.query_with(&players)? {
        entities.extend_from_slice(a.entities());
    }
    let clips = shared.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let decoded: Vec<(Entity, Vec<u8>, Value, record::VideoPlayer)> = entities
        .into_iter()
        .map(|e| {
            let bytes = ctx.get_bytes(e, player.0)?;
            let v = player.1.decode(&bytes);
            let row = player.1.read::<record::VideoPlayer>(&bytes).map_err(bad)?;
            Ok((e, bytes, v, row))
        })
        .collect::<og_core::Result<_>>()?;
    let textures = assign(engine_id, decoded.iter().map(|d| &d.3)).map_err(bad)?;
    let locale = {
        let l = crate::bind::i18n::og_i18n_locale(engine_id);
        if l.requested.is_empty() {
            l.active
        } else {
            l.requested
        }
    };
    for ((e, bytes, mut v, row), texture) in decoded.into_iter().zip(textures) {
        let Some(c) = clips.get(&row.video) else {
            if row.texture != 0 {
                v["texture"] = json!(0.0);
                let out = player.1.encode(Some(&bytes), Some(&v)).map_err(bad)?;
                ctx.set_bytes(e, player.0, &out)?;
            }
            stop_audio(ctx, e, audio, &bad)?;
            continue;
        };
        let fps = f64::from(c.fps);
        let speed = f64::from(row.speed).clamp(0.0, 4.0);
        let playing = row.playing;
        let looped = row.r#loop;
        let has_sub_loop = looped && row.loop_end > row.loop_start && row.loop_start >= 0.0;
        let loop_start = if has_sub_loop {
            row.loop_start.min(c.seconds)
        } else {
            0.0
        };
        let loop_end = if has_sub_loop {
            row.loop_end.min(c.seconds)
        } else {
            c.seconds
        };
        let start = row.time.max(0.0);
        // A player this system has not written yet starts where it says;
        // afterwards a time outside the frame last written is a seek.
        let fresh = row.texture == 0;
        let last = f64::from(row.frame);
        let seek = !fresh && (start < last / fps - 1e-4 || start >= (last + 1.0) / fps + 1e-4);
        let mut time = start;
        if playing {
            time += speed / f64::from(rate);
        }
        let mut finished = false;
        if has_sub_loop && loop_end > loop_start {
            if time >= loop_end {
                let span = loop_end - loop_start;
                time = loop_start + (time - loop_start).rem_euclid(span);
            }
        } else if time >= c.seconds {
            if looped && c.seconds > 0.0 {
                time %= c.seconds;
            } else {
                time = c.seconds;
                finished = true;
            }
        }
        v["time"] = json!(time);
        v["frame"] = json!(frame_at(time, c));
        v["finished"] = json!(finished);
        v["texture"] = json!(texture as f64);
        let out = player.1.encode(Some(&bytes), Some(&v)).map_err(bad)?;
        ctx.set_bytes(e, player.0, &out)?;
        // The sound: started at the video's time, stopped for a tick on a
        // seek so it starts again there on the next. A silent clip stops any
        // sound left over from an earlier video on the same entity.
        let sound = sound_for_locale(c, &locale);
        if sound == 0 {
            stop_audio(ctx, e, audio, &bad)?;
            continue;
        }
        let Ok(ab) = ctx.get_bytes(e, audio.0) else {
            continue;
        };
        let mut s = audio.1.decode(&ab);
        s["sound"] = json!(sound as f64);
        s["playing"] = json!(playing && !finished && !seek && speed > 0.0);
        s["playbackRate"] = json!(speed.max(0.0625));
        s["loop"] = json!(looped);
        // The loop wraps where the picture does, never at the sound's own
        // end (an encoder's last frame may run past it).
        s["loopStart"] = json!(loop_start);
        s["loopEnd"] = json!(loop_end);
        s["startOffset"] = json!(start);
        let out = audio.1.encode(Some(&ab), Some(&s)).map_err(bad)?;
        ctx.set_bytes(e, audio.0, &out)?;
    }
    Ok(())
}
