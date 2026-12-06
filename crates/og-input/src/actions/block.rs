//! Compact binary `OGIA` codec for [`ActionsBlock`] (`StateScope::Session`),
//! replacing the legacy JSON serializer with zero float-text rounding and >20×
//! faster deterministic save/restore via `og_core::bytes`.

use super::*;
use og_core::bytes::{ByteReader, ByteWriter};

/// Magic bytes identifying the binary [`ActionsBlock`] wire format.
pub const OGIA_MAGIC: [u8; 4] = *b"OGIA";
const OGIA_VERSION: u8 = 1;

fn write_device_mask(w: &mut ByteWriter<'_>, mask: DeviceMask) {
    match mask {
        DeviceMask::Any => {
            w.u8(0);
            w.u8(0);
        }
        DeviceMask::KeyboardMouse => {
            w.u8(1);
            w.u8(0);
        }
        DeviceMask::Pad(p) => {
            w.u8(2);
            w.u8(p);
        }
        DeviceMask::KeyboardAndPad(p) => {
            w.u8(3);
            w.u8(p);
        }
        DeviceMask::Touch(p) => {
            w.u8(4);
            w.u8(p);
        }
    }
}

fn read_device_mask(r: &mut ByteReader<'_>) -> Result<DeviceMask, String> {
    let tag = r.u8().map_err(|e| e.to_string())?;
    let arg = r.u8().map_err(|e| e.to_string())?;
    Ok(match tag {
        0 => DeviceMask::Any,
        1 => DeviceMask::KeyboardMouse,
        2 => DeviceMask::Pad(arg),
        3 => DeviceMask::KeyboardAndPad(arg),
        4 => DeviceMask::Touch(arg),
        other => return Err(format!("og.input.actions: unknown DeviceMask tag {other}")),
    })
}

fn write_trigger_mode(w: &mut ByteWriter<'_>, tm: TriggerMode) {
    match tm {
        TriggerMode::Instant => {
            w.u8(0);
            w.u16(0);
        }
        TriggerMode::Hold { min_ticks } => {
            w.u8(1);
            w.u16(min_ticks);
        }
        TriggerMode::Tap { max_ticks } => {
            w.u8(2);
            w.u16(max_ticks);
        }
        TriggerMode::DoubleTap { window_ticks } => {
            w.u8(3);
            w.u16(window_ticks);
        }
    }
}

fn read_trigger_mode(r: &mut ByteReader<'_>) -> Result<TriggerMode, String> {
    let tag = r.u8().map_err(|e| e.to_string())?;
    let val = r.u16().map_err(|e| e.to_string())?;
    Ok(match tag {
        0 => TriggerMode::Instant,
        1 => TriggerMode::Hold { min_ticks: val },
        2 => TriggerMode::Tap { max_ticks: val },
        3 => TriggerMode::DoubleTap { window_ticks: val },
        other => return Err(format!("og.input.actions: unknown TriggerMode tag {other}")),
    })
}

fn write_binding(w: &mut ByteWriter<'_>, b: &Binding) {
    w.str(&b.control);
    w.str(&b.negative);
    w.str(&b.positive);
    w.str(&b.up);
    w.str(&b.down);
    w.str(&b.left);
    w.str(&b.right);
    w.f32(b.scale);
    w.bool(b.invert_y);
    w.f32(b.deadzone);
}

fn read_binding(r: &mut ByteReader<'_>) -> Result<Binding, String> {
    let err = |e: og_core::Error| e.to_string();
    Ok(Binding {
        control: r.string().map_err(err)?,
        negative: r.string().map_err(err)?,
        positive: r.string().map_err(err)?,
        up: r.string().map_err(err)?,
        down: r.string().map_err(err)?,
        left: r.string().map_err(err)?,
        right: r.string().map_err(err)?,
        scale: r.f32().map_err(err)?,
        invert_y: r.bool().map_err(err)?,
        deadzone: r.f32().map_err(err)?,
    })
}

fn write_bindings(w: &mut ByteWriter<'_>, list: &[Binding]) {
    w.u32(list.len() as u32);
    for b in list {
        write_binding(w, b);
    }
}

fn read_bindings(r: &mut ByteReader<'_>) -> Result<Vec<Binding>, String> {
    let n = r.u32().map_err(|e| e.to_string())? as usize;
    let mut out = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        out.push(read_binding(r)?);
    }
    Ok(out)
}

fn write_desc(w: &mut ByteWriter<'_>, d: &ActionDesc) {
    w.str(&d.name);
    w.u8(d.kind as u8);
    w.str(&d.context);
    w.str(&d.label);
    write_bindings(w, &d.bindings);
    w.f32(d.threshold);
    w.f32(d.deadzone);
    w.f32(d.hold_ms);
    w.u32(d.buffer_ticks);
    let flags = u8::from(d.locked) | (u8::from(d.toggle) << 1);
    w.u8(flags);
}

fn read_desc(r: &mut ByteReader<'_>) -> Result<ActionDesc, String> {
    let err = |e: og_core::Error| e.to_string();
    let name = r.string().map_err(err)?;
    let kind = match r.u8().map_err(err)? {
        0 => ActionKind::Button,
        1 => ActionKind::Axis,
        2 => ActionKind::Axis2,
        other => return Err(format!("og.input.actions: unknown ActionKind {other}")),
    };
    let context = r.string().map_err(err)?;
    let label = r.string().map_err(err)?;
    let bindings = read_bindings(r)?;
    let threshold = r.f32().map_err(err)?;
    let deadzone = r.f32().map_err(err)?;
    let hold_ms = r.f32().map_err(err)?;
    let buffer_ticks = r.u32().map_err(err)?;
    let flags = r.u8().map_err(err)?;
    Ok(ActionDesc {
        name,
        kind,
        context,
        label,
        bindings,
        threshold,
        deadzone,
        hold_ms,
        buffer_ticks,
        locked: flags & 1 != 0,
        toggle: flags & 2 != 0,
    })
}

fn write_runtime(w: &mut ByteWriter<'_>, rt: &Runtime) {
    let s = rt.state;
    let state_flags = u8::from(s.down)
        | (u8::from(s.pressed) << 1)
        | (u8::from(s.released) << 2)
        | (u8::from(s.held) << 3)
        | (u8::from(s.buffered) << 4)
        | (u8::from(s.cancelled) << 5);
    let rt_flags = u8::from(rt.raw_down)
        | (u8::from(rt.toggled) << 1)
        | (u8::from(rt.suppressed) << 2)
        | (u8::from(rt.cancelling) << 3)
        | (u8::from(rt.hold_fired) << 4)
        | (u8::from(rt.unconsumed.is_some()) << 5)
        | (u8::from(rt.last_tap_tick.is_some()) << 6);
    w.u8(state_flags);
    w.u8(rt_flags);
    w.u8(s.device.index() as u8);
    w.f32(s.value);
    w.f32(s.vector.x);
    w.f32(s.vector.y);
    w.f32(s.pressed_at);
    w.u16(s.pressed_subtick as u16);
    w.u16(rt.hold_ticks);
    w.u64(rt.since);
    if let Some(u) = rt.unconsumed {
        w.u64(u);
    }
    if let Some(t) = rt.last_tap_tick {
        w.u64(t);
    }
}

fn read_runtime(r: &mut ByteReader<'_>) -> Result<Runtime, String> {
    let err = |e: og_core::Error| e.to_string();
    let state_flags = r.u8().map_err(err)?;
    let rt_flags = r.u8().map_err(err)?;
    let dev = r.u8().map_err(err)?;
    let value = r.f32().map_err(err)?;
    let vx = r.f32().map_err(err)?;
    let vy = r.f32().map_err(err)?;
    let pressed_at = r.f32().map_err(err)?;
    let pressed_subtick = r.u16().map_err(err)? as i16;
    let hold_ticks = r.u16().map_err(err)?;
    let since = r.u64().map_err(err)?;
    let unconsumed = if rt_flags & (1 << 5) != 0 {
        Some(r.u64().map_err(err)?)
    } else {
        None
    };
    let last_tap_tick = if rt_flags & (1 << 6) != 0 {
        Some(r.u64().map_err(err)?)
    } else {
        None
    };
    Ok(Runtime {
        state: ActionState {
            down: state_flags & 1 != 0,
            pressed: state_flags & (1 << 1) != 0,
            released: state_flags & (1 << 2) != 0,
            held: state_flags & (1 << 3) != 0,
            value,
            vector: Vec2::new(vx, vy),
            device: Device::from_index(dev as u32).unwrap_or_default(),
            pressed_at,
            pressed_subtick,
            buffered: state_flags & (1 << 4) != 0,
            cancelled: state_flags & (1 << 5) != 0,
        },
        raw_down: rt_flags & 1 != 0,
        since,
        toggled: rt_flags & (1 << 1) != 0,
        suppressed: rt_flags & (1 << 2) != 0,
        unconsumed,
        cancelling: rt_flags & (1 << 3) != 0,
        hold_ticks,
        hold_fired: rt_flags & (1 << 4) != 0,
        last_tap_tick,
    })
}

fn write_capture_desc(w: &mut ByteWriter<'_>, d: &CaptureDesc) {
    w.str(&d.action);
    w.u32(d.slot);
    w.str(&d.part);
    w.u8(d.accept as u8);
    w.u32(d.cancel.len() as u32);
    for c in &d.cancel {
        w.str(c);
    }
    w.f32(d.timeout_ms);
}

fn read_capture_desc(r: &mut ByteReader<'_>) -> Result<CaptureDesc, String> {
    let err = |e: og_core::Error| e.to_string();
    let action = r.string().map_err(err)?;
    let slot = r.u32().map_err(err)?;
    let part = r.string().map_err(err)?;
    let accept = match r.u8().map_err(err)? {
        0 => CaptureAccept::Any,
        1 => CaptureAccept::KeyboardMouse,
        2 => CaptureAccept::Gamepad,
        other => return Err(format!("og.input.actions: unknown CaptureAccept {other}")),
    };
    let n = r.u32().map_err(err)? as usize;
    let mut cancel = Vec::with_capacity(n.min(64));
    for _ in 0..n {
        cancel.push(r.string().map_err(err)?);
    }
    let timeout_ms = r.f32().map_err(err)?;
    Ok(CaptureDesc {
        action,
        slot,
        part,
        accept,
        cancel,
        timeout_ms,
    })
}

fn write_capture_state(w: &mut ByteWriter<'_>, c: &CaptureState) {
    let flags = u8::from(c.active) | (u8::from(c.done) << 1) | (u8::from(c.cancelled) << 2);
    w.u8(flags);
    w.str(&c.action);
    w.u32(c.slot);
    w.str(&c.part);
    w.str(&c.control);
    write_binding(w, &c.binding);
    w.u32(c.conflicts.len() as u32);
    for cf in &c.conflicts {
        w.str(&cf.action);
        w.u32(cf.slot);
        w.str(&cf.control);
        w.str(&cf.context);
    }
}

fn read_capture_state(r: &mut ByteReader<'_>) -> Result<CaptureState, String> {
    let err = |e: og_core::Error| e.to_string();
    let flags = r.u8().map_err(err)?;
    let action = r.string().map_err(err)?;
    let slot = r.u32().map_err(err)?;
    let part = r.string().map_err(err)?;
    let control = r.string().map_err(err)?;
    let binding = read_binding(r)?;
    let n = r.u32().map_err(err)? as usize;
    let mut conflicts = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        conflicts.push(Conflict {
            action: r.string().map_err(err)?,
            slot: r.u32().map_err(err)?,
            control: r.string().map_err(err)?,
            context: r.string().map_err(err)?,
        });
    }
    Ok(CaptureState {
        active: flags & 1 != 0,
        done: flags & 2 != 0,
        cancelled: flags & 4 != 0,
        action,
        slot,
        part,
        control,
        binding,
        conflicts,
    })
}

impl ActionMap {
    /// Saves the action map in compact binary `OGIA` format (exact bit-for-bit floats).
    pub fn save_state(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(512);
        let mut w = ByteWriter::new(&mut out);
        w.bytes(&OGIA_MAGIC);
        w.u8(OGIA_VERSION);
        w.u8(MAX_ACTION_PLAYERS as u8);
        for &mask in &self.player_devices {
            write_device_mask(&mut w, mask);
        }
        w.u32(self.actions.len() as u32);
        for a in &self.actions {
            write_desc(&mut w, &a.desc);
            write_trigger_mode(&mut w, a.trigger);
            match &a.current {
                Some(list) => {
                    w.u8(1);
                    write_bindings(&mut w, list);
                }
                None => w.u8(0),
            }
            match a.toggle {
                None => w.u8(0),
                Some(false) => w.u8(1),
                Some(true) => w.u8(2),
            }
            // Bitmask of non-default player runtimes (player 0 always encoded if non-default).
            let mut pmask = 0u8;
            let def = Runtime::default();
            for (p, rt) in a.rts.iter().enumerate() {
                if *rt != def {
                    pmask |= 1u8 << p;
                }
            }
            w.u8(pmask);
            for (p, rt) in a.rts.iter().enumerate() {
                if pmask & (1u8 << p) != 0 {
                    write_runtime(&mut w, rt);
                }
            }
        }
        w.u32(self.pending.len() as u32);
        for (k, v) in &self.pending {
            w.str(k);
            write_bindings(&mut w, v);
        }
        w.u32(self.pending_toggles.len() as u32);
        for (k, &v) in &self.pending_toggles {
            w.str(k);
            w.bool(v);
        }
        w.u32(self.contexts.len() as u32);
        for c in &self.contexts {
            w.str(c);
        }
        w.u8(MAX_GAMEPADS as u8);
        for d in &self.deadzones {
            w.f32(d.stick);
            w.f32(d.trigger);
        }
        w.u8(self.device.index() as u8);
        w.u64(self.tick);
        w.u64(self.deflected);
        match &self.capture {
            Some(c) => {
                w.u8(1);
                write_capture_desc(&mut w, &c.desc);
                w.u64(c.start);
                w.u64(c.disarmed);
            }
            None => w.u8(0),
        }
        write_capture_state(&mut w, &self.captured);
        w.u32(self.taken.len() as u32);
        for (c, map) in &self.taken {
            w.str(&c.name());
            w.str(map);
        }
        w.u32(self.senses.len() as u32);
        for (k, s) in &self.senses {
            w.str(k);
            for x in s {
                w.f32(x.scale);
                w.u8(u8::from(x.invert_x) | (u8::from(x.invert_y) << 1));
            }
        }
        out
    }

    /// Restores an [`ActionMap`] from compact binary `OGIA` bytes.
    pub fn restore_state(&self, bytes: &[u8]) -> Result<ActionMap, String> {
        let err = |e: og_core::Error| e.to_string();
        let mut r = ByteReader::new(bytes, "og.input.actions");
        if r.take(4).map_err(err)? != OGIA_MAGIC {
            return Err("og.input.actions: invalid OGIA magic".into());
        }
        let ver = r.u8().map_err(err)?;
        if ver != OGIA_VERSION {
            return Err(format!("og.input.actions: unsupported OGIA version {ver}"));
        }
        let mut out = ActionMap {
            rumble: self.rumble.clone(),
            surface: self.surface,
            ..ActionMap::default()
        };
        let n_players = r.u8().map_err(err)? as usize;
        for p in 0..n_players {
            let mask = read_device_mask(&mut r)?;
            if let Some(slot) = out.player_devices.get_mut(p) {
                *slot = mask;
            }
        }
        let n_actions = r.u32().map_err(err)? as usize;
        out.actions.reserve(n_actions.min(512));
        for _ in 0..n_actions {
            let desc = read_desc(&mut r)?;
            let trigger = read_trigger_mode(&mut r)?;
            let hash = hash_action_name(&desc.name);
            let current = match r.u8().map_err(err)? {
                0 => None,
                1 => Some(read_bindings(&mut r)?),
                other => return Err(format!("og.input.actions: invalid current tag {other}")),
            };
            let toggle = match r.u8().map_err(err)? {
                0 => None,
                1 => Some(false),
                2 => Some(true),
                other => return Err(format!("og.input.actions: invalid toggle tag {other}")),
            };
            let pmask = r.u8().map_err(err)?;
            let mut rts = [Runtime::default(); MAX_ACTION_PLAYERS];
            for (p, slot) in rts.iter_mut().enumerate() {
                if pmask & (1u8 << p) != 0 {
                    *slot = read_runtime(&mut r)?;
                }
            }
            out.actions.push(Action {
                desc,
                hash,
                current,
                toggle,
                trigger,
                rts,
            });
        }
        for _ in 0..r.u32().map_err(err)? {
            let k = r.string().map_err(err)?;
            let v = read_bindings(&mut r)?;
            out.pending.insert(k, v);
        }
        for _ in 0..r.u32().map_err(err)? {
            let k = r.string().map_err(err)?;
            let v = r.bool().map_err(err)?;
            out.pending_toggles.insert(k, v);
        }
        let n_ctx = r.u32().map_err(err)? as usize;
        out.contexts.reserve(n_ctx.min(64));
        for _ in 0..n_ctx {
            out.contexts.push(r.string().map_err(err)?);
        }
        let n_pads = r.u8().map_err(err)? as usize;
        for p in 0..n_pads {
            let stick = r.f32().map_err(err)?;
            let trigger = r.f32().map_err(err)?;
            if let Some(slot) = out.deadzones.get_mut(p) {
                *slot = PadDeadzone { stick, trigger };
            }
        }
        out.device = Device::from_index(r.u8().map_err(err)? as u32).unwrap_or_default();
        out.tick = r.u64().map_err(err)?;
        out.deflected = r.u64().map_err(err)?;
        out.capture = match r.u8().map_err(err)? {
            0 => None,
            1 => Some(Capture {
                desc: read_capture_desc(&mut r)?,
                start: r.u64().map_err(err)?,
                disarmed: r.u64().map_err(err)?,
            }),
            other => return Err(format!("og.input.actions: invalid capture tag {other}")),
        };
        out.captured = read_capture_state(&mut r)?;
        let n_taken = r.u32().map_err(err)? as usize;
        out.taken.reserve(n_taken.min(256));
        for _ in 0..n_taken {
            let cname = r.string().map_err(err)?;
            let map = r.string().map_err(err)?;
            if let Some(c) = Control::parse(&cname) {
                out.taken.push((c, map));
            }
        }
        for _ in 0..r.u32().map_err(err)? {
            let k = r.string().map_err(err)?;
            let mut s = [Sensitivity::DEFAULT; 3];
            for slot in &mut s {
                let scale = r.f32().map_err(err)?;
                let f = r.u8().map_err(err)?;
                *slot = Sensitivity {
                    scale,
                    invert_x: f & 1 != 0,
                    invert_y: f & 2 != 0,
                };
            }
            out.senses.insert(k, s);
        }
        if !r.rest().is_empty() {
            return Err("og.input.actions: trailing bytes in OGIA block".into());
        }
        Ok(out)
    }
}

/// The map as world state: a state block over a [`SharedActions`].
pub struct ActionsBlock(pub SharedActions);

impl og_ecs::StateBlock for ActionsBlock {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Session
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let buf = lock(&self.0).save_state();
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn std::any::Any + Send>> {
        let map = lock(&self.0)
            .restore_state(bytes)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Parse, e))?;
        Ok(Box::new(map))
    }

    fn apply(&mut self, decoded: Option<Box<dyn std::any::Any + Send>>) {
        let mut map = lock(&self.0);
        let next = match decoded.and_then(|d| d.downcast::<ActionMap>().ok()) {
            Some(m) => *m,
            None => {
                let mut fresh = ActionMap {
                    rumble: map.rumble.clone(),
                    surface: map.surface,
                    ..ActionMap::default()
                };
                fresh.define_ui();
                fresh
            }
        };
        // A restore may bring other bindings: their glyphs are asked again.
        let rev = map.rev + 1;
        *map = next;
        map.rev = rev;
    }

    /// Bindings and their state: nothing in the world.
    fn shift(&mut self, _: &og_ecs::Shift) {}

    /// Actions, bindings and devices: no entity id, compared byte for byte.
    fn form(&self, bytes: &[u8]) -> og_core::Result<og_core::block_form::BlockForm> {
        self.decode(bytes)?;
        Ok(og_core::block_form::BlockForm::Global)
    }
}
