use super::*;

impl ActionMap {
    /// The player's settings as data to keep (og.platform's settings, a
    /// save): every rebound action's bindings, the toggles they set and
    /// the dead zones that differ from the defaults.
    pub fn save_bindings(&self) -> Value {
        let mut bindings = Map::new();
        let mut toggles = Map::new();
        for a in &self.actions {
            if let Some(c) = &a.current {
                bindings.insert(
                    a.desc.name.clone(),
                    Value::Array(c.iter().map(Binding::to_json).collect()),
                );
            }
            if let Some(t) = a.toggle {
                toggles.insert(a.desc.name.clone(), json!(t));
            }
        }
        // Loaded for actions not defined (yet) in this run: kept as they were.
        for (name, c) in &self.pending {
            bindings
                .entry(name.clone())
                .or_insert_with(|| Value::Array(c.iter().map(Binding::to_json).collect()));
        }
        for (name, t) in &self.pending_toggles {
            toggles.entry(name.clone()).or_insert(json!(t));
        }
        let deadzones: Vec<Value> = self
            .deadzones
            .iter()
            .enumerate()
            .filter(|(_, d)| **d != PadDeadzone::DEFAULT)
            .map(|(p, d)| json!({ "pad": p, "stick": d.stick, "trigger": d.trigger }))
            .collect();
        let mut out = json!({ "bindings": bindings, "toggles": toggles, "deadzones": deadzones });
        if !self.senses.is_empty() {
            out["sensitivity"] = self
                .senses
                .iter()
                .map(|(k, v)| (k.clone(), senses_json(v)))
                .collect::<Map<_, _>>()
                .into();
        }
        out
    }

    /// Takes what [`ActionMap::save_bindings`] wrote, in place of the
    /// player's settings now. Answers a warning for each entry it could
    /// not take (and leaves that action at its defaults); bindings of an
    /// action not defined yet are kept until it is.
    pub fn load_bindings(&mut self, v: &Value) -> Result<Vec<String>, String> {
        if !v["bindings"].is_object()
            || !v["toggles"].is_object()
            || !v["deadzones"].is_array()
            || v.as_object().is_none_or(|o| {
                o.keys().any(|k| {
                    !["bindings", "toggles", "deadzones", "sensitivity"].contains(&k.as_str())
                })
            })
        {
            return Err("bindings must contain bindings and toggles objects and a deadzones array, with optional sensitivity and no other fields".into());
        }
        let mut warnings = Vec::new();
        self.rev += 1;
        for a in &mut self.actions {
            a.current = None;
            a.toggle = None;
        }
        self.pending.clear();
        self.pending_toggles.clear();
        self.deadzones = [PadDeadzone::DEFAULT; MAX_GAMEPADS];
        self.senses.clear();
        for (name, list) in v["sensitivity"].as_object().into_iter().flatten() {
            match senses_of(list) {
                Ok(_)
                    if self
                        .find(name)
                        .is_some_and(|i| self.actions[i].desc.kind == ActionKind::Button) =>
                {
                    warnings.push(format!("{name}: only an axis action has a sensitivity"))
                }
                Ok(senses) => {
                    self.senses.insert(name.clone(), senses);
                }
                Err(e) => warnings.push(format!("{name}: {e}")),
            }
        }
        for (name, list) in v["bindings"].as_object().into_iter().flatten() {
            let parsed: Result<Vec<Binding>, String> = list
                .as_array()
                .ok_or_else(|| "its bindings are a list".to_string())
                .and_then(|l| l.iter().map(Binding::from_json).collect());
            let parsed = match parsed {
                Ok(p) => p,
                Err(e) => {
                    warnings.push(format!("{name}: {e}"));
                    continue;
                }
            };
            match self.find(name) {
                Some(i) => {
                    let a = &mut self.actions[i];
                    match parsed.iter().try_for_each(|b| b.check(a.desc.kind)) {
                        Ok(()) if a.desc.locked => warnings
                            .push(format!("{name} is locked: its saved bindings are not used")),
                        Ok(()) => a.current = (parsed != a.desc.bindings).then_some(parsed),
                        Err(e) => warnings.push(format!("{name}: {e}")),
                    }
                }
                None => {
                    self.pending.insert(name.clone(), parsed);
                }
            }
        }
        for (name, t) in v["toggles"].as_object().into_iter().flatten() {
            let Some(t) = t.as_bool() else {
                warnings.push(format!("{name}: its toggle is true or false"));
                continue;
            };
            match self.find(name) {
                Some(i) if self.actions[i].desc.kind == ActionKind::Button => {
                    self.actions[i].toggle = Some(t)
                }
                Some(_) => warnings.push(format!("{name}: only a button action toggles")),
                None => {
                    self.pending_toggles.insert(name.clone(), t);
                }
            }
        }
        for d in v["deadzones"].as_array().into_iter().flatten() {
            let pad = d["pad"].as_u64().unwrap_or(u64::MAX) as usize;
            let dz = PadDeadzone {
                stick: d["stick"].as_f64().unwrap_or(-1.0) as f32,
                trigger: d["trigger"].as_f64().unwrap_or(-1.0) as f32,
            };
            if let Err(e) = self.set_deadzone(Some(pad), dz) {
                warnings.push(format!("dead zone: {e}"));
            }
        }
        Ok(warnings)
    }
}
