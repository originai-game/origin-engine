use super::*;

/// `flow:choose:<i>`, `flow:play`, `flow:pause`, `flow:skip`, `flow:speed:<x>`,
/// `flow:seek:<t>`, `flow:inspect:<id>`, `flow:jump:<node>`.
pub(crate) fn register_commands(probe: &mut og_probe::Probe, engine_id: u32) {
    let _ = probe.register_command(
        "flow",
        og_probe::CommandDesc {
            usage: "flow:choose:<index> | flow:play | flow:pause | flow:skip | flow:advance[:<outcome>] | flow:speed:<mult> | flow:seek:<seconds> | flow:inspect:<id> | flow:jump:<node>".into(),
            doc: "control every playing flow from the command channel; takes effect at this tick's og.flow".into(),
        },
        move |_world, args| command(engine_id, args),
    );
    let _ = probe.register_dump(
        "dump_flow",
        og_probe::CommandDesc {
            usage: "dump_flow[:path]".into(),
            doc: "og.flow: every flow (its dialogue, node, speed, paused, held, looping, ended, history count, music) and its decks".into(),
        },
        0,
        move |world, _args| dump(engine_id, world),
    );
}

/// `dump_flow`: every flow's decks, each with the node it holds and how
/// ready its segment is to show (pre-roll, scenes, modules).
fn dump(engine_id: u32, world: &World) -> Result<Value, String> {
    let eng = engine(engine_id)?;
    let st = state(engine_id)?;
    let layout = |name: &str| -> Result<(SchemaId, Layout), String> {
        let l = eng
            .state
            .borrow()
            .layouts
            .get(name)
            .cloned()
            .ok_or_else(|| format!("{name} has no layout"))?;
        Ok((world.id_by_name(name).map_err(|e| e.to_string())?, l))
    };
    let (Ok(fr), Ok(dr), Ok(tr)) = (layout(FLOW), layout(DECK), layout(TIMELINE)) else {
        return Ok(json!({ "flows": [] }));
    };
    let mut flows = Vec::new();
    let mut decks = Vec::new();
    for e in world.entities() {
        if let Ok(b) = world.get_bytes(e, fr.0) {
            flows.push((e, fr.1.read::<record::Flow>(&b)?));
        }
        if let Ok(b) = world.get_bytes(e, dr.0) {
            decks.push((e, dr.1.read::<record::FlowDeck>(&b)?));
        }
    }
    flows.sort_by_key(|(e, _)| e.to_bits());
    decks.sort_by_key(|(e, _)| e.to_bits());
    let (declared, music_map, history_counts) = {
        let rt = lock(&st);
        let mus: BTreeMap<u64, String> = rt
            .saved
            .music
            .iter()
            .map(|(&k, m)| (k, m.sound.clone()))
            .collect();
        let hist: BTreeMap<u64, usize> = rt
            .saved
            .history
            .iter()
            .map(|(&k, h)| (k, h.lines.len()))
            .collect();
        (rt.saved.declared, mus, hist)
    };
    let mut out = Vec::new();
    for (f, flow) in &flows {
        let key = f.to_bits();
        let dialogue = crate::bind::story::dialogue_of(engine_id, flow.conversation);
        let prep = dialogue
            .as_ref()
            .and_then(|d| lock(&st).flows.get(d).cloned());
        let title = |id: u32| {
            prep.as_ref()
                .and_then(|p| p.nodes.get(&id))
                .map(|n| n.title.clone())
                .unwrap_or_default()
        };
        let mut ds = Vec::new();
        for (d, deck) in decks.iter().filter(|(_, d)| d.flow == key) {
            let t: record::Timeline = match world.get_bytes(*d, tr.0) {
                Ok(b) => tr.1.read(&b)?,
                Err(_) => record::Timeline::default(),
            };
            let node = prep.as_ref().and_then(|p| p.nodes.get(&deck.node));
            let role = if d.to_bits() == flow.current {
                "current"
            } else if d.to_bits() == flow.previous {
                "previous"
            } else if deck.node != 0 {
                "warm"
            } else {
                "free"
            };
            let scenes: Vec<Value> = node
                .map(|_| crate::bind::timeline::scenes_of(engine_id, t.asset))
                .unwrap_or_default()
                .into_iter()
                .map(|id| {
                    let (ready, why) = match crate::world::scenes::prepared(&eng, &id) {
                        crate::world::assets::Prepared::Yes => ("yes", String::new()),
                        crate::world::assets::Prepared::Busy => ("busy", String::new()),
                        crate::world::assets::Prepared::No(w) => ("no", w),
                    };
                    json!({ "scene": id, "prepared": ready, "why": why })
                })
                .collect();
            ds.push(json!({
                "deck": d.to_bits() as f64,
                "role": role,
                "node": node.map(|n| n.title.clone()).unwrap_or_default(),
                "segment": node.map(|n| n.segment.clone()).unwrap_or_default(),
                "time": t.time,
                "playing": t.playing,
                "preroll": t.preroll,
                "scenes": scenes,
                "modules": node
                    .map(|n| crate::world::needs::of(&eng, &n.segment, None))
                    .unwrap_or_default(),
            }));
        }
        out.push(json!({
            "flow": key as f64,
            "dialogue": dialogue.unwrap_or_default(),
            "declared": declared == Some(key),
            "prepared": prep.is_some(),
            "node": title(flow.node),
            "speed": flow.speed,
            "paused": flow.paused,
            "held": flow.held,
            "looping": flow.looping,
            "ended": flow.ended,
            "music": music_map.get(&key).cloned().unwrap_or_default(),
            "historyCount": history_counts.get(&key).copied().unwrap_or(0),
            "decks": ds,
        }));
    }
    Ok(json!({ "flows": out }))
}

fn command(engine_id: u32, args: &[String]) -> Result<(), String> {
    const USAGE: &str = "write flow:choose:<index>, flow:play, flow:pause, flow:skip, flow:advance[:<outcome>], flow:speed:<mult>, flow:seek:<seconds>, flow:inspect:<id> or flow:jump:<node>";
    let st = state(engine_id)?;
    let flows: Vec<u64> = lock(&st).views.keys().copied().collect();
    if flows.is_empty() {
        return Err("no flow is playing (og.flow.start)".into());
    }
    let op = match args.first().map(String::as_str) {
        Some("choose") => Op::Choose(
            args.get(1)
                .and_then(|a| a.trim().parse().ok())
                .ok_or("write flow:choose:<index>, such as flow:choose:0")?,
        ),
        Some("play") => Op::Play,
        Some("pause") => Op::Pause,
        Some("skip") => Op::Skip,
        Some("advance") => Op::Advance(args.get(1).filter(|o| !o.is_empty()).cloned()),
        Some("speed") => Op::SetSpeed(
            args.get(1)
                .and_then(|a| a.trim().parse().ok())
                .ok_or("write flow:speed:<multiplier>, such as flow:speed:2")?,
        ),
        Some("seek") => Op::Seek(
            args.get(1)
                .and_then(|a| a.trim().parse().ok())
                .ok_or("write flow:seek:<seconds>, such as flow:seek:1.5")?,
        ),
        Some("inspect") => Op::Inspect(
            args.get(1)
                .filter(|s| !s.is_empty())
                .cloned()
                .ok_or("write flow:inspect:<hotspot>")?,
        ),
        Some("jump") => Op::Jump(FlowJumpDesc {
            node: args
                .get(1)
                .filter(|s| !s.is_empty())
                .cloned()
                .ok_or("write flow:jump:<node>")?,
            vars: WireValue::Null,
        }),
        _ => return Err(USAGE.into()),
    };
    for f in flows {
        queue(engine_id, f as f64, op.clone())?;
    }
    Ok(())
}
