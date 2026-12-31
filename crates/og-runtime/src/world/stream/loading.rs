//! Streaming admission and prioritized pack and sound reads.

use super::*;

impl Streams {
    pub(crate) fn preparing(&self) -> bool {
        self.groups.iter().any(Group::coming)
    }

    /// Whether group `name` is.
    pub(crate) fn coming(&self, name: &str) -> bool {
        self.find(name).is_some_and(|i| self.groups[i].coming())
    }
}

impl Group {
    /// Whether it loads, or is resident with its assets not all in place.
    fn coming(&self) -> bool {
        self.state == State::Loading || self.state == State::Resident && !self.ready
    }
}

/// At every tick boundary: what is wanted, what is admitted, what loads and
/// unloads.
pub(crate) fn update(eng: &Engine) {
    // Mirror any completed background residency decodes into FrameHeader@0x18
    // on the host thread, and drain cooperative WASM decode budgets.
    let decoder = super::decode_pool::global();
    decoder.step_budgeted(2.0);
    decoder.sync_frame_header();
    if eng.assets.borrow().stream.groups.is_empty() {
        return;
    }
    let tick = tick_of(eng);
    retry_retained(eng);
    let cam = camera(eng);
    // A distance group's anchor is cooked in the absolute world: the
    // camera's place there is its own plus og.WorldOrigin's zero (R12).
    let zero = eng.world_ref().map_or(glam::DVec3::ZERO, |w| {
        let l = eng
            .state
            .borrow()
            .layouts
            .get(crate::world::origin::RESOURCE)
            .cloned();
        crate::world::origin::zero(&w, l.as_ref())
    });
    let absolute = cam.map(|c| c.as_dvec3() + zero);
    // Cell groups: wanted with their cells, read ahead of the anchors.
    let cell_wants = if eng
        .assets
        .borrow()
        .stream
        .groups
        .iter()
        .any(|g| g.desc.trigger == StreamTrigger::Cell)
    {
        super::cells::wanted_groups(eng, super::cell_groups::PREFETCH_SECONDS)
    } else {
        Default::default()
    };
    // Each volume group's box, in its entity's space (the camera inside it).
    let volumes: BTreeMap<String, bool> = {
        let a = eng.assets.borrow();
        let names: Vec<String> = a
            .stream
            .groups
            .iter()
            .filter_map(|g| match &g.desc.trigger {
                StreamTrigger::Volume(e) => Some(e.clone()),
                _ => None,
            })
            .collect();
        drop(a);
        let mut out = BTreeMap::new();
        if !names.is_empty()
            && let (Some(c), Ok(world)) = (cam, eng.world_ref())
        {
            let mut h = super::extract::Hierarchy::of(&world);
            for n in names {
                let bits = eng.state.borrow().names.get(&n).copied();
                let inside = bits.is_some_and(|b| {
                    let local = h.world_of(b).inverse().transform_point3(c);
                    local.abs().max_element() <= 0.5
                });
                out.insert(n, inside);
            }
        }
        out
    };
    // What the game asks for (the world's) and the scenes in place,
    // pending or prepared by a timeline.
    let asked = super::requests::all(eng);
    let by_scenes = crate::world::scenes::held_groups(eng);
    let mut unload = Vec::new();
    let mut budget_warnings = Vec::new();
    {
        let mut a = eng.assets.borrow_mut();
        let s = &mut a.stream;
        let held = s.held_group().map(str::to_string);
        for g in &mut s.groups {
            let trigger = match &g.desc.trigger {
                StreamTrigger::Manual => false,
                StreamTrigger::Cell => {
                    cell_wants.contains(&g.desc.name) || held.as_ref() == Some(&g.desc.name)
                }
                StreamTrigger::Distance {
                    anchor,
                    radius,
                    unload,
                } => {
                    let d =
                        absolute.map(|c| c.distance(glam::Vec3::from(*anchor).as_dvec3()) as f32);
                    g.near = match d {
                        Some(d) if d <= *radius => true,
                        Some(d) if d > *unload => false,
                        Some(_) => g.near,
                        None => false,
                    };
                    g.near
                }
                StreamTrigger::Volume(e) => volumes.get(e).copied().unwrap_or(false),
            };
            g.wanted = asked.contains(&g.desc.name) || by_scenes.contains(&g.desc.name) || trigger;
        }
        // Unwanted groups go; a failed one is tried again once wanted again.
        for i in 0..s.groups.len() {
            if !s.groups[i].wanted && s.groups[i].state != State::Unloaded {
                if matches!(s.groups[i].state, State::Loading | State::Resident) {
                    unload.push(s.groups[i].desc.name.clone());
                }
                set_state(s, &eng.modules.stream, i, State::Unloaded, tick, "");
            }
        }
    }
    // They let go before admission, so what they keep for the frame counts.
    for name in std::mem::take(&mut unload) {
        downgrade(eng, &name);
    }
    // Read metadata before admission. In particular, an old manifest's
    // RGBA estimate must not refuse a pack that fits in BC/ASTC/ETC memory.
    // No texture conversion or GPU allocation happens in this read.
    fetch(eng);
    {
        let mut a = eng.assets.borrow_mut();
        let s = &mut a.stream;
        // Admission: the wanted groups by priority (then name) within the budget.
        let budget = s.budget();
        let mut order: Vec<usize> = (0..s.groups.len())
            .filter(|&i| s.groups[i].wanted)
            .collect();
        // The group a held tick waits for comes first, whatever its priority.
        let held = s.held_group().map(str::to_string);
        let is_held = |s: &Streams, i: usize| held.as_ref() == Some(&s.groups[i].desc.name);
        og_core::sort::sort_by(&mut order, |&x, &y| {
            let (gx, gy) = (&s.groups[x], &s.groups[y]);
            is_held(s, y)
                .cmp(&is_held(s, x))
                .then(gy.desc.priority.cmp(&gx.desc.priority))
                .then(gx.desc.name.cmp(&gy.desc.name))
        });
        let admitted = |s: &Streams, i: usize| s.groups[i].reserved;
        // A lowered budget evicts the lowest admitted groups first.
        for &i in order.iter().rev() {
            if s.used() <= budget {
                break;
            }
            if admitted(s, i) {
                unload.push(s.groups[i].desc.name.clone());
                set_state(
                    s,
                    &eng.modules.stream,
                    i,
                    State::Queued,
                    tick,
                    "evicted to keep within the budget",
                );
            }
        }
        for (k, &i) in order.iter().enumerate() {
            if admitted(s, i) {
                continue;
            }
            // A pack that could not be read is not read again while wanted.
            if s.groups[i].state == State::Failed && !s.groups[i].reason.starts_with("needs ") {
                continue;
            }
            let Some(need) = s.groups[i].memory else {
                set_state(
                    s,
                    &eng.modules.stream,
                    i,
                    State::Loading,
                    tick,
                    "reading pack metadata",
                );
                continue;
            };
            if need > budget {
                let why = format!("needs {need} B, more than the budget of {budget} B");
                budget_warnings.push(format!(
                    "streaming group '{}' failed to load: {why} (raise og.stream.setBudget or reduce pack VRAM)",
                    s.groups[i].desc.name
                ));
                set_state(s, &eng.modules.stream, i, State::Failed, tick, &why);
                if !s.groups[i].files.is_empty() {
                    unload.push(s.groups[i].desc.name.clone());
                }
                continue;
            }
            // Room is made from the lowest-priority admitted groups below it.
            let mut free = budget - s.used().min(budget);
            let mut evict = Vec::new();
            for &j in order[k + 1..].iter().rev() {
                if free >= need {
                    break;
                }
                let below = s.groups[j].desc.priority < s.groups[i].desc.priority
                    || (is_held(s, i) && !is_held(s, j));
                if admitted(s, j) && below {
                    free += s.groups[j].memory.expect("admitted group's reservation");
                    evict.push(j);
                }
            }
            if free < need {
                set_state(
                    s,
                    &eng.modules.stream,
                    i,
                    State::Queued,
                    tick,
                    "waiting for room in the budget",
                );
                if !s.groups[i].files.is_empty() {
                    unload.push(s.groups[i].desc.name.clone());
                }
                continue;
            }
            for j in evict {
                unload.push(s.groups[j].desc.name.clone());
                let why = format!("evicted for '{}'", s.groups[i].desc.name);
                set_state(s, &eng.modules.stream, j, State::Queued, tick, &why);
            }
            set_state(s, &eng.modules.stream, i, State::Loading, tick, "");
            s.groups[i].reserved = true;
            let used = s.used();
            s.peak = s.peak.max(used);
        }
    }
    for msg in budget_warnings {
        warn_once(eng, msg);
    }
    for name in unload {
        downgrade(eng, &name);
    }
    // Loading groups read their packs (after the sound chunks a playhead
    // needs); one ordinary group is put in place per tick. A probe call or a frame
    // that takes no tick runs a boundary too: counted per boundary, they
    // would move the tick a group becomes resident. A hold must still admit
    // the groups it waits for, the cell hold gate's and a display frame's
    // holding the clock for a scene: waiting for another tick's quota while
    // holding this tick would deadlock (a scene with two groups never
    // places its second) and make their timing host-dependent.
    fetch(eng);
    let ready: Option<String> = {
        let a = eng.assets.borrow();
        a.stream
            .groups
            .iter()
            .find(|g| {
                g.state == State::Loading
                    && g.reserved
                    && !g.files.is_empty()
                    && (a.stream.placed != Some(tick)
                        || a.stream.held_group() == Some(g.desc.name.as_str())
                        || a.stream.display.contains(&g.desc.name))
            })
            .map(|g| g.desc.name.clone())
    };
    if let Some(name) = ready {
        // Pack/scene readiness drives simulation events. Texture worker
        // completion is presentation state and must never move those events.
        let mut a = eng.assets.borrow_mut();
        let s = &mut a.stream;
        if let Some(i) = s.find(&name) {
            s.placed = Some(tick);
            s.groups[i].loads += 1;
            s.groups[i].ready = false;
            set_state(s, &eng.modules.stream, i, State::Resident, tick, "");
        }
    }
    refresh(eng);
    super::cell_groups::resolve_scenes(eng, None);
}

/// Upgrades the assets loaded after their group became resident.
pub(crate) fn refresh(eng: &Engine) {
    let names: Vec<String> = {
        let a = eng.assets.borrow();
        a.stream
            .groups
            .iter()
            .filter(|g| {
                g.state == State::Resident
                    && (!g.ready
                        || a.stream
                            .slots
                            .get(&g.desc.name)
                            .is_some_and(|slots| slots.iter().any(|(_, up)| !up)))
            })
            .map(|g| g.desc.name.clone())
            .collect()
    };
    for name in names {
        if eng.render.is_in_flight() {
            let mut assets = eng.assets.borrow_mut();
            let stream = &mut assets.stream;
            if stream.find(&name).is_some_and(|i| stream.groups[i].ready)
                && stream.slots[&name]
                    .iter()
                    .all(|(slot, up)| *up || matches!(slot, Slot::Texture { .. }))
            {
                stream.deferred_images = true;
                continue;
            }
        }
        let start = crate::author::trace::start();
        let answer = upgrade(eng, &name);
        crate::author::trace::preparation(&format!("stream group {name}"), start);
        if let Err(e) = &answer {
            eng.render
                .borrow_mut()
                .notes
                .push(format!("{name}: texture preparation failed: {e}"));
        }
        let mut a = eng.assets.borrow_mut();
        if let Some(i) = a.stream.find(&name) {
            a.stream.groups[i].ready = matches!(answer, Ok(true));
        }
    }
}

/// The chunks the playheads want that are not in the bank (dropping the
/// others), each with how soon it is needed.
fn wanted_chunks(eng: &Engine) -> Vec<Wanted> {
    let Some(link) = og_audio::link(eng.id) else {
        return Vec::new();
    };
    if !eng.assets.borrow().sounds.iter().any(|s| s.chunked()) {
        return Vec::new();
    }
    let Ok(world) = eng.world_ref() else {
        return Vec::new();
    };
    let bank = link.bank();
    let distances = og_audio::chunk_distances(&world, bank);
    let sets: IdMap<u64, _> = distances
        .iter()
        .map(|(h, chunks)| (*h, og_core::sort::set(chunks.keys().copied())))
        .collect();
    let a = eng.assets.borrow();
    let mut out = Vec::new();
    for (handle, id, n) in bank.keep_chunks(&sets) {
        let chunk = og_bundle::runtime::chunk_id(&id, n);
        let Ok((bundle, dir)) = a.bundle_for(&chunk) else {
            continue;
        };
        let Ok(o) = bundle.output(&chunk) else {
            continue;
        };
        let seconds = distances
            .get(&handle)
            .and_then(|c| c.get(&n))
            .copied()
            .unwrap_or(f64::INFINITY);
        out.push(Wanted {
            path: format!("{dir}/{}", o.file),
            need: Need::Chunk {
                handle,
                id,
                n,
                seconds,
            },
        });
    }
    out
}

/// The streaming reads, in order: the sound and video chunks a playhead or
/// player needs soonest first, then the loading groups' packs by priority
/// and name; at
/// most [`MAX_FETCHES`] in flight (a read the host answers `Pending` holds
/// its slot until it lands). A chunk no playhead wants any more is still
/// asked after until it lands (then dropped), so its slot comes back; a
/// pack whose group let go of it frees its slot at once (the host drops it
/// when it lands).
pub(crate) fn fetch(eng: &Engine) {
    let mut wants = wanted_chunks(eng);
    wants.extend(
        crate::bind::video::wanted_chunks(eng)
            .into_iter()
            .map(|w| Wanted {
                path: w.path,
                need: Need::Video {
                    video: w.video,
                    stream: w.stream,
                    n: w.n,
                    seconds: w.seconds,
                },
            }),
    );
    // The soonest needed first; a tie by file, so the order is the same
    // on every run.
    og_core::sort::sort_by(&mut wants, |a, b| {
        let (sa, sb) = (a.need.seconds(), b.need.seconds());
        sa.unwrap_or(f64::INFINITY)
            .total_cmp(&sb.unwrap_or(f64::INFINITY))
            .then(a.path.cmp(&b.path))
    });
    {
        let a = eng.assets.borrow();
        let mut packs: Vec<&Group> = a
            .stream
            .groups
            .iter()
            .filter(|g| {
                g.files.is_empty()
                    && (g.state == State::Loading
                        || g.wanted && g.memory.is_none() && g.state != State::Failed)
            })
            .collect();
        og_core::sort::sort_by(&mut packs, |x, y| {
            y.desc
                .priority
                .cmp(&x.desc.priority)
                .then(x.desc.name.cmp(&y.desc.name))
        });
        wants.extend(packs.into_iter().map(|g| Wanted {
            path: format!("{}/{}", g.dir, g.desc.file),
            need: Need::Pack {
                group: g.desc.name.clone(),
                priority: g.desc.priority,
            },
        }));
        // Then the textures wanted whole, the most magnified first.
        wants.extend(super::mips::wanted(&a));
    }
    let read = |path: &str| match hooks() {
        Some(h) => h.take_asset(path),
        None => super::assets::Fetch::Failed("no host is installed to read assets".into()),
    };
    // In flight, no longer wanted: asked after so the slot comes back.
    let stale: Vec<String> = {
        let a = eng.assets.borrow();
        a.stream
            .fetch
            .in_flight
            .keys()
            .filter(|p| !wants.iter().any(|w| &w.path == *p))
            .cloned()
            .collect()
    };
    for path in stale {
        if !matches!(read(&path), super::assets::Fetch::Pending) {
            let f = &mut eng.assets.borrow_mut().stream.fetch;
            f.in_flight.remove(&path);
            f.finished += 1;
        }
    }
    let mut queued = Vec::new();
    for w in wants {
        {
            let a = eng.assets.borrow();
            let f = &a.stream.fetch;
            if !f.in_flight.contains_key(&w.path) && f.in_flight.len() >= MAX_FETCHES {
                drop(a);
                queued.push(w);
                continue;
            }
        }
        let result = read(&w.path);
        {
            let mut a = eng.assets.borrow_mut();
            let f = &mut a.stream.fetch;
            let flying = f.in_flight.contains_key(&w.path);
            if !flying {
                f.started += 1;
            }
            if matches!(result, super::assets::Fetch::Pending) {
                f.in_flight.insert(w.path.clone(), w.need.clone());
                f.peak = f.peak.max(f.in_flight.len());
                drop(a);
                if let Need::Mips { id, handle } = &w.need {
                    super::mips::reading(eng, id, *handle);
                }
                continue;
            }
            f.in_flight.remove(&w.path);
            f.finished += 1;
        }
        let bytes = match result {
            super::assets::Fetch::Ready(b) => Ok(b),
            super::assets::Fetch::Failed(e) => Err(e),
            super::assets::Fetch::Pending => unreachable!("held in flight above"),
        };
        deliver(eng, &w, bytes);
    }
    eng.assets.borrow_mut().stream.fetch.queued = queued;
}

/// A read landed: a chunk into the bank, a pack into its loading group (a
/// failure fails the group and lets go of what the host put).
fn deliver(eng: &Engine, w: &Wanted, bytes: Result<Vec<u8>, String>) {
    let path = &w.path;
    match &w.need {
        Need::Chunk { handle, id, n, .. } => {
            let bytes = match bytes {
                Ok(b) => b,
                Err(e) => return warn_once(eng, format!("{path}: {e}")),
            };
            let chunk = og_bundle::runtime::chunk_id(id, *n);
            let decoded = {
                let a = eng.assets.borrow();
                let Ok((bundle, _)) = a.bundle_for(&chunk) else {
                    return;
                };
                bundle.sound_chunk(&chunk, super::assets::aligned(&bytes).bytes())
            };
            match decoded {
                Ok((k, qoa)) if k == *n => {
                    if let Some(link) = og_audio::link(eng.id)
                        && let Err(e) = link.bank().put_chunk(*handle, *n, &qoa)
                    {
                        warn_once(eng, e.reason().to_string());
                    }
                }
                Ok((k, _)) => warn_once(eng, format!("{path} holds chunk {k}, not {n}")),
                Err(e) => warn_once(eng, e.to_string()),
            }
        }
        Need::Mips { id, handle } => super::mips::deliver(eng, id, *handle, bytes),
        Need::Video { video, n, .. } => crate::bind::video::deliver_chunk(eng, *video, *n, bytes),
        Need::Pack { group, .. } => {
            let tick = tick_of(eng);
            let formats = super::assets::texture_formats(eng);
            {
                let mut a = eng.assets.borrow_mut();
                let Some(i) = a.stream.find(group) else {
                    return;
                };
                // Let go of while it was fetched: the host dropped it.
                if !a.stream.groups[i].wanted {
                    return;
                }
                match bytes
                    .and_then(|b| og_bundle::runtime::unpack(&b).map_err(|e| e.to_string()))
                    .and_then(|files| {
                        let files: BTreeMap<_, _> = files.into_iter().collect();
                        let g = &a.stream.groups[i];
                        let super::assets::Payload::Bundle { bundle, .. } =
                            &a.entries[g.bundle].payload
                        else {
                            return Err("streaming group's bundle is not open".into());
                        };
                        let memory = pack_memory(bundle, g, &files, formats.as_ref())?;
                        Ok((files, memory))
                    }) {
                    Ok((files, memory)) => {
                        a.stream.groups[i].files = files;
                        a.stream.groups[i].memory = Some(memory);
                        return;
                    }
                    Err(e) => set_state(
                        &mut a.stream,
                        &eng.modules.stream,
                        i,
                        State::Failed,
                        tick,
                        &format!("{path}: {e}"),
                    ),
                }
            }
            // Textures the host put before the pack failed go with it.
            release(eng, group);
        }
    }
}

/// Replace the cook's conservative texture estimates with the exact
/// device allocation. Other assets retain their cooked mesh/audio costs.
fn pack_memory(
    bundle: &og_bundle::runtime::Bundle,
    group: &Group,
    files: &BTreeMap<String, Vec<u8>>,
    formats: Option<&og_render::TextureFormats>,
) -> Result<u64, String> {
    let mut estimated = 0;
    let mut actual = 0;
    for output in bundle
        .manifest()
        .outputs()
        .filter(|o| o.group.as_deref() == Some(&group.desc.name) && o.ty == "og.Texture")
    {
        let bytes = files
            .get(&output.file)
            .ok_or_else(|| format!("{} is missing from the pack", output.file))?;
        let aligned = super::assets::aligned(bytes);
        let tex = bundle
            .texture(&output.id, aligned.bytes())
            .map_err(|e| e.to_string())?;
        estimated += u64::from(tex.meta.width) * u64::from(tex.meta.height) * 4 * 4 / 3;
        // The whole streamed chain is a separate mip-budget allocation;
        // only the tail is resident with its group.
        if output.id.ends_with("#mips") {
            continue;
        }
        let format = tex.target_format(formats);
        let levels = if tex.is_pixel_art() {
            1
        } else if format == og_render::TextureFormat::Rgba8 {
            u32::BITS - tex.meta.width.max(tex.meta.height).leading_zeros()
        } else {
            tex.meta.levels
        };
        actual += (0..levels)
            .map(|level| format.level_bytes(tex.meta.width, tex.meta.height, level) as u64)
            .sum::<u64>();
    }
    Ok(group.desc.memory.saturating_sub(estimated) + actual)
}

/// `dump_stream`'s `fetch`: the slots, what is in flight and what waits.
pub(super) fn fetch_json(s: &Streams) -> Value {
    let f = &s.fetch;
    json!({
        "max": MAX_FETCHES,
        "inFlight": f.in_flight.iter().map(|(path, need)| Wanted { path: path.clone(), need: need.clone() }.json()).collect::<Vec<_>>(),
        "queued": f.queued.iter().map(Wanted::json).collect::<Vec<_>>(),
        "started": f.started as f64,
        "finished": f.finished as f64,
        "peak": f.peak,
    })
}

fn warn_once(eng: &Engine, text: String) {
    let mut st = eng.state.borrow_mut();
    if st.ui_warned.insert(text.clone()) {
        st.log
            .push(json!({ "tick": 0, "warning": true, "text": text }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn courtyard_world(trigger: StreamTrigger) -> u32 {
        let game = crate::og_game_game(None);
        let world = crate::og_engine_create(game, &[]).expect("create engine");
        let eng = crate::engine::engine(world).expect("engine");
        {
            let mut a = eng.assets.borrow_mut();
            a.stream.budget = Some(1024);
            a.stream.groups.push(Group {
                desc: ManifestStream {
                    name: "oversized-courtyard".into(),
                    scene: String::new(),
                    trigger,
                    priority: 0,
                    file: "stream/oversized-courtyard.ogb".into(),
                    bytes: 4096,
                    hash: 0,
                    integrity: String::new(),
                    memory: 4096,
                    assets: Vec::new(),
                    sounds: Vec::new(),
                },
                bundle: 0,
                dir: String::new(),
                state: State::Unloaded,
                ready: false,
                near: false,
                wanted: false,
                memory: Some(4096),
                reserved: false,
                files: BTreeMap::new(),
                reason: String::new(),
                since: 0,
                loads: 0,
            });
        }
        world
    }

    fn model_notes(eng: &Engine, group: &str) -> Vec<String> {
        let mut notes = Vec::new();
        warn_waiting(eng, BTreeSet::from([group.into()]), &mut notes);
        notes
    }

    #[test]
    fn hidden_models_warn_for_missing_groups_not_normal_streaming_states() {
        let world = courtyard_world(StreamTrigger::Distance {
            anchor: [1000.0, 0.0, 0.0],
            radius: 10.0,
            unload: 20.0,
        });
        let eng = crate::engine::engine(world).expect("engine");
        update(&eng);
        let group = "oversized-courtyard";
        let status = og_stream_status(world, group.into()).unwrap();
        assert!(status.state == StreamState::Unloaded);
        assert_eq!(status.trigger, "distance");
        assert!(!status.wanted && !status.requested);
        assert!(model_notes(&eng, group).is_empty());
        for state in [State::Queued, State::Loading, State::Resident] {
            eng.assets.borrow_mut().stream.groups[0].state = state;
            assert!(model_notes(&eng, group).is_empty(), "{state:?}");
        }
        let notes = model_notes(&eng, "missing-courtyard");
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("no ready open bundle declares"));
        assert!(notes[0].contains("missing-courtyard"));
        drop(eng);
        crate::og_engine_destroy(world);
    }

    #[test]
    fn stream_group_over_budget_emits_deduplicated_warning() {
        let world = courtyard_world(StreamTrigger::Manual);
        let eng = crate::engine::engine(world).expect("engine");
        let model_notes = || model_notes(&eng, "oversized-courtyard");
        assert!(model_notes().is_empty(), "manual group on standby");
        crate::world::stream::requests::set(&eng, "oversized-courtyard", true).unwrap();
        assert!(
            model_notes().is_empty(),
            "already requested before admission"
        );
        update(&eng);
        update(&eng);
        assert!(model_notes()[0].contains("failed to load"));
        let status = og_stream_status(world, "oversized-courtyard".into()).unwrap();
        assert!(status.reason.contains("needs 4096 B"));
        let warnings: Vec<String> = eng
            .state
            .borrow()
            .log
            .iter()
            .filter(|e| e["warning"].as_bool() == Some(true))
            .filter_map(|e| e["text"].as_str().map(str::to_owned))
            .collect();
        assert_eq!(
            warnings.len(),
            1,
            "expected exactly 1 deduplicated over-budget warning, got: {warnings:?}"
        );
        assert!(warnings[0].contains("oversized-courtyard"));
        assert!(warnings[0].contains("4096"));
        assert!(warnings[0].contains("1024"));
        assert_eq!(eng.assets.borrow().stream.groups[0].state, State::Failed);
        drop(eng);
        crate::og_engine_destroy(world);
    }
}
