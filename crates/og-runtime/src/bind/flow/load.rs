use super::*;

/// Dialogue `name` as og.flow plays it: every flow node's segment loaded
/// and checked, and where each choice may lead.
fn prepare(
    eng: &Engine,
    mut world: Option<&mut World>,
    name: &str,
) -> Result<(Prepared, FlowInfo), String> {
    let graph = crate::bind::story::graph_of(eng.id, name)
        .ok_or_else(|| format!("no dialogue '{name}' is loaded: og.story.load it first"))?;
    // The flow nodes reachable from `to` without passing another flow node.
    let reach = |to: &[String]| -> Vec<u32> {
        og_story::graph::flow_reach(&graph, to)
            .into_iter()
            .map(node_id)
            .collect()
    };
    let mut p = Prepared::default();
    let mut info = FlowInfo {
        dialogue: name.to_string(),
        ..FlowInfo::default()
    };
    for n in &graph {
        let header = |k: &str| n.headers.get(k).cloned().unwrap_or_default();
        if let Some(c) = n.headers.get("og-flow-chapter") {
            info.chapters.push(c.clone());
        }
        if let Some(e) = n.headers.get("og-flow-ending") {
            info.endings.push(e.clone());
        }
        let Some(segment) = n.headers.get(HEADER) else {
            continue;
        };
        let at = |e: String| format!("{name}: node '{}': {e}", n.title);
        let id = node_id(&n.title);
        if let Some(existing) = p.nodes.get(&id) {
            return Err(at(format!(
                "its 32-bit node id collides with node '{}': rename one of them",
                existing.title
            )));
        }
        let timeline = crate::bind::timeline::load_granted(eng, segment, world.as_deref_mut())
            .map_err(|e| at(format!("segment {segment}: {e}")))?;
        let (s, first) = crate::bind::timeline::segment(eng.id, timeline)
            .map_err(|e| at(format!("segment {segment}: {e}")))?;
        // Group-aware `#default` check: at most one `#default` per Yarn option group.
        let mut defaults_by_group: BTreeMap<u32, usize> = BTreeMap::new();
        for c in &n.choices {
            if c.tags.contains_key("default") {
                *defaults_by_group.entry(c.group).or_default() += 1;
            }
        }
        if let Some((_, count)) = defaults_by_group.into_iter().find(|&(_, n)| n > 1) {
            return Err(at(format!(
                "{count} choices in the same option group are #default; one at most"
            )));
        }
        let dissolve = match n.headers.get("og-flow-dissolve") {
            Some(h) => og_timeline::segment::dissolve(h).map_err(at)?,
            None => 0.0,
        };
        let music = match n.headers.get("og-flow-music") {
            Some(h) => {
                let m = og_timeline::segment::music_header(h).map_err(at)?;
                if !m.sound.is_empty() {
                    let _ = crate::world::assets::load_sound(eng, &m.sound);
                }
                Some(m)
            }
            None => None,
        };
        let parsed_outcomes = og_timeline::segment::outcomes(
            s.hold.is_some(),
            n.choices.iter().map(|c| (c.index, &c.tags)),
        )
        .map_err(at)?;
        let mut outcomes = Vec::new();
        let mut choices_list = Vec::with_capacity(n.choices.len());
        let mut choice_by_id = BTreeMap::new();
        let mut qte_slots = 0usize;
        for (c, out) in n.choices.iter().zip(parsed_outcomes) {
            let (slot, qte) = match c.tags.get("qte") {
                Some(t) => {
                    let q = Qte::parse(t).map_err(|e| at(format!("choice {}: {e}", c.index)))?;
                    if qte_slots >= QTE_CHOICES {
                        return Err(at(format!(
                            "choice {} is a #qte; a node may have at most {QTE_CHOICES} #qte choices",
                            c.index
                        )));
                    }
                    let sl = qte_slots;
                    qte_slots += 1;
                    (Some(sl), Some(q))
                }
                None => (None, None),
            };
            if let Some(ref o) = out {
                outcomes.push((c.index, o.clone()));
            }
            let idx = choices_list.len();
            choice_by_id.insert(c.id.clone(), idx);
            let to = reach(&c.to);
            choices_list.push(ChoiceMeta {
                index: c.index,
                key: c.key.clone(),
                slot,
                qte,
                outcome: out,
                immediate: c.tags.contains_key("immediate"),
                conditional: c.tags.contains_key("if") || to.len() > 1,
                to,
            });
        }
        let vinfo = first.and_then(|(vid, _)| crate::bind::video::info_of(eng, vid));
        let poster = vinfo.as_ref().map_or(0, |v| v.poster);
        let video_width = vinfo.as_ref().map_or(0, |v| v.width);
        let video_height = vinfo.as_ref().map_or(0, |v| v.height);
        let video_alpha = vinfo.as_ref().is_some_and(|v| v.alpha);
        p.nodes.insert(
            id,
            Node {
                title: n.title.clone(),
                display_title: header("og-flow-title"),
                segment: segment.clone(),
                timeline,
                first,
                poster,
                video_width,
                video_height,
                video_alpha,
                open: s.open,
                lock: s.lock,
                cut: s.cut,
                chapter: header("og-flow-chapter"),
                ending: header("og-flow-ending"),
                dissolve,
                music,
                loop_region: s.loop_region,
                hotspots: s.hotspots,
                hold: s.hold,
                under: s.under,
                live: s.live,
                outcomes,
                choices_list,
                choice_by_id,
                next: reach(&n.to),
            },
        );
        p.order.push(id);
        info.segments.push(n.title.clone());
    }
    let start = crate::bind::story::start_of(eng.id, name)
        .filter(|s| !s.is_empty())
        .or_else(|| graph.first().map(|n| n.title.clone()))
        .unwrap_or_default();
    p.roots = reach(&[start]);
    if p.nodes.is_empty() {
        return Err(format!(
            "{name} has no flow node: give a node an `og-flow: base/segments/<segment>` header"
        ));
    }
    Ok((p, info))
}

/// After a hot reload: re-prepares every loaded flow dialogue whose story or
/// segment timelines changed so edits take effect immediately.
pub(crate) fn refresh(eng: &Engine) -> Vec<String> {
    let names: Vec<String> = lock(&eng.modules.flow).flows.keys().cloned().collect();
    let mut failed = Vec::new();
    for name in names {
        let mut w = eng.world().ok();
        match prepare(eng, w.as_deref_mut(), &name) {
            Ok((p, _)) => {
                lock(&eng.modules.flow).flows.insert(name, Arc::new(p));
            }
            Err(e) => failed.push(format!("flow {name}: {e}")),
        }
    }
    failed
}

pub fn og_flow_load(world: u32, dialogue: String) -> Result<FlowInfo, String> {
    let eng = engine(world)?;
    let mut w = eng.world().map_err(|e| {
        format!(
            "og.flow.load registers og.Flow, which a system cannot do: load flows in setup ({e})"
        )
    })?;
    crate::engine::lazy::ensure(&eng, &mut w, FLOW)?;
    let (p, info) = prepare(&eng, Some(&mut w), &dialogue)?;
    lock(&eng.modules.flow).flows.insert(dialogue, Arc::new(p));
    Ok(info)
}
