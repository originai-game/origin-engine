//! [`Probe`]'s states: its fields grouped by the subject that owns them.

use super::*;
use crate::frame::Rgba;

/// What the host gave the probe: its input sink, renderer, UI and files,
/// and the hooks its members answer through.
pub(crate) struct Host {
    pub(super) engine: String,
    pub(super) input: Box<dyn InputSink>,
    pub(crate) capture: Option<Box<dyn Capture>>,
    pub(crate) ui: Option<Box<dyn UiTree>>,
    pub(super) reloader: Option<Box<dyn Reloader>>,
    pub(crate) facts: Option<FactsFn>,
    /// Reads the last frame's triangles from the GPU for a check of them
    /// ([`super::Probe::set_triangle_reader`]).
    pub(crate) triangles: Option<Box<dyn Fn() -> Option<u64>>>,
    /// The frame as data and picking ([`Probe::set_scene_view`]).
    pub(crate) scene_view: Option<Box<dyn SceneView>>,
    /// Source provenance and prefab resets ([`Probe::set_scene_author`]).
    pub(crate) scene_author: Option<Box<dyn SceneAuthor>>,
    /// Reference files for `expect:frame` ([`Probe::set_reader`]).
    pub(crate) reader: Option<ReaderFn>,
    pub(super) listen: Option<ListenFn>,
    pub(super) memory: Option<MemoryFn>,
    pub(super) derive: Option<DeriveFn>,
    pub(super) register: Option<RegisterFn>,
    #[cfg(not(feature = "publish"))]
    pub(crate) seam5: Option<Box<dyn crate::seam5_hooks::Seam5Facts>>,
    #[cfg(not(feature = "publish"))]
    pub(crate) table_probe: Option<Box<dyn crate::seam5_hooks::TableProbe>>,
}

/// Whether the next tick runs: the holds and the host's hooks around a tick.
pub(crate) struct Clock {
    pub(super) paused: bool,
    /// The clock was held by a script's `pause`: the script's later steps
    /// run in order on the held world instead of waiting for ticks that
    /// will not come.
    pub(super) script_paused: bool,
    /// The clock stands whenever no step is left (`steps`' `hold`), with
    /// where in its tick the last script ended: the next goes on from there.
    pub(super) between: Option<f64>,
    pub(super) quit: bool,
    /// The host's timer ([`Probe::set_timer`]).
    pub(super) timer: Option<TimerFn>,
    /// The host's end-of-tick work ([`Probe::set_after_tick`]).
    pub(super) after_tick: Option<AfterTickFn>,
    /// The host's start-of-tick work ([`Probe::set_before_tick`]).
    pub(super) before_tick: Option<AfterTickFn>,
    /// The tick whose start-of-tick work is done, its systems not run
    /// ([`super::Probe::begin`]), with the world's restores by then: a restore
    /// to that very tick undoes the work.
    pub(super) begun: Option<(u64, u64)>,
    /// The host's tick gate ([`Probe::set_gate`]).
    pub(super) gate: Option<GateFn>,
    /// After a rollback's rewind (the gate moved `Time` back): the tick the
    /// world had reached. The ticks below it run again: they take no share
    /// of a frame's ticks, and the input's edges, which belong to the
    /// present tick, stay for it.
    pub(super) replay_until: u64,
}

/// The scripts still running, and the screenshot that holds them.
#[derive(Clone)]
pub(crate) struct Schedule {
    pub(super) scripts: Vec<super::steps::Script>,
    /// How many scripts were scheduled: the next one's id.
    pub(super) scheduled: u64,
    /// A screenshot waiting on its frame: it holds the clock and later steps.
    pub(super) shot: Option<Shot>,
    /// The steps done since `steps` last read them, the oldest dropped
    /// past [`super::steps::MAX_DONE`].
    pub(super) done: VecDeque<super::steps::Done>,
    /// What the game was given since `steps` last read it, while it holds
    /// the clock: each input and each step done at once, with its tick and
    /// its place in it. `replay` gives it again.
    #[cfg(not(feature = "publish"))]
    pub(super) given: Vec<Value>,
}

/// The command channel: the registered actions and the ones modules push.
pub(crate) struct Commands {
    pub(super) registered: BTreeMap<String, Registered>,
    pub(super) inbox: Inbox,
}

/// What a run hands back to the host: output files and log lines.
pub(crate) struct Out {
    pub(super) outputs: Vec<Output>,
    pub(super) log: Vec<LogLine>,
    /// Bounded recent copy of `log` kept across `take_log()` drains so
    /// `Probe::logs` can always inspect warnings and refusal reasons.
    pub(super) recent_log: VecDeque<LogLine>,
    pub(super) dropped_logs: u64,
    /// The tick of the last unnamed `get` and how many it has had, so a
    /// second one on the same tick writes `get-<tick>-2.json`.
    pub(super) gets: (u64, u32),
    /// The files this script's steps wrote, each with the step that wrote
    /// it (its time and action): a second step naming one is written beside
    /// it, suffixed, with a warning naming both ([`Probe::emit`]).
    pub(super) written: BTreeMap<String, (f64, String)>,
    /// The files the step being done wrote.
    pub(super) fresh: Vec<String>,
}

/// The input being injected: where the pointer is and when in the tick.
pub(crate) struct Inject {
    pub(super) pointer: (f32, f32),
    pub(super) target_missed: bool,
    /// The sub-tick stamp of the input being delivered (InputSink::inject_at).
    pub(super) stamp: f32,
    /// The host's input filter ([`Probe::set_input_filter`]).
    pub(super) filter: Option<InputFilterFn>,
    /// How many inputs were accepted since the probe was made and their
    /// digest: 64-bit FNV-1a over each one's tick, stamp and event, in the
    /// order they were delivered (a shot's `inputs` and `inputHash`).
    pub(super) accepted: (u64, u64),
}

/// FNV-1a's 64-bit offset basis: the digest of no input.
pub(super) const INPUT_DIGEST_START: u64 = 0xcbf2_9ce4_8422_2325;

/// What a `screenshot` step knows of the world its frame shows, read when
/// the step runs: a frame that lands later is still of this state.
#[derive(Clone, Copy)]
pub(crate) struct ShotState {
    pub(super) seed: u32,
    pub(super) world_hash: u64,
    pub(super) inputs: (u64, u64),
}

impl ShotState {
    pub(super) fn of(world: &World, inject: &Inject) -> ShotState {
        ShotState {
            seed: world.resource::<og_core::Rng>().map_or(0, |r| r.seed()),
            world_hash: world.world_hash(),
            inputs: inject.accepted,
        }
    }
}

/// What a run asserts: its expectations, assertions, invariants and counted events.
pub(crate) struct Checks {
    /// Expectations evaluated since the host last took them.
    pub(crate) expectations: Vec<ExpectResult>,
    /// The run's assertions: the game's, the default invariants' and the
    /// script's `invariant:` steps' (shared with the host, which records
    /// the game's calls while a system runs).
    pub(crate) assertions: Rc<RefCell<Assertions>>,
    /// The script's `invariant:` steps, each an expectation (its words
    /// after `invariant:`) evaluated after every tick.
    pub(crate) invariants: Vec<Vec<String>>,
    /// An invariant is being evaluated: its expectation is not kept or logged.
    pub(crate) quiet: bool,
    /// The game's facts, read once for expectations quietly evaluated
    /// together, between which the world stands still.
    pub(crate) facts: Option<Value>,
    /// Event types an expectation counts, with their counts, and each
    /// one's count when the script that asks began.
    pub(crate) events: BTreeMap<String, Watch>,
    pub(crate) event_base: BTreeMap<String, u64>,
}

/// The host's last measurements, for `state().timings`.
pub(crate) struct Stats {
    /// The last tick's milliseconds per system and per render pass.
    pub(super) systems_ms: Vec<(String, f64)>,
    pub(super) passes_ms: Vec<(String, f64)>,
    pub(super) gpu_passes_ms: Vec<(String, f64)>,
    pub(super) step_ms: f64,
    pub(super) render_ms: f64,
    pub(super) triangles: u64,
}

/// A probe fork also owns the scheduled inputs and checks outside the ECS.
/// Capture sweeps only need `Saved`: they never run command steps.
pub(super) struct Fork {
    saved: Saved,
    schedule: Schedule,
    paused: bool,
    script_paused: bool,
    replay_until: u64,
    pointer: (f32, f32),
    written: BTreeMap<String, (f64, String)>,
    assertions: Assertions,
    expectations: Vec<ExpectResult>,
    invariants: Vec<Vec<String>>,
    events: BTreeMap<String, Watch>,
    event_base: BTreeMap<String, u64>,
}

/// Worlds kept to go back to: the snapshots and a sweep in flight.
pub(crate) struct Saves {
    pub(super) snapshots: VecDeque<(String, Fork)>,
    pub(super) next_snapshot: u64,
    pub(super) sweeping: Option<SweepJob>,
    #[cfg(not(feature = "publish"))]
    pub(super) strip: Option<facts::StripJob>,
    /// A `capture_views` whose frames land on later calls (the web): its
    /// views' key, its tick, the frames it has and the polls so far.
    pub(super) viewing: Option<(String, u64, Vec<Value>, u32)>,
}

impl Clock {
    /// Whether the gate holds the next tick. A gate that moved `Time`
    /// restored a peer's snapshot (lockstep's start or a late join): the
    /// world now runs on the room's shared clock, and the scheduled steps
    /// stay on their ticks of it, so every peer of a room runs the same
    /// script step (a `quit`, an `expect`) on the same tick. A step whose
    /// tick the jump passed runs at the next tick, in order.
    pub(super) fn held(&mut self, world: &mut World) -> bool {
        let Some(gate) = self.gate.as_mut() else {
            return false;
        };
        let before = world.time().tick;
        let go = gate(world);
        let after = world.time().tick;
        if after < before {
            self.replay_until = self.replay_until.max(before);
        }
        !go
    }

    /// Whether the next tick runs again after a rollback's rewind.
    pub(super) fn replaying(&self, world: &World) -> bool {
        world.time().tick < self.replay_until
    }
}

impl Schedule {
    /// [`Probe::shift_schedule`].
    pub(super) fn shift(&mut self, from: u64, to: u64) {
        if from != to {
            for script in &mut self.scripts {
                script.shift(from, to);
            }
        }
    }

    /// Polls a screenshot whose frame is in flight and writes it when it
    /// lands; true while it still waits.
    pub(super) fn shot_waits(
        &mut self,
        world: &World,
        host: &mut state::Host,
        out: &mut state::Out,
    ) -> bool {
        let Some(shot) = self.shot.as_mut() else {
            return false;
        };
        let frame = match host.capture.as_mut() {
            Some(capture) => capture.capture(world, shot.width, shot.height),
            None => None,
        };
        let error = host.capture.as_ref().and_then(|c| c.capture_error());
        shot.polls += 1;
        if frame.is_none() && error.is_none() && shot.polls < MAX_CAPTURE_POLLS {
            return true;
        }
        let shot = self.shot.take().expect("waiting");
        match frame {
            #[cfg(not(feature = "publish"))]
            Some(frame) => super::actions::emit_shot(
                host, out, shot.at, shot.tick, shot.path, "final", frame, shot.state,
            ),
            // A published game takes no `screenshot`: no shot waits there.
            #[cfg(feature = "publish")]
            Some(_) => {}
            None => out.note(
                shot.tick,
                true,
                format!(
                    "{}s screenshot: {}",
                    shot.at,
                    error.unwrap_or_else(|| format!(
                        "the renderer produced no frame in {MAX_CAPTURE_POLLS} frames"
                    ))
                ),
            ),
        }
        false
    }
}

impl Commands {
    /// [`Probe::register_command`].
    pub(super) fn register_command(
        &mut self,
        name: &str,
        desc: CommandDesc,
        handler: impl Fn(&mut World, &[String]) -> Result<(), String> + 'static,
    ) -> og_core::Result<()> {
        let valid = command::parse(name)
            .is_ok_and(|s| s.len() == 1 && s[0].action == name && s[0].args.is_empty());
        if !valid {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("'{name}' is not an action name (snake_case, such as `spawn_wave`)"),
            ));
        }
        if CORE_ACTIONS.iter().any(|(core, _, _)| *core == name) {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("'{name}' is a core action; register under another name"),
            ));
        }
        if self.registered.contains_key(name) {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("'{name}' is already registered"),
            ));
        }
        self.registered.insert(
            name.to_owned(),
            Registered {
                desc,
                handler: Handler::Act(Rc::new(handler)),
            },
        );
        Ok(())
    }

    /// [`Probe::register_dump`].
    pub(super) fn register_dump(
        &mut self,
        name: &str,
        desc: CommandDesc,
        path_arg: usize,
        handler: impl Fn(&World, &[String]) -> Result<Value, String> + 'static,
    ) -> og_core::Result<()> {
        // A dump only observes the world for a tool: a publish build keeps
        // none, so the handlers the engine's modules register are not built.
        #[cfg(feature = "publish")]
        let _ = (name, desc, path_arg, handler);
        #[cfg(not(feature = "publish"))]
        {
            self.register_command(name, desc, |_, _| Ok(()))?;
            if let Some(r) = self.registered.get_mut(name) {
                r.handler = Handler::Dump(Rc::new(handler), path_arg);
            }
        }
        Ok(())
    }

    /// [`Probe::help`].
    pub(super) fn help(&self) -> Vec<CommandInfo> {
        let core = CORE_ACTIONS.iter().map(|(name, usage, doc)| CommandInfo {
            name: (*name).to_owned(),
            usage: (*usage).to_owned(),
            doc: (*doc).to_owned(),
            core: true,
        });
        let registered = self.registered.iter().map(|(name, r)| CommandInfo {
            name: name.clone(),
            usage: if r.desc.usage.is_empty() {
                name.clone()
            } else {
                format!("{name}:{}", r.desc.usage)
            },
            doc: r.desc.doc.clone(),
            core: false,
        });
        core.chain(registered).collect()
    }

    /// [`Probe::act`].
    pub(super) fn act(
        &mut self,
        world: &mut World,
        action: &str,
        args: &[String],
    ) -> Option<Result<(), String>> {
        match self.registered.get(action).map(|r| r.handler.clone())? {
            Handler::Act(handler) => Some(handler(world, args)),
            Handler::Dump(..) => Some(Err(format!(
                "`{action}` is a dump; run it through a commands script"
            ))),
            #[cfg(not(feature = "publish"))]
            Handler::Play(..) => Some(Err(format!(
                "`{action}` takes more than a tick; run it through a commands script"
            ))),
        }
    }

    /// [`Probe::registered`].
    pub(super) fn registered(&self) -> Vec<String> {
        self.registered.keys().cloned().collect()
    }

    pub(super) fn knows(&self, action: &str) -> bool {
        CORE_ACTIONS.iter().any(|(name, _, _)| *name == action)
            || self.registered.contains_key(action)
    }
}

impl Out {
    /// Hands an output a step made to the host. A file an earlier step of
    /// this script already wrote is not overwritten: the second is written
    /// beside it as `<stem>-2.<ext>` (then `-3`, ...), with a warning naming
    /// both steps, so a check reading the first finds what it expects and
    /// the clash is in the run's warnings instead of far from its cause.
    pub(crate) fn emit(&mut self, at: f64, mut output: Output) -> String {
        let named = output.path.is_some();
        let wanted = output.file_name();
        let mut name = wanted.clone();
        let mut n = 1;
        while self.written.contains_key(&name) {
            n += 1;
            name = suffixed(&wanted, n);
        }
        if name != wanted {
            output.path = Some(name.clone());
            // Unnamed outputs are the probe's own names: suffixed quietly.
            if named {
                let (first_at, first_action) = &self.written[&wanted];
                self.note(
                    output.tick,
                    true,
                    format!(
                        "{at}s {}: '{wanted}' was already written by the {first_at}s {first_action} step, so this one is '{name}'; give each step its own file name",
                        output.action
                    ),
                );
            }
        }
        self.written
            .insert(name.clone(), (at, output.action.clone()));
        self.outputs.push(output);
        self.fresh.push(name.clone());
        name
    }

    pub(crate) fn note(&mut self, tick: u64, warning: bool, text: String) {
        let line = LogLine {
            tick,
            warning,
            text,
        };
        if self.recent_log.len() >= MAX_RECENT_LOGS {
            self.recent_log.pop_front();
            self.dropped_logs += 1;
        }
        self.recent_log.push_back(line.clone());
        self.log.push(line);
    }
}

impl Inject {
    pub(super) fn deliver(
        &mut self,
        world: &mut World,
        input: &mut dyn InputSink,
        event: &InjectedInput,
    ) -> bool {
        let taken = self.filter.as_mut().is_some_and(|f| f(world, event));
        let accepted = taken || input.inject_at(world, event, self.stamp);
        if accepted {
            let line = format!("{} {} {event:?}\n", world.time().tick, self.stamp);
            self.accepted.0 += 1;
            for byte in line.bytes() {
                self.accepted.1 =
                    (self.accepted.1 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
            match event {
                InjectedInput::Pointer { x, y, id: 0, .. } | InjectedInput::Wheel { x, y, .. } => {
                    self.pointer = (*x, *y);
                }
                InjectedInput::Pointer { .. }
                | InjectedInput::Key { .. }
                | InjectedInput::Gamepad(_)
                | InjectedInput::Text { .. }
                | InjectedInput::A11y { .. }
                | InjectedInput::Intent { .. }
                | InjectedInput::PointerLock { .. } => {}
            }
        }
        accepted
    }

    pub(super) fn pointer_event(
        &mut self,
        world: &mut World,
        input: &mut dyn InputSink,
        action: PointerAction,
        button: PointerButton,
    ) -> Result<(), String> {
        let (x, y) = self.pointer;
        let event = InjectedInput::Pointer {
            action,
            x,
            y,
            button,
            id: 0,
            movement_x: 0.0,
            movement_y: 0.0,
            subtick_q15: 0,
        };
        if self.deliver(world, input, &event) {
            Ok(())
        } else {
            Err("the input layer refused the pointer event".into())
        }
    }
}

impl Host {
    /// Whether a renderer draws this run's frames.
    pub(crate) fn has_renderer(&self) -> bool {
        self.capture.as_ref().is_some_and(|c| c.has_renderer())
    }

    /// The game's facts (`state().facts`); null without the hook.
    pub(crate) fn facts(&self, world: &World) -> Value {
        self.facts.as_ref().map_or(Value::Null, |f| f(world))
    }

    /// The UI's elements; none without a UI.
    pub(crate) fn elements(&self, world: &World) -> Vec<crate::hooks::UiElement> {
        match &self.ui {
            Some(ui) => ui.elements(world),
            None => Vec::new(),
        }
    }

    /// Whether the host installed an audio listen hook.
    pub(crate) fn has_listen(&self) -> bool {
        self.listen.is_some()
    }

    /// Reads the last `seconds` (clamped to 0..=2) of rendered audio from the host.
    pub(crate) fn heard(&self, seconds: f32) -> Option<Heard> {
        (self.listen.as_ref()?)(seconds.clamp(0.0, 2.0))
    }

    /// [`Probe::listen`].
    pub(super) fn listen(&mut self, world: &World, seconds: f32) -> Option<Value> {
        let h = self.heard(seconds)?;
        Some(json!({
            "tick": world.time().tick,
            "rate": h.rate,
            "frames": h.frames,
            "peak": h.peak,
            "rms": h.rms,
            "wav": base64::encode(&h.wav),
        }))
    }

    /// [`Probe::memory`].
    pub(super) fn memory(&self, world: &World) -> Option<Value> {
        self.memory.as_ref().map(|f| f(world))
    }

    /// [`Probe::hello`].
    pub(super) fn hello(&self, world: &World) -> Value {
        json!({
            "protocolVersion": crate::protocol::PROTOCOL_VERSION,
            "substrate": "origin-engine",
            "engine": self.engine,
            "hostBuildId": og_core::build_identity::host_build(),
            "simAbiId": og_core::build_identity::sim_abi(),
            "ticksPerSecond": world.time().rate,
            "tier": self.capture.as_ref().map_or("none", |c| c.tier()),
            "build": BUILD,
            "members": served_members(),
        })
    }

    /// [`Probe::accepted`].
    pub(super) fn accepted(&self) -> u32 {
        self.input.accepted()
    }

    /// [`Probe::pick_ui`].
    pub(super) fn pick_ui(&self, world: &World, x: f32, y: f32) -> Option<Value> {
        let elements = self.ui.as_ref()?.elements(world);
        let e = crate::hooks::pick_ui(&elements, x, y)?;
        let d = &e.detail;
        let field = |k: &str| d.get(k).cloned().unwrap_or(Value::Null);
        // A published game names no file of its project.
        let publish = cfg!(feature = "publish");
        let rules = match d.get("rules") {
            Some(rules) if !publish => rules.clone(),
            _ => json!([]),
        };
        let source = if publish {
            Value::Null
        } else {
            field("source")
        };
        Some(json!({
            "id": e.id,
            "path": e.path,
            "kind": e.kind,
            "text": e.text,
            "rect": { "x": e.x, "y": e.y, "width": e.width, "height": e.height },
            "layer": field("layer"),
            "source": source,
            "part": field("part"),
            "rule": rules.as_array().and_then(|r| r.last()).cloned().unwrap_or(Value::Null),
            "rules": rules,
        }))
    }

    /// [`Probe::capture`].
    pub(super) fn capture(
        &mut self,
        world: &World,
        width: u32,
        height: u32,
        fit: u32,
        region: Option<[f32; 4]>,
    ) -> Option<Value> {
        let frame = self.capture.as_mut()?.capture(world, width, height)?;
        self.frame_json(world, frame, fit, region)
    }

    /// [`Probe::capture_with_debug`].
    #[cfg(not(feature = "publish"))]
    pub(super) fn capture_with_debug(
        &mut self,
        world: &World,
        width: u32,
        height: u32,
        fit: u32,
        region: Option<[f32; 4]>,
        debug_view: og_render_data::DebugView,
    ) -> Option<Value> {
        let frame = self
            .capture
            .as_mut()?
            .capture_with_debug(world, width, height, debug_view)?;
        self.frame_json(world, frame, fit, region)
    }

    /// A frame as `capture` answers it: cut to `region`, fitted to `fit`.
    pub(super) fn frame_json(
        &self,
        world: &World,
        image: Rgba,
        fit: u32,
        region: Option<[f32; 4]>,
    ) -> Option<Value> {
        let mut scale = self.surface_scale(world, image.width);
        let image = match region {
            Some([x, y, w, h]) => {
                let r =
                    crate::frame::PixelRect::clipped(x, y, w, h, scale, image.width, image.height)?;
                image.crop(r)
            }
            None => image,
        };
        let fitted = image.fit(fit);
        scale *= fitted.width as f32 / image.width as f32;
        Some(json!({
            "tick": world.time().tick,
            "width": fitted.width,
            "height": fitted.height,
            "scale": scale,
            "region": region.map(|[x, y, w, h]| json!({ "x": x, "y": y, "width": w, "height": h })),
            "png": base64::encode(&fitted.png()),
        }))
    }

    /// [`Probe::prefab_edit`].
    pub(super) fn prefab_edit(
        &mut self,
        world: &mut World,
        edit: &crate::PrefabEdit,
    ) -> Result<(), String> {
        let writer = self
            .scene_author
            .as_mut()
            .ok_or("this host has no prefab reset")?;
        writer.prefab(world, edit)
    }

    /// [`Probe::dump_ui`].
    pub(super) fn dump_ui(&self, world: &World) -> Value {
        let elements: Vec<Value> = self
            .ui
            .as_ref()
            .map(|ui| ui.elements(world).iter().map(|e| e.to_json()).collect())
            .unwrap_or_default();
        let surface = self.ui.as_ref().and_then(|ui| ui.surface(world)).map_or(
            Value::Null,
            |(w, h, dpr)| json!({ "width": w, "height": h, "dpr": dpr }),
        );
        // The style's name ("" is the engine's default style): a
        // check that the game dressed its UI reads it here.
        let style = self.ui.as_ref().and_then(|ui| ui.style(world));
        let mut dump = json!({"kind": "ui", "tick": world.time().tick, "surface": surface, "style": style, "elements": elements});
        if let (Some(extra), Value::Object(o)) =
            (self.ui.as_ref().and_then(|ui| ui.extra(world)), &mut dump)
        {
            for (k, v) in extra {
                o.entry(k).or_insert(v);
            }
        }
        dump
    }

    /// [`Probe::dump_layers`].
    pub(super) fn dump_layers(&self, world: &World) -> Value {
        let layers = self
            .ui
            .as_ref()
            .and_then(|ui| ui.extra(world))
            .and_then(|mut e| e.remove("layers"))
            .unwrap_or_else(|| json!([]));
        json!({"kind": "layers", "tick": world.time().tick, "layers": layers})
    }

    /// [`Probe::dump_motion`].
    pub(super) fn dump_motion(&self, world: &World) -> Value {
        let motion = self
            .ui
            .as_ref()
            .and_then(|ui| ui.extra(world))
            .and_then(|mut e| e.remove("motion"))
            .unwrap_or_else(|| json!([]));
        json!({"kind": "motion", "tick": world.time().tick, "motion": motion})
    }

    /// Frame pixels per CSS pixel of the play surface for a frame
    /// `width` pixels wide: 1 without a UI module that knows the surface.
    pub(crate) fn surface_scale(&self, world: &World, width: u32) -> f32 {
        match self.ui.as_ref().and_then(|u| u.surface(world)) {
            Some((w, _, _)) if w > 0.0 => width as f32 / w,
            _ => 1.0,
        }
    }

    pub(super) fn save(&mut self, world: &World) -> Saved {
        let bytes = world.snapshot();
        Saved {
            hash: world.world_hash(),
            world: bytes,
            tick: world.time().tick,
            render: self.capture.as_mut().map_or(0, |c| c.save_state(world)),
        }
    }

    pub(super) fn load(&mut self, world: &mut World, saved: &Saved) -> og_core::Result<()> {
        if let Some(c) = self.capture.as_ref() {
            c.validate_restore(saved.render)?;
        }
        world.restore(&saved.world)?;
        if let Some(c) = self.capture.as_mut() {
            c.restore_state(saved.render);
        }
        Ok(())
    }

    /// [`Probe::frame_rgba`].
    pub(super) fn frame_rgba(&mut self) -> Option<Rgba> {
        self.capture.as_mut()?.frame()
    }
}

impl Stats {
    /// `state().timings` (IDL `ProbeTimings`).
    pub(super) fn timings(&self) -> Value {
        json!({
            "step": self.step_ms,
            "render": self.render_ms,
            "frameMs": self.step_ms + self.render_ms,
            "systems": self.systems_ms.iter().map(|(name, ms)| json!({"name": name, "ms": ms})).collect::<Vec<_>>(),
            "triangles": self.triangles,
            "passes": self.passes_ms.iter().map(|(name, ms)| json!({"name": name, "ms": ms})).collect::<Vec<_>>(),
            "gpuPasses": self.gpu_passes_ms.iter().map(|(name, ms)| json!({"name": name, "ms": ms})).collect::<Vec<_>>(),
        })
    }
}

impl Probe {
    /// [`Probe::snapshot`]: the world, with the renderer's state beside it,
    /// kept under the next id.
    pub(super) fn save_fork(&mut self, world: &World) -> Value {
        let saved = self.host.save(world);
        let id = format!("s{}", self.saves.next_snapshot);
        self.saves.next_snapshot += 1;
        let presentation = self
            .host
            .capture
            .as_ref()
            .and_then(|c| c.presentation_hash(world))
            .map_or_else(String::new, |h| format!("{h:016x}"));
        let info = json!({
            "id": id,
            "tick": saved.tick,
            "hash": format!("{:016x}", saved.hash),
            "bytes": saved.world.len(),
            "presentation": presentation,
        });
        self.saves.snapshots.push_back((
            id,
            Fork {
                saved,
                schedule: self.schedule.clone(),
                paused: self.clock.paused,
                script_paused: self.clock.script_paused,
                replay_until: self.clock.replay_until,
                pointer: self.inject.pointer,
                written: self.out.written.clone(),
                assertions: self.checks.assertions.borrow().clone(),
                expectations: self.checks.expectations.clone(),
                invariants: self.checks.invariants.clone(),
                events: self.checks.events.clone(),
                event_base: self.checks.event_base.clone(),
            },
        ));
        while self.saves.snapshots.len() > MAX_SNAPSHOTS {
            self.saves.snapshots.pop_front();
        }
        info
    }

    pub(super) fn load_fork(&mut self, world: &mut World, id: &str) -> bool {
        let Some((_, fork)) = self.saves.snapshots.iter().find(|(sid, _)| sid == id) else {
            return false;
        };
        if self.host.load(world, &fork.saved).is_err() {
            return false;
        }
        self.schedule.clone_from(&fork.schedule);
        self.clock.paused = fork.paused;
        self.clock.script_paused = fork.script_paused;
        self.clock.replay_until = fork.replay_until;
        self.clock.quit = false;
        self.inject.pointer = fork.pointer;
        self.out.written.clone_from(&fork.written);
        self.checks
            .assertions
            .borrow_mut()
            .clone_from(&fork.assertions);
        self.checks.expectations.clone_from(&fork.expectations);
        self.checks.invariants.clone_from(&fork.invariants);
        self.checks.events.clone_from(&fork.events);
        self.checks.event_base.clone_from(&fork.event_base);
        true
    }
}

impl Saves {
    /// The sweep in flight when it is `desc` from the world at `from` (its
    /// tick and hash), which goes on from the frames it has; else a new one.
    pub(super) fn sweep_job(&mut self, desc: &SweepDesc, from: (u64, u64)) -> SweepJob {
        match self.sweeping.take() {
            Some(job) if job.desc == *desc && job.from == from => job,
            _ => SweepJob {
                desc: desc.clone(),
                from,
                frames: Vec::with_capacity(desc.values.len()),
                waiting: None,
                polls: 0,
            },
        }
    }
}
