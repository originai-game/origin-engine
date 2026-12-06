use super::*;

impl Story {
    // ── quests ─────────────────────────────────────────────────────────

    /// Starts a quest; false if it has started before.
    pub fn start_quest(&mut self, lib: &Library, id: &str) -> Result<bool, String> {
        let r = self.quest_op(lib, &QuestOp::Start(id.to_string()));
        self.settle(lib);
        r
    }

    /// Counts `n` toward an objective of an active quest's current stage;
    /// false when the quest is not active or the stage has no such
    /// objective.
    pub fn progress(&mut self, lib: &Library, id: &str, objective: &str, n: u32) -> bool {
        let Some(def) = lib.quests.get(id).cloned() else {
            self.warn(format!("no quest '{id}' is loaded"));
            return false;
        };
        let tick = self.tick;
        let Some(q) = self.quest_mut(id) else {
            return false;
        };
        if q.status != "active" {
            return false;
        }
        let Some(o) = def
            .stage(&q.stage)
            .and_then(|s| s.objectives.iter().find(|o| o.id == objective))
        else {
            return false;
        };
        let count = q.counts.entry(objective.to_string()).or_insert(0);
        let next = count.saturating_add(n).min(o.target);
        if next != *count {
            *count = next;
            q.updated = true;
            q.updated_tick = tick;
            let ev = Event::Quest {
                quest: id.to_string(),
                status: "active",
            };
            self.events.push(ev);
        }
        self.settle(lib);
        true
    }

    /// The event names quest objectives count (`on <Event>`) across the
    /// loaded quests, sorted.
    pub fn counted_events(lib: &Library) -> Vec<String> {
        let mut out: Vec<String> = lib
            .quests
            .values()
            .flat_map(|q| q.stages.iter())
            .flat_map(|s| s.objectives.iter())
            .filter_map(|o| o.on.clone())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// One event `name` the world sent: every objective of an active
    /// quest's current stage that counts it (`on name`) and whose `where`
    /// holds counts one. `read` reads the event's fields (`event.kind`) and
    /// the world. True when something counted.
    pub fn count_event(&mut self, lib: &Library, name: &str, read: Read<'_>) -> bool {
        let mut hits = Vec::new();
        let mut rng = self.rng;
        for q in self.quests.iter().filter(|q| q.status == "active") {
            let Some(stage) = lib.quests.get(&q.id).and_then(|d| d.stage(&q.stage)) else {
                continue;
            };
            for o in stage
                .objectives
                .iter()
                .filter(|o| o.on.as_deref() == Some(name))
            {
                let scope = ConvScope {
                    story: self,
                    rng: Cell::new(rng),
                    lib,
                    dialogue: None,
                    locals: None,
                    world: Some((read, None)),
                };
                if o.filter
                    .as_ref()
                    .is_none_or(|x| x.eval(&scope).is_ok_and(|v| v.truthy()))
                {
                    hits.push((q.id.clone(), o.id.clone()));
                }
                rng = scope.rng.get();
            }
        }
        self.rng = rng;
        let mut any = false;
        for (q, o) in hits {
            any |= self.progress(lib, &q, &o, 1);
        }
        any
    }

    /// A quest operation; Ok(false) when it changes nothing.
    pub fn quest_op(&mut self, lib: &Library, op: &QuestOp) -> Result<bool, String> {
        let id = match op {
            QuestOp::Start(q)
            | QuestOp::Progress(q, ..)
            | QuestOp::Stage(q, _)
            | QuestOp::Complete(q)
            | QuestOp::Fail(q) => q.clone(),
        };
        let def = lib
            .quests
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("no quest '{id}' is loaded (og.story.load it first)"))?;
        let tick = self.tick;
        match op {
            QuestOp::Start(_) => {
                if self.quest(&id).is_some() {
                    return Ok(false);
                }
                let tracked = !self
                    .quests
                    .iter()
                    .any(|q| q.tracked && q.status == "active");
                self.quests.push(QuestState {
                    id: id.clone(),
                    stage: def.stages[0].id.clone(),
                    status: "active",
                    counts: BTreeMap::new(),
                    failed: BTreeSet::new(),
                    tracked,
                    is_new: true,
                    updated: true,
                    updated_tick: tick,
                    marker: None,
                });
                self.events.push(Event::Quest {
                    quest: id,
                    status: "active",
                });
            }
            QuestOp::Progress(_, o, x) => {
                let n = match x {
                    Expr::Lit(Val::Num(n)) => *n,
                    _ => 1.0,
                };
                return Ok(self.progress(lib, &id, o, n.max(0.0) as u32));
            }
            QuestOp::Stage(_, s) => {
                if def.stage(s).is_none() {
                    return Err(format!("the quest '{id}' has no stage '{s}'"));
                }
                let Some(q) = self.quest_mut(&id) else {
                    return Ok(false);
                };
                if q.status != "active" || q.stage == *s {
                    return Ok(false);
                }
                q.stage = s.clone();
                q.counts.clear();
                q.updated = true;
                q.updated_tick = tick;
                self.events.push(Event::Quest {
                    quest: id,
                    status: "active",
                });
            }
            QuestOp::Complete(_) | QuestOp::Fail(_) => {
                let status = if matches!(op, QuestOp::Complete(_)) {
                    "completed"
                } else {
                    "failed"
                };
                let Some(q) = self.quest_mut(&id) else {
                    return Ok(false);
                };
                if q.status != "active" {
                    return Ok(false);
                }
                finish(q, &def, status, tick);
                self.events.push(Event::Quest { quest: id, status });
            }
        }
        Ok(true)
    }

    /// Re-checks every active quest's conditions to a fixpoint: failures,
    /// `when` objectives, finished stages.
    pub fn settle(&mut self, lib: &Library) {
        for _ in 0..64 {
            let mut changed = false;
            for i in 0..self.quests.len() {
                let (id, stage) = (self.quests[i].id.clone(), self.quests[i].stage.clone());
                if self.quests[i].status != "active" {
                    continue;
                }
                let Some(def) = lib.quests.get(&id).cloned() else {
                    continue;
                };
                let Some(st) = def.stage(&stage) else {
                    let first = def.stages[0].id.clone();
                    self.warn(format!(
                        "quest '{id}': the stage '{stage}' is gone (renamed or removed); it falls back to '{first}'"
                    ));
                    let q = &mut self.quests[i];
                    q.stage = first;
                    q.counts.clear();
                    changed = true;
                    continue;
                };
                let gone: Vec<String> = self.quests[i]
                    .counts
                    .keys()
                    .filter(|k| !st.objectives.iter().any(|o| &o.id == *k))
                    .cloned()
                    .collect();
                for g in gone {
                    self.warn(format!(
                        "quest '{id}': the objective '{g}' is gone from stage '{stage}' (renamed or removed); its count is dropped"
                    ));
                    self.quests[i].counts.remove(&g);
                }
                let scope = ConvScope {
                    story: self,
                    rng: Cell::new(self.rng),
                    lib,
                    dialogue: None,
                    locals: None,
                    world: None,
                };
                let holds = |x: &Expr| x.eval(&scope).is_ok_and(|v| v.truthy());
                let fail = st.fail.as_ref().is_some_and(holds);
                let whens: Vec<(String, u32)> = st
                    .objectives
                    .iter()
                    .filter(|o| o.when.as_ref().is_some_and(holds))
                    .map(|o| (o.id.clone(), o.target))
                    .collect();
                self.rng = scope.rng.get();
                let tick = self.tick;
                let q = &mut self.quests[i];
                if fail {
                    finish(q, &def, "failed", tick);
                    self.events.push(Event::Quest {
                        quest: id,
                        status: "failed",
                    });
                    changed = true;
                    continue;
                }
                for (o, t) in whens {
                    let c = q.counts.entry(o).or_insert(0);
                    if *c < t {
                        *c = t;
                        q.updated = true;
                        q.updated_tick = tick;
                        changed = true;
                    }
                }
                let done = st
                    .objectives
                    .iter()
                    .filter(|o| !o.optional)
                    .all(|o| q.counts.get(&o.id).copied().unwrap_or(0) >= o.target);
                if done {
                    let status = match &st.next {
                        Some(n) => {
                            q.stage = n.clone();
                            q.counts.clear();
                            q.updated = true;
                            q.updated_tick = tick;
                            "active"
                        }
                        None => {
                            finish(q, &def, "completed", tick);
                            "completed"
                        }
                    };
                    self.events.push(Event::Quest { quest: id, status });
                    changed = true;
                }
            }
            if !changed {
                return;
            }
        }
    }
}

fn finish(q: &mut QuestState, def: &Quest, status: &'static str, tick: u32) {
    q.status = status;
    q.updated = true;
    q.updated_tick = tick;
    if status == "failed"
        && let Some(st) = def.stage(&q.stage)
    {
        for o in &st.objectives {
            if q.counts.get(&o.id).copied().unwrap_or(0) < o.target {
                q.failed.insert(o.id.clone());
            }
        }
    }
}
