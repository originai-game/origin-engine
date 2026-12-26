//! Command action execution.

use super::*;
#[cfg(not(feature = "publish"))]
use og_render_data::DebugView;

impl Probe {
    pub(super) fn action(&mut self, world: &mut World, step: &CommandStep) -> Result<(), String> {
        match step.action.as_str() {
            #[cfg(not(feature = "publish"))]
            "screenshot" | "listen" => capture_step(
                &mut self.host,
                &mut self.schedule,
                &mut self.out,
                &self.inject,
                world,
                step,
            ),
            "touch_move_to" | "move_to_text" | "touch_move" | "touch_start" | "touch_end"
            | "mouse_move" | "pointer_lock" | "scroll" | "touch" => {
                self.inject.pointer_step(&mut self.host, world, step)
            }
            "gamepad" | "intent" | "key_down" | "key_up" | "type" | "compose" | "commit" => self
                .inject
                .key_step(&mut self.host, &mut self.schedule, world, step),
            "teleport" | "frame_entity" | "set" | "seed" => self.world_step(world, step),
            "ui" => self.ui_step(world, step),
            #[cfg(not(feature = "publish"))]
            "describe" | "dump_world" | "dump_ui" | "dump_entity" | "dump_drawn" | "get"
            | "help" => self.dump_step(world, step),
            #[cfg(not(feature = "publish"))]
            "revert_prefab" => self.prefab_step(world, step),
            #[cfg(not(feature = "publish"))]
            "expect" | "invariant" => self.check_step(world, step),
            // The pump runs a script's `wait`: only there are there later steps to hold.
            #[cfg(not(feature = "publish"))]
            "wait" => Err(
                "`wait` holds the later steps of a script; it runs as a script's step only".into(),
            ),
            "pause" | "resume" | "advance" | "quit" => self.clock_step(world, step),
            // A publish build runs the actions that change the world (input,
            // set, teleport, the clock, registered commands: what og.ai's
            // commands and a timeline's event keys reach); the ones that only
            // observe it for a tool are not built in.
            #[cfg(feature = "publish")]
            "screenshot" | "listen" | "describe" | "expect" | "invariant" | "wait"
            | "revert_prefab" | "dump_world" | "dump_ui" | "dump_entity" | "dump_drawn" | "get"
            | "help" => Err(format!(
                "`{}` is not built into a publish build",
                step.action
            )),
            _ => self.commands.registered_step(&mut self.out, world, step),
        }
    }

    /// The actions that write the world: `teleport`, `frame_entity`, `set`, `seed`.
    fn world_step(&mut self, world: &mut World, step: &CommandStep) -> Result<(), String> {
        let args = &step.args;
        let joined = args.join(":");
        match step.action.as_str() {
            "teleport" => {
                let id = step.arg(0, "teleport:<entity>:x,y,z")?;
                let e = self.entity_of(world, id)?;
                let mut xyz = numbers(step.arg(1, "teleport:<entity>:x,y,z")?)?;
                let tid = engine_type(world, "Transform")?;
                let current = world.get_bytes(e, tid).map_err(|e| e.reason().to_owned())?;
                let schema = world
                    .schema(tid)
                    .map_err(|e| e.reason().to_owned())?
                    .clone();
                let fi = schema
                    .field_index("position")
                    .ok_or("Transform has no position field")?;
                let lanes = schema.fields[fi].ty.lanes();
                if xyz.len() == lanes - 1 {
                    let layout = Layout::of(&schema);
                    let old = value::field_json(schema.fields[fi].ty, &current[layout.range(fi)]);
                    xyz.push(old[lanes - 1].as_f64().unwrap_or(0.0) as f32);
                }
                if xyz.len() != lanes {
                    return Err(format!("Transform.position takes {lanes} numbers"));
                }
                let parameter = format!("{}.position", schema.name);
                self.write_field(world, e, &parameter, &json!(xyz), false)?;
                if let Some(c) = self.host.capture.as_mut() {
                    c.teleported(world, e);
                }
                Ok(())
            }
            "frame_entity" => {
                let id = step.arg(0, "frame_entity:<entity>")?;
                let e = self.entity_of(world, id)?;
                let target = self.position_of(world, e)?;
                let cid = engine_type(world, "Camera")?;
                let schema = world
                    .schema(cid)
                    .map_err(|e| e.reason().to_owned())?
                    .clone();
                let mut bytes = world
                    .resource_bytes(cid)
                    .map_err(|_| "no Camera resource in the world".to_owned())?;
                let layout = Layout::of(&schema);
                let (Some(pi), Some(qi)) = (
                    schema.field_index("position"),
                    schema.field_index("quaternion"),
                ) else {
                    return Err("Camera needs position and quaternion fields".into());
                };
                if schema.fields[pi].ty != FieldType::Vec3
                    || schema.fields[qi].ty != FieldType::Quat
                {
                    return Err(
                        "Camera.position must be a vec3 and Camera.quaternion a quat".into(),
                    );
                }
                let eye: Vec3 =
                    og_core::bytemuck::pod_read_unaligned::<[f32; 3]>(&bytes[layout.range(pi)])
                        .into();
                let rotation = look_at(eye, target)
                    .ok_or("the camera is at the entity; nothing to look at")?;
                bytes[layout.range(qi)]
                    .copy_from_slice(og_core::bytemuck::bytes_of(&rotation.to_array()));
                world
                    .insert_resource_bytes(cid, &bytes)
                    .map_err(|e| e.reason().to_owned())
            }
            "set" => {
                let (target, text) = joined.split_once('=').ok_or_else(|| {
                    "write `set:<entity>.<component>.<field>=<value> or set:<Resource>.<field>=<value>`"
                        .to_string()
                })?;
                self.tune(world, target, text)
            }
            "seed" => {
                let seed: u32 = step
                    .arg(0, "seed:<n>")?
                    .trim()
                    .parse()
                    .map_err(|_| "the seed is a whole number in [0, 4294967295]".to_owned())?;
                *world
                    .resource_mut::<Rng>()
                    .map_err(|e| e.reason().to_owned())? = Rng::new(seed);
                Ok(())
            }
            _ => unreachable!("`action` sends this family's names only"),
        }
    }

    /// The actions that write what the world holds as an output: the dumps,
    /// `describe`, `get` and `help`.
    #[cfg(not(feature = "publish"))]
    fn dump_step(&mut self, world: &mut World, step: &CommandStep) -> Result<(), String> {
        let tick = world.time().tick;
        let args = &step.args;
        match step.action.as_str() {
            #[cfg(not(feature = "publish"))]
            "describe" => {
                let value = self.describe(world);
                self.out.emit(
                    step.at,
                    Output {
                        tick,
                        action: step.action.clone(),
                        path: output_path(args.first())?,
                        payload: Payload::Json(value),
                    },
                );
                Ok(())
            }
            #[cfg(not(feature = "publish"))]
            "dump_drawn" => {
                let dump = self.dump_drawn(world);
                self.out.emit(
                    step.at,
                    Output {
                        tick,
                        action: step.action.clone(),
                        path: output_path(args.first())?,
                        payload: Payload::Json(dump),
                    },
                );
                Ok(())
            }
            #[cfg(not(feature = "publish"))]
            "dump_world" | "dump_ui" => {
                // `dump_ui:layers[:path]`: the layer stack alone;
                // `dump_ui:motion[:path]`: the motion alone.
                let (part, args) = if step.action == "dump_ui" {
                    ui_part(args)
                } else {
                    (None, args.as_slice())
                };
                let dump = if step.action == "dump_world" {
                    self.dump_world(world)
                } else if part == Some("layers") {
                    self.dump_layers(world)
                } else if part.is_some() {
                    self.dump_motion(world)
                } else {
                    self.dump_ui(world)
                };
                self.out.emit(
                    step.at,
                    Output {
                        tick,
                        action: step.action.clone(),
                        path: output_path(args.first())?,
                        payload: Payload::Json(dump),
                    },
                );
                Ok(())
            }
            #[cfg(not(feature = "publish"))]
            "dump_entity" => {
                let id = step.arg(0, "dump_entity:<entity>[:path]")?;
                let e = self.entity_of(world, id)?;
                let dump = self.dump_entity(world, e);
                self.out.emit(
                    step.at,
                    Output {
                        tick,
                        action: step.action.clone(),
                        path: output_path(args.get(1))?,
                        payload: Payload::Json(dump),
                    },
                );
                Ok(())
            }
            #[cfg(not(feature = "publish"))]
            "get" => {
                let usage = "get:<Resource>[.<field>] or get:<entity>[.<component>[.<field>]]";
                let target = step.arg(0, usage)?.trim();
                let value = self.read_target(world, target)?;
                let mut shown = value.to_string();
                if shown.len() > 160 {
                    let mut end = 157;
                    while !shown.is_char_boundary(end) {
                        end -= 1;
                    }
                    shown.truncate(end);
                    shown.push_str("...");
                }
                self.out
                    .note(tick, false, format!("get {target} = {shown}"));
                // Unnamed gets on one tick: get-<tick>.json, then -2, -3, ...
                let mut path = output_path(args.get(1))?;
                if path.is_none() {
                    self.out.gets = if self.out.gets.0 == tick {
                        (tick, self.out.gets.1 + 1)
                    } else {
                        (tick, 1)
                    };
                    if self.out.gets.1 > 1 {
                        path = Some(format!("get-{tick:06}-{}.json", self.out.gets.1));
                    }
                }
                self.out.emit(
                    step.at,
                    Output {
                        tick,
                        action: "get".into(),
                        path,
                        payload: Payload::Json(json!({
                            "kind": "get",
                            "target": target,
                            "tick": tick,
                            "value": value,
                        })),
                    },
                );
                Ok(())
            }
            #[cfg(not(feature = "publish"))]
            "help" => {
                let mut text = String::new();
                for info in self.help() {
                    let origin = if info.core { "" } else { " (registered)" };
                    text.push_str(&format!("{}{origin}\n    {}\n", info.usage, info.doc));
                }
                self.out
                    .note(tick, false, format!("help: {} actions", self.help().len()));
                self.out.emit(
                    step.at,
                    Output {
                        tick,
                        action: "help".into(),
                        path: output_path(args.first())?,
                        payload: Payload::Text(text),
                    },
                );
                Ok(())
            }
            _ => unreachable!("`action` sends this family's names only"),
        }
    }

    /// Reset live prefab fields without editing any author source.
    #[cfg(not(feature = "publish"))]
    fn prefab_step(&mut self, world: &mut World, step: &CommandStep) -> Result<(), String> {
        let tick = world.time().tick;
        let args = &step.args;
        let usage = "revert_prefab:<entity>[:<Component>[.<field>]]";
        if args.len() > 2 {
            return Err(usage.into());
        }
        let id = step.arg(0, usage)?;
        let edit = crate::PrefabEdit {
            entity: self.entity_of(world, id)?,
            target: args.get(1).cloned(),
        };
        self.prefab_edit(world, &edit)?;
        self.out
            .note(tick, false, format!("revert_prefab: {id} reset in memory"));
        Ok(())
    }

    /// `expect` and `invariant`: what the run asserts.
    #[cfg(not(feature = "publish"))]
    fn check_step(&mut self, world: &mut World, step: &CommandStep) -> Result<(), String> {
        let args = &step.args;
        match step.action.as_str() {
            #[cfg(not(feature = "publish"))]
            "expect" => self.expect_args(world, args, Some(step.at)).map(|_| ()),
            #[cfg(not(feature = "publish"))]
            "invariant" => self.checks.add_invariant(args),
            _ => unreachable!("`action` sends this family's names only"),
        }
    }

    /// The clock's actions: `pause`, `resume`, `advance`, `quit`.
    fn clock_step(&mut self, world: &mut World, step: &CommandStep) -> Result<(), String> {
        match step.action.as_str() {
            "pause" => {
                self.clock.paused = true;
                self.clock.script_paused = true;
                Ok(())
            }
            "resume" => {
                self.clock.paused = false;
                self.clock.script_paused = false;
                Ok(())
            }
            "advance" => {
                let ticks: u64 = step
                    .arg(0, "advance:<ticks>")?
                    .trim()
                    .parse()
                    .ok()
                    .filter(|t| *t <= PLAYTEST_MAX_TICKS)
                    .ok_or_else(|| {
                        format!("ticks is a whole number in [0, {PLAYTEST_MAX_TICKS}]")
                    })?;
                // The script's steps after this one that are already due
                // wait for the steps: `0:advance:300;0:dump_world;0:quit`
                // dumps tick 300 and quits there, instead of the nested pump
                // running them (quit included) before the first step.
                let now = world.time().tick;
                let later = self.schedule.queue.split_off(&(now + 1, 0));
                let due = std::mem::replace(&mut self.schedule.queue, later);
                let advanced = self.advance(world, ticks);
                let tick = world.time().tick;
                for ((_, seq), step) in due {
                    self.schedule.queue.insert((tick, seq), step);
                }
                advanced.map(|_| ()).map_err(|e| e.reason().to_owned())
            }
            "quit" => {
                self.clock.quit = true;
                Ok(())
            }
            _ => unreachable!("`action` sends this family's names only"),
        }
    }
}

impl state::Inject {
    /// The pointer's actions: the mouse, the wheel, the lock and the touches.
    fn pointer_step(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        match step.action.as_str() {
            "touch_move_to" | "move_to_text" => self.move_to(host, world, step),
            "touch_move" => self.touch_move(host, world, step),
            "touch_start" | "touch_end" => self.touch_press(host, world, step),
            "mouse_move" => self.mouse_move(host, world, step),
            "pointer_lock" => self.pointer_lock(host, world, step),
            "scroll" => self.scroll(host, world, step),
            "touch" => self.touch(host, world, step),
            _ => unreachable!("`action` sends this family's names only"),
        }
    }

    /// `touch_move_to` and `move_to_text`: the pointer to a UI element, by id or
    /// by its text.
    fn move_to(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        let joined = step.args.join(":");
        let target = if step.action == "touch_move_to" {
            step.arg(0, "touch_move_to:<ui id>")?.to_owned()
        } else {
            if joined.is_empty() {
                return Err("missing argument; write `move_to_text:[=]text[@N]`".into());
            }
            joined.clone()
        };
        let elements = host.elements(world);
        let found = if step.action == "touch_move_to" {
            find_by_id(&elements, &target)
        } else {
            find_by_text(&elements, &target)
        };
        let Some(element) = found else {
            self.target_missed = true;
            return Err(format!(
                "target not found: '{target}' ({} UI elements; `dump_ui` lists them); the next touch_start/touch_end are skipped",
                elements.len()
            ));
        };
        self.target_missed = false;
        let (x, y) = element.center();
        self.pointer = (x, y);
        self.pointer_event(
            world,
            &mut *host.input,
            PointerAction::Move,
            PointerButton::None,
        )
    }

    /// `touch_move`: the pointer to a point.
    fn touch_move(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        let xy = numbers(step.arg(0, "touch_move:x,y")?)?;
        let [x, y] = xy[..] else {
            return Err("write `touch_move:x,y` with two numbers".into());
        };
        self.target_missed = false;
        self.pointer = (x, y);
        self.pointer_event(
            world,
            &mut *host.input,
            PointerAction::Move,
            PointerButton::None,
        )
    }

    /// `touch_start` and `touch_end`: the pointer down and up where it is; skipped
    /// after a target that was not found.
    fn touch_press(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        if self.target_missed {
            if step.action == "touch_end" {
                self.target_missed = false;
            }
            return Err("skipped: the last touch target was not found".into());
        }
        let action = if step.action == "touch_start" {
            PointerAction::Down
        } else {
            PointerAction::Up
        };
        self.pointer_event(world, &mut *host.input, action, PointerButton::Left)
    }

    /// `mouse_move`: relative movement, as a locked pointer reports it.
    fn mouse_move(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        let d = numbers(step.arg(0, "mouse_move:dx,dy")?)?;
        let [dx, dy] = d[..] else {
            return Err("write `mouse_move:dx,dy` with two numbers".into());
        };
        let (x, y) = self.pointer;
        let event = InjectedInput::Pointer {
            action: PointerAction::Move,
            x,
            y,
            button: PointerButton::None,
            id: 0,
            movement_x: dx,
            movement_y: dy,
            subtick_q15: 0,
        };
        if self.deliver(world, &mut *host.input, &event) {
            Ok(())
        } else {
            Err("the input layer refused the mouse move".into())
        }
    }

    /// `pointer_lock`: the host's report that the lock was taken or released.
    fn pointer_lock(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        let locked = match step.arg(0, "pointer_lock:<on|off>")? {
            "on" => true,
            "off" => false,
            other => {
                return Err(format!(
                    "'{other}' is not on or off; write `pointer_lock:<on|off>`"
                ));
            }
        };
        if self.deliver(
            world,
            &mut *host.input,
            &InjectedInput::PointerLock { locked },
        ) {
            Ok(())
        } else {
            Err("the input layer refused the pointer lock report".into())
        }
    }

    /// `scroll`: the wheel, where the pointer is.
    fn scroll(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        let d = numbers(step.arg(0, "scroll:dx,dy")?)?;
        let [dx, dy] = d[..] else {
            return Err("write `scroll:dx,dy` with two numbers".into());
        };
        let (x, y) = self.pointer;
        let event = InjectedInput::Wheel {
            x,
            y,
            delta_x: dx,
            delta_y: dy,
        };
        if self.deliver(world, &mut *host.input, &event) {
            Ok(())
        } else {
            Err("the input layer refused the wheel event".into())
        }
    }

    /// `touch`: one of the other touches (1 to 4), at a point or a UI element.
    fn touch(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        let usage = "touch:<id>:<down|move|up>:<x,y | ui id>";
        let id: u32 = step
            .arg(0, usage)?
            .parse()
            .ok()
            .filter(|id| (1..MAX_POINTERS as u32).contains(id))
            .ok_or("the touch id is 1 to 4 (0 is the pointer touch_start drives)")?;
        let action = match step.arg(1, usage)? {
            "down" => PointerAction::Down,
            "move" => PointerAction::Move,
            "up" => PointerAction::Up,
            other => {
                return Err(format!(
                    "'{other}' is not down, move or up; write `{usage}`"
                ));
            }
        };
        let target = step.args.get(2..).map(|a| a.join(":")).unwrap_or_default();
        let (x, y) = match numbers(&target).ok().as_deref() {
            Some(&[x, y]) => (x, y),
            _ => {
                let elements = host.elements(world);
                let element = find_by_id(&elements, &target).ok_or_else(|| {
                    format!("touch target not found: '{target}' (x,y or a UI id)")
                })?;
                element.center()
            }
        };
        let event = InjectedInput::Pointer {
            action,
            x,
            y,
            button: if action == PointerAction::Move {
                PointerButton::None
            } else {
                PointerButton::Left
            },
            id,
            movement_x: 0.0,
            movement_y: 0.0,
            subtick_q15: 0,
        };
        if self.deliver(world, &mut *host.input, &event) {
            Ok(())
        } else {
            Err(format!("the input layer refused touch {id}"))
        }
    }

    /// The pad's, the keys' and the text's actions, and `intent`.
    fn key_step(
        &mut self,
        host: &mut state::Host,
        schedule: &mut state::Schedule,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        match step.action.as_str() {
            "gamepad" => self.gamepad(host, world, step),
            "intent" => self.intent(host, world, step),
            "key_down" | "key_up" => self.key(host, world, step),
            "type" => schedule.type_text(world.time().tick, step),
            "compose" | "commit" => self.text(host, world, step),
            _ => unreachable!("`action` sends this family's names only"),
        }
    }

    /// `gamepad`: a pad's whole state (buttons, sticks, triggers), or `off`.
    fn gamepad(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        let usage = "gamepad:<a+b+...|->[@pad][:lx,ly[,rx,ry]][:lt,rt]";
        let (first, pad) = match step.arg(0, usage)?.split_once('@') {
            Some((buttons, pad)) => (
                buttons,
                pad.parse::<u32>()
                    .ok()
                    .filter(|p| (*p as usize) < MAX_GAMEPADS)
                    .ok_or_else(|| format!("'@{pad}' is not a pad (0 to 7); write `{usage}`"))?,
            ),
            None => (step.arg(0, usage)?, 0),
        };
        let connected = first != "off";
        let mut buttons = 0u32;
        let mut axes_vals = [0.0f32; 4];
        let mut triggers = [0.0f32; 2];
        if connected && first != "-" {
            for name in first.split('+') {
                let b = gamepad_button(name).ok_or_else(|| {
                    format!(
                        "'{name}' is not a standard gamepad button ({})",
                        GAMEPAD_BUTTONS.join(", ")
                    )
                })?;
                buttons |= 1 << b;
            }
        }
        if let Some(axes) = step.args.get(1) {
            let v = numbers(axes)?;
            if v.len() != 2 && v.len() != 4 {
                return Err(format!(
                    "the axes are lx,ly or lx,ly,rx,ry; write `{usage}`"
                ));
            }
            axes_vals[..v.len()].copy_from_slice(&v);
        }
        if let Some(t) = step.args.get(2) {
            let v = numbers(t)?;
            let [lt, rt] = v[..] else {
                return Err(format!("the triggers are lt,rt; write `{usage}`"));
            };
            triggers = [lt, rt];
        }
        let raw = RawPad {
            connected,
            ..RawPad::standard(pad, buttons, axes_vals, triggers)
        };
        if self.deliver(world, &mut *host.input, &InjectedInput::Gamepad(raw)) {
            Ok(())
        } else {
            Err("the input layer refused the gamepad state".into())
        }
    }

    /// `intent`: an event of a registered type, its fields given as JSON.
    fn intent(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        let usage = "intent:<Event>[:<fields as JSON>]";
        let name = step.arg(0, usage)?.trim();
        let id = world
            .id_by_name(name)
            .map_err(|_| format!("no event type '{name}' is registered; write `{usage}`"))?;
        let schema = world.schema(id).map_err(|e| e.reason().to_owned())?.clone();
        let text = step.args.get(1..).map(|a| a.join(":")).unwrap_or_default();
        let fields: serde_json::Map<String, Value> = if text.trim().is_empty() {
            serde_json::Map::new()
        } else {
            match serde_json::from_str(&text) {
                Ok(Value::Object(m)) => m,
                _ => {
                    return Err(format!(
                        "'{text}' is not a JSON object of {name}'s fields; write `{usage}`"
                    ));
                }
            }
        };
        if let Some(k) = fields
            .keys()
            .find(|k| !schema.fields.iter().any(|f| &f.name == *k))
        {
            return Err(format!("{name} has no field '{k}'"));
        }
        // The event's packed bytes: each field named, the others their defaults.
        let mut payload = Vec::new();
        for f in &schema.fields {
            match fields.get(&f.name) {
                Some(v) => payload.extend(
                    crate::value::json_field(f, v)
                        .map_err(|e| format!("{name}.{}: {e}", f.name))?,
                ),
                None => payload.extend(f.default_bytes()),
            }
        }
        let event = InjectedInput::Intent {
            name: name.to_owned(),
            layout_hash: schema.layout_hash(),
            payload,
        };
        if self.deliver(world, &mut *host.input, &event) {
            Ok(())
        } else {
            Err(format!("the input layer refused intent '{name}'"))
        }
    }

    /// `key_down` and `key_up`: a key, its modifiers down before it and up after.
    fn key(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        let (modifiers, held, key) = key_chord(step.arg(0, "key_down:[Mod+]<Key>")?)?;
        let down = step.action == "key_down";
        let action = if down { KeyAction::Down } else { KeyAction::Up };
        // The modifiers go down before the key and up after it.
        let modifier = |code: &str| InjectedInput::Key {
            key: code.to_owned(),
            action,
            modifiers: Modifiers::default(),
            subtick_q15: 0,
        };
        let mut events: Vec<InjectedInput> = Vec::new();
        if down {
            events.extend(held.iter().map(|c| modifier(c)));
        }
        events.push(InjectedInput::Key {
            key: key.clone(),
            action,
            modifiers,
            subtick_q15: 0,
        });
        if !down {
            events.extend(held.iter().rev().map(|c| modifier(c)));
        }
        for event in &events {
            if !self.deliver(world, &mut *host.input, event) {
                return Err(format!(
                    "the input layer refused key '{key}'; keys are KeyboardEvent.code names such as KeyW, Space, ArrowLeft"
                ));
            }
        }
        Ok(())
    }

    /// `compose` and `commit`: an input method's composition and its committed
    /// text.
    fn text(
        &mut self,
        host: &mut state::Host,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        let joined = step.args.join(":");
        // An input method: `compose` shows its composition so far
        // (empty ends it), `commit` inserts the committed text.
        let event = InjectedInput::Text {
            text: joined.clone(),
            composing: step.action == "compose",
        };
        if step.action == "commit" && joined.is_empty() {
            return Err("missing argument; write `commit:<text>`".into());
        }
        if self.deliver(world, &mut *host.input, &event) {
            Ok(())
        } else {
            Err("the input layer refused the text (no og.TextInput in this world)".into())
        }
    }
}

impl state::Schedule {
    /// `type`: text as its keys and its characters, queued two ticks apart.
    fn type_text(&mut self, tick: u64, step: &CommandStep) -> Result<(), String> {
        let joined = step.args.join(":");
        if joined.is_empty() {
            return Err("missing argument; write `type:<text>`".into());
        }
        // Per character, one tick apart from the next by two: the
        // key that types it (a press: down one tick, up the next,
        // Shift for capitals and symbols) and the character itself
        // as typed text (og.TextInput), which a text field inserts;
        // a character no key types (é, 中) is typed text alone.
        let mut at = tick;
        for c in joined.chars() {
            if let Some((key, shift)) = key_for_char(c) {
                let event = InjectedInput::Key {
                    key,
                    action: KeyAction::Press,
                    modifiers: Modifiers {
                        shift,
                        ..Modifiers::default()
                    },
                    subtick_q15: 0,
                };
                self.push(at, Queued::Inject(event));
            }
            self.push(
                at,
                Queued::Inject(InjectedInput::Text {
                    text: c.to_string(),
                    composing: false,
                }),
            );
            at += 2;
        }
        Ok(())
    }
}

impl state::Commands {
    /// A registered action: a module's or a game's command, or a dump.
    fn registered_step(
        &self,
        out: &mut state::Out,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<(), String> {
        let tick = world.time().tick;
        let args = &step.args;
        let name = step.action.as_str();
        let Some(registered) = self.registered.get(name) else {
            return Err(format!(
                "unknown action '{name}', skipped; `help` lists the actions"
            ));
        };
        match registered.handler.clone() {
            Handler::Act(handler) => handler(world, args),
            Handler::Dump(handler, path_arg) => {
                let (head, path) = if args.len() > path_arg {
                    (&args[..path_arg], output_path(args.get(path_arg))?)
                } else {
                    (&args[..], None)
                };
                let value = handler(world, head)?;
                out.emit(
                    step.at,
                    Output {
                        tick,
                        action: name.to_owned(),
                        path,
                        payload: Payload::Json(value),
                    },
                );
                Ok(())
            }
        }
    }
}

/// `screenshot` and `listen`: what the renderer and the mixer made, as outputs.
#[cfg(not(feature = "publish"))]
fn capture_step(
    host: &mut state::Host,
    schedule: &mut state::Schedule,
    out: &mut state::Out,
    inject: &state::Inject,
    world: &mut World,
    step: &CommandStep,
) -> Result<(), String> {
    let tick = world.time().tick;
    let args = &step.args;
    match step.action.as_str() {
        #[cfg(not(feature = "publish"))]
        "screenshot" => {
            let ShotArgs { path, edge, passes } = shot_args(args)?;
            // No renderer is a host configuration, not a fault: the
            // step notes the frame it did not take and the run goes on
            // exactly as it would with one (rendering never feeds back).
            let Some(capture) = host.capture.as_mut().filter(|c| c.has_renderer()) else {
                let file = path.unwrap_or_else(|| format!("screenshot-{tick:06}.png"));
                out.note(
                    tick,
                    false,
                    format!("{}s {FRAME_UNCHECKED} ({file})", step.at),
                );
                return Ok(());
            };
            let (width, height) = match edge {
                None => (0, 0),
                Some(n) => {
                    let (tw, th) = capture.target_size();
                    let (tw, th) = (f64::from(tw.max(1)), f64::from(th.max(1)));
                    if tw >= th {
                        (n, ((f64::from(n) * th / tw).round() as u32).max(1))
                    } else {
                        (((f64::from(n) * tw / th).round() as u32).max(1), n)
                    }
                }
            };
            // A host whose frame lands on a later call takes the frame as
            // played only: its diagnostic passes would each hold the script.
            if capture.deferred() && passes != [("final", DebugView::None)] {
                return Err(
                    "this host's frames land on a later call: it takes `pass=final` only".into(),
                );
            }
            let state = state::ShotState::of(world, inject);
            for (pass, view) in passes {
                let capture = host.capture.as_mut().expect("has a renderer");
                let frame = if view.is_active() {
                    capture.capture_with_debug(world, width, height, view)
                } else {
                    capture.capture(world, width, height)
                };
                let Some(frame) = frame else {
                    if let Some(why) = capture.capture_error() {
                        return Err(format!("the renderer produced no frame: {why}"));
                    }
                    if !capture.deferred() {
                        return Err("the renderer produced no frame".into());
                    }
                    // Its frame lands on a later call: written then.
                    schedule.shot = Some(Shot {
                        tick,
                        at: step.at,
                        path,
                        width,
                        height,
                        polls: 0,
                        state,
                    });
                    return Ok(());
                };
                // A diagnostic pass is written beside the frame as played,
                // `<stem>.<pass>.png`.
                let file = match (pass, &path) {
                    ("final", _) => path.clone(),
                    (_, Some(path)) => Some(pass_path(path, pass)),
                    (_, None) => Some(format!("screenshot-{tick:06}.{pass}.png")),
                };
                emit_shot(host, out, step.at, tick, file, pass, frame, state);
            }
            Ok(())
        }
        #[cfg(not(feature = "publish"))]
        "listen" => {
            let (path, seconds) = listen_args(args)?;
            let listen = host
                .listen
                .as_ref()
                .ok_or("no audio in this host: nothing to listen to")?;
            let heard = listen(seconds).ok_or("the mixer has rendered nothing yet")?;
            out.emit(
                step.at,
                Output {
                    tick,
                    action: step.action.clone(),
                    path,
                    payload: Payload::Wav(heard.wav),
                },
            );
            Ok(())
        }
        _ => unreachable!("`action` sends this family's names only"),
    }
}

/// What a `screenshot` step asks for.
#[cfg(not(feature = "publish"))]
struct ShotArgs {
    path: Option<String>,
    /// The long edge in pixels; `None` is the render target's size.
    edge: Option<u32>,
    /// The passes to draw, the frame as played first.
    passes: Vec<(&'static str, DebugView)>,
}

#[cfg(not(feature = "publish"))]
fn shot_args(args: &[String]) -> Result<ShotArgs, String> {
    const USAGE: &str = "screenshot[:path][:full|:N][:pass=final+<view>...]";
    let mut path = None;
    let mut edge = None;
    let mut passes = Vec::new();
    for a in args {
        if a == "full" {
            edge = None;
        } else if let Ok(n) = a.parse::<u32>() {
            edge = Some(n.clamp(1, MAX_CAPTURE_EDGE));
        } else if let Some(names) = a.strip_prefix("pass=") {
            for name in names.split('+') {
                let pass = shot_pass(name)?;
                if passes.contains(&pass) {
                    return Err(format!("pass '{name}' is named twice"));
                }
                passes.push(pass);
            }
        } else if path.is_none() && !a.is_empty() {
            path = output_path(Some(a))?;
        } else {
            return Err(format!("unexpected argument '{a}'; write `{USAGE}`"));
        }
    }
    if passes.is_empty() {
        passes.push(("final", DebugView::None));
    }
    // The frame as played is drawn first, as a step without `pass=` draws it.
    passes.sort_by_key(|(_, view)| view.is_active());
    Ok(ShotArgs { path, edge, passes })
}

/// A `listen` step's path and seconds.
#[cfg(not(feature = "publish"))]
fn listen_args(args: &[String]) -> Result<(Option<String>, f32), String> {
    let mut path = None;
    let mut seconds = 1.0f32;
    for a in args {
        if let Ok(s) = a.parse::<f32>() {
            seconds = s.clamp(0.0, 2.0);
        } else if path.is_none() && !a.is_empty() {
            path = output_path(Some(a))?;
        }
    }
    Ok((path, seconds))
}

/// `dump_ui`'s part (`layers` or `motion`), and the arguments after it.
#[cfg(not(feature = "publish"))]
fn ui_part(args: &[String]) -> (Option<&str>, &[String]) {
    match args.first().map(String::as_str) {
        Some(part @ ("layers" | "motion")) => (Some(part), &args[1..]),
        _ => (None, args),
    }
}

impl state::Commands {
    /// Refuses, before a script runs, a step whose arguments no world could
    /// make right: a pass nothing draws, a path outside the output directory.
    #[cfg(not(feature = "publish"))]
    pub(super) fn check_args(&self, step: &CommandStep) -> Result<(), String> {
        let args = &step.args;
        let path = match step.action.as_str() {
            "screenshot" => return shot_args(args).map(|_| ()),
            "listen" => return listen_args(args).map(|_| ()),
            "describe" | "dump_world" | "dump_drawn" | "help" => args.first(),
            "dump_ui" => ui_part(args).1.first(),
            "dump_entity" | "get" => args.get(1),
            name => match self.registered.get(name).map(|r| &r.handler) {
                Some(Handler::Dump(_, path_arg)) => args.get(*path_arg),
                _ => None,
            },
        };
        output_path(path).map(|_| ())
    }
}

/// A `screenshot` pass by name: `final`, the frame as played, or a view of
/// the same tick's scene: `normal`, `lighting`, or an
/// `og_render_data::DebugView` that draws by its own name (`clay`,
/// `albedo`, `cascades`, ...).
#[cfg(not(feature = "publish"))]
fn shot_pass(name: &str) -> Result<(&'static str, DebugView), String> {
    let view = match name {
        "final" => return Ok(("final", DebugView::None)),
        "wire" => DebugView::Wireframe,
        "normal" => DebugView::Normals,
        "lighting" => DebugView::DirectLight,
        other => DebugView::from_name(other).unwrap_or(DebugView::None),
    };
    // A view no surface draws would write the unsupported checker.
    if !view.draws() {
        let views: Vec<&str> = DebugView::ALL
            .iter()
            .filter(|v| v.draws())
            .map(|v| v.as_str())
            .collect();
        return Err(format!(
            "no pass '{name}' draws; a pass is final, normal, lighting or a view: {}",
            views.join(", ")
        ));
    }
    let alias = match name {
        "normal" => "normal",
        "lighting" => "lighting",
        _ => view.as_str(),
    };
    Ok((alias, view))
}

/// `shots/heavy.png` as pass `wire`'s file: `shots/heavy.wire.png`.
#[cfg(not(feature = "publish"))]
fn pass_path(path: &str, pass: &str) -> String {
    match path.rsplit_once('.') {
        Some((stem, ext)) if !ext.contains('/') => format!("{stem}.{pass}.{ext}"),
        _ => format!("{path}.{pass}"),
    }
}

/// Hands the host a `screenshot`'s frame and, beside it as
/// `<stem>.shot.json`, what the frame is of: the pass, the tick, the Rng's
/// seed, the frame's size, the backend, the engine's build, the camera it
/// was drawn from, the inputs accepted by then (their count and digest) and
/// the world's hash. Two shots that agree on these are of one state; their
/// PNGs agree where the backend reproduces.
#[cfg(not(feature = "publish"))]
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_shot(
    host: &state::Host,
    out: &mut state::Out,
    at: f64,
    tick: u64,
    path: Option<String>,
    pass: &str,
    frame: crate::frame::Rgba,
    state: state::ShotState,
) {
    let capture = host.capture.as_ref();
    let (width, height) = (frame.width, frame.height);
    let name = out.emit(
        at,
        Output {
            tick,
            action: "screenshot".into(),
            path,
            payload: Payload::Png {
                width,
                height,
                bytes: frame.png(),
            },
        },
    );
    let facts = json!({
        "shot": name,
        "pass": pass,
        "tick": tick,
        "seed": state.seed,
        "width": width,
        "height": height,
        "backend": capture.map_or("", |c| c.tier()),
        "engine": og_core::build_identity::engine(),
        "camera": capture.and_then(|c| c.shot_camera()),
        "inputs": state.inputs.0,
        "inputHash": format!("{:016x}", state.inputs.1),
        "worldHash": format!("{:016x}", state.world_hash),
    });
    let stem = name.strip_suffix(".png").unwrap_or(&name);
    out.emit(
        at,
        Output {
            tick,
            action: "screenshot".into(),
            path: Some(format!("{stem}.shot.json")),
            payload: Payload::Json(facts),
        },
    );
}
