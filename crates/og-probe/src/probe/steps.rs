//! Running scripts: each step once the one before it is done, the `on` steps
//! beside them, and what each step came to (`steps`).

use super::*;

/// Steps a recording leaves out: they only write files or check, and given
/// again would write over the pictures a replay is compared with; or they
/// hold or move the clock, which a recording's ticks already tell.
#[cfg(not(feature = "publish"))]
const NOT_GIVEN: [&str; 16] = [
    "screenshot",
    "listen",
    "record",
    "describe",
    "get",
    "dump_world",
    "dump_entity",
    "dump_drawn",
    "dump_ui",
    "expect",
    "invariant",
    "pause",
    "resume",
    "advance",
    "quit",
    "help",
];

/// Steps that act on what the screen shows: one that finds nothing there, or
/// that its target refuses, fails the run.
#[cfg(not(feature = "publish"))]
const ON_SCREEN: [&str; 4] = ["ui", "touch_move_to", "move_to_text", "touch"];

/// The most done steps kept between two reads of `steps`.
pub(super) const MAX_DONE: usize = 4096;
const WAIT: &str =
    "wait:<max seconds>:<an expect: form but region, frame and audio> or wait:<seconds>";

/// A script running: several run side by side, each at its own step.
#[derive(Clone, Default)]
pub(crate) struct Script {
    id: u64,
    /// The steps still to do, the one being done first.
    steps: VecDeque<CommandStep>,
    /// The tick it was scheduled at.
    start: u64,
    /// The tick it has got to, with where in the tick: an input step's
    /// events carry the part, so `wait:0.02` keeps its fifth of a tick.
    position: f64,
    /// The tick the step being done began, for one that takes longer than its tick.
    since: Option<u64>,
    /// What `type` still types, each on its tick.
    typing: VecDeque<(u64, InjectedInput)>,
    /// The `on` steps whose expectation has not held yet, in order.
    #[cfg(not(feature = "publish"))]
    armed: Vec<Armed>,
    /// What plays the step being done, with the tick it last played.
    #[cfg(not(feature = "publish"))]
    player: Option<(Box<dyn Player>, u64)>,
    /// What `replay` still gives, and the ticks its recording took.
    #[cfg(not(feature = "publish"))]
    take: Option<(VecDeque<Value>, u64)>,
    /// The first step that fails drops the ones after it.
    strict: bool,
}

/// What plays the game for a step ([`Probe::register_player`]): a driver
/// that goes somewhere, or the game's own. It reaches the game through its
/// input alone.
#[cfg(not(feature = "publish"))]
pub trait Player {
    /// The input of the tick that starts now.
    fn tick(&mut self, world: &mut World) -> Played;
    /// Itself as it is now, for a snapshot.
    fn copy(&self) -> Box<dyn Player>;
}

#[cfg(not(feature = "publish"))]
impl Clone for Box<dyn Player> {
    fn clone(&self) -> Self {
        self.copy()
    }
}

/// A tick of a [`Player`].
#[cfg(not(feature = "publish"))]
pub struct Played {
    pub input: Vec<InjectedInput>,
    /// What it came to, once it is done; its input then lets go of all it held.
    pub done: Option<Result<(), String>>,
}

/// An `on` step waiting for its expectation.
#[cfg(not(feature = "publish"))]
#[derive(Clone)]
pub(crate) struct Armed {
    step: CommandStep,
    when: Vec<String>,
    /// What it runs the first tick `when` holds.
    pub(super) then: CommandStep,
    since: u64,
}

/// A step that is done.
#[derive(Clone)]
pub(crate) struct Done {
    step: String,
    from: u64,
    tick: u64,
    outcome: Result<(), String>,
    /// The files it wrote.
    wrote: Vec<String>,
}

impl Script {
    /// The steps still to do, the `on` steps that wait among them.
    pub(super) fn left(&self) -> usize {
        #[cfg(not(feature = "publish"))]
        let armed = self.armed.len();
        #[cfg(feature = "publish")]
        let armed = 0;
        self.steps.len() + armed
    }

    /// The steps still to do, with those the waiting `on` steps run.
    pub(super) fn upcoming(&self) -> impl Iterator<Item = &CommandStep> {
        #[cfg(not(feature = "publish"))]
        let armed = self.armed.iter().flat_map(|a| [&a.step, &a.then]);
        #[cfg(feature = "publish")]
        let armed = std::iter::empty();
        self.steps.iter().chain(armed)
    }

    /// Whether the steps the pump of tick `now` may run look at the UI. A
    /// plain `wait` that still holds runs none after it; anything else may
    /// end on this tick.
    fn looks_at_ui(&self, commands: &state::Commands, now: u64, rate: u32) -> bool {
        #[cfg(not(feature = "publish"))]
        let armed = !self.armed.is_empty();
        #[cfg(feature = "publish")]
        let armed = false;
        let holds = self.steps.front().is_some_and(|step| {
            let to = match self.since {
                Some(_) => self.position,
                None => self.position + wait_seconds(step).unwrap_or(0.0) * f64::from(rate),
            };
            step.action == "wait" && step.args.len() == 1 && (now as f64) < to.round()
        });
        (armed || !holds) && self.upcoming().any(|step| commands.looks_at_ui(step))
    }

    /// Moves with `Time`, which a restore moved from tick `from` to `to`:
    /// the steps keep their remaining delays.
    pub(super) fn shift(&mut self, from: u64, to: u64) {
        let moved = |tick: u64| (tick + to).saturating_sub(from);
        self.start = moved(self.start);
        self.position += to as f64 - from as f64;
        self.since = self.since.map(moved);
        for (tick, _) in &mut self.typing {
            *tick = moved(*tick);
        }
        #[cfg(not(feature = "publish"))]
        if let Some((_, tick)) = &mut self.player {
            *tick = moved(*tick);
        }
    }

    /// The seconds since it began.
    fn seconds(&self, world: &World) -> f64 {
        let time = world.time();
        (time.tick.saturating_sub(self.start)) as f64 / f64::from(time.rate)
    }

    fn drop_rest(&mut self) {
        self.steps.clear();
        self.typing.clear();
        #[cfg(not(feature = "publish"))]
        self.armed.clear();
    }
}

impl state::Commands {
    /// Whether `step` may look at the UI: all but those known to read the
    /// world or give input alone, as a [`Player`] and a recording do.
    fn looks_at_ui(&self, step: &CommandStep) -> bool {
        let kind = match step.action.as_str() {
            "wait" => step.args.get(1),
            "expect" | "invariant" | "on" => step.args.first(),
            "key_down" | "key_up" | "gamepad" | "intent" | "mouse_move" | "quit" => None,
            #[cfg(not(feature = "publish"))]
            "replay" => None,
            #[cfg(not(feature = "publish"))]
            name if self.plays(name) => None,
            _ => return true,
        };
        kind.is_some_and(|kind| !matches!(kind.as_str(), "state" | "entity" | "event" | "timings"))
    }
}

#[cfg(not(feature = "publish"))]
impl state::Commands {
    /// Whether a [`Player`] plays the action.
    pub(super) fn plays(&self, action: &str) -> bool {
        matches!(
            self.registered.get(action).map(|r| &r.handler),
            Some(Handler::Play(..))
        )
    }

    fn start_player(
        &self,
        world: &mut World,
        step: &CommandStep,
    ) -> Result<Box<dyn Player>, String> {
        match self.registered.get(&step.action).map(|r| r.handler.clone()) {
            Some(Handler::Play(start, _)) => start(world, &step.args),
            _ => Err(format!("`{}` is no longer registered", step.action)),
        }
    }
}

/// `wait`'s seconds.
fn wait_seconds(step: &CommandStep) -> Result<f64, String> {
    step.arg(0, WAIT)?
        .trim()
        .parse()
        .ok()
        .filter(|s: &f64| s.is_finite() && *s >= 0.0)
        .ok_or_else(|| format!("`wait` takes seconds ≥ 0; write `{WAIT}`"))
}

/// Refuses a `wait` that can never work.
pub(super) fn check_wait(step: &CommandStep) -> Result<(), String> {
    wait_seconds(step)?;
    match &step.args[1..] {
        [] => Ok(()),
        #[cfg(not(feature = "publish"))]
        what => every_tick(what, WAIT),
        #[cfg(feature = "publish")]
        _ => Err("a publish build waits for time alone; write `wait:<seconds>`".into()),
    }
}

/// Checks an expectation that is evaluated every tick, for the step `usage` writes.
#[cfg(not(feature = "publish"))]
fn every_tick(what: &[String], usage: &str) -> Result<(), String> {
    crate::expect::parse(what)?;
    if matches!(
        what.first().map(String::as_str),
        Some("region" | "frame" | "audio")
    ) {
        return Err(format!(
            "a region, frame or audio expectation reads a frame or audio buffer, which every tick cannot afford; write `{usage}`"
        ));
    }
    Ok(())
}

impl Probe {
    /// Schedule a script from the current tick, beside the ones that run:
    /// each step runs once the one before it is done. A step whose
    /// arguments can never work refuses the whole script.
    pub fn schedule(&mut self, world: &World, script: &str) -> Result<CommandsReport, ParseError> {
        let steps = command::parse(script)?;
        for (index, step) in steps.iter().enumerate() {
            self.commands
                .check_args(step)
                .map_err(|reason| ParseError {
                    step: index + 1,
                    text: step.to_string(),
                    reason,
                })?;
        }
        // The events its expectations count, from now.
        let watched = steps
            .iter()
            .filter_map(|s| match (s.action.as_str(), s.args.as_slice()) {
                ("expect" | "on", [kind, name, ..]) | ("wait", [_, kind, name, ..])
                    if kind == "event" =>
                {
                    Some(name.split("=>").next().unwrap_or(name))
                }
                _ => None,
            });
        self.checks.watch_events(watched);
        // A script's outputs are its own: one names each file once.
        self.out.written.clear();
        self.out.fresh.clear();
        let time = world.time();
        let warnings = steps
            .iter()
            .filter(|s| !self.commands.knows(&s.action))
            .map(|s| {
                format!(
                    "unknown action '{}'; it is skipped unless registered before its step runs (`help` lists the actions)",
                    s.action
                )
            })
            .collect();
        let report = CommandsReport {
            scheduled: steps.len() as u32,
            until_tick: time.tick + command::least_ticks(&steps, time.rate),
            warnings,
        };
        self.schedule.scheduled += 1;
        self.schedule.scripts.push(Script {
            id: self.schedule.scheduled,
            steps: steps.into(),
            start: time.tick,
            position: time.tick as f64,
            ..Script::default()
        });
        Ok(report)
    }

    /// Run the steps due at the current tick, each script's in order. A
    /// `screenshot` whose frame lands on a later call (the web) holds the
    /// steps after it until it lands.
    pub fn pump(&mut self, world: &mut World) {
        self.timed(Part::Script, |p| p.run_due(world));
    }

    fn run_due(&mut self, world: &mut World) {
        if self
            .schedule
            .shot_waits(world, &mut self.host, &mut self.out)
        {
            return;
        }
        let mut inbox = self.commands.inbox.take().into_iter();
        while !self.stopped() {
            let Some((action, args)) = inbox.next() else {
                break;
            };
            let tick = world.time().tick;
            self.schedule.scheduled += 1;
            let mut one = Script {
                id: self.schedule.scheduled,
                steps: VecDeque::from([CommandStep {
                    at: 0.0,
                    action,
                    args,
                }]),
                start: tick,
                position: tick as f64,
                ..Script::default()
            };
            self.run_script(world, &mut one);
            if one.left() > 0 {
                self.schedule.scripts.push(one);
            }
        }
        if !self.clock.quit {
            self.commands.inbox.requeue(inbox.collect());
        }
        // `advance` pumps again inside a step: the script it is a step of is
        // away meanwhile, and only the others go on.
        let ids: Vec<u64> = self.schedule.scripts.iter().map(|s| s.id).collect();
        for id in ids {
            if self.stopped() {
                break;
            }
            let Some(at) = self.schedule.scripts.iter().position(|s| s.id == id) else {
                continue;
            };
            let mut script = self.schedule.scripts.remove(at);
            self.run_script(world, &mut script);
            if script.left() > 0 {
                let at = self.schedule.scripts.partition_point(|s| s.id < id);
                self.schedule.scripts.insert(at, script);
            } else if let Some(ended) = &mut self.clock.between {
                *ended = script.position;
            }
        }
        if self.clock.between.is_some() && self.steps_left() == 0 {
            self.clock.paused = true;
        }
    }

    /// Whether a check of every tick, or a step the pump of `world`'s tick
    /// may run, looks at the UI: it has to be drawn by then.
    pub fn looks_at_ui(&self, world: &World) -> bool {
        let time = world.time();
        self.checks.invariants.iter().any(|what| {
            !matches!(
                what.first().map(String::as_str),
                Some("state" | "entity" | "event")
            )
        }) || self
            .schedule
            .scripts
            .iter()
            .any(|s| s.looks_at_ui(&self.commands, time.tick, time.rate))
    }

    /// Whether no step runs now: the run quit, or a screenshot waits.
    fn stopped(&self) -> bool {
        self.clock.quit || self.schedule.shot.is_some()
    }

    /// Runs `script`'s steps until one takes longer than this tick.
    fn run_script(&mut self, world: &mut World, script: &mut Script) {
        #[cfg(not(feature = "publish"))]
        self.fire_armed(world, script);
        while !self.stopped() {
            let Some(mut step) = script.steps.front().cloned() else {
                break;
            };
            step.at = script.seconds(world);
            let now = world.time().tick;
            let from = script.since.unwrap_or(now);
            let ran = match step.action.as_str() {
                "wait" => self.wait_step(world, script, &step),
                "type" => self.type_step(world, script, &step),
                #[cfg(not(feature = "publish"))]
                name if self.commands.plays(name) => self.play_step(world, script, &step),
                #[cfg(not(feature = "publish"))]
                "replay" => self.replay_step(world, script, &step),
                #[cfg(not(feature = "publish"))]
                "on" => match Armed::of(&step, now) {
                    Ok(armed) => {
                        self.timeline.step(now, &step);
                        script.steps.pop_front();
                        script.armed.push(armed);
                        self.fire_armed(world, script);
                        continue;
                    }
                    Err(reason) => Some(Err(reason)),
                },
                _ => {
                    #[cfg(not(feature = "publish"))]
                    if step.action == "quit" {
                        self.fail_armed(world, script);
                    }
                    self.inject.stamp = script.stamp(now);
                    let ran = self.execute(world, &step);
                    self.inject.stamp = 0.0;
                    let after = world.time().tick;
                    if after != now {
                        script.position = after as f64;
                    }
                    Some(ran)
                }
            };
            let Some(outcome) = ran else {
                return;
            };
            script.since = None;
            script.steps.pop_front();
            self.done(script, &step, from, world.time().tick, outcome);
        }
        #[cfg(not(feature = "publish"))]
        if script.steps.is_empty() && !self.stopped() {
            self.fail_armed(world, script);
        }
    }

    /// Runs one step that is done on its tick. A check it makes that fails
    /// fails it.
    fn execute(&mut self, world: &mut World, step: &CommandStep) -> Result<(), String> {
        let tick = world.time().tick;
        let checked = self.checks.expectations.len();
        self.timeline.step(tick, step);
        #[cfg(not(feature = "publish"))]
        let given = (!NOT_GIVEN.contains(&step.action.as_str())).then(|| {
            let line = std::iter::once(&step.action).chain(&step.args);
            self.given(tick, "step", json!(line.collect::<Vec<_>>()));
            self.schedule.given.len()
        });
        let acted = self.action(world, step);
        // The input it made comes again with the step itself.
        #[cfg(not(feature = "publish"))]
        if let Some(given) = given {
            self.schedule.given.truncate(given);
        }
        if let Err(reason) = acted {
            // What a player could not have done: the run fails as `go`'s does.
            #[cfg(not(feature = "publish"))]
            if ON_SCREEN.contains(&step.action.as_str()) {
                self.fail_step(tick, step, &reason);
                return Err(reason);
            }
            self.out.note(
                tick,
                true,
                format!("{}s {}: {reason}", step.at, step.action),
            );
            return Err(reason);
        }
        let new = self.checks.expectations.get(checked..).unwrap_or_default();
        match new.iter().find(|r| r.status == Status::Fail) {
            Some(r) => Err(format!("observed {}; {}", r.observed, r.reason)),
            None => Ok(()),
        }
    }

    /// Keeps what `step`, begun at tick `from`, came to at `tick`.
    fn done(
        &mut self,
        script: &mut Script,
        step: &CommandStep,
        from: u64,
        tick: u64,
        outcome: Result<(), String>,
    ) {
        if script.strict && outcome.is_err() {
            script.drop_rest();
        }
        if self.schedule.done.len() >= MAX_DONE {
            self.schedule.done.pop_front();
        }
        self.schedule.done.push_back(Done {
            step: step.to_string(),
            from,
            tick,
            outcome,
            wrote: std::mem::take(&mut self.out.fresh),
        });
    }

    /// `wait`: `None` while it still holds its script.
    fn wait_step(
        &mut self,
        world: &mut World,
        script: &mut Script,
        step: &CommandStep,
    ) -> Option<Result<(), String>> {
        let now = world.time().tick;
        let rate = f64::from(world.time().rate);
        // Held by the script, the clock lets no time pass.
        let held = self.clock.paused && self.clock.script_paused;
        let ticks = match check_wait(step).and_then(|()| wait_seconds(step)) {
            Ok(seconds) => seconds * rate,
            Err(reason) => return Some(self.refuse(now, step, reason)),
        };
        let first = script.since.is_none();
        if first {
            self.timeline.step(now, step);
        }
        let since = *script.since.get_or_insert(now);
        if step.args.len() == 1 {
            if held {
                script.position = now as f64;
                return Some(Ok(()));
            }
            if first {
                let to = script.position + ticks;
                // Seconds written as a tick's time are the tick: the
                // division's error is not a part of one.
                script.position = if (to - to.round()).abs() < 1e-6 {
                    to.round()
                } else {
                    to
                };
            }
            return (now as f64 >= script.position.round()).then_some(Ok(()));
        }
        #[cfg(feature = "publish")]
        return Some(Ok(()));
        #[cfg(not(feature = "publish"))]
        {
            if held {
                let reason = "the script holds the clock (`pause`), so nothing it waits for can change; `resume` first".into();
                return Some(self.refuse(now, step, reason));
            }
            let what = &step.args[1..];
            let limit = ticks.round() as u64;
            if now < since + limit && !self.holds(world, what) {
                return None;
            }
            script.position = now as f64;
            Some(match self.expect_args(world, what, Some(step.at)) {
                Ok(r) if r.status == Status::Pass => {
                    let text = format!("wait: {} held after {} tick(s)", r.expect, now - since);
                    self.out.note(now, false, text);
                    Ok(())
                }
                Ok(r) => {
                    let text = format!("wait: {} did not hold within {limit} tick(s)", r.expect);
                    self.out.note(now, true, text);
                    Err(format!(
                        "it did not hold within {} s; observed {}; {}",
                        limit as f64 / rate,
                        r.observed,
                        r.reason
                    ))
                }
                Err(reason) => self.refuse(now, step, reason),
            })
        }
    }

    /// A step a [`Player`] plays: `None` until it is done. One that fails is
    /// a failed expectation, with a picture of where it was.
    #[cfg(not(feature = "publish"))]
    fn play_step(
        &mut self,
        world: &mut World,
        script: &mut Script,
        step: &CommandStep,
    ) -> Option<Result<(), String>> {
        let now = world.time().tick;
        script.position = now as f64;
        let outcome = if self.clock.paused && self.clock.script_paused {
            Err("the script holds the clock (`pause`), so nothing moves; `resume` first".into())
        } else {
            if script.since.is_none() {
                script.since = Some(now);
                self.timeline.step(now, step);
            }
            match self.play_tick(world, script, step, now) {
                Ok(None) => return None,
                Ok(Some(outcome)) => outcome,
                Err(reason) => Err(reason),
            }
        };
        script.player = None;
        if let Err(reason) = &outcome {
            self.fail_step(now, step, reason);
            if self.host.capture.as_ref().is_some_and(|c| c.has_renderer()) {
                let shot = CommandStep {
                    at: step.at,
                    action: "screenshot".into(),
                    args: vec![format!("{}-failed.png", step.action)],
                };
                let _ = self.execute(world, &shot);
            }
        }
        Some(outcome)
    }

    /// Records a step that could not be done as a failed expectation.
    #[cfg(not(feature = "publish"))]
    fn fail_step(&mut self, tick: u64, step: &CommandStep, reason: &str) {
        let failed = ExpectResult {
            tick,
            at: Some(step.at),
            expect: step.to_string(),
            kind: step.action.clone(),
            status: Status::Fail,
            expected: json!("done"),
            observed: Value::Null,
            reason: reason.to_owned(),
        };
        self.checks
            .record(&mut self.out, &mut self.timeline, failed);
    }

    /// One tick of the step's player, which its first tick starts.
    #[cfg(not(feature = "publish"))]
    fn play_tick(
        &mut self,
        world: &mut World,
        script: &mut Script,
        step: &CommandStep,
        now: u64,
    ) -> Result<Option<Result<(), String>>, String> {
        let (mut player, played) = match script.player.take() {
            Some(playing) => playing,
            None => (self.commands.start_player(world, step)?, u64::MAX),
        };
        // `advance` in another script pumps again: a tick is played once.
        let done = if played == now {
            None
        } else {
            let tick = player.tick(world);
            for event in &tick.input {
                self.given(now, "input", event.to_json());
                if !self.inject.deliver(world, &mut *self.host.input, event) {
                    let text = format!("{}: {} was refused", step.action, event.to_json());
                    self.out.note(now, true, text);
                }
            }
            tick.done
        };
        script.player = Some((player, now));
        Ok(done)
    }

    /// Keeps what the game is given for a later `replay`.
    #[cfg(not(feature = "publish"))]
    pub(super) fn given(&mut self, tick: u64, kind: &str, what: Value) {
        if self.clock.between.is_some() {
            let given = json!({ "tick": tick, "at": self.inject.stamp, kind: what });
            self.schedule.given.push(given);
        }
    }

    /// `replay`: gives the game what a recording holds, each on its tick:
    /// `None` until the ticks it took have passed.
    #[cfg(not(feature = "publish"))]
    fn replay_step(
        &mut self,
        world: &mut World,
        script: &mut Script,
        step: &CommandStep,
    ) -> Option<Result<(), String>> {
        let now = world.time().tick;
        let (mut given, ticks) = match script.take.take() {
            Some(take) => take,
            None => {
                self.timeline.step(now, step);
                match self.read_take(now, step) {
                    Ok(take) => take,
                    Err(reason) => return Some(self.refuse(now, step, reason)),
                }
            }
        };
        let since = *script.since.get_or_insert(now);
        script.position = now as f64;
        while let Some(g) = given.pop_front_if(|g| g["tick"].as_u64() <= Some(now - since)) {
            self.inject.stamp = g["at"].as_f64().unwrap_or(0.0) as f32;
            let done = if let Some(event) = g.get("input") {
                self.given(now, "input", event.clone());
                InjectedInput::from_json(event)
                    .map(|e| {
                        self.inject.deliver(world, &mut *self.host.input, &e);
                    })
                    .ok_or_else(|| format!("{event} is no input"))
            } else {
                let mut parts = (g["step"].as_array().into_iter().flatten())
                    .filter_map(|p| p.as_str().map(str::to_owned));
                let one = CommandStep {
                    at: step.at,
                    action: parts.next().unwrap_or_default(),
                    args: parts.collect(),
                };
                self.execute(world, &one)
                    .map_err(|e| format!("`{one}`: {e}"))
            };
            self.inject.stamp = 0.0;
            if let Err(reason) = done {
                let reason = format!("tick {} of the recording, {reason}", now - since);
                return Some(self.refuse(now, step, reason));
            }
        }
        if now - since >= ticks {
            return Some(Ok(()));
        }
        script.take = Some((given, ticks));
        None
    }

    #[cfg(not(feature = "publish"))]
    fn read_take(&self, now: u64, step: &CommandStep) -> Result<(VecDeque<Value>, u64), String> {
        let path = step.arg(0, "replay:<file>")?;
        if now != 0 {
            return Err("a recording plays from the game's start: make `replay` the first step of a game just opened (`og play quit` closes one)".into());
        }
        let bytes = (self.host.reader.as_ref())
            .and_then(|read| read(path))
            .ok_or_else(|| format!("cannot read '{path}' (a path in the project)"))?;
        let mut take: Value =
            serde_json::from_slice(&bytes).map_err(|e| format!("'{path}': {e}"))?;
        match (take["given"].take(), take["ticks"].as_u64()) {
            (Value::Array(given), Some(ticks)) => Ok((given.into(), ticks)),
            _ => Err(format!(
                "'{path}' is no recording; `og play --save <name>.input.json` writes one"
            )),
        }
    }

    /// `type`: a character every two ticks, the key that types it (a press:
    /// down one tick, up the next, Shift for capitals and symbols) and the
    /// character itself as typed text (og.TextInput), which a text field
    /// inserts; a character no key types (é, 中) is typed text alone.
    /// `None` until the last one's two ticks are over.
    fn type_step(
        &mut self,
        world: &mut World,
        script: &mut Script,
        step: &CommandStep,
    ) -> Option<Result<(), String>> {
        let now = world.time().tick;
        if script.since.is_none() {
            let text = step.args.join(":");
            if text.is_empty() {
                let reason = "missing argument; write `type:<text>`".to_owned();
                return Some(self.refuse(now, step, reason));
            }
            self.timeline.step(now, step);
            script.since = Some(now);
            let mut at = now;
            for c in text.chars() {
                if let Some((key, shift)) = key_for_char(c) {
                    let modifiers = Modifiers {
                        shift,
                        ..Modifiers::default()
                    };
                    let press = InjectedInput::Key {
                        key,
                        action: KeyAction::Press,
                        modifiers,
                        subtick_q15: 0,
                    };
                    script.typing.push_back((at, press));
                }
                let typed = InjectedInput::Text {
                    text: c.to_string(),
                    composing: false,
                };
                script.typing.push_back((at, typed));
                at += 2;
            }
            script.position = at as f64;
        }
        while let Some((_, event)) = script.typing.pop_front_if(|(tick, _)| *tick <= now) {
            #[cfg(not(feature = "publish"))]
            self.given(now, "input", event.to_json());
            if !self.inject.deliver(world, &mut *self.host.input, &event) {
                self.out
                    .note(now, true, format!("type: {} was refused", event.to_json()));
            }
        }
        // A clock the script holds passes no tick: the text goes in whole.
        if self.clock.paused && self.clock.script_paused {
            for (tick, _) in &mut script.typing {
                *tick = now;
            }
            script.position = now as f64;
            if !script.typing.is_empty() {
                return self.type_step(world, script, step);
            }
        }
        (now as f64 >= script.position).then_some(Ok(()))
    }

    /// A step refused as it came up: the reason, noted.
    fn refuse(&mut self, tick: u64, step: &CommandStep, reason: String) -> Result<(), String> {
        self.out.note(
            tick,
            true,
            format!("{}s {}: {reason}", step.at, step.action),
        );
        Err(reason)
    }
}

impl Script {
    /// When its input falls, in ticks from the tick's start: a step run
    /// late happened that many ticks earlier.
    fn stamp(&self, now: u64) -> f32 {
        (self.position - now as f64).clamp(-1.0, 1.0) as f32
    }
}

/// Why `on` cannot run `action`.
#[cfg(not(feature = "publish"))]
pub(super) fn not_at_once(action: &str) -> String {
    format!(
        "`{action}` takes more than its tick; `on` runs a step that is done at once, such as `screenshot`"
    )
}

#[cfg(not(feature = "publish"))]
impl Armed {
    /// An `on` step's expectation and the step it runs, from tick `since`.
    pub(super) fn of(step: &CommandStep, since: u64) -> Result<Armed, String> {
        const USAGE: &str = "on:<an expect: form but region, frame and audio>=><step>";
        let split = step
            .args
            .iter()
            .enumerate()
            .find_map(|(i, a)| a.split_once("=>").map(|(when, then)| (i, when, then)));
        let Some((i, when, then)) = split else {
            return Err(format!("no `=>` before the step to run; write `{USAGE}`"));
        };
        let mut what = step.args[..i].to_vec();
        what.push(when.trim_end().to_owned());
        every_tick(&what, USAGE)?;
        let action = then.trim();
        if matches!(action, "wait" | "on" | "type" | "replay") {
            return Err(not_at_once(action));
        }
        let [then] = &command::parse(action).map_err(|e| e.reason)?[..] else {
            return Err(format!("no step after `=>`; write `{USAGE}`"));
        };
        Ok(Armed {
            step: step.clone(),
            when: what,
            then: CommandStep {
                at: step.at,
                action: then.action.clone(),
                args: step.args[i + 1..].to_vec(),
            },
            since,
        })
    }
}

#[cfg(not(feature = "publish"))]
impl Probe {
    /// Whether an expectation holds now, unrecorded.
    fn holds(&mut self, world: &mut World, what: &[String]) -> bool {
        self.checks.quiet = true;
        let r = self.expect_args(world, what, None);
        self.checks.quiet = false;
        matches!(r, Ok(r) if r.status == Status::Pass)
    }

    /// Runs the `on` steps whose expectation holds now. The game's facts are
    /// read once for all of them, and again after a step that ran.
    fn fire_armed(&mut self, world: &mut World, script: &mut Script) {
        for mut armed in std::mem::take(&mut script.armed) {
            if self.stopped() || !self.holds(world, &armed.when) {
                script.armed.push(armed);
                continue;
            }
            // Recorded as an `expect` step's is.
            armed.then.at = script.seconds(world);
            let _ = self.expect_args(world, &armed.when, Some(armed.then.at));
            let outcome = self.execute(world, &armed.then);
            self.checks.facts = None;
            self.done(script, &armed.step, armed.since, world.time().tick, outcome);
        }
        self.checks.facts = None;
    }

    /// The script is over: an `on` step still waiting never held, a failed
    /// expectation.
    fn fail_armed(&mut self, world: &mut World, script: &mut Script) {
        self.fire_armed(world, script);
        for armed in std::mem::take(&mut script.armed) {
            const NEVER: &str = "it never held before the script's last step was done; write `on` before the steps that make it hold";
            self.checks.quiet = true;
            let last = self.expect_args(world, &armed.when, Some(script.seconds(world)));
            self.checks.quiet = false;
            self.checks.facts = None;
            let reason = match last {
                Ok(mut r) => {
                    r.status = Status::Fail;
                    r.reason = NEVER.into();
                    let observed = r.observed.clone();
                    self.checks.record(&mut self.out, &mut self.timeline, r);
                    format!("{NEVER}; observed {observed}")
                }
                Err(reason) => reason,
            };
            self.done(
                script,
                &armed.step,
                armed.since,
                world.time().tick,
                Err(reason),
            );
        }
    }

    /// `steps`: schedules `script`, whose first failing step drops the ones
    /// after it, and answers the steps left and those done since the last
    /// call: `{ tick, rate, left, done: [{ step, from, tick, ok, reason, wrote }] }`,
    /// `wrote` the names of the files it wrote. With `hold` the clock stands
    /// from then on whenever no step is left: scripts given one after
    /// another play as one, and `given` is what the game was given since,
    /// for `replay`. A malformed script is `{ refused }` and
    /// schedules nothing.
    pub fn steps(&mut self, world: &World, script: Option<&str>, hold: bool) -> Value {
        if hold && self.clock.between.is_none() {
            self.clock.between = Some(world.time().tick as f64);
        }
        if let Some(script) = script {
            if let Err(err) = self.schedule(world, script) {
                return json!({ "refused": err.to_string() });
            }
            if let Some(script) = self.schedule.scripts.last_mut() {
                script.strict = true;
                if let Some(ended) = self.clock.between {
                    if (ended - script.position).abs() < 1.0 {
                        script.position = ended;
                    }
                    self.clock.paused = self.clock.script_paused;
                }
            }
        }
        let done: Vec<Value> = std::mem::take(&mut self.schedule.done)
            .into_iter()
            .map(|d| {
                json!({
                    "step": d.step,
                    "from": d.from,
                    "tick": d.tick,
                    "ok": d.outcome.is_ok(),
                    "reason": d.outcome.err().unwrap_or_default(),
                    "wrote": d.wrote,
                })
            })
            .collect();
        let time = world.time();
        let given = std::mem::take(&mut self.schedule.given);
        json!({
            "tick": time.tick,
            "rate": time.rate,
            "left": self.steps_left(),
            "done": done,
            "given": given,
        })
    }
}
