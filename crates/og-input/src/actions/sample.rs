use super::*;

impl ActionMap {
    // ── sampling ────────────────────────────────────────────────────────

    /// Reads this tick's actions from the tick's input. `tick` and `dt`
    /// are og.Time's (holds and a capture's timeout count ticks).
    pub fn sample(
        &mut self,
        input: &Input,
        pointers: &Pointers,
        pads: &Gamepad,
        presses: &[(Control, f32)],
        tick: u64,
        dt: f32,
    ) {
        let deadzones = self.deadzones;
        let reader = Reader {
            input,
            pointers,
            pads,
            deadzones: &deadzones,
            surface: self.surface,
        };
        self.track_device(&reader);
        self.tick = tick;
        self.deflected = 0;
        for pad in 0..MAX_GAMEPADS as u32 {
            for (k, ax) in GamepadAxis::ALL.iter().enumerate() {
                if pads.axis(*ax, pad).abs() >= 0.25 {
                    self.deflected |= 1 << (pad as usize * 6 + k);
                }
            }
        }
        let capturing = self.capture.is_some();
        if capturing {
            self.capture_step(&reader, tick, dt);
        }
        let claims = self.live_claims();
        let contexts = self.contexts.clone();
        // A control held under a live map's binding belongs to that map until
        // it is released, whatever action maps come and go meanwhile.
        let actions = &self.actions;
        let is_live = |ctx: &str| {
            contexts.is_empty() || contexts.iter().any(|c| c == ctx) || ctx == UI_CONTEXT
        };
        let held = |c: Control| -> bool {
            let active = |opts: &ReadOptions| {
                let v = reader.read(c, opts).value;
                match c {
                    Control::Axis2(_) => v.length_squared() > 0.0,
                    Control::Axis(_, Half::Full) => v.x != 0.0,
                    _ => v.x > 0.0,
                }
            };
            if !matches!(
                c,
                Control::Axis(Axis::Pad(_), _) | Control::Axis2(Axis2::PadLeft | Axis2::PadRight)
            ) {
                return active(&ReadOptions::default());
            }
            let mut has_default = false;
            let mut min_explicit: Option<f32> = None;
            for a in actions {
                if !is_live(&a.desc.context) {
                    continue;
                }
                for b in a.bindings() {
                    if b.controls().iter().any(|(_, bc)| overlaps(*bc, c)) {
                        if b.deadzone > 0.0 {
                            min_explicit =
                                Some(min_explicit.map_or(b.deadzone, |m| m.min(b.deadzone)));
                        } else {
                            has_default = true;
                        }
                    }
                }
            }
            match (has_default, min_explicit) {
                (false, Some(d)) => active(&ReadOptions { deadzone: d }),
                (true, Some(d)) => {
                    active(&ReadOptions::default()) || active(&ReadOptions { deadzone: d })
                }
                (_, None) => active(&ReadOptions::default()),
            }
        };
        self.taken.retain(|(c, _)| held(*c));
        for &(c, _) in &claims {
            for atom in held_atoms(c).into_iter().flatten() {
                if held(atom) && !self.taken.iter().any(|(t, _)| overlaps(*t, atom)) {
                    let top = claims
                        .iter()
                        .filter(|(o, _)| overlaps(*o, atom))
                        .map(|(_, r)| *r)
                        .min();
                    self.taken.extend(top.map(|r| (atom, contexts[r].clone())));
                }
            }
        }
        let taken = &self.taken;
        // Assign each down pointer exclusively to one zone in reverse paint
        // order (topmost wins): Button/Stick/Pad claim before Look, and Cancel
        // targets never claim pointers.
        let mut owner = [None::<usize>; MAX_POINTERS];
        for id in 0..MAX_POINTERS as u32 {
            if !pointers.down(id) {
                continue;
            }
            let start = pointers.start(id);
            let control = self.zones.iter().rposition(|z| {
                matches!(z.kind, ZoneKind::Button | ZoneKind::Stick | ZoneKind::Pad)
                    && z.contains(start)
            });
            owner[id as usize] = control.or_else(|| {
                self.zones
                    .iter()
                    .rposition(|z| z.kind == ZoneKind::Look && z.contains(start))
            });
        }
        self.zone_states.clear();
        for (k, z) in self.zones.iter().enumerate() {
            let pointer = (0..MAX_POINTERS as u32).find(|&id| owner[id as usize] == Some(k));
            let (mut r, mut state) = reader.read_zone(z, pointer);
            if z.kind == ZoneKind::Look
                && let Some(id) = state.pointer
            {
                let previous = if pointers.is_pressed(id) {
                    pointers.start(id)
                } else {
                    self.look_pointers
                        .iter()
                        .find(|p| p.0 == id)
                        .map_or(pointers.position(id), |p| p.1)
                };
                let delta = pointers.position(id) - previous;
                r.value = Vec2::new(delta.x, -delta.y);
                state.value = r.value;
            }
            self.zone_states.push((r, state));
        }
        // An aimed button's finger over a cancel target: the button shows
        // it, its aim reads nothing, and every cancel target shows while
        // any aimed button is held.
        let aiming = self.zones.iter().zip(&self.zone_states).any(|(z, (_, s))| {
            z.kind == ZoneKind::Button
                && !z.aim.is_empty()
                && (s.pointer.is_some() || z.input.is_some())
        });
        for k in 0..self.zones.len() {
            let z = &self.zones[k];
            let Some(id) = self.zone_states[k].1.pointer else {
                continue;
            };
            if z.kind != ZoneKind::Button || z.aim.is_empty() {
                continue;
            }
            let at = pointers.position(id);
            let over = self
                .zones
                .iter()
                .rposition(|c| c.kind == ZoneKind::Cancel && c.contains(at));
            if let Some(c) = over {
                self.zone_states[c].1.cancel = true;
                let s = &mut self.zone_states[k].1;
                s.cancel = true;
                s.aim = Vec2::ZERO;
            }
        }
        for (z, (_, s)) in self.zones.iter().zip(&mut self.zone_states) {
            s.aiming = aiming && z.kind == ZoneKind::Cancel;
        }
        self.look_pointers.clear();
        if self.zones.iter().any(|z| z.kind == ZoneKind::Look) {
            self.look_pointers.extend(
                (0..MAX_POINTERS as u32)
                    .filter(|&id| pointers.down(id))
                    .map(|id| (id, pointers.position(id))),
            );
        }
        let zones = &self.zones;
        let zone_states = &self.zone_states;
        let senses = &self.senses;
        for a in &mut self.actions {
            let sense = senses.get(&a.desc.name);
            let rank = if contexts.is_empty() {
                Some(usize::MAX)
            } else {
                contexts
                    .iter()
                    .position(|c| *c == a.desc.context)
                    .or((a.desc.context == UI_CONTEXT).then_some(contexts.len()))
            };
            let muted = |c: Control| {
                rank.is_some_and(|r| claims.iter().any(|(cc, ci)| *ci < r && overlaps(*cc, c)))
                    || taken
                        .iter()
                        .any(|(t, map)| *map != a.desc.context && overlaps(*t, c))
            };
            // The binding that reads most this tick.
            let mut best = Reading::default();
            let mut best_len = 0.0f32;
            let mut any_pressed = false;
            let mut cancelling = false;
            if rank.is_some() && !capturing {
                for (z, (r, st)) in zones.iter().zip(zone_states) {
                    // An aimed button's drag feeds its aim action, a stick's way.
                    if z.aim == a.desc.name && (st.pointer.is_some() || z.input.is_some()) {
                        let len = st.aim.length();
                        if a.desc.kind == ActionKind::Axis2 && len > best_len {
                            best_len = len;
                            best = Reading {
                                value: st.aim,
                                device: r.device,
                                ..Reading::default()
                            };
                        }
                        continue;
                    }
                    if z.action != a.desc.name {
                        continue;
                    }
                    cancelling |= st.cancel;
                    let mut r = *r;
                    if a.desc.kind == ActionKind::Axis && z.kind == ZoneKind::Button {
                        r.value.x = r.value.length();
                    }
                    if let (Some(s), Some(d)) = (sense, r.device)
                        && a.desc.kind != ActionKind::Button
                        && z.kind == ZoneKind::Look
                    {
                        r.value = s[sense_class(d)].apply(r.value, true);
                    }
                    any_pressed |= r.pressed;
                    let len = match a.desc.kind {
                        ActionKind::Axis2 => r.value.length(),
                        ActionKind::Button => r.value.length(),
                        ActionKind::Axis => r.value.x.abs(),
                    };
                    if len > best_len {
                        best_len = len;
                        best = r;
                    }
                }
                for b in a.bindings() {
                    if b.is_empty() {
                        continue;
                    }
                    let mut r = b.read(a.desc.kind, &reader, &muted);
                    if let (Some(s), Some(d)) = (sense, r.device)
                        && a.desc.kind != ActionKind::Button
                    {
                        r.value = s[sense_class(d)].apply(r.value, b.is_analog());
                    }
                    any_pressed |= r.pressed;
                    let len = match a.desc.kind {
                        ActionKind::Axis2 => r.value.length(),
                        _ => r.value.x.abs(),
                    };
                    if len > best_len
                        || best.device.is_none() && r.device.is_some() && len >= best_len
                    {
                        best_len = len;
                        best = r;
                    }
                }
            }
            // The earliest press of one of its controls this tick, in ticks.
            let press_at = a
                .bindings()
                .iter()
                .flat_map(|b| b.controls())
                .filter_map(|(_, c)| presses.iter().find(|p| p.0 == c).map(|p| p.1))
                .fold(None, |m: Option<f32>, t| Some(m.map_or(t, |m| m.min(t))))
                .unwrap_or(0.0);
            let rt = &mut a.rt;
            if rt.suppressed {
                if best_len == 0.0 && !any_pressed {
                    rt.suppressed = false;
                }
                best = Reading::default();
                best_len = 0.0;
                any_pressed = false;
            }
            let (value, vector) = match a.desc.kind {
                ActionKind::Button => (best_len, Vec2::new(best_len, 0.0)),
                ActionKind::Axis => {
                    let v = deadzone(best.value.x, a.desc.deadzone);
                    (v, Vec2::new(v, 0.0))
                }
                ActionKind::Axis2 => {
                    let v = if a.desc.deadzone > 0.0 {
                        deadzone2(best.value, a.desc.deadzone)
                    } else {
                        best.value
                    };
                    (v.length(), v)
                }
            };
            let magnitude = value.abs();
            let threshold = a.desc.threshold;
            let on = if rt.raw_down {
                magnitude >= threshold * 0.75 && magnitude > 0.0
            } else {
                magnitude >= threshold
            };
            // A press and a release between two ticks: both edges.
            let tap = any_pressed && !on;
            let pressed = (!rt.raw_down && on) || tap;
            let released = (rt.raw_down && !on) || tap;
            rt.raw_down = on;
            let cancelled = released && rt.cancelling;
            rt.cancelling = cancelling;
            let mut s = ActionState {
                value,
                vector,
                device: best.device.unwrap_or(rt.state.device),
                cancelled,
                ..ActionState::default()
            };
            if a.toggle.unwrap_or(a.desc.toggle) {
                if pressed {
                    rt.toggled = !rt.toggled;
                    s.pressed = rt.toggled;
                    s.released = !rt.toggled;
                }
                s.down = rt.toggled;
                s.value = f32::from(u8::from(rt.toggled));
                s.vector = Vec2::new(s.value, 0.0);
            } else {
                s.down = on;
                s.pressed = pressed;
                s.released = released;
            }
            if s.pressed {
                rt.since = tick;
                rt.unconsumed = Some(tick);
                s.pressed_at = press_at * dt;
            }
            s.buffered = rt
                .unconsumed
                .is_some_and(|t| tick <= t + u64::from(a.desc.buffer_ticks));
            if a.desc.hold_ms > 0.0 && s.down && dt > 0.0 {
                let need = ((a.desc.hold_ms / 1000.0) / dt).ceil() as u64;
                s.held = tick.saturating_sub(rt.since) >= need;
            }
            rt.state = s;
            // Outside the live action maps: a control still held when its
            // map comes back (the Escape that closed a panel) is no press.
            if rank.is_none() {
                rt.suppressed = true;
            }
        }
        if capturing && self.capture.is_none() {
            // The capture ended: what the player pressed for it moves no
            // action until it is let go.
            for a in &mut self.actions {
                a.rt.suppressed = true;
            }
        }
    }

    /// Each control the live contexts bind, with the rank of the first
    /// context that binds it (empty when every context is live).
    pub(super) fn live_claims(&self) -> Vec<(Control, usize)> {
        let mut out: Vec<(Control, usize)> = Vec::new();
        for (rank, ctx) in self.contexts.iter().enumerate() {
            for a in self.actions.iter().filter(|a| a.desc.context == *ctx) {
                for b in a.bindings() {
                    for (_, c) in b.controls() {
                        if !out.iter().any(|(x, _)| *x == c) {
                            out.push((c, rank));
                        }
                    }
                }
            }
        }
        out
    }

    fn track_device(&mut self, r: &Reader) {
        for pad in 0..MAX_GAMEPADS as u32 {
            if !r.pads.is_connected(pad) {
                continue;
            }
            let moved = GamepadAxis::ALL
                .iter()
                .any(|a| r.pads.axis(*a, pad).abs() > 0.5);
            if r.pads.masks(pad).1 != 0 || moved {
                self.device = r.pads.device(pad).unwrap_or(Device::Xbox);
                return;
            }
        }
        let p = r.pointers;
        let touch_mask = if r.surface.coarse { !0 } else { !1 };
        if p.pressed & touch_mask != 0 {
            self.device = Device::Touch;
            return;
        }
        let keys = (0..4).any(|w| r.input.word(KeySet::Pressed, w) != 0);
        let mouse = !r.surface.coarse
            && (r.input.buttons_pressed != 0
                || r.input.wheel != Vec2::ZERO
                || p.movement != Vec2::ZERO);
        if keys || mouse {
            self.device = Device::KeyboardMouse;
        }
    }
}

/// Decomposes a bound control into the held atoms tracked for cross-map
/// ownership (`taken`): per-tick deltas and touches yield nothing; full stick
/// axes split into their signed halves; `Axis2::Dpad` splits into its four
/// buttons; triggers and 2D sticks stay whole to preserve their deadzones.
fn held_atoms(c: Control) -> [Option<Control>; 4] {
    match c {
        Control::Key(_) | Control::Mouse(_) | Control::PadButton(_) => [Some(c), None, None, None],
        Control::Axis(Axis::Pad(a), Half::Full) if !a.is_trigger() => [
            Some(Control::Axis(Axis::Pad(a), Half::Positive)),
            Some(Control::Axis(Axis::Pad(a), Half::Negative)),
            None,
            None,
        ],
        Control::Axis(Axis::Pad(_), _) => [Some(c), None, None, None],
        Control::Axis2(Axis2::Dpad) => [
            Some(Control::PadButton(12)),
            Some(Control::PadButton(13)),
            Some(Control::PadButton(14)),
            Some(Control::PadButton(15)),
        ],
        Control::Axis2(Axis2::PadLeft | Axis2::PadRight) => [Some(c), None, None, None],
        Control::Touch | Control::Axis(..) | Control::Axis2(Axis2::Mouse) => [None; 4],
    }
}
