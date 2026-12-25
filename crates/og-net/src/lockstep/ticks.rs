use super::*;

impl Lockstep {
    /// At a tick boundary, before tick `tick`: whether it may run.
    /// `snapshot` gives the world's snapshot now, when one is needed (to
    /// start, or for a newcomer).
    pub fn gate(&mut self, cfg: &Config, tick: u64, snapshot: &mut dyn FnMut() -> Vec<u8>) -> Gate {
        self.state_bytes = cfg.state_bytes as usize;
        if let Some((run, at, bytes)) = self.handover.take() {
            if run.shape != cfg.shape {
                self.deferred.clear();
                self.notes.push(format!(
                    "lockstep: the start of tick {at} was refused: its input shape (og.net.shape) differs from this peer's; every peer sets the same one before the room starts"
                ));
                return Gate::Go;
            }
            self.notes.push(format!(
                "lockstep: joined at tick {at} as {} of {} ({} peers running, {})",
                match self.me.and_then(|me| run.open_seat(me)) {
                    Some(s) => format!("player {s}"),
                    None => "a spectator".into(),
                },
                run.players,
                run.running.len(),
                mode_text(&run),
            ));
            let bytes = Rc::new(bytes);
            self.begin(run, at, bytes.clone());
            for (from, d) in std::mem::take(&mut self.deferred) {
                self.message(from, &d);
            }
            return Gate::Restore {
                snapshot: bytes,
                tick: at,
            };
        }
        let Some(me) = self.me else {
            return Gate::Go;
        };
        if !cfg.enabled {
            if self.run.take().is_some() {
                self.notes
                    .push(format!("lockstep: turned off at tick {tick}; the other peers will wait for this one's input"));
            }
            return Gate::Go;
        }
        if self.run.is_none() {
            if self.rejoining {
                // Dropped: the world holds for the authority's, unless
                // every other peer is gone, and only so long: messages lost
                // one way would hold it for ever. It still takes the
                // authority's when it comes, and starts no run of its own.
                if self.peers.len() > 1 {
                    self.say_back();
                    return if self.holds(cfg) {
                        Gate::Wait
                    } else {
                        Gate::Go
                    };
                }
                self.rejoining = false;
            }
            let players = cfg.players.max(1);
            if (self.peers.len() as u32) < players {
                self.full_since = None;
                return Gate::Go;
            }
            if self.authority() != Some(me) {
                // The room is full and the authority's start is on its way:
                // this lobby's ticks would be replaced by its snapshot, so
                // they wait for it (a slow authority must not leave a
                // scripted run's steps spent in a lobby), but only so long
                // (an authority that never starts leaves a free lobby).
                return if self.holds(cfg) {
                    Gate::Wait
                } else {
                    Gate::Go
                };
            }
            self.start(cfg, tick, snapshot());
        }
        self.awake(me);
        if let Some(m) = self.rewind_to.take()
            && m < tick
        {
            match self.ring.get(&m) {
                Some((_, Some(bytes))) => {
                    self.rollbacks += 1;
                    // The ticks from m run again: what they ran with goes,
                    // so an input arriving meanwhile marks nothing stale.
                    self.used.retain(|t, _| *t < m);
                    return Gate::Rewind {
                        snapshot: bytes.clone(),
                        tick: m,
                    };
                }
                _ => self.notes.push(format!(
                    "lockstep: no snapshot of tick {m} to roll back to (the ring holds {:?}); the worlds will differ",
                    self.ring.keys().next()
                )),
            }
        }
        self.judge_held();
        self.watch();
        self.give_up(me);
        if self.run.is_none() {
            // This peer was dropped meanwhile.
            return Gate::Wait;
        }
        if self.authority() == Some(me) {
            let run = self.run.as_ref().expect("running");
            // A newcomer waits for the seats being emptied: one that is a
            // player back after a lost connection may be here before its
            // old seat's drop is agreed, and would find it taken.
            let settled = self.proposals.is_empty()
                && run.seats.iter().all(|h| {
                    h.last()
                        .is_none_or(|l| l.until.is_some() || self.peers.contains_key(&l.peer))
                });
            let newcomers: Vec<u32> = self
                .peers
                .keys()
                .copied()
                .filter(|p| settled && !run.admitted.contains(p) && !self.held_back.contains(p))
                .collect();
            if !newcomers.is_empty() {
                // A newcomer gets a confirmed world: this one when every
                // tick run so far is, else the last final snapshot (the
                // ring's base: in rollback, where a tick runs unconfirmed,
                // every ring entry has one; without one the newcomers wait
                // for the next boundary).
                let world = if self.confirmed_next >= tick && self.rewind_to.is_none() {
                    Some((tick, Rc::new(snapshot())))
                } else {
                    self.ring
                        .iter()
                        .next()
                        .and_then(|(t, (_, b))| Some((*t, b.clone()?)))
                };
                if let Some((at, bytes)) = world {
                    for p in newcomers {
                        self.admit(p, tick, at, &bytes);
                    }
                }
            }
        }
        // With zero input delay (rollback only), this peer's own input for `tick`
        // is committed at the tick boundary before inputs_for(tick) runs.
        if let Some(run) = self.run.as_ref()
            && run.delay == 0
            && tick >= self.frontier
            && !self.own.contains_key(&tick)
        {
            let commands = std::mem::take(&mut self.commands);
            if let Some(seat) = self.me.and_then(|me| run.seat_of(me, tick)) {
                let mut bytes = self.local.clone();
                bytes.extend_from_slice(&commands);
                self.own.insert(tick, bytes.clone());
                self.take_input(tick, seat, bytes);
                self.send_inputs(None);
            }
        }
        self.advance_confirmed();
        let run = self.run.as_ref().expect("running");
        let predict = run.max_prediction.min(u64::from(cfg.budget));
        if tick >= self.confirmed_next.saturating_add(predict) {
            let next = self.confirmed_next;
            let have = self.inputs.get(&next);
            self.waiting_for = (0..run.seats.len())
                .filter(|s| {
                    run.hold(*s, next).is_some()
                        && !have.is_some_and(|m| m.contains_key(&(*s as u32)))
                })
                .map(|s| s as u32)
                .collect();
            self.waits += 1;
            self.stuck_since.get_or_insert(self.now);
            // What the others lack goes again: a lost input message, or a
            // lost acknowledgement, would otherwise hold both sides.
            self.send_inputs(None);
            return Gate::Wait;
        }
        self.waiting_for.clear();
        self.stuck_since = None;
        if tick < self.frontier {
            self.resimulated += 1;
        }
        let used = self.inputs_for(tick);
        self.used.insert(tick, used);
        Gate::Go
    }

    /// Whether this peer still holds its world for the authority's.
    fn holds(&mut self, cfg: &Config) -> bool {
        let since = *self.full_since.get_or_insert(self.now);
        let bound = match cfg.stall_timeout_ms {
            0 => START_HOLD_MS,
            t => u64::from(t),
        };
        let holds = self.now.saturating_sub(since) < bound;
        self.waits += u64::from(holds);
        holds
    }

    fn start(&mut self, cfg: &Config, tick: u64, bytes: Vec<u8>) {
        let players = cfg.players.max(1);
        let delay = if cfg.rollback {
            u64::from(cfg.input_delay_ticks)
        } else {
            u64::from(cfg.input_delay_ticks.max(1))
        };
        let peers: Vec<u32> = self.peers.keys().copied().collect();
        let mut seats = vec![Vec::new(); players as usize];
        for (s, p) in peers.iter().take(players as usize).enumerate() {
            seats[s].push(Hold {
                peer: *p,
                since: tick.saturating_add(delay),
                until: None,
                left: false,
            });
        }
        let run = Run {
            start: tick,
            players,
            delay,
            hash_every: u64::from(cfg.hash_every_ticks),
            max_prediction: if cfg.rollback {
                u64::from(cfg.max_prediction_ticks)
            } else {
                0
            },
            seats,
            running: peers.iter().copied().collect(),
            admitted: peers.iter().copied().collect(),
            stall_timeout: u64::from(cfg.stall_timeout_ms),
            rejoin: cfg.rejoin,
            shape: cfg.shape,
        };
        let msg = start_msg(&run, tick, &bytes, &self.inputs, &self.seat_last);
        self.notes.push(format!(
            "lockstep: started at tick {tick}: {players} seats for peers {peers:?}, input delay {delay}, hashes every {} ticks, {}",
            run.hash_every,
            mode_text(&run),
        ));
        self.begin(run, tick, Rc::new(bytes));
        self.send(None, msg);
    }

    /// Admits `peer` at this peer's boundary `tick`, handing it the
    /// confirmed world `bytes` of tick `at`.
    fn admit(&mut self, peer: u32, tick: u64, at: u64, bytes: &[u8]) {
        let run = self.run.as_mut().expect("running");
        let name = self.names.get(&peer).cloned().unwrap_or_default();
        let was = self.was.get(&peer).copied();
        let free = |h: &Vec<Hold>| h.last().is_none_or(|h| h.until.is_some());
        // With rejoin, a returning player takes back the seat it held (the
        // same peer, the peer it was before its connection was lost, or a
        // newcomer of the same name), else the first free one; without,
        // only a seat nobody held yet.
        let free = if run.rejoin {
            let held = |by: &dyn Fn(&Hold) -> bool| {
                run.seats
                    .iter()
                    .position(|h| free(h) && h.last().is_some_and(by))
            };
            held(&|l| l.peer == peer || was == Some(l.peer))
                .or_else(|| held(&|l| !name.is_empty() && self.names.get(&l.peer) == Some(&name)))
                .or_else(|| run.seats.iter().position(free))
        } else {
            run.seats.iter().position(Vec::is_empty)
        };
        // After every input this peer made already (in rollback a boundary
        // may be a re-simulated one, its inputs sent up to the frontier's):
        // a peer that confirms a tick from `since` needs one sent after
        // the admit.
        let since = tick.max(self.frontier).saturating_add(run.delay);
        if let Some(s) = free {
            run.seats[s].push(Hold {
                peer,
                since,
                until: None,
                left: false,
            });
        }
        self.heard.insert(peer, self.now);
        run.admitted.insert(peer);
        run.running.insert(peer);
        self.acks.insert(peer, at);
        self.notes.push(format!(
            "lockstep: admitted peer {peer} at tick {tick} as {} (from the world of tick {at})",
            match free {
                Some(s) => format!("player {s} from tick {since}"),
                None => "a spectator".into(),
            }
        ));
        self.send(
            None,
            json!({ "k": "admit", "peer": peer, "seat": free, "tick": at, "since": since }),
        );
        let run = self.run.as_ref().expect("running");
        let msg = start_msg(run, at, bytes, &self.inputs, &self.seat_last);
        self.send(Some(peer), msg);
    }

    /// Sends this peer's own inputs the others lack: every input from the
    /// lowest acknowledgement on (at most [`MAX_RESEND`]), to `to` or all.
    pub(super) fn send_inputs(&mut self, to: Option<u32>) {
        if to.is_none() {
            // A peer far behind the others (a stalled one) gets its own
            // message, so the rest are not held to its window.
            let lo = self.acks.values().copied().min().unwrap_or(0);
            let hi = self.acks.values().copied().max().unwrap_or(0);
            if hi - lo > MAX_RESEND / 2 {
                let peers: Vec<u32> = self.acks.keys().copied().collect();
                for p in peers {
                    self.send_inputs(Some(p));
                }
                return;
            }
        }
        let (Some(run), Some(me)) = (self.run.as_ref(), self.me) else {
            return;
        };
        let floor = match to {
            Some(p) => self.acks.get(&p).copied(),
            None => self.acks.values().copied().min(),
        };
        // Every message carries the acknowledgement, inputs or not (a
        // spectator's, or a seated peer's before its first input).
        let mut msg = json!({ "k": "inputs", "a": self.confirmed_next, "e": run.epoch() });
        if let Some(floor) = floor
            && let Some((&first, _)) = self.own.range(floor..).next()
            && let Some(seat) = run.seat_of(me, first)
        {
            let ticks: Vec<String> = self
                .own
                .range(first..)
                .take(MAX_RESEND as usize)
                .enumerate()
                .take_while(|(i, (t, _))| {
                    first.checked_add(*i as u64) == Some(**t) && run.seat_of(me, **t) == Some(seat)
                })
                .map(|(_, (_, b))| base64::encode(b))
                .collect();
            msg["t"] = json!(first);
            msg["s"] = json!(seat);
            msg["h"] = json!(run.hold(seat as usize, first).map(|h| h.since));
            msg["i"] = json!(ticks);
        }
        self.out.push((to, msg, true));
    }

    /// After tick `tick_after - 1` ran (the world's tick is `tick_after`):
    /// on a tick run for the first time, this peer's input for the tick
    /// `inputDelayTicks` on; then the world's hash (from `world`), with its
    /// snapshot where one is kept: in rollback every tick's, for a rewind;
    /// in lockstep only each hash batch's last tick's, for a desync's diff.
    /// Then the hashes of every tick now final.
    pub fn after_tick(&mut self, tick_after: u64, world: &mut dyn TickWorld) {
        let Some(run) = &self.run else { return };
        let ran = tick_after.saturating_sub(1);
        let (delay, every, rollback) = (run.delay, run.hash_every, run.max_prediction > 0);
        if tick_after > self.frontier {
            self.frontier = tick_after;
            let target = ran.saturating_add(delay);
            if !self.own.contains_key(&target) {
                let commands = std::mem::take(&mut self.commands);
                if let Some(seat) = self.me.and_then(|me| run.seat_of(me, target)) {
                    let mut bytes = self.local.clone();
                    bytes.extend_from_slice(&commands);
                    self.own.insert(target, bytes.clone());
                    self.take_input(target, seat, bytes);
                }
                self.send_inputs(None);
            }
            let keep_own =
                tick_after.saturating_sub(KEEP_OWN.saturating_add(delay.saturating_mul(2)));
            self.own.retain(|t, _| *t >= keep_own);
        }
        if rollback || (every > 0 && tick_after.is_multiple_of(every)) {
            let (hash, bytes) = world.snapshot();
            self.ring.insert(tick_after, (hash, Some(Rc::new(bytes))));
        } else if every > 0 {
            self.ring.insert(tick_after, (world.hash(), None));
        }
        self.advance_confirmed();
        // Every tick whose world is final now: confirmed, run with its
        // real inputs, and not marked for a rollback.
        while let Some(h) = self.hashed.checked_add(1) {
            let ok = h <= tick_after
                && h <= self.confirmed_next
                && self.rewind_to.is_none_or(|m| m > h - 1);
            if !ok {
                break;
            }
            self.hashed = h;
            if every == 0 {
                continue;
            }
            let Some((hv, snapshot)) = self.ring.get(&h).cloned() else {
                continue;
            };
            self.finals.insert(h, hv);
            if self.finals.len() > KEEP_FINALS {
                let first = *self.finals.keys().next().expect("non-empty");
                self.finals.remove(&first);
            }
            if let Some(s) = &snapshot {
                self.keep_for_desync(h, s);
            }
            self.mine.insert(h, (hv, snapshot));
            self.batch.push(json!(hex(hv)));
            if h.is_multiple_of(every) && !self.batch.is_empty() {
                let hashes = std::mem::take(&mut self.batch);
                let from = self.batch_from;
                self.batch_from = h + 1;
                self.send(None, json!({ "k": "hash", "from": from, "h": hashes }));
            }
        }
        let hashed = self.hashed;
        self.ring.retain(|t, _| *t >= hashed);
        self.used.retain(|t, _| *t >= hashed);
        // Each seat's last real input stays, for the next prediction, and
        // every input a running peer may lack, for a drop to hand on.
        let floor = self
            .acks
            .values()
            .copied()
            .min()
            .map_or(hashed, |a| a.min(hashed))
            .max(hashed.saturating_sub(CONFIRM_AHEAD));
        self.inputs.retain(|t, _| *t + 1 >= floor);
        let peers: Vec<u32> = self.theirs.keys().copied().collect();
        for p in peers {
            self.compare(p);
        }
        // Snapshots every running peer compared (or the oldest, past the cap) go.
        let me = self.me;
        let others: Vec<u32> = self
            .run
            .as_ref()
            .map(|r| {
                r.running
                    .iter()
                    .copied()
                    .filter(|p| Some(*p) != me)
                    .collect()
            })
            .unwrap_or_default();
        let floor = others
            .iter()
            .map(|p| self.compared.get(p).copied().unwrap_or(0))
            .min();
        let desync_tick = self.desync.as_ref().map(|d| d.tick);
        if let Some(floor) = floor {
            self.mine
                .retain(|t, _| *t > floor || Some(*t) == desync_tick);
        }
        while self.mine.len() > MAX_KEPT {
            let first = *self.mine.keys().next().expect("non-empty");
            self.mine.remove(&first);
        }
        // Past the cap the oldest snapshots go, but not the one a desync's
        // diff compares (the other peer asks for it).
        let mut kept = self.mine.values().filter(|(_, s)| s.is_some()).count();
        if kept > MAX_KEPT_SNAPSHOTS {
            let diffed = self.desync.as_ref().and_then(|d| {
                self.mine
                    .range(d.tick..)
                    .find(|(_, (_, s))| s.is_some())
                    .map(|(t, _)| *t)
            });
            for (t, (_, s)) in self.mine.iter_mut() {
                if kept <= MAX_KEPT_SNAPSHOTS {
                    break;
                }
                if Some(*t) != diffed && s.take().is_some() {
                    kept -= 1;
                }
            }
        }
    }

    /// A pending desync's diff takes the first snapshot kept at or after
    /// its tick: `snapshot`, of final tick `h`.
    fn keep_for_desync(&mut self, h: u64, snapshot: &Rc<Vec<u8>>) {
        if let Some(d) = self.desync.as_mut()
            && d.local.is_none()
            && h >= d.tick
        {
            d.local = Some((h, snapshot.clone()));
            let peer = d.peer;
            self.out
                .push((Some(peer), json!({ "k": "snap?", "t": h }), false));
        }
    }

    /// The probe's `desync` dump: the first divergent tick, the hashes and
    /// the component-level diff of the two snapshots of `snapshotTick`, the
    /// first tick at or after it whose snapshot is kept (in lockstep its
    /// hash batch's last; `null` before any desync).
    pub fn dump(&self) -> Value {
        let Some(d) = &self.desync else {
            return json!({
                "desync": false,
                "running": self.running(),
                "compared": self.compared.iter().map(|(p, t)| json!({ "peer": p, "tick": t })).collect::<Vec<_>>(),
            });
        };
        let player = |peer: u32| {
            self.run
                .as_ref()
                .and_then(|r| r.seat_of(peer, d.tick).or_else(|| r.open_seat(peer)))
        };
        let at = d.local.as_ref().map(|(t, _)| *t);
        let pending = match at {
            Some(t) => format!("waiting for peer {}'s snapshot of tick {t}", d.peer),
            None => format!(
                "waiting for this peer's first snapshot kept at or after tick {}",
                d.tick
            ),
        };
        json!({
            "desync": true,
            "tick": d.tick,
            "snapshotTick": at,
            "local": { "peer": self.me, "player": self.me.and_then(player), "hash": hex(d.local_hash) },
            "remote": { "peer": d.peer, "player": player(d.peer), "hash": hex(d.remote_hash) },
            "diff": d.diff.clone().unwrap_or_else(|| json!({ "pending": pending })),
        })
    }

    /// og.net.status: the room, the seats, who this peer waits for, and
    /// rollback's counts.
    pub fn status(&self) -> Value {
        let run = self.run.as_ref();
        json!({
            "running": self.running(),
            "peer": self.me,
            "peers": self.peers.keys().collect::<Vec<_>>(),
            "startTick": run.map(|r| r.start),
            "players": run.map(|r| r.players),
            "inputDelayTicks": run.map(|r| r.delay),
            "hashEveryTicks": run.map(|r| r.hash_every),
            "rollback": run.map(|r| r.max_prediction > 0),
            "maxPredictionTicks": run.map(|r| r.max_prediction),
            "seats": run.map(|r| r.holds_json()),
            "spectators": run.map(|r| r.running.iter().filter(|p| r.open_seat(**p).is_none()).collect::<Vec<_>>()),
            "waitingFor": self.waiting_for,
            "waits": self.waits,
            "confirmedTick": run.map(|_| self.confirmed_next.saturating_sub(1)),
            "finalTick": run.map(|_| self.hashed),
            "acknowledged": run.and(self.acks.values().copied().min().map(|a| a.saturating_sub(1))),
            "predictedTicks": run.map(|_| self.frontier.saturating_sub(self.confirmed_next)),
            "rollbacks": self.rollbacks,
            "resimulatedTicks": self.resimulated,
            "snapshotBytes": self.ring.values().filter_map(|(_, b)| b.as_ref()).map(|b| b.len()).sum::<usize>(),
            "stalled": self.silent,
            "drops": self.drops,
            "compared": self.compared.iter().map(|(p, t)| json!({ "peer": p, "tick": t })).collect::<Vec<_>>(),
            "desync": self.desync.as_ref().map(|d| json!({ "tick": d.tick, "peer": d.peer })),
        })
    }
}
