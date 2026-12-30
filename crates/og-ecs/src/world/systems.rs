//! System schedule registration, ordering, execution ([`World::step`]), and command application.

use super::{LAST_TICK, PENDING, World};
use crate::reactive::{HookEvent, Slot};
use crate::registry::SchemaId;
use crate::schedule::{Command, System, SystemContext, SystemDesc, SystemInfo};
use og_core::{Error, ErrorKind, Result, Time, TimeScale};

impl World {
    // ---- schedule ---------------------------------------------------------

    /// Adds a system at the end of the schedule. Refused, with the type and
    /// field named, when a query writes or reads a component the system did
    /// not declare, a declared name is unknown, or the name is taken.
    pub fn add_system<F>(&mut self, desc: SystemDesc, run: F) -> Result<()>
    where
        F: Fn(&mut SystemContext<'_>) -> Result<()> + Send + 'static,
    {
        self.push_system(desc, Box::new(run), None)
    }

    /// [`Self::add_system`] with a run condition: before each tick's run
    /// (after the systems before it, so it sees what they wrote) `condition`
    /// is called with the system's declarations as read-only access, and the
    /// system runs only when it answers true. A skipped run is not a run:
    /// change filters keep reading from the last one.
    pub fn add_system_if<C, F>(&mut self, desc: SystemDesc, condition: C, run: F) -> Result<()>
    where
        C: Fn(&mut SystemContext<'_>) -> Result<bool> + Send + 'static,
        F: Fn(&mut SystemContext<'_>) -> Result<()> + Send + 'static,
    {
        self.push_system(desc, Box::new(run), Some(Box::new(condition)))
    }

    /// Widens scheduled system `system`'s declarations by `writes` (type
    /// names; a write implies a read): a module whose system touches a type
    /// registered only once a game uses it (og.nav's `og.Crowd`) grants it
    /// then, so a world that never uses the type keeps its type table.
    /// Refused, naming the system or type, for an unknown one, and for a
    /// write to Time or og.TimeScale.
    pub fn grant(&mut self, system: &str, writes: &[&str]) -> Result<()> {
        let mut ids = Vec::with_capacity(writes.len());
        for &n in writes {
            let id = self.registry.id_by_name(n).map_err(|_| {
                Error::new(
                    ErrorKind::NotFound,
                    format!("system '{system}' is granted unknown type '{n}'"),
                )
            })?;
            if id == self.time_id || id == self.scale_id {
                return Err(Error::new(
                    ErrorKind::Access,
                    format!("system '{system}' cannot be granted a write to '{n}'"),
                ));
            }
            ids.push(id);
        }
        let s = self
            .systems
            .iter_mut()
            .find(|s| s.name == system)
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::NotFound,
                    format!("no system named '{system}' is scheduled"),
                )
            })?;
        for list in [&mut s.writes, &mut s.reads] {
            list.extend(&ids);
            og_core::sort::sort(list);
            list.dedup();
        }
        if let Some(c) = s.condition.as_mut() {
            c.0.reads.extend(&ids);
            og_core::sort::sort(&mut c.0.reads);
            c.0.reads.dedup();
        }
        Ok(())
    }

    fn push_system(
        &mut self,
        desc: SystemDesc,
        run: crate::schedule::SystemFn,
        condition: Option<crate::reactive::ConditionFn>,
    ) -> Result<()> {
        let filters: Vec<String> = desc
            .queries
            .iter()
            .flat_map(|q| q.changed.iter().chain(&q.added).chain(&q.removed).cloned())
            .collect();
        let read_only = SystemDesc {
            name: desc.name.clone(),
            reads: desc.reads.iter().chain(&desc.writes).cloned().collect(),
            ..SystemDesc::default()
        };
        let mut system = System::resolve(self, desc, run)?;
        if let Some(condition) = condition {
            let access = System::resolve(self, read_only, Box::new(|_| Ok(())))?;
            system.condition = Some(Box::new((access, condition)));
        }
        for name in filters {
            let id = self.registry.id_by_name(&name)?;
            self.track(id)?;
        }
        self.systems.push(system);
        Ok(())
    }

    /// System names in run order.
    pub fn systems(&self) -> Vec<&str> {
        self.systems.iter().map(|s| s.name.as_str()).collect()
    }

    /// Places an installed system immediately before another. Engine modules
    /// registered lazily use this to feed the same tick's physics step.
    pub fn move_system_before(&mut self, name: &str, before: &str) -> Result<()> {
        let index = |name: &str| {
            self.systems
                .iter()
                .position(|s| s.name == name)
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::NotFound,
                        format!("no system named '{name}' is scheduled"),
                    )
                })
        };
        let (from, to) = (index(name)?, index(before)?);
        if from != to {
            let system = self.systems.remove(from);
            self.systems
                .insert(if from < to { to - 1 } else { to }, system);
        }
        Ok(())
    }

    /// Every system in run order: its name, its declared reads and writes
    /// (type names in id order; `reads` excludes what `writes` lists), its
    /// queries, and how many entities its queries matched when it last ran.
    pub fn system_info(&self) -> Vec<SystemInfo> {
        self.systems
            .iter()
            .map(|s| {
                let name = |id: &SchemaId| self.registry.name(*id).to_owned();
                SystemInfo {
                    name: s.name.clone(),
                    reads: s
                        .reads
                        .iter()
                        .filter(|id| s.writes.binary_search(id).is_err())
                        .map(name)
                        .collect(),
                    writes: s.writes.iter().map(name).collect(),
                    queries: s.desc_queries.clone(),
                    matched: s.matched.iter().sum(),
                    query_matched: s.matched.clone(),
                    last_tick: s.last_tick,
                    start: s.start,
                    ms: s.ms,
                    total_ms: s.total_ms,
                    runs: s.runs,
                }
            })
            .collect()
    }

    /// Every timed system's name and the milliseconds of its last run, in
    /// run order: [`World::system_info`]'s `name` and `ms` without the
    /// declarations it copies, for a reader of every frame (the probe's
    /// `state().timings.systems`).
    pub fn system_ms(&self) -> Vec<(String, f64)> {
        self.systems
            .iter()
            .filter_map(|s| s.ms.map(|ms| (s.name.clone(), ms)))
            .collect()
    }

    /// Calls `f` with each system that ran at tick `tick` and its
    /// milliseconds, in run order, copying nothing: the per-frame reader's
    /// [`World::system_ms`].
    pub fn each_system_ms(&self, tick: u64, mut f: impl FnMut(&str, f64)) {
        self.each_system_span(tick, |name, _, ms| f(name, ms));
    }

    /// Benchmark reader: same runs, including their start on the host clock.
    pub fn each_system_span(&self, tick: u64, mut f: impl FnMut(&str, f64, f64)) {
        for s in &self.systems {
            if s.last_tick == Some(tick)
                && let (Some(start), Some(ms)) = (s.start, s.ms)
            {
                f(&s.name, start, ms);
            }
        }
    }

    /// Times every system's run (with its commands applied) with `clock`,
    /// wall-clock milliseconds from any origin, reported by
    /// [`World::system_info`]; `None` stops timing. Measurement only: no
    /// system reads the clock, so the simulation and its hash never depend
    /// on it.
    pub fn set_clock(&mut self, clock: Option<fn() -> f64>) {
        self.clock = clock;
    }

    /// Entities each query of `system` matches now, in query order.
    /// The systems that ran but whose queries never matched an entity on a
    /// tick they ran, in run order, each with the smallest set of the
    /// components its queries require that no archetype the world made
    /// has ever held together (by type name in id order; empty when every
    /// required set has an archetype, which then never held an entity while
    /// the system ran, or which its `without` excludes). Systems whose
    /// queries require no component (resource-only ones) are left out.
    pub fn never_matched(&self) -> Vec<(String, Vec<String>)> {
        self.systems
            .iter()
            .filter(|s| s.last_tick.is_some() && !s.ever_matched)
            .filter(|s| !s.queries.is_empty() && s.queries.iter().all(|q| !q.required.is_empty()))
            .map(|s| {
                let apart = s
                    .queries
                    .iter()
                    .map(|q| self.apart(&q.required))
                    .filter(|a| !a.is_empty())
                    .min_by_key(Vec::len)
                    .unwrap_or_default();
                let names = apart
                    .iter()
                    .map(|id| self.registry.name(*id).to_owned())
                    .collect();
                (s.name.clone(), names)
            })
            .collect()
    }

    /// The smallest subset of `required` no archetype holds all of (the
    /// first in subset order among the smallest), or empty when one holds
    /// them all. Past 16 components, the whole set when none holds it.
    fn apart(&self, required: &[SchemaId]) -> Vec<SchemaId> {
        let held = |set: &[SchemaId]| {
            self.archetypes
                .iter()
                .any(|a| set.iter().all(|id| a.has(*id)))
        };
        if held(required) {
            return Vec::new();
        }
        let n = required.len();
        if n > 16 {
            return required.to_vec();
        }
        let mut masks: Vec<u32> = (1..(1u32 << n)).collect();
        masks.sort_by_key(|m| (m.count_ones(), *m));
        for m in masks {
            let set: Vec<SchemaId> = (0..n)
                .filter(|b| m & (1 << b) != 0)
                .map(|b| required[b])
                .collect();
            if !held(&set) {
                return set;
            }
        }
        required.to_vec()
    }

    fn sync_plans_and_counts(&mut self, i: usize) {
        let structural = self.structural;
        let restores = self.restores;
        let total = self.archetypes.len();
        let need_counts = self.systems[i].matched_at != Some(structural);
        let plans_len = self.systems[i].query_plans.len();
        for q_idx in 0..plans_len {
            let (need_reset, start) = {
                let plan = &self.systems[i].query_plans[q_idx];
                let reset = plan.restore_epoch != restores || plan.scanned_archetypes > total;
                (reset, if reset { 0 } else { plan.scanned_archetypes })
            };
            if need_reset {
                let plan = &mut self.systems[i].query_plans[q_idx];
                plan.matched.clear();
                plan.scanned_archetypes = 0;
                plan.restore_epoch = restores;
            }
            if start < total {
                let access = self.systems[i].query_plans[q_idx].access.clone();
                let mut added = Vec::new();
                for (idx, arch) in self.archetypes.iter().enumerate().take(total).skip(start) {
                    if access.matches(arch) {
                        added.push(idx);
                    }
                }
                let plan = &mut self.systems[i].query_plans[q_idx];
                plan.matched.extend(added);
                plan.scanned_archetypes = total;
            }
            if need_counts {
                let count: usize = self.systems[i].query_plans[q_idx]
                    .matched
                    .iter()
                    .map(|&idx| self.archetypes[idx].len())
                    .sum();
                self.systems[i].matched[q_idx] = count;
            }
        }
        if need_counts {
            self.systems[i].matched_at = Some(structural);
        }
    }

    /// Whether the next [`World::step`] completes a tick a snapshot was taken
    /// in: that tick has started already.
    pub fn resumes(&self) -> bool {
        self.resume.is_some()
    }

    /// Runs one fixed tick: delivers pending events, runs every system in
    /// order (applying each system's commands when it returns), then advances
    /// `Time`. A system error stops the tick and is returned with the tick and
    /// the system named; the world is left as it was when the system failed
    /// (earlier systems' effects stay; restore a snapshot to undo them).
    ///
    /// The first step after restoring a snapshot a system took mid-tick
    /// completes that snapshot's tick instead: it runs the systems after
    /// the one that took it, with the tick's events as they were, then
    /// advances `Time`, as the tick that saved went on.
    pub fn step(&mut self) -> Result<()> {
        let resumed = self.resume.take();
        if resumed.is_none() {
            for queue in &mut self.events {
                let queue = queue.get_mut();
                std::mem::swap(&mut queue.current, &mut queue.pending);
                queue.pending.clear();
            }
            self.begin_tick_changes();
            self.begin_transitions();
        }
        let tick = self.time().tick;
        LAST_TICK.store(tick, std::sync::atomic::Ordering::Relaxed);
        let slots = self.slots();
        let mut first = 0;
        if let Some(k) = resumed {
            // The saver returned: its writes are compared and its run
            // recorded as its return would have.
            first = slots.len();
            if let Some(saver) = k.checked_sub(1).filter(|&i| i < self.systems.len()) {
                let writes = std::mem::take(&mut self.systems[saver].writes);
                self.diff(Some(&writes), self.reactive.change_tick);
                self.systems[saver].writes = writes;
                self.systems[saver].last_run = self.reactive.change_tick;
                if let Some(p) = slots.iter().position(|s| *s == Slot::Run(saver)) {
                    first = p + 1;
                }
            }
        }
        self.reactive.in_step = true;
        let ran = self.run_slots(&slots[first..], tick);
        self.reactive.in_step = false;
        ran?;
        self.reactive.transitions.clear();
        let time = self.time();
        if let Ok(scale) = self.resource_mut::<TimeScale>() {
            scale.end_tick(&time);
        }
        if self.time_groups().is_some_and(|g| g.stopped()) {
            self.resource_mut::<og_core::TimeGroups>()?.end_tick();
        }
        self.resource_mut::<Time>()?.advance();
        Ok(())
    }

    /// Runs a tick's steps in order (see [`crate::reactive`]).
    fn run_slots(&mut self, slots: &[Slot], tick: u64) -> Result<()> {
        let mut commands = Vec::new();
        for slot in slots {
            let i = match *slot {
                Slot::Set(k) => {
                    let t = self.reactive.transitions[k];
                    self.reactive.states[t.state].current = t.to;
                    continue;
                }
                Slot::Run(i) => i,
            };
            if !self.in_its_state(i) {
                continue;
            }
            let holds = self.condition_holds(i).map_err(|err| {
                err.context(format!(
                    "tick {tick}, run condition of system '{}'",
                    self.systems[i].name
                ))
            })?;
            if !holds {
                continue;
            }
            // Sync incremental query plans and update archetype counts only when
            // structure or archetype count changed.
            self.sync_plans_and_counts(i);
            if self.systems[i].matched.iter().any(|&n| n > 0) {
                self.systems[i].ever_matched = true;
            }
            self.systems[i].last_tick = Some(tick);
            self.reactive.change_tick += 1;
            let this_run = self.reactive.change_tick;
            let t0 = self.clock.map(|now| now());
            let result = {
                let system = &self.systems[i];
                let mut ctx = SystemContext::new(self, system, &mut commands);
                (system.run)(&mut ctx)
            };
            let writes = std::mem::take(&mut self.systems[i].writes);
            self.diff(Some(&writes), this_run);
            self.systems[i].writes = writes;
            self.systems[i].last_run = this_run;
            let failed = match result {
                Err(err) => Some(err),
                Ok(()) => self.apply(&mut commands).err(),
            };
            if let (Some(now), Some(t0)) = (self.clock, t0) {
                let ms = (now() - t0).max(0.0);
                let s = &mut self.systems[i];
                s.start = Some(t0);
                s.ms = Some(ms);
                s.total_ms += ms;
                s.runs += 1;
            }
            if let Some(err) = failed {
                let err = err.context(format!("tick {tick}, system '{}'", self.systems[i].name));
                self.discard(&mut commands);
                return Err(err);
            }
        }
        Ok(())
    }

    /// Applies a system's (or a hook's) commands in order, running the
    /// hooks they set off; on error the rest stay in `commands`.
    pub(crate) fn apply(&mut self, commands: &mut Vec<Command>) -> Result<()> {
        let mut drained = std::mem::take(commands).into_iter();
        while let Some(command) = drained.next() {
            let result = match command {
                Command::Spawn(e, components) => {
                    let types: Vec<SchemaId> = components.iter().map(|(id, _)| *id).collect();
                    self.place(e, components);
                    self.fire(HookEvent::Add, e, &types)
                }
                Command::Insert(e, id, bytes) => self.insert_bytes(e, id, &bytes),
                Command::Remove(e, id) => self.remove_id(e, id),
                Command::Name(e, name) => {
                    // As a name given between ticks: refused (taken, or
                    // the entity gone), it is not given.
                    let _ = self.set_name(e, &name);
                    Ok(())
                }
                Command::State(state, value) => {
                    let s = &mut self.reactive.states[state];
                    s.pending = (value != s.current).then_some(value);
                    Ok(())
                }
                Command::Despawn(e) => {
                    if self.is_alive(e) {
                        self.despawn(e)
                    } else {
                        Ok(()) // despawning twice in one tick is not an error
                    }
                }
                Command::Run(f) => f(self),
            };
            if let Err(err) = result {
                commands.extend(drained);
                return Err(err);
            }
        }
        Ok(())
    }

    /// Drops unapplied commands, freeing entities they reserved.
    pub(crate) fn discard(&mut self, commands: &mut Vec<Command>) {
        for command in commands.drain(..) {
            if let Command::Spawn(e, _) = command {
                let entities = self.entities.get_mut();
                if entities.locations[e.index() as usize].archetype == PENDING {
                    let _ = entities.alloc.free(e.0);
                }
            }
        }
    }
}
