use super::*;

/// What the player's rebinding does with a control another action holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConflictPolicy {
    /// Change nothing and answer the conflicts.
    #[default]
    Refuse,
    /// The other action takes what this slot had.
    Swap,
    /// The other action loses the control.
    Replace,
    /// Bind it anyway: both read it.
    Allow,
}

impl ConflictPolicy {
    pub const NAMES: [&'static str; 4] = ["refuse", "swap", "replace", "allow"];
    const ALL: [ConflictPolicy; 4] = [
        ConflictPolicy::Refuse,
        ConflictPolicy::Swap,
        ConflictPolicy::Replace,
        ConflictPolicy::Allow,
    ];

    pub fn from_name(n: &str) -> Option<ConflictPolicy> {
        Self::NAMES
            .iter()
            .position(|x| *x == n)
            .map(|i| Self::ALL[i])
    }
}

/// Another binding a rebinding would share a control with (IDL
/// `input.BindingConflict`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub action: String,
    pub slot: u32,
    /// The shared control, as the new binding names it.
    pub control: String,
    pub context: String,
}

impl Conflict {
    pub fn to_json(&self) -> Value {
        json!({ "action": self.action, "slot": self.slot, "control": self.control, "actionMap": self.context })
    }
}

/// A rebinding (IDL `input.RebindDesc`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RebindDesc {
    pub action: String,
    /// Which binding: 0 the first; one past the last adds one.
    pub slot: u32,
    /// A composite's part to change; empty sets the whole binding.
    pub part: String,
    /// The new binding; for a part, its `control` is the part's.
    pub binding: Binding,
    pub policy: ConflictPolicy,
}

impl RebindDesc {
    pub fn from_json(v: &Value) -> Result<RebindDesc, String> {
        Ok(RebindDesc {
            action: str_of(v, "action")?,
            slot: f32_of(v, "slot", 0.0)?.max(0.0) as u32,
            part: str_of(v, "part")?,
            binding: match v.get("binding") {
                None | Some(Value::Null) => Binding::default(),
                Some(b) => Binding::from_json(b)?,
            },
            policy: match v.get("policy") {
                None | Some(Value::Null) => ConflictPolicy::Refuse,
                Some(p) => p
                    .as_str()
                    .and_then(ConflictPolicy::from_name)
                    .ok_or_else(|| format!("policy is refuse, swap, replace or allow, not {p}"))?,
            },
        })
    }
}

/// What a rebinding did (IDL `input.RebindAnswer`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RebindAnswer {
    pub applied: bool,
    pub conflicts: Vec<Conflict>,
}

impl RebindAnswer {
    pub fn to_json(&self) -> Value {
        json!({ "applied": self.applied, "conflicts": self.conflicts.iter().map(Conflict::to_json).collect::<Vec<_>>() })
    }
}

/// Which devices a capture takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptureAccept {
    /// Keyboard and mouse, and pads.
    #[default]
    Any,
    KeyboardMouse,
    Gamepad,
}

impl CaptureAccept {
    pub const NAMES: [&'static str; 3] = ["any", "keyboardMouse", "gamepad"];
    const ALL: [CaptureAccept; 3] = [
        CaptureAccept::Any,
        CaptureAccept::KeyboardMouse,
        CaptureAccept::Gamepad,
    ];

    fn from_name(n: &str) -> Option<CaptureAccept> {
        Self::NAMES
            .iter()
            .position(|x| *x == n)
            .map(|i| Self::ALL[i])
    }

    fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }
}

/// A capture of the player's next input for a binding (IDL
/// `input.CaptureDesc`): a controls screen's "press a key".
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureDesc {
    pub action: String,
    pub slot: u32,
    /// A composite's part to capture (`up` of WASD); empty: the whole binding.
    pub part: String,
    pub accept: CaptureAccept,
    /// Controls that cancel it (empty: Escape and the pad's back).
    pub cancel: Vec<String>,
    /// It cancels itself after this long (0: never), in simulated time.
    pub timeout_ms: f32,
}

impl CaptureDesc {
    pub fn from_json(v: &Value) -> Result<CaptureDesc, String> {
        let cancel = match v.get("cancel") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) => a
                .iter()
                .map(|c| {
                    c.as_str()
                        .map(str::to_string)
                        .ok_or("cancel lists control names")
                })
                .collect::<Result<_, _>>()?,
            Some(_) => return Err("cancel is a list of control names".into()),
        };
        Ok(CaptureDesc {
            action: str_of(v, "action")?,
            slot: f32_of(v, "slot", 0.0)?.max(0.0) as u32,
            part: str_of(v, "part")?,
            accept: match v.get("accept") {
                None | Some(Value::Null) => CaptureAccept::Any,
                Some(a) => a
                    .as_str()
                    .and_then(CaptureAccept::from_name)
                    .ok_or_else(|| format!("accept is any, keyboardMouse or gamepad, not {a}"))?,
            },
            cancel,
            timeout_ms: f32_of(v, "timeoutMs", 0.0)?.max(0.0),
        })
    }

    pub(super) fn to_json(&self) -> Value {
        json!({ "action": self.action, "slot": self.slot, "part": self.part, "accept": self.accept.name(),
            "cancel": self.cancel, "timeoutMs": self.timeout_ms })
    }
}

/// Where a capture is (IDL `input.CaptureState`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaptureState {
    /// It waits for input.
    pub active: bool,
    /// It took a control: `binding` holds the slot with it, until applied
    /// ([`ActionMap::apply_capture`]) or another capture starts.
    pub done: bool,
    /// The player cancelled it, or it timed out.
    pub cancelled: bool,
    pub action: String,
    pub slot: u32,
    pub part: String,
    /// The control it took.
    pub control: String,
    /// The slot's binding with that control in it.
    pub binding: Binding,
    /// What applying it would conflict with.
    pub conflicts: Vec<Conflict>,
}

impl CaptureState {
    pub fn to_json(&self) -> Value {
        json!({
            "active": self.active, "done": self.done, "cancelled": self.cancelled,
            "action": self.action, "slot": self.slot, "part": self.part, "control": self.control,
            "binding": self.binding.to_json(),
            "conflicts": self.conflicts.iter().map(Conflict::to_json).collect::<Vec<_>>(),
        })
    }

    pub(super) fn from_json(v: &Value) -> Result<CaptureState, String> {
        Ok(CaptureState {
            active: bool_of(v, "active", false)?,
            done: bool_of(v, "done", false)?,
            cancelled: bool_of(v, "cancelled", false)?,
            action: str_of(v, "action")?,
            slot: f32_of(v, "slot", 0.0)? as u32,
            part: str_of(v, "part")?,
            control: str_of(v, "control")?,
            binding: Binding::from_json(v.get("binding").unwrap_or(&json!({})))?,
            conflicts: v["conflicts"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    Ok(Conflict {
                        action: str_of(c, "action")?,
                        slot: f32_of(c, "slot", 0.0)? as u32,
                        control: str_of(c, "control")?,
                        context: str_of(c, "actionMap")?,
                    })
                })
                .collect::<Result<_, String>>()?,
        })
    }
}

impl ActionMap {
    // ── rebinding ───────────────────────────────────────────────────────

    /// The other bindings (of actions in the same context, or other slots
    /// of this one) that share a control with `binding` in `slot` of
    /// `action`.
    pub fn conflicts(&self, action: &str, slot: u32, binding: &Binding) -> Vec<Conflict> {
        let Some(i) = self.find(action) else {
            return Vec::new();
        };
        let context = &self.actions[i].desc.context;
        let mine = binding.controls();
        let mut out = Vec::new();
        for (j, other) in self.actions.iter().enumerate() {
            if other.desc.context != *context {
                continue;
            }
            for (s, b) in other.bindings().iter().enumerate() {
                if j == i && s as u32 == slot {
                    continue;
                }
                let theirs = b.controls();
                if let Some((_, c)) = mine
                    .iter()
                    .find(|(_, c)| theirs.iter().any(|(_, t)| overlaps(*c, *t)))
                {
                    out.push(Conflict {
                        action: other.desc.name.clone(),
                        slot: s as u32,
                        control: c.name(),
                        context: context.clone(),
                    });
                }
            }
        }
        out
    }

    /// The binding `slot` of `action` becomes with `binding` (or, for a
    /// part, with the part's control), checked against the action's kind.
    fn rebound(
        &self,
        i: usize,
        slot: u32,
        part: &str,
        binding: &Binding,
    ) -> Result<Binding, String> {
        let a = &self.actions[i];
        let list = a.bindings();
        if slot as usize > list.len() {
            return Err(format!(
                "{}: slot {slot} is past its {} bindings (one past the last adds one)",
                a.desc.name,
                list.len()
            ));
        }
        let out = if part.is_empty() {
            binding.clone()
        } else {
            if !a.desc.kind.parts().contains(&part) {
                return Err(format!(
                    "{}: a {} action has no part '{part}'{}",
                    a.desc.name,
                    a.desc.kind.name(),
                    match a.desc.kind {
                        ActionKind::Button => String::new(),
                        k => format!(" (its parts: {})", k.parts().join(", ")),
                    }
                ));
            }
            let mut b = list.get(slot as usize).cloned().unwrap_or_default();
            b.control.clear();
            *b.part_mut(part).expect("a part") = binding.control.clone();
            b
        };
        out.check(a.desc.kind)
            .map_err(|e| format!("{}: {e}", a.desc.name))?;
        Ok(out)
    }

    /// Rebinds a slot of an action: the player's binding, kept until reset
    /// and written by [`ActionMap::save_bindings`].
    pub fn rebind(&mut self, desc: &RebindDesc) -> Result<RebindAnswer, String> {
        let i = self.known(&desc.action)?;
        if self.actions[i].desc.locked {
            return Err(format!(
                "{} is locked: the player cannot rebind it",
                desc.action
            ));
        }
        let new = self.rebound(i, desc.slot, &desc.part, &desc.binding)?;
        let conflicts = self.conflicts(&desc.action, desc.slot, &new);
        if !conflicts.is_empty() && desc.policy == ConflictPolicy::Refuse {
            return Ok(RebindAnswer {
                applied: false,
                conflicts,
            });
        }
        let old = self.actions[i]
            .bindings()
            .get(desc.slot as usize)
            .cloned()
            .unwrap_or_default();
        // What the other actions get in a swap: what this slot (or part) had.
        let given = if desc.part.is_empty() {
            old.control.clone()
        } else {
            old.part(&desc.part).unwrap_or_default().to_string()
        };
        let mut changes: Vec<(usize, usize, Binding)> = Vec::new();
        if matches!(desc.policy, ConflictPolicy::Swap | ConflictPolicy::Replace) {
            for c in &conflicts {
                let j = self.find(&c.action).expect("a conflict names an action");
                if j != i && self.actions[j].desc.locked {
                    return Err(format!(
                        "{} is locked: its {} cannot move (refuse or allow instead)",
                        c.action, c.control
                    ));
                }
                let shared = Control::parse(&c.control).expect("a conflict names a control");
                let mut b = changes
                    .iter()
                    .find(|(x, s, _)| *x == j && *s == c.slot as usize)
                    .map(|(_, _, b)| b.clone())
                    .unwrap_or_else(|| self.actions[j].bindings()[c.slot as usize].clone());
                let to = if desc.policy == ConflictPolicy::Swap {
                    given.clone()
                } else {
                    String::new()
                };
                let kind = self.actions[j].desc.kind;
                for name in ["", "negative", "positive", "up", "down", "left", "right"] {
                    let now = if name.is_empty() {
                        b.control.as_str()
                    } else {
                        b.part(name).expect("a part")
                    };
                    if !Control::parse(now).is_some_and(|f| overlaps(f, shared)) {
                        continue;
                    }
                    let mut trial = b.clone();
                    set_field(&mut trial, name, &to);
                    if trial.check(kind).is_err() {
                        // What this slot had does not fit there: unbind it instead.
                        set_field(&mut trial, name, "");
                    }
                    b = trial;
                }
                match changes
                    .iter_mut()
                    .find(|(x, s, _)| *x == j && *s == c.slot as usize)
                {
                    Some(entry) => entry.2 = b,
                    None => changes.push((j, c.slot as usize, b)),
                }
            }
        }
        changes.push((i, desc.slot as usize, new));
        for (j, slot, b) in changes {
            let a = &mut self.actions[j];
            let mut list = a.bindings().to_vec();
            if slot == list.len() {
                list.push(b);
            } else {
                list[slot] = b;
            }
            a.current = (list != a.desc.bindings).then_some(list);
        }
        self.rev += 1;
        Ok(RebindAnswer {
            applied: true,
            conflicts,
        })
    }

    /// Back to the defaults: one action's bindings and toggle, or every
    /// action's.
    pub fn reset(&mut self, action: Option<&str>) -> Result<(), String> {
        self.rev += 1;
        match action {
            Some(name) => {
                let i = self.known(name)?;
                self.actions[i].current = None;
                self.actions[i].toggle = None;
                self.senses.remove(name);
            }
            None => {
                for a in &mut self.actions {
                    a.current = None;
                    a.toggle = None;
                }
                self.pending.clear();
                self.pending_toggles.clear();
                self.deadzones = [PadDeadzone::DEFAULT; MAX_GAMEPADS];
                self.senses.clear();
            }
        }
        Ok(())
    }

    // ── capture ─────────────────────────────────────────────────────────

    /// Starts capturing the player's next input for a slot of an action
    /// (a controls screen's "press a key"): from the next tick every
    /// action reads nothing until it ends ([`ActionMap::capture`]).
    pub fn start_capture(&mut self, desc: CaptureDesc) -> Result<(), String> {
        let i = self.known(&desc.action)?;
        let a = &self.actions[i];
        if a.desc.locked {
            return Err(format!(
                "{} is locked: the player cannot rebind it",
                desc.action
            ));
        }
        // The same checks a rebinding of this slot and part makes.
        self.rebound(i, desc.slot, &desc.part, &Binding::default())?;
        for c in &desc.cancel {
            Control::parse(c)
                .ok_or_else(|| format!("cancel: '{c}' names no control: {NO_CONTROL}"))?;
        }
        let disarmed = self.deflected;
        let tick = self.tick;
        self.captured = CaptureState {
            active: true,
            action: desc.action.clone(),
            slot: desc.slot,
            part: desc.part.clone(),
            ..CaptureState::default()
        };
        self.capture = Some(Capture {
            desc,
            start: tick,
            disarmed,
        });
        Ok(())
    }

    /// Where the capture is: waiting, done with the control it took and
    /// the conflicts applying it would meet, or cancelled.
    pub fn capture(&self) -> &CaptureState {
        &self.captured
    }

    /// Stops a capture without taking anything.
    pub fn cancel_capture(&mut self) {
        if self.capture.take().is_some() {
            self.captured.active = false;
            self.captured.cancelled = true;
            for a in &mut self.actions {
                a.rt.suppressed = true;
            }
        }
    }

    /// Applies what a capture took ([`ActionMap::rebind`] with its slot,
    /// part and binding). Refused when no capture is done.
    pub fn apply_capture(&mut self, policy: ConflictPolicy) -> Result<RebindAnswer, String> {
        if !self.captured.done {
            return Err("no capture took a control: start one with og.input.startCapture and wait for capture().done".into());
        }
        let c = self.captured.clone();
        let answer = self.rebind(&RebindDesc {
            action: c.action,
            slot: c.slot,
            part: String::new(),
            binding: c.binding,
            policy,
        })?;
        if answer.applied {
            self.captured.done = false;
        } else {
            self.captured.conflicts = answer.conflicts.clone();
        }
        Ok(answer)
    }

    pub(super) fn capture_step(&mut self, r: &Reader, tick: u64, dt: f32) {
        let Some(cap) = self.capture.as_mut() else {
            return;
        };
        // Axes that were deflected at the start count once they return.
        for pad in 0..MAX_GAMEPADS as u32 {
            for (k, ax) in GamepadAxis::ALL.iter().enumerate() {
                if r.pads.axis(*ax, pad).abs() < 0.25 {
                    cap.disarmed &= !(1 << (pad as usize * 6 + k));
                }
            }
        }
        let desc = cap.desc.clone();
        let disarmed = cap.disarmed;
        let cancel: Vec<Control> = if desc.cancel.is_empty() {
            vec![
                Control::parse("Escape").expect("a key"),
                Control::parse("pad.back").expect("a button"),
            ]
        } else {
            desc.cancel
                .iter()
                .filter_map(|c| Control::parse(c))
                .collect()
        };
        let o = ReadOptions::default();
        let timed_out = desc.timeout_ms > 0.0
            && dt > 0.0
            && tick.saturating_sub(cap.start) >= ((desc.timeout_ms / 1000.0) / dt).ceil() as u64;
        if timed_out || cancel.iter().any(|c| r.read(*c, &o).pressed) {
            self.capture = None;
            self.captured.active = false;
            self.captured.cancelled = true;
            return;
        }
        let Some(i) = self.find(&desc.action) else {
            self.capture = None;
            self.captured.active = false;
            self.captured.cancelled = true;
            return;
        };
        let kind = self.actions[i].desc.kind;
        let need = match (kind, desc.part.is_empty()) {
            (_, false) | (ActionKind::Button, true) => Need::Digital,
            (ActionKind::Axis, true) => Need::Signed,
            (ActionKind::Axis2, true) => Need::Plane,
        };
        let keys = desc.accept != CaptureAccept::Gamepad;
        let pads = desc.accept != CaptureAccept::KeyboardMouse;
        let mut found: Option<Control> = None;
        if keys && need != Need::Plane {
            found = (0..crate::KEY_CODES.len())
                .find(|k| r.input.contains(KeySet::Pressed, *k))
                .map(|k| Control::Key(k as u16))
                .or_else(|| {
                    [
                        crate::PointerButton::Left,
                        crate::PointerButton::Middle,
                        crate::PointerButton::Right,
                    ]
                    .into_iter()
                    .find(|b| r.input.buttons_pressed & b.bit() != 0)
                    .map(Control::Mouse)
                })
                .or_else(|| {
                    let w = r.input.wheel;
                    let half = |v: f32| {
                        if v < 0.0 {
                            Half::Positive
                        } else {
                            Half::Negative
                        }
                    };
                    if w.y != 0.0 {
                        Some(Control::Axis(
                            Axis::WheelY,
                            if need == Need::Signed {
                                Half::Full
                            } else {
                                half(w.y)
                            },
                        ))
                    } else if w.x != 0.0 {
                        Some(Control::Axis(
                            Axis::WheelX,
                            if need == Need::Signed {
                                Half::Full
                            } else {
                                half(-w.x)
                            },
                        ))
                    } else {
                        None
                    }
                });
        }
        if found.is_none() && pads {
            'pads: for pad in 0..MAX_GAMEPADS as u32 {
                if !r.pads.is_connected(pad) {
                    continue;
                }
                let pressed = r.pads.masks(pad).1;
                for (b, _) in GAMEPAD_BUTTONS.iter().enumerate() {
                    if pressed & (1 << b) == 0 || b == 6 || b == 7 {
                        continue;
                    }
                    found = match need {
                        Need::Plane if (12..=15).contains(&b) => Some(Control::Axis2(Axis2::Dpad)),
                        Need::Plane => None,
                        _ => Some(Control::PadButton(b as u8)),
                    };
                    if found.is_some() {
                        break 'pads;
                    }
                }
                for (k, ax) in GamepadAxis::ALL.iter().enumerate() {
                    let v = r.pads.axis(*ax, pad);
                    if v.abs() < 0.5 || disarmed & (1 << (pad as usize * 6 + k)) != 0 {
                        continue;
                    }
                    // Up-positive, as actions read it.
                    let v = if matches!(ax, GamepadAxis::LeftY | GamepadAxis::RightY) {
                        -v
                    } else {
                        v
                    };
                    found = Some(match (need, ax.is_trigger()) {
                        (Need::Plane, _) => Control::Axis2(match ax {
                            GamepadAxis::LeftX | GamepadAxis::LeftY => Axis2::PadLeft,
                            GamepadAxis::RightX | GamepadAxis::RightY => Axis2::PadRight,
                            _ => continue,
                        }),
                        (_, true) | (Need::Signed, _) => Control::Axis(Axis::Pad(*ax), Half::Full),
                        (Need::Digital, false) => Control::Axis(
                            Axis::Pad(*ax),
                            if v > 0.0 {
                                Half::Positive
                            } else {
                                Half::Negative
                            },
                        ),
                    });
                    break 'pads;
                }
            }
        }
        let Some(control) = found else {
            return;
        };
        let name = control.name();
        let template = Binding::control(&name);
        // A control that does not fit here (a stick for a key's part)
        // leaves it waiting for another.
        if let Ok(binding) = self.rebound(i, desc.slot, &desc.part, &template) {
            {
                let conflicts = self.conflicts(&desc.action, desc.slot, &binding);
                self.captured = CaptureState {
                    active: false,
                    done: true,
                    cancelled: false,
                    action: desc.action,
                    slot: desc.slot,
                    part: desc.part,
                    control: name,
                    binding,
                    conflicts,
                };
                self.capture = None;
            }
        }
    }
}
