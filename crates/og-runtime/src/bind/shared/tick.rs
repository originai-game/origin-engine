use super::*;

/// Schedules og.shared on a world that names its records
/// (`crate::engine::lazy`), right after og.net: before the game's systems,
/// so they see this tick's remote avatars.
pub(crate) fn enable(world: &mut World, mount: crate::engine::Mount<'_>) -> og_core::Result<()> {
    if world.systems().contains(&SYSTEM) || RECORDS.iter().any(|r| world.id_by_name(r).is_err()) {
        // The last of og.shared's records to register schedules it.
        return Ok(());
    }
    let engine_id = mount.id;
    let mut writes: Vec<String> = RECORDS.iter().map(|s| s.to_string()).collect();
    writes.push(TRANSFORM.into());
    let mut reads = Vec::new();
    if world.id_by_name(ORIGIN).is_ok() {
        reads.push(ORIGIN.to_string());
    }
    world.add_system(
        SystemDesc {
            name: SYSTEM.into(),
            reads,
            writes,
            queries: vec![QueryDesc {
                read: vec![AVATAR.into()],
                write: vec![TRANSFORM.into()],
                ..QueryDesc::default()
            }],
            ..Default::default()
        },
        move |ctx| system(ctx, engine_id),
    )?;
    // Before the systems mounted after og.net (og.story's), so before the game's.
    match world.move_system_before(SYSTEM, crate::bind::story::SYSTEM) {
        Ok(()) => Ok(()),
        Err(_) => Ok(()),
    }
}

fn invalid(e: impl std::fmt::Display) -> og_core::Error {
    og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string())
}

/// What a tick's system holds of the records it writes.
struct Recs {
    layouts: BTreeMap<String, Layout>,
}

impl Recs {
    fn get(&self, name: &str) -> og_core::Result<&Layout> {
        self.layouts
            .get(name)
            .ok_or_else(|| invalid(format!("{name} has no layout")))
    }

    fn event(&self, ctx: &SystemContext<'_>, name: &str, v: &Value) -> og_core::Result<()> {
        let bytes = self.get(name)?.encode(None, Some(v)).map_err(invalid)?;
        ctx.send_bytes(ctx.id_by_name(name)?, &bytes)
    }
}

/// A String event field holds at most 63 bytes, cut on a character.
fn short(s: &str) -> String {
    let mut end = s.len().min(63);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

/// The yaw (about y) of a rotation, radians.
fn yaw_of(q: &Value) -> f32 {
    let g = |k: &str| q[k].as_f64().unwrap_or(0.0);
    let (x, y, z, w) = (g("x"), g("y"), g("z"), g("w"));
    og_core::math::double::atan2(2.0 * (w * y + x * z), 1.0 - 2.0 * (x * x + y * y)) as f32
}

fn quat_arr(yaw: f32) -> [f32; 4] {
    let h = f64::from(yaw) * 0.5;
    let (s, c) = og_core::math::double::sin_cos(h);
    [0.0, s as f32, 0.0, c as f32]
}

fn quat_of(yaw: f32) -> Value {
    let h = f64::from(yaw) * 0.5;
    let (s, c) = og_core::math::double::sin_cos(h);
    json!({ "x": 0.0, "y": s, "z": 0.0, "w": c })
}

fn vec3(v: &Value) -> [f64; 3] {
    [&v["x"], &v["y"], &v["z"]].map(|c| c.as_f64().unwrap_or(0.0))
}

fn system(ctx: &mut SystemContext<'_>, engine_id: u32) -> og_core::Result<()> {
    let Ok(eng) = engine(engine_id) else {
        return Ok(());
    };
    let time = ctx.time();
    let tick = time.tick;
    let dt = time.seconds(1);
    let recs = Recs {
        layouts: {
            let st = eng.state.borrow();
            let mut names: Vec<&str> = RECORDS.to_vec();
            names.extend([TRANSFORM, ORIGIN]);
            let (avatar, object) = with(engine_id, |s| (s.avatar.clone(), s.object.clone()));
            let mut m: BTreeMap<String, Layout> = names
                .iter()
                .filter_map(|n| st.layouts.get(*n).map(|l| (n.to_string(), l.clone())))
                .collect();
            for c in [avatar, object] {
                if !c.is_empty()
                    && let Some(l) = st.layouts.get(&c)
                {
                    m.insert(c, l.clone());
                }
            }
            m
        },
    };
    let settings = {
        let id = ctx.id_by_name(WORLD)?;
        recs.get(WORLD)?
            .read::<record::SharedWorld>(&ctx.resource_bytes(id)?)
            .unwrap_or_default()
    };
    // The world's zero (og.WorldOrigin): shared places are absolute.
    let origin = match (ctx.id_by_name(ORIGIN), recs.layouts.get(ORIGIN)) {
        (Ok(id), Some(l)) => ctx
            .resource_bytes(id)
            .ok()
            .and_then(|b| l.read::<record::WorldOrigin>(&b).ok())
            .map_or([0.0; 3], |o| [o.x, o.y, o.z]),
        _ => [0.0; 3],
    };
    let transform = (ctx.id_by_name(TRANSFORM)?, recs.get(TRANSFORM)?.clone());
    // The local avatar: the first og.SharedAvatar in entity order.
    let local = {
        let mut found: Vec<Entity> = ctx.query(0)?.flat_map(|v| v.entities().to_vec()).collect();
        found.sort_by_key(|e| e.to_bits());
        found.first().copied()
    };

    let inbox = with(engine_id, |s| {
        s.send_hz = settings.send_rate_hz;
        s.events.clear();
        std::mem::take(&mut s.inbox)
    });
    for ev in inbox {
        apply(ctx, engine_id, &recs, &transform, local, origin, tick, &ev)?;
    }

    // Avatars held across a reconnect that the server did not enter again
    // within a second of server ticks have left.
    let stale: Vec<(String, Entity)> = with(engine_id, |s| {
        if s.newest < s.resumed_until {
            return Vec::new();
        }
        let Some(fresh) = s.objects_fresh.take() else {
            return Vec::new();
        };
        let gone: Vec<String> = s
            .objects
            .keys()
            .filter(|k| !fresh.contains(*k))
            .cloned()
            .collect();
        gone.into_iter()
            .filter_map(|k| s.objects.remove(&k).map(|(e, _)| (k, e)))
            .collect()
    });
    for (key, e) in stale {
        object_gone(ctx, &recs, &key, e)?;
    }
    let gone: Vec<Remote> = with(engine_id, |s| {
        if s.resumed.is_empty() || s.newest < s.resumed_until {
            return Vec::new();
        }
        std::mem::take(&mut s.resumed).into_values().collect()
    });
    for r in gone {
        let _ = ctx.despawn(r.entity);
        recs.event(
            ctx,
            PRESENCE_LEFT,
            &json!({ "entity": r.entity.to_bits(), "player": short(&r.player) }),
        )?;
    }

    // Reconnecting: ask again when the wait is over; give up after 30 s.
    with(engine_id, |s| {
        if s.state != SharedState::Reconnecting {
            return;
        }
        let lost = s.lost_at.unwrap_or(tick);
        if (tick - lost) as f64 * dt * 1000.0 > RECONNECT_FOR_MS {
            s.state = SharedState::Refused;
            s.reason = "offline: no connection for 30 s".into();
            s.asking = false;
            // Nothing left to resume.
            s.session = None;
            s.inbox.push(SessionInput::GaveUp);
            return;
        }
        if !s.asking && s.retry_at.is_some_and(|t| tick >= t) {
            s.retry_at = None;
            s.connect(true);
        }
    });

    // og.shared.teleport: the avatar moves as the tick starts.
    if let (Some(e), Some(at)) = (local, with(engine_id, |s| s.teleport.take())) {
        let rel = [at[0] - origin[0], at[1] - origin[1], at[2] - origin[2]];
        let (old, _) = local_transform(ctx, &transform, e)?;
        let b = transform
            .1
            .encode(
                Some(&old),
                Some(&json!({ "position": { "x": rel[0], "y": rel[1], "z": rel[2] } })),
            )
            .map_err(invalid)?;
        ctx.set_bytes(e, transform.0, &b)?;
        with(engine_id, |s| {
            s.jump_next = true;
            s.easing = [0.0; 3];
        });
    }

    // A simulating server's correction, a share of what is left each tick.
    if let Some(e) = local {
        let step = with(engine_id, |s| {
            // No session, nothing to ease towards: a correction left over
            // when the avatar left, was refused or gave up is dropped.
            if s.session.is_none() {
                s.easing = [0.0; 3];
            }
            let left = s.easing;
            let length = left.iter().map(|d| d * d).sum::<f64>().sqrt();
            if length == 0.0 {
                return None;
            }
            let share = if length < 0.001 {
                1.0
            } else {
                (EASE_PER_SECOND * dt).min(1.0)
            };
            let step: [f64; 3] = std::array::from_fn(|k| left[k] * share);
            s.easing = std::array::from_fn(|k| left[k] - step[k]);
            Some(step)
        });
        if let Some(step) = step {
            shift_local(ctx, engine_id, &transform, e, step)?;
        }
    }

    draw_remotes(ctx, engine_id, &recs, &transform, origin, &settings, dt)?;

    // This client's proposal, at sendRateHz.
    if let Some(e) = local {
        propose(
            ctx, engine_id, &recs, &transform, e, origin, tick, dt, &settings,
        )?;
    }

    // og.SharedWorld: where the session stands.
    let (state, in_sight) = with(engine_id, |s| (s.state, s.remotes.len() as u32));
    let id = ctx.id_by_name(WORLD)?;
    let base = ctx.resource_bytes(id)?;
    let b = recs
        .get(WORLD)?
        .encode(
            Some(&base),
            Some(&json!({ "state": state.as_str(), "inSight": in_sight })),
        )
        .map_err(invalid)?;
    if b != base {
        ctx.set_resource_bytes(id, &b)?;
    }
    Ok(())
}

/// Despawns every remote avatar, telling the game.
fn clear_remotes(ctx: &mut SystemContext<'_>, engine_id: u32, recs: &Recs) -> og_core::Result<()> {
    let gone: Vec<Remote> = with(engine_id, |s| {
        s.clock = None;
        let mut gone: Vec<Remote> = std::mem::take(&mut s.remotes).into_values().collect();
        gone.extend(std::mem::take(&mut s.resumed).into_values());
        gone
    });
    for r in gone {
        let _ = ctx.despawn(r.entity);
        recs.event(
            ctx,
            PRESENCE_LEFT,
            &json!({ "entity": r.entity.to_bits(), "player": short(&r.player) }),
        )?;
    }
    let objects = with(engine_id, |s| {
        s.objects_fresh = None;
        std::mem::take(&mut s.objects)
    });
    for (key, (e, _)) in objects {
        object_gone(ctx, recs, &key, e)?;
    }
    Ok(())
}

fn object_gone(
    ctx: &mut SystemContext<'_>,
    recs: &Recs,
    key: &str,
    e: Entity,
) -> og_core::Result<()> {
    let _ = ctx.despawn(e);
    recs.event(
        ctx,
        OBJECT_GONE,
        &json!({ "entity": e.to_bits(), "key": short(key) }),
    )
}

/// A shared object's state on its entity: spawned, or written over.
fn object_in(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    recs: &Recs,
    transform: &(og_ecs::SchemaId, Layout),
    origin: [f64; 3],
    o: SharedObject,
) -> og_core::Result<()> {
    let (cs, object, held) = with(engine_id, |s| {
        if let Some(f) = s.objects_fresh.as_mut() {
            f.insert(o.key.clone());
        }
        (
            s.cell_size,
            s.object.clone(),
            s.objects.get(&o.key).map(|(e, _)| *e),
        )
    });
    let p = o.place.position(cs);
    let at = json!({
        "position": { "x": p[0] - origin[0], "y": p[1] - origin[1], "z": p[2] - origin[2] },
        "quaternion": quat_of(o.place.yaw()),
    });
    let mut parts = vec![
        (
            transform.0,
            transform.1.encode(None, Some(&at)).map_err(invalid)?,
        ),
        (
            ctx.id_by_name(OBJECT)?,
            recs.get(OBJECT)?
                .encode(None, Some(&json!({ "version": o.version })))
                .map_err(invalid)?,
        ),
    ];
    if !object.is_empty()
        && let Some(l) = recs.layouts.get(&object)
    {
        let mut b = o.data.clone();
        b.resize(l.size(), 0);
        parts.push((ctx.id_by_name(&object)?, b));
    }
    let entity = match held {
        Some(e) => {
            for (id, b) in &parts {
                ctx.set_bytes(e, *id, b)?;
            }
            e
        }
        None => ctx.spawn_bytes(parts)?,
    };
    with(engine_id, |s| {
        s.objects.insert(o.key.clone(), (entity, o.version))
    });
    recs.event(
        ctx,
        OBJECT_CHANGED,
        &json!({ "entity": entity.to_bits(), "key": short(&o.key), "version": o.version }),
    )
}

#[allow(clippy::too_many_arguments)]
fn apply(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    recs: &Recs,
    transform: &(og_ecs::SchemaId, Layout),
    local: Option<Entity>,
    origin: [f64; 3],
    tick: u64,
    ev: &SessionInput,
) -> og_core::Result<()> {
    let ended = |ctx: &mut SystemContext<'_>, reason: String| -> og_core::Result<()> {
        clear_remotes(ctx, engine_id, recs)?;
        recs.event(ctx, LEFT, &json!({ "reason": short(&reason) }))
    };
    let ev = match ev {
        SessionInput::Host(ev) => ev,
        SessionInput::Left => {
            with(engine_id, |s| {
                s.state = SharedState::Off;
                s.reason = "left".into();
                s.session = None;
            });
            return ended(ctx, "left".into());
        }
        SessionInput::GaveUp => return ended(ctx, with(engine_id, |s| s.reason.clone())),
    };
    match ev {
        SharedHostEvent::Host(ev) => {
            let host = ev.host.clone();
            let refuse = with(engine_id, |s| {
                s.host = host.clone();
                (host == "none" && s.asking).then(|| {
                    s.asking = false;
                    s.state = SharedState::Refused;
                    s.reason = "unavailable: this host carries no shared worlds".into();
                    s.reason.clone()
                })
            });
            if let Some(r) = refuse {
                ended(ctx, r)?;
            }
        }
        SharedHostEvent::Refused(ev) => {
            let reason = format!("{}: {}", ev.code, ev.message);
            let end = with(engine_id, |s| {
                if s.ended() {
                    return None;
                }
                s.asking = false;
                s.open = false;
                s.state = SharedState::Refused;
                s.reason = reason.clone();
                Some(reason.clone())
            });
            if let Some(r) = end {
                ended(ctx, r)?;
            }
        }
        SharedHostEvent::Open(ev) => {
            let token = ev.token.clone();
            let transport = ev.transport.clone();
            let kind = match local {
                Some(e) => {
                    let id = ctx.id_by_name(AVATAR)?;
                    recs.get(AVATAR)?
                        .read::<record::SharedAvatar>(&ctx.get_bytes(e, id)?)
                        .map_or(0, |a| a.kind)
                }
                None => 0,
            };
            with(engine_id, |s| {
                if s.ended() {
                    s.push(SharedHostOp::Close);
                    return;
                }
                s.asking = false;
                s.open = true;
                s.transport = transport;
                s.view = View::new();
                let hello = Hello {
                    engine_build: og_core::build_identity::sim_abi().into(),
                    token,
                    world: s.world.clone(),
                    shape: s.fingerprint,
                    fields_len: s.avatar_bytes as u8,
                    // Built for either: the welcome says which the server runs.
                    authority: Authority::Simulate,
                    send_hz: s.send_hz.clamp(1, 60) as u8,
                    kind,
                    resume: s.session,
                };
                s.send(ClientMsg::Hello(hello).to_bytes());
            });
        }
        SharedHostEvent::Closed(_) => {
            with(engine_id, |s| {
                s.open = false;
                s.asking = false;
                if matches!(
                    s.state,
                    SharedState::Joined | SharedState::Connecting | SharedState::Reconnecting
                ) {
                    // A refusal said why already; a plain loss reconnects.
                    s.state = SharedState::Reconnecting;
                    s.lost_at.get_or_insert(tick);
                    let wait = s.backoff_ms.max(BACKOFF_FIRST_MS);
                    s.backoff_ms = (wait * 2.0).min(BACKOFF_MAX_MS);
                    let dt_ms = ctx.time().seconds(1) * 1000.0;
                    s.retry_at = Some(tick + (wait / dt_ms).ceil() as u64);
                }
            });
        }
        SharedHostEvent::Message(ev) => {
            let bytes = &ev.bytes;
            with(engine_id, |s| s.bytes_in += bytes.len() as u64);
            let Ok(msg) = ServerMsg::decode(bytes) else {
                warn(
                    engine_id,
                    tick,
                    "a server message did not decode; it was dropped",
                );
                return Ok(());
            };
            message(ctx, engine_id, recs, transform, local, origin, tick, msg)?;
        }
    }
    Ok(())
}

/// Moves the local avatar by `by` metres as a correction: not a move of
/// its own, so the next proposal's velocity leaves it out, and counted
/// against the corrections that answer proposals sent before it.
fn shift_local(
    ctx: &SystemContext<'_>,
    engine_id: u32,
    transform: &(og_ecs::SchemaId, Layout),
    e: Entity,
    by: [f64; 3],
) -> og_core::Result<()> {
    let mut b = ctx.get_bytes(e, transform.0)?;
    let at = transform
        .1
        .read::<og_api::wire::record::Transform>(&b)
        .map_or(glam::Vec3::ZERO, |t| t.position);
    let to: [f32; 3] = std::array::from_fn(|k| (f64::from(at[k]) + by[k]) as f32);
    crate::host::codec::RowMut::new(&transform.1, &mut b).set_vec3("position", to);
    ctx.set_bytes(e, transform.0, &b)?;
    with(engine_id, |s| {
        for k in 0..3 {
            s.eased[k] += by[k];
            if let Some((_, sent)) = &mut s.last_sent {
                sent[k] += by[k];
            }
        }
    });
    Ok(())
}

/// The local avatar's og.Transform: its bytes and its value.
fn local_transform(
    ctx: &SystemContext<'_>,
    transform: &(og_ecs::SchemaId, Layout),
    e: Entity,
) -> og_core::Result<(Vec<u8>, Value)> {
    let b = ctx.get_bytes(e, transform.0)?;
    let v = transform.1.decode(&b);
    Ok((b, v))
}

fn warn(engine_id: u32, tick: u64, text: &str) {
    if let Ok(eng) = engine(engine_id)
        && let Ok(mut st) = eng.state.try_borrow_mut()
    {
        st.log
            .push(json!({ "tick": tick, "warning": true, "text": format!("og.shared: {text}") }));
    }
}

#[allow(clippy::too_many_arguments)]
fn message(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    recs: &Recs,
    transform: &(og_ecs::SchemaId, Layout),
    local: Option<Entity>,
    origin: [f64; 3],
    tick: u64,
    msg: ServerMsg,
) -> og_core::Result<()> {
    match msg {
        ServerMsg::Welcome(w) => {
            // A reconnect keeps the avatars it held, resumed or not: the
            // server enters those still in sight again, and each carries on
            // as the same entity, with no og.PresenceLeft or
            // og.PresenceEntered.
            with(engine_id, |s| {
                s.clock = None;
                s.resumed_until = w.tick + u32::from(w.tick_hz).max(1);
                s.objects_fresh = Some(BTreeSet::new());
                let held = std::mem::take(&mut s.remotes);
                s.resumed
                    .extend(held.into_values().map(|r| (r.player.clone(), r)));
            });
            with(engine_id, |s| {
                s.state = SharedState::Joined;
                s.session = Some(w.session);
                s.player = w.player.clone();
                s.name = w.name.clone();
                s.cell_size = f64::from(w.cell_size);
                s.server_hz = u32::from(w.tick_hz).max(1);
                s.newest = w.tick;
                s.lost_at = None;
                s.retry_at = None;
                s.backoff_ms = BACKOFF_FIRST_MS;
                // The server takes the next proposal whole.
                s.last_sent = None;
                s.simulated = w.authority == Authority::Simulate;
                s.jumped_at = None;
                s.easing = [0.0; 3];
                s.eased_at.clear();
            });
            recs.event(
                ctx,
                JOINED,
                &json!({ "player": short(&w.player), "name": short(&w.name), "resumed": w.resumed }),
            )?;
        }
        ServerMsg::Refused { code, message } => {
            let reason = format!("{}: {message}", code.code());
            with(engine_id, |s| {
                s.state = SharedState::Refused;
                s.reason = reason.clone();
                s.open = false;
                s.session = None;
                s.push(SharedHostOp::Close);
            });
            clear_remotes(ctx, engine_id, recs)?;
            recs.event(ctx, LEFT, &json!({ "reason": short(&reason) }))?;
        }
        ServerMsg::Enter(e) => {
            let (cs, avatar, avatar_bytes) = with(engine_id, |s| {
                (s.cell_size, s.avatar.clone(), s.avatar_bytes)
            });
            if let Some(old) = with(engine_id, |s| {
                s.view.enter(&e);
                s.remotes.remove(&e.id)
            }) {
                let _ = ctx.despawn(old.entity);
            }
            let p = e.state.position(cs);
            let at = json!({
                "position": { "x": p[0] - origin[0], "y": p[1] - origin[1], "z": p[2] - origin[2] },
                "quaternion": quat_of(e.state.yaw()),
            });
            let mut parts = vec![
                (
                    transform.0,
                    transform.1.encode(None, Some(&at)).map_err(invalid)?,
                ),
                (
                    ctx.id_by_name(REMOTE)?,
                    recs.get(REMOTE)?
                        .encode(
                            None,
                            Some(&json!({ "id": e.id, "kind": e.kind, "sinceTick": tick })),
                        )
                        .map_err(invalid)?,
                ),
            ];
            if !avatar.is_empty()
                && let Some(l) = recs.layouts.get(&avatar)
            {
                let mut b = e.state.fields().to_vec();
                b.resize(avatar_bytes.max(l.size()), 0);
                b.truncate(l.size());
                parts.push((ctx.id_by_name(&avatar)?, b));
            }
            let kept = with(engine_id, |s| s.resumed.remove(&e.player));
            let (entity, since) = match &kept {
                Some(r) => {
                    let (id_remote, since) = (ctx.id_by_name(REMOTE)?, r.since);
                    for (id, b) in &parts {
                        if *id == id_remote {
                            let b = recs
                                .get(REMOTE)?
                                .encode(
                                    None,
                                    Some(
                                        &json!({ "id": e.id, "kind": e.kind, "sinceTick": since }),
                                    ),
                                )
                                .map_err(invalid)?;
                            ctx.set_bytes(r.entity, *id, &b)?;
                        } else {
                            ctx.set_bytes(r.entity, *id, b)?;
                        }
                    }
                    (r.entity, since)
                }
                None => (ctx.spawn_bytes(parts)?, tick),
            };
            with(engine_id, |s| {
                let mut samples = VecDeque::new();
                samples.push_back((e.tick, e.state, true));
                s.remotes.insert(
                    e.id,
                    Remote {
                        entity,
                        player: e.player.clone(),
                        name: e.name.clone(),
                        kind: e.kind,
                        since,
                        samples,
                        drawn_jump: Some(e.tick),
                    },
                );
                s.newest = s.newest.max(e.tick);
            });
            if kept.is_none() {
                recs.event(
                    ctx,
                    ENTERED,
                    &json!({ "entity": entity.to_bits(), "player": short(&e.player), "name": short(&e.name), "kind": e.kind }),
                )?;
            }
        }
        ServerMsg::Leave { id } => {
            if let Some(r) = with(engine_id, |s| {
                s.view.leave(id);
                s.remotes.remove(&id)
            }) {
                let _ = ctx.despawn(r.entity);
                recs.event(
                    ctx,
                    PRESENCE_LEFT,
                    &json!({ "entity": r.entity.to_bits(), "player": short(&r.player) }),
                )?;
            }
        }
        ServerMsg::Snapshot(bytes) => {
            with(engine_id, |s| s.snapshot_since = true);
            with(engine_id, |s| match s.view.snapshot(&bytes) {
                Ok(Some(applied)) => {
                    let t = applied.head.tick;
                    s.newest = s.newest.max(t);
                    s.others = applied.head.others;
                    for u in applied.updates {
                        if let Some(r) = s.remotes.get_mut(&u.id) {
                            r.samples.push_back((t, u.state, u.jump));
                            while r.samples.len() > 2
                                && r.samples
                                    .front()
                                    .is_some_and(|(st, _, _)| t.saturating_sub(*st) > KEEP_SAMPLES)
                            {
                                r.samples.pop_front();
                            }
                        }
                    }
                }
                Ok(None) => {}
                // Ahead of an enter still on the stream: the next applies.
                Err(og_shared::view::NOT_ENTERED) => {}
                Err(e) => warn(engine_id, tick, &format!("a snapshot was dropped: {e}")),
            });
        }
        ServerMsg::Correct { seq, .. }
            if with(engine_id, |s| {
                s.teleport.is_some() || s.jump_next || s.jumped_at.is_some_and(|at| seq < at)
            }) =>
        {
            // Of a proposal before the avatar's teleport: where it stood
            // then is not where it stands, and the teleport's own proposal
            // is the one the server answers next.
        }
        ServerMsg::Correct { seq, state } => {
            let Some(e) = local else {
                return Ok(());
            };
            let (cs, proposed, simulated, eased_since) = with(engine_id, |s| {
                s.corrections += 1;
                let then = s.eased_at.iter().find(|(n, _)| *n == seq);
                let since = then.map_or([0.0; 3], |(_, was)| {
                    std::array::from_fn(|k| s.eased[k] - was[k])
                });
                (s.cell_size, s.proposer.state(seq), s.simulated, since)
            });
            // The state the server holds, plus what the avatar moved since
            // `seq`: off where it is by what the server holds differs from
            // what `seq` proposed, less the corrections applied since.
            let b = ctx.get_bytes(e, transform.0)?;
            let now_v = transform
                .1
                .read::<og_api::wire::record::Transform>(&b)
                .map_or(glam::Vec3::ZERO, |t| t.position);
            let now = [f64::from(now_v.x), f64::from(now_v.y), f64::from(now_v.z)];
            let held = state.position(cs);
            let off: [f64; 3] = match proposed {
                Some(p) => {
                    let p = p.position(cs);
                    std::array::from_fn(|k| held[k] - p[k] - eased_since[k])
                }
                None => std::array::from_fn(|k| held[k] - now[k] - origin[k]),
            };
            let far = off.iter().map(|d| d * d).sum::<f64>().sqrt() > EASE_BELOW_M;
            if simulated && proposed.is_some() && !far {
                // The server's own place for it: eased in over the next ticks.
                with(engine_id, |s| s.easing = off);
            } else {
                shift_local(ctx, engine_id, transform, e, off)?;
                with(engine_id, |s| {
                    s.easing = [0.0; 3];
                    s.last_sent =
                        Some((tick, std::array::from_fn(|k| now[k] + off[k] + origin[k])));
                });
            }
            recs.event(ctx, CORRECTED, &json!({ "sequence": seq }))?;
        }
        ServerMsg::Event { from, data, .. } => {
            with(engine_id, |s| {
                if !s.event.is_empty() {
                    s.events.push((from, data));
                }
            });
        }
        ServerMsg::Moving { .. } => {
            // The server drains: a new connection through the provider, at once.
            with(engine_id, |s| {
                s.push(SharedHostOp::Close);
                s.open = false;
                s.state = SharedState::Reconnecting;
                s.session = None;
                s.lost_at.get_or_insert(tick);
                s.retry_at = Some(tick);
            });
        }
        ServerMsg::Pong { .. } => {}
        ServerMsg::Object(o) => object_in(ctx, engine_id, recs, transform, origin, o)?,
        ServerMsg::ObjectGone { key } => {
            if let Some((e, _)) = with(engine_id, |s| s.objects.remove(&key)) {
                object_gone(ctx, recs, &key, e)?;
            }
        }
        ServerMsg::Op {
            seq,
            taken,
            version,
        } => recs.event(
            ctx,
            OP_ANSWERED,
            &json!({ "op": seq, "taken": taken, "version": version }),
        )?,
    }
    Ok(())
}

/// One remote avatar's state at playout time `t` (server ticks): between
/// the two samples around it, at the later one across a jump, along the
/// last velocity past the newest for `extrapolate` ticks, then held.
fn sample(
    r: &Remote,
    t: f64,
    cs: f64,
    extrapolate: f64,
    hz: f64,
) -> ([f64; 3], f32, Option<u32>, &[u8]) {
    let s = &r.samples;
    let first = s.front().expect("a remote has its enter's sample");
    if t <= f64::from(first.0) {
        return (
            first.1.position(cs),
            first.1.yaw(),
            first.2.then_some(first.0),
            first.1.fields(),
        );
    }
    let i = s
        .iter()
        .rposition(|(st, _, _)| f64::from(*st) <= t)
        .unwrap_or(0);
    let (ta, a, ja) = &s[i];
    let pa = a.position(cs);
    let jump_a = ja.then_some(*ta);
    match s.get(i + 1) {
        Some((tb, b, jb)) => {
            if *jb {
                return (pa, a.yaw(), jump_a, a.fields());
            }
            let f = (t - f64::from(*ta)) / f64::from(tb - ta).max(1.0);
            let pb = b.position(cs);
            let p = std::array::from_fn(|k| pa[k] + (pb[k] - pa[k]) * f);
            let (ya, yb) = (a.yaw(), b.yaw());
            let tau = std::f32::consts::TAU;
            let d = (yb - ya + tau * 1.5).rem_euclid(tau) - tau * 0.5;
            (p, ya + d * f as f32, jump_a, a.fields())
        }
        None => {
            let ahead = (t - f64::from(*ta)).min(extrapolate) / hz;
            let v = a.velocity();
            let p = std::array::from_fn(|k| pa[k] + f64::from(v[k]) * ahead);
            (p, a.yaw(), jump_a, a.fields())
        }
    }
}

/// Where a remote avatar is drawn this tick.
struct Draw {
    entity: Entity,
    at: [f64; 3],
    yaw: f32,
    /// The server tick of a jump it made, the first tick it is drawn.
    jumped: Option<u32>,
    fields: Vec<u8>,
}

#[allow(clippy::too_many_arguments)]
fn draw_remotes(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    recs: &Recs,
    transform: &(og_ecs::SchemaId, Layout),
    origin: [f64; 3],
    settings: &record::SharedWorld,
    dt: f64,
) -> og_core::Result<()> {
    let (cs, hz, avatar) = with(engine_id, |s| {
        (s.cell_size, f64::from(s.server_hz.max(1)), s.avatar.clone())
    });
    if cs <= 0.0 {
        return Ok(());
    }
    let delay = f64::from(settings.interp_delay_ms) / 1000.0 * hz;
    let extrapolate = f64::from(settings.extrapolate_ms) / 1000.0 * hz;
    let remote_id = ctx.id_by_name(REMOTE)?;
    let avatar_id = if avatar.is_empty() {
        None
    } else {
        ctx.id_by_name(&avatar).ok()
    };
    // The playout clock: moved by the tick, pulled toward the newest server
    // tick less the delay.
    let draws: Vec<Draw> = with(engine_id, |s| {
        if s.remotes.is_empty() {
            return Vec::new();
        }
        let target = f64::from(s.newest) - delay;
        let clock = match s.clock {
            None => target,
            Some(c) => {
                let c = c + dt * hz;
                let err = target - c;
                if err.abs() > SNAP_TICKS {
                    target
                } else {
                    c + err * 0.05
                }
            }
        };
        s.clock = Some(clock);
        s.remotes
            .values_mut()
            .map(|r| {
                let (p, yaw, jump, fields) = sample(r, clock, cs, extrapolate, hz);
                let fields = fields.to_vec();
                let jumped = jump.filter(|j| r.drawn_jump != Some(*j));
                if let Some(j) = jumped {
                    r.drawn_jump = Some(j);
                }
                Draw {
                    entity: r.entity,
                    at: p,
                    yaw,
                    jumped,
                    fields,
                }
            })
            .collect()
    });
    let tick = ctx.time().tick;
    for Draw {
        entity: e,
        at: p,
        yaw,
        jumped,
        fields,
    } in draws
    {
        let Ok(old) = ctx.get_bytes(e, transform.0) else {
            continue;
        };
        let mut b = old.clone();
        {
            let mut row = crate::host::codec::RowMut::new(&transform.1, &mut b);
            row.set_vec3(
                "position",
                [
                    (p[0] - origin[0]) as f32,
                    (p[1] - origin[1]) as f32,
                    (p[2] - origin[2]) as f32,
                ],
            );
            row.set_quat("quaternion", quat_arr(yaw));
        }
        if b != old {
            ctx.set_bytes(e, transform.0, &b)?;
        }
        if jumped.is_some() {
            let mut rb = ctx.get_bytes(e, remote_id)?;
            crate::host::codec::RowMut::new(recs.get(REMOTE)?, &mut rb)
                .set_f64("jumpedTick", tick as f64);
            ctx.set_bytes(e, remote_id, &rb)?;
        }
        if let (Some(id), Some(l)) = (avatar_id, recs.layouts.get(&avatar))
            && let Ok(old) = ctx.get_bytes(e, id)
        {
            let mut b = fields;
            b.resize(l.size(), 0);
            if b != old {
                ctx.set_bytes(e, id, &b)?;
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn propose(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    recs: &Recs,
    transform: &(og_ecs::SchemaId, Layout),
    e: Entity,
    origin: [f64; 3],
    tick: u64,
    dt: f64,
    settings: &record::SharedWorld,
) -> og_core::Result<()> {
    let (joined, cs, last, avatar) = with(engine_id, |s| {
        (
            s.state == SharedState::Joined && s.open,
            s.cell_size,
            s.last_sent,
            s.avatar.clone(),
        )
    });
    if !joined || cs <= 0.0 {
        return Ok(());
    }
    // A proposal leaves on the tick after a snapshot arrives, so the
    // transport's acknowledgement of that snapshot rides in the same packet
    // instead of one of its own: over WebTransport a lone ACK costs as much
    // as the proposal, and a client acks every snapshot (20 Hz) within
    // 25 ms. The server sends a snapshot every tick, so proposals lock to
    // them within one; the shortest gap (two thirds of the period) keeps
    // the rate at sendRateHz and lets the phase move, and with no snapshot
    // a proposal leaves after half a period more.
    let every = ((1.0 / dt) / f64::from(settings.send_rate_hz.max(1)))
        .round()
        .max(1.0) as u64;
    let snapshot = with(engine_id, |s| s.snapshot_since);
    if last.is_some_and(|(t, _)| {
        let gap = tick.saturating_sub(t);
        !(snapshot && gap >= (2 * every).div_ceil(3) || gap >= every + every / 2)
    }) {
        return Ok(());
    }
    let v = transform.1.decode(&ctx.get_bytes(e, transform.0)?);
    let rel = vec3(&v["position"]);
    let abs = [rel[0] + origin[0], rel[1] + origin[1], rel[2] + origin[2]];
    let yaw = yaw_of(&v["quaternion"]);
    let jump = with(engine_id, |s| std::mem::take(&mut s.jump_next));
    let vel = match last {
        Some((t, p)) if !jump && tick > t => {
            let secs = (tick - t) as f64 * dt;
            std::array::from_fn(|k| ((abs[k] - p[k]) / secs) as f32)
        }
        _ => [0.0; 3],
    };
    let mut state = AvatarState::from_world(cs, abs, vel, yaw);
    if !avatar.is_empty()
        && let Some(l) = recs.layouts.get(&avatar)
        && let Ok(id) = ctx.id_by_name(&avatar)
        && let Ok(b) = ctx.get_bytes(e, id)
    {
        state.set_fields(&b[..l.size().min(b.len())]);
    }
    // To a server that simulates: what this avatar's own movement asks for.
    let buttons = match (ctx.id_by_name(AVATAR), recs.layouts.get(AVATAR)) {
        (Ok(id), Some(l)) => l
            .read::<record::SharedAvatar>(&ctx.get_bytes(e, id)?)
            .map_or(0, |a| a.buttons),
        _ => 0,
    };
    with(engine_id, |s| {
        let input = s.simulated.then_some(Input {
            move_x: vel[0],
            move_z: vel[2],
            yaw,
            buttons,
        });
        let bytes = s
            .proposer
            .propose(state, jump, s.view.ack(), s.view.ack_seq, input);
        if jump {
            s.jumped_at = Some(s.proposer.seq);
        }
        s.eased_at.push_back((s.proposer.seq, s.eased));
        while s.eased_at.len() > ACK_WINDOW as usize {
            s.eased_at.pop_front();
        }
        s.send(bytes);
        s.proposals += 1;
        s.last_sent = Some((tick, abs));
        s.snapshot_since = false;
    });
    Ok(())
}
