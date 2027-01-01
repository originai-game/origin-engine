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
                (false, Some(d)) => active(&ReadOptions {
                    deadzone: d,
                    ..ReadOptions::default()
                }),
                (true, Some(d)) => {
                    active(&ReadOptions::default())
                        || active(&ReadOptions {
                            deadzone: d,
                            ..ReadOptions::default()
                        })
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
        let virtual_actions = &self.virtual_actions;
        let senses = &self.senses;
        let player_devices = self.player_devices;
        // Player 0 is always sampled; players 1..8 are sampled whenever their device is
        // connected/custom-assigned, has virtual actions, or carries live state.
        let mut active_players = [false; MAX_ACTION_PLAYERS];
        active_players[0] = true;
        for p in 1..MAX_ACTION_PLAYERS {
            let mask = player_devices[p];
            let device_active = match mask {
                DeviceMask::Any | DeviceMask::KeyboardMouse | DeviceMask::KeyboardAndPad(_) => true,
                DeviceMask::Pad(pad) => pads.is_connected(pad as u32),
                DeviceMask::Touch(_) => true,
            };
            let has_va = virtual_actions.iter().any(|va| va.player as usize == p);
            let has_rt = self.actions.iter().any(|a| {
                let rt = &a.rts[p];
                rt.raw_down
                    || rt.state.down
                    || rt.state.pressed
                    || rt.state.released
                    || rt.toggled
                    || rt.unconsumed.is_some()
                    || rt.last_tap_tick.is_some()
            });
            active_players[p] = device_active || has_va || has_rt;
        }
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
            // The earliest press of one of its controls this tick, in ticks.
            let press_at = a
                .bindings()
                .iter()
                .flat_map(|b| b.controls())
                .filter_map(|(_, c)| presses.iter().find(|p| p.0 == c).map(|p| p.1))
                .fold(None, |m: Option<f32>, t| Some(m.map_or(t, |m| m.min(t))))
                .unwrap_or(0.0);
            let kind = a.desc.kind;
            let deadzone_val = a.desc.deadzone;
            let threshold = a.desc.threshold;
            let hold_ms = a.desc.hold_ms;
            let buffer_ticks = a.desc.buffer_ticks;
            let toggles = a.toggle.unwrap_or(a.desc.toggle);
            let trigger = a.trigger;
            let action_hash = a.hash;
            let bindings: Vec<Binding> = a.bindings().to_vec();

            for (player_idx, &is_active) in active_players.iter().enumerate() {
                if !is_active {
                    continue;
                }
                let device_mask = player_devices[player_idx];
                // The binding that reads most this tick for this player.
                let mut best = Reading::default();
                let mut best_len = 0.0f32;
                let mut any_pressed = false;
                let mut cancelling = false;
                if rank.is_some() && !capturing {
                    for va in virtual_actions {
                        if va.action_hash != action_hash || va.player as usize != player_idx {
                            continue;
                        }
                        cancelling |= va.cancelled();
                        if !va.held() && !va.just_pressed() && va.value() == Vec2::ZERO {
                            continue;
                        }
                        let mut r = Reading {
                            value: va.value(),
                            pressed: va.just_pressed(),
                            released: false,
                            device: Some(va.device()),
                        };
                        if kind == ActionKind::Axis
                            && va.kind == NormalizedVirtualAction::KIND_BUTTON
                        {
                            r.value.x = r.value.length();
                        }
                        if let (Some(s), Some(d)) = (sense, r.device)
                            && kind != ActionKind::Button
                            && va.kind == NormalizedVirtualAction::KIND_LOOK
                        {
                            r.value = s[sense_class(d)].apply(r.value, true);
                        }
                        any_pressed |= r.pressed;
                        let len = match kind {
                            ActionKind::Axis2 => r.value.length(),
                            ActionKind::Button => r.value.length(),
                            ActionKind::Axis => r.value.x.abs(),
                        };
                        if len > best_len {
                            best_len = len;
                            best = r;
                        }
                    }
                    for b in &bindings {
                        if b.is_empty() {
                            continue;
                        }
                        let mut r = b.read(kind, &reader, device_mask, &muted);
                        if let (Some(s), Some(d)) = (sense, r.device)
                            && kind != ActionKind::Button
                        {
                            r.value = s[sense_class(d)].apply(r.value, b.is_analog());
                        }
                        any_pressed |= r.pressed;
                        let len = match kind {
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
                let rt = &mut a.rts[player_idx];
                if rt.suppressed {
                    if best_len == 0.0 && !any_pressed {
                        rt.suppressed = false;
                    }
                    best = Reading::default();
                    best_len = 0.0;
                    any_pressed = false;
                }
                let (value, vector) = match kind {
                    ActionKind::Button => (best_len, Vec2::new(best_len, 0.0)),
                    ActionKind::Axis => {
                        let v = deadzone(best.value.x, deadzone_val);
                        (v, Vec2::new(v, 0.0))
                    }
                    ActionKind::Axis2 => {
                        let v = if deadzone_val > 0.0 {
                            deadzone2(best.value, deadzone_val)
                        } else {
                            best.value
                        };
                        (v.length(), v)
                    }
                };
                let magnitude = value.abs();
                let was_raw = rt.raw_down;
                let on = if was_raw {
                    magnitude >= threshold * 0.75 && magnitude > 0.0
                } else {
                    magnitude >= threshold
                };
                // A press and a release between two ticks: both edges.
                let tap = any_pressed && !on;
                let raw_pressed = (!was_raw && on) || tap;
                let raw_released = (was_raw && !on) || tap;
                rt.raw_down = on;
                let cancelled = raw_released && rt.cancelling;
                rt.cancelling = cancelling;
                let mut s = ActionState {
                    value,
                    vector,
                    device: best.device.unwrap_or(rt.state.device),
                    cancelled,
                    ..ActionState::default()
                };
                // Apply TriggerMode for button actions (Instant, Hold, Tap, DoubleTap).
                if kind == ActionKind::Button && !toggles && trigger != TriggerMode::Instant {
                    match trigger {
                        TriggerMode::Instant => unreachable!(),
                        TriggerMode::Hold { min_ticks } => {
                            if on {
                                if !was_raw {
                                    rt.hold_ticks = 1;
                                    rt.hold_fired = false;
                                } else {
                                    rt.hold_ticks = rt.hold_ticks.saturating_add(1);
                                }
                                let min = min_ticks.max(1);
                                if rt.hold_ticks >= min {
                                    s.down = true;
                                    s.held = true;
                                    if !rt.hold_fired {
                                        s.pressed = true;
                                        rt.hold_fired = true;
                                    }
                                }
                            } else {
                                if rt.hold_fired {
                                    s.released = true;
                                }
                                rt.hold_ticks = 0;
                                rt.hold_fired = false;
                            }
                        }
                        TriggerMode::Tap { max_ticks } => {
                            if on {
                                if !was_raw {
                                    rt.hold_ticks = 1;
                                } else {
                                    rt.hold_ticks = rt.hold_ticks.saturating_add(1);
                                }
                            } else {
                                let held_for = if tap { 1 } else { rt.hold_ticks };
                                if raw_released && held_for > 0 && held_for <= max_ticks.max(1) {
                                    s.pressed = true;
                                    s.released = true;
                                    s.value = 1.0;
                                    s.vector = Vec2::new(1.0, 0.0);
                                }
                                rt.hold_ticks = 0;
                            }
                        }
                        TriggerMode::DoubleTap { window_ticks } => {
                            if raw_pressed {
                                if let Some(prev) = rt.last_tap_tick
                                    && tick.saturating_sub(prev) <= u64::from(window_ticks)
                                {
                                    s.pressed = true;
                                    s.down = on;
                                    rt.last_tap_tick = None;
                                    rt.hold_fired = true;
                                } else {
                                    rt.last_tap_tick = Some(tick);
                                    rt.hold_fired = false;
                                }
                            } else if on && rt.hold_fired {
                                s.down = true;
                            } else if raw_released && rt.hold_fired {
                                s.released = true;
                                rt.hold_fired = false;
                            }
                        }
                    }
                } else if toggles {
                    if raw_pressed {
                        rt.toggled = !rt.toggled;
                        s.pressed = rt.toggled;
                        s.released = !rt.toggled;
                    }
                    s.down = rt.toggled;
                    s.value = f32::from(u8::from(rt.toggled));
                    s.vector = Vec2::new(s.value, 0.0);
                } else {
                    s.down = on;
                    s.pressed = raw_pressed;
                    s.released = raw_released;
                    if on {
                        rt.hold_ticks = if !was_raw {
                            1
                        } else {
                            rt.hold_ticks.saturating_add(1)
                        };
                    } else {
                        rt.hold_ticks = 0;
                    }
                }
                if s.pressed {
                    rt.since = tick;
                    rt.unconsumed = Some(tick);
                    s.pressed_subtick = quantize_subtick(press_at);
                    s.pressed_at = dequantize_subtick(s.pressed_subtick) * dt;
                }
                s.buffered = rt
                    .unconsumed
                    .is_some_and(|t| tick <= t + u64::from(buffer_ticks));
                if hold_ms > 0.0 && s.down && dt > 0.0 {
                    let need = ((hold_ms / 1000.0) / dt).ceil() as u64;
                    s.held = tick.saturating_sub(rt.since) >= need;
                }
                rt.state = s;
                // Outside the live action maps: a control still held when its
                // map comes back (the Escape that closed a panel) is no press.
                if rank.is_none() {
                    rt.suppressed = true;
                }
            }
        }
        if capturing && self.capture.is_none() {
            // The capture ended: what the player pressed for it moves no
            // action until it is let go.
            for a in &mut self.actions {
                for rt in &mut a.rts {
                    rt.suppressed = true;
                }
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
        let used = self.ui_device.take();
        if let Some(device) = used.or_else(|| device_used(r.input, r.pointers, r.surface)) {
            self.device = device;
        }
    }
}

/// What the player used this tick, of a touch screen and a keyboard with its
/// mouse.
pub fn device_used(input: &Input, pointers: &Pointers, surface: InputSurface) -> Option<Device> {
    let touch_mask = if surface.is_coarse() { !0 } else { !1 };
    if pointers.pressed & touch_mask != 0 {
        return Some(Device::Touch);
    }
    let keys = (0..4).any(|w| input.word(KeySet::Pressed, w) != 0);
    let mouse = !surface.is_coarse()
        && (input.buttons_pressed != 0
            || input.wheel != Vec2::ZERO
            || pointers.movement != Vec2::ZERO);
    (keys || mouse).then_some(Device::KeyboardMouse)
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
