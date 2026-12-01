use super::*;

/// Ticks or steps of input a quick-time event needs.
fn qte_need(q: &Qte, dt: f32) -> u32 {
    match q.kind {
        QteKind::Press => 1,
        QteKind::Hold(ms) if dt > 0.0 => ((ms / 1000.0) / dt).ceil().max(1.0) as u32,
        QteKind::Hold(_) => 1,
        QteKind::Mash(n) => n.max(1),
        QteKind::Timing(_, _) => 1,
        QteKind::Sequence => q.sequence.len().max(1) as u32,
        QteKind::Swipe => 1,
        QteKind::Drag => 1000,
    }
}

fn emit_qte_result(
    ctx: &mut SystemContext<'_>,
    eng: &Engine,
    f: Entity,
    node: &Node,
    choice: u32,
    grade: &str,
) -> og_core::Result<()> {
    send(
        ctx,
        eng,
        QTE_RESULT,
        json!({
            "flow": f.to_bits() as f64,
            "node": node.title,
            "choice": choice,
            "grade": grade,
        }),
    )
}

/// Counts this tick's inputs and gestures toward the open window's QTEs.
#[allow(clippy::too_many_arguments)]
pub(super) fn qte_tick(
    ctx: &mut SystemContext<'_>,
    eng: &Engine,
    st: &ModuleState,
    f: Entity,
    flow: &mut record::Flow,
    node: &Node,
    view: &crate::host::wire::DialogueView,
    gestures: &[FlowGestureDesc],
    t: f32,
    dt: f32,
) -> og_core::Result<()> {
    let actions = eng.state.borrow().actions.clone();
    let action_state = |name: &str| {
        actions
            .as_ref()
            .and_then(|a| a.lock().unwrap_or_else(|e| e.into_inner()).state(name))
    };
    for c in view.choices.iter().filter(|c| c.enabled && !outcome(c)) {
        let Some(meta) = node.choice_meta(c) else {
            continue;
        };
        let (Some(slot), Some(q)) = (meta.slot, meta.qte.as_ref()) else {
            continue;
        };
        if (flow.qte_state[slot] & QTE_RESOLVED) != 0 {
            continue;
        }
        let need = qte_need(q, dt);
        match &q.kind {
            QteKind::Press => {
                let Some(s) = action_state(&q.action) else {
                    warn_missing_action(eng, st, f, node, c.index, q, &q.action);
                    continue;
                };
                if s.pressed {
                    flow.qte[slot] = 1;
                    flow.qte_state[slot] |= QTE_RESOLVED;
                    set_grade(&mut flow.qte_state[slot], GRADE_PERFECT);
                    flow.pending = c.index as i32;
                    emit_qte_result(ctx, eng, f, node, c.index, "perfect")?;
                }
            }
            QteKind::Hold(_) => {
                let Some(s) = action_state(&q.action) else {
                    warn_missing_action(eng, st, f, node, c.index, q, &q.action);
                    continue;
                };
                if s.pressed {
                    flow.qte_state[slot] |= QTE_STARTED;
                }
                if (flow.qte_state[slot] & QTE_STARTED) != 0 && s.down {
                    flow.qte[slot] = (flow.qte[slot] + 1).min(need);
                } else if flow.qte[slot] > 0 {
                    // Decay smoothly on early release and allow re-press.
                    flow.qte[slot] = flow.qte[slot].saturating_sub(2);
                    if flow.qte[slot] == 0 {
                        flow.qte_state[slot] &= !QTE_STARTED;
                    }
                }
                if flow.qte[slot] >= need {
                    flow.qte_state[slot] |= QTE_RESOLVED;
                    set_grade(&mut flow.qte_state[slot], GRADE_PERFECT);
                    flow.pending = c.index as i32;
                    emit_qte_result(ctx, eng, f, node, c.index, "perfect")?;
                }
            }
            QteKind::Mash(_) => {
                let Some(s) = action_state(&q.action) else {
                    warn_missing_action(eng, st, f, node, c.index, q, &q.action);
                    continue;
                };
                if s.pressed {
                    flow.qte[slot] = (flow.qte[slot] + 1).min(need);
                }
                if flow.qte[slot] >= need {
                    flow.qte_state[slot] |= QTE_RESOLVED;
                    set_grade(&mut flow.qte_state[slot], GRADE_PERFECT);
                    flow.pending = c.index as i32;
                    emit_qte_result(ctx, eng, f, node, c.index, "perfect")?;
                }
            }
            QteKind::Timing(zone_start, zone_end) => {
                let Some(s) = action_state(&q.action) else {
                    warn_missing_action(eng, st, f, node, c.index, q, &q.action);
                    continue;
                };
                if s.pressed {
                    let span = (node.lock - node.open).max(1e-4);
                    let pos = ((t - node.open) / span).clamp(0.0, 1.0);
                    flow.qte_state[slot] |= QTE_RESOLVED;
                    if pos >= *zone_start && pos <= *zone_end {
                        let mid = 0.5 * (zone_start + zone_end);
                        let half_w = 0.5 * (zone_end - zone_start).max(1e-4);
                        let (grade_bits, grade_str) = if (pos - mid).abs() <= half_w * 0.4 {
                            (GRADE_PERFECT, "perfect")
                        } else {
                            (GRADE_GOOD, "good")
                        };
                        flow.qte[slot] = 1;
                        set_grade(&mut flow.qte_state[slot], grade_bits);
                        flow.pending = c.index as i32;
                        emit_qte_result(ctx, eng, f, node, c.index, grade_str)?;
                    } else {
                        set_grade(&mut flow.qte_state[slot], GRADE_MISS);
                        emit_qte_result(ctx, eng, f, node, c.index, "miss")?;
                    }
                }
            }
            QteKind::Sequence => {
                let step = flow.qte[slot] as usize;
                let Some(act) = q.sequence.get(step) else {
                    continue;
                };
                let Some(s) = action_state(act) else {
                    warn_missing_action(eng, st, f, node, c.index, q, act);
                    continue;
                };
                if s.pressed {
                    flow.qte[slot] += 1;
                    if flow.qte[slot] >= need {
                        flow.qte_state[slot] |= QTE_RESOLVED;
                        set_grade(&mut flow.qte_state[slot], GRADE_PERFECT);
                        flow.pending = c.index as i32;
                        emit_qte_result(ctx, eng, f, node, c.index, "perfect")?;
                    }
                }
            }
            QteKind::Swipe => {
                let want = q.direction.as_str();
                if gestures
                    .iter()
                    .any(|g| g.kind == "swipe" && g.direction.eq_ignore_ascii_case(want))
                {
                    flow.qte[slot] = 1;
                    flow.qte_state[slot] |= QTE_RESOLVED;
                    set_grade(&mut flow.qte_state[slot], GRADE_PERFECT);
                    flow.pending = c.index as i32;
                    emit_qte_result(ctx, eng, f, node, c.index, "perfect")?;
                }
            }
            QteKind::Drag => {
                let want = q.direction.as_str();
                for g in gestures
                    .iter()
                    .filter(|g| g.kind == "drag" && g.direction.eq_ignore_ascii_case(want))
                {
                    let p = (g.progress.clamp(0.0, 1.0) * 1000.0).round() as u32;
                    flow.qte[slot] = flow.qte[slot].max(p).min(1000);
                }
                if flow.qte[slot] >= need {
                    flow.qte_state[slot] |= QTE_RESOLVED;
                    set_grade(&mut flow.qte_state[slot], GRADE_PERFECT);
                    flow.pending = c.index as i32;
                    emit_qte_result(ctx, eng, f, node, c.index, "perfect")?;
                }
            }
        }
    }
    Ok(())
}

/// Emits `"miss"` for any unresolved QTE when its choice window locks.
pub(super) fn qte_timeout(
    ctx: &mut SystemContext<'_>,
    eng: &Engine,
    f: Entity,
    flow: &mut record::Flow,
    node: &Node,
    view: &crate::host::wire::DialogueView,
) -> og_core::Result<()> {
    for c in view.choices.iter().filter(|c| c.enabled && !outcome(c)) {
        let Some(meta) = node.choice_meta(c) else {
            continue;
        };
        let (Some(slot), Some(_)) = (meta.slot, meta.qte.as_ref()) else {
            continue;
        };
        if (flow.qte_state[slot] & QTE_RESOLVED) == 0 {
            flow.qte_state[slot] |= QTE_RESOLVED;
            set_grade(&mut flow.qte_state[slot], GRADE_MISS);
            emit_qte_result(ctx, eng, f, node, c.index, "miss")?;
        }
    }
    Ok(())
}

fn warn_missing_action(
    eng: &Engine,
    st: &ModuleState,
    f: Entity,
    node: &Node,
    choice: u32,
    q: &Qte,
    action: &str,
) {
    warn(
        eng,
        st,
        format!(
            "flow {}: node '{}': choice {choice} is #qte:{}:{action}, an action og.input.defineAction has not defined",
            f.to_bits(),
            node.title,
            q.kind.name(),
        ),
    );
}

/// The hotspots and quick-time events a node offers now: inspect hotspots
/// throughout the segment, choice hotspots while the window is open, and QTEs
/// while the window is open or locked.
pub(super) fn offers(
    node: &Node,
    flow: &record::Flow,
    choices: &[ChoiceView],
    inspected: Option<&BTreeSet<String>>,
    t: f32,
    dt: f32,
) -> (Vec<FlowHotspot>, Vec<QteView>) {
    let mut hotspots = Vec::new();
    let mut qtes = Vec::new();
    let here = og_timeline::eval::hotspots_at(&node.hotspots, t);
    // Non-cutting inspect hotspots are active whenever their timeline span covers `t`.
    for h in here.iter().filter(|h| h.kind == HotspotKind::Inspect) {
        let [x, y, width, height] = h.rect;
        let mark = format!("{}:{}", node.title, h.id);
        hotspots.push(FlowHotspot {
            choice: None,
            id: h.id.to_string(),
            kind: "inspect".to_string(),
            shape: h.shape.name().to_string(),
            x,
            y,
            width,
            height,
            label: h.label.to_string(),
            inspected: inspected.is_some_and(|s| s.contains(&mark)),
        });
    }
    for c in choices.iter().filter(|c| c.enabled) {
        if flow.window == 1
            && let WireValue::Object(tags) = &c.tags
            && let Some(WireValue::String(id)) = tags.get("hotspot")
            && let Some(h) = here
                .iter()
                .find(|h| h.kind == HotspotKind::Choice && h.id == id.as_str())
        {
            let [x, y, width, height] = h.rect;
            hotspots.push(FlowHotspot {
                choice: Some(c.index),
                id: id.to_string(),
                kind: "choice".to_string(),
                shape: h.shape.name().to_string(),
                x,
                y,
                width,
                height,
                label: if h.label.is_empty() {
                    c.text.clone()
                } else {
                    h.label.to_string()
                },
                inspected: false,
            });
        }
        if flow.window > 0
            && let Some(meta) = node.choice_meta(c)
            && let (Some(slot), Some(q)) = (meta.slot, meta.qte.as_ref())
        {
            let need = qte_need(q, dt);
            let have = flow.qte.get(slot).copied().unwrap_or(0);
            let st_bits = flow.qte_state.get(slot).copied().unwrap_or(0);
            let grade = grade_name(st_bits).to_string();
            let (action, direction, progress, zone_start, zone_end, done) = match q.kind {
                QteKind::Timing(zone_start, zone_end) => {
                    let span = (node.lock - node.open).max(1e-4);
                    let pos = ((t - node.open) / span).clamp(0.0, 1.0);
                    let passed = grade == "perfect" || grade == "good";
                    (
                        q.action.clone(),
                        String::new(),
                        pos,
                        zone_start,
                        zone_end,
                        passed,
                    )
                }
                QteKind::Sequence => {
                    let cur = q
                        .sequence
                        .get(have as usize)
                        .or_else(|| q.sequence.last())
                        .cloned()
                        .unwrap_or_default();
                    (
                        cur,
                        String::new(),
                        (have as f32 / need as f32).min(1.0),
                        0.0,
                        0.0,
                        have >= need,
                    )
                }
                QteKind::Swipe | QteKind::Drag => (
                    String::new(),
                    q.direction.clone(),
                    (have as f32 / need as f32).min(1.0),
                    0.0,
                    0.0,
                    have >= need,
                ),
                QteKind::Press | QteKind::Hold(_) | QteKind::Mash(_) => (
                    q.action.clone(),
                    String::new(),
                    (have as f32 / need as f32).min(1.0),
                    0.0,
                    0.0,
                    have >= need,
                ),
            };
            qtes.push(QteView {
                choice: c.index,
                kind: q.kind.name().into(),
                action,
                direction,
                progress,
                zone_start,
                zone_end,
                grade,
                done,
            });
        }
    }
    (hotspots, qtes)
}
