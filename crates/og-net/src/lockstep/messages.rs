use super::*;

impl Lockstep {
    pub(super) fn message(&mut self, from: u32, d: &Value) {
        if self.handover.is_some() && d["k"] != "start" {
            if self.deferred.len() < MAX_DEFERRED {
                self.deferred.push((from, d.clone()));
            }
            return;
        }
        match d["k"].as_str().unwrap_or_default() {
            "start" => {
                if self.run.is_some() {
                    return;
                }
                let allowed = if self.rejoining {
                    self.me != Some(from) && self.peers.contains_key(&from)
                } else {
                    self.authority() == Some(from)
                };
                if !allowed {
                    self.notes.push(format!(
                        "lockstep: ignored start from non-authority peer {from}"
                    ));
                    return;
                }
                match parse_start(d) {
                    Ok((run, tick, snapshot, inputs, last)) => {
                        for (t, s, b) in inputs.into_iter().take(MAX_KEPT) {
                            if self.inputs.len() < MAX_KEPT || self.inputs.contains_key(&t) {
                                self.inputs.entry(t).or_default().insert(s, b);
                            }
                        }
                        for (s, t) in last {
                            let e = self.seat_last.entry(s).or_insert(t);
                            *e = (*e).max(t);
                        }
                        self.handover = Some((run, tick, snapshot));
                    }
                    Err(why) => self
                        .notes
                        .push(format!("lockstep: peer {from}'s start was refused: {why}")),
                }
            }
            "admit" => {
                if !self.is_acting_authority(from) {
                    return;
                }
                let (Some(peer), Some(tick), Some(since)) =
                    (u32_of(&d["peer"]), u64_of(&d["tick"]), u64_of(&d["since"]))
                else {
                    return;
                };
                if Some(peer) == self.me {
                    return;
                }
                let Some(run) = self.run.as_mut() else { return };
                if !run.admitted.insert(peer) {
                    return;
                }
                run.running.insert(peer);
                if let Some(seat) = u32_of(&d["seat"]).filter(|s| *s < run.players) {
                    run.seats[seat as usize].push(Hold {
                        peer,
                        since,
                        until: None,
                        left: false,
                    });
                    // A tick from `since` this peer predicted ran without
                    // the seat's new holder (and its og.SeatRejoined).
                    if self.frontier > since {
                        self.mark_wrong(since);
                    }
                }
                self.heard.insert(peer, self.now);
                // The newcomer has none of this peer's inputs from its
                // snapshot's tick on.
                self.acks.insert(peer, tick);
                self.send_inputs(Some(peer));
            }
            "inputs" => {
                if let Some(a) = u64_of(&d["a"])
                    && self.run.as_ref().is_some_and(|r| r.running.contains(&from))
                {
                    let e = self.acks.entry(from).or_insert(a);
                    *e = (*e).max(a);
                }
                let (Some(t0), Some(s), Some(since)) =
                    (u64_of(&d["t"]), u32_of(&d["s"]), u64_of(&d["h"]))
                else {
                    return;
                };
                // Sent after a seat change this peer has not heard yet (an
                // unreliable message overtakes a reliable one): its inputs
                // may confirm a tick the change moves, so they wait for
                // the resend.
                if self
                    .run
                    .as_ref()
                    .is_none_or(|r| u64_of(&d["e"]).is_some_and(|e| e > r.epoch()))
                {
                    return;
                }
                let list = d["i"].as_array().cloned().unwrap_or_default();
                let max_tick = self.frontier.saturating_add(CONFIRM_AHEAD);
                for (i, b) in list.iter().take(MAX_RESEND as usize).enumerate() {
                    let Some(t) = t0.checked_add(i as u64) else {
                        break;
                    };
                    if t > max_tick {
                        break;
                    }
                    if self.inputs.len() >= MAX_KEPT && !self.inputs.contains_key(&t) {
                        break;
                    }
                    // Only the seat's holder at t, in the hold it sent for:
                    // never a dropped peer's inputs from before its drop.
                    let holds = self.run.as_ref().and_then(|r| {
                        r.seats
                            .get(s as usize)?
                            .iter()
                            .find(|h| h.covers(t))
                            .map(|h| h.peer == from && h.since == since)
                    });
                    if holds != Some(true) {
                        continue;
                    }
                    let bytes = b.as_str().and_then(base64::decode).unwrap_or_default();
                    self.take_input(t, s, bytes);
                }
            }
            "drop?" => self.drop_asked(from, d),
            "drop!" => {
                let (Some(s), Some(since), Some(last), Some(t0)) = (
                    u32_of(&d["s"]),
                    u64_of(&d["since"]),
                    u64_of(&d["last"]),
                    u64_of(&d["t"]),
                ) else {
                    return;
                };
                let Some(p) = self.proposals.get_mut(&s).filter(|p| p.since == since) else {
                    return;
                };
                if !p.waiting.remove(&from) {
                    return;
                }
                p.last = p.last.max(last);
                p.low = p.low.min(last);
                for (i, b) in d["i"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(MAX_RESEND as usize)
                    .enumerate()
                {
                    let Some(t) = t0.checked_add(i as u64) else {
                        break;
                    };
                    if t > p.from
                        && t <= last
                        && p.inputs.len() < MAX_KEPT
                        && let Some(bytes) = b.as_str().and_then(base64::decode)
                    {
                        p.inputs.entry(t).or_insert(bytes);
                    }
                }
            }
            "drop" => {
                // Only the acting authority (or a lower peer resolving a
                // partition) may issue drops.
                let trusted = self.is_acting_authority(from)
                    || (self.peers.contains_key(&from) && self.me.is_some_and(|me| from < me));
                if trusted {
                    self.apply_drop(d);
                } else {
                    self.hold(from, d);
                }
            }
            // Heard already ([`Lockstep::on_event`]).
            "back" => {}
            "hash" => {
                let Some(first) = u64_of(&d["from"]) else {
                    return;
                };
                // A peer out of the run, or one whose drop this peer still
                // holds, hashes another world: it takes this one's anew.
                let apart = self
                    .held
                    .iter()
                    .any(|(p, x)| *p == from && x["k"] == "drop");
                if apart || !self.run.as_ref().is_some_and(|r| r.running.contains(&from)) {
                    return;
                }
                let list = d["h"].as_array().cloned().unwrap_or_default();
                let theirs = self.theirs.entry(from).or_default();
                for (i, h) in list.iter().take(MAX_KEPT).enumerate() {
                    let Some(t) = first.checked_add(i as u64) else {
                        break;
                    };
                    if theirs.len() >= MAX_KEPT && !theirs.contains_key(&t) {
                        break;
                    }
                    if let Some(h) = unhex(h) {
                        theirs.insert(t, h);
                    }
                }
                self.compare(from);
            }
            "snap?" => {
                let Some(t) = u64_of(&d["t"]) else { return };
                let sent = self.snap_sent.entry(from).or_insert(0);
                if *sent >= MAX_SNAP_REPLIES {
                    return;
                }
                *sent += 1;
                let answer = match self.mine.get(&t) {
                    Some((_, Some(s))) => json!({ "k": "snap", "t": t, "s": base64::encode(s) }),
                    _ => json!({ "k": "snap", "t": t, "missing": true }),
                };
                self.send(Some(from), answer);
            }
            "snap" => {
                let Some(t) = u64_of(&d["t"]) else { return };
                let Some(ds) = self
                    .desync
                    .as_mut()
                    .filter(|x| x.peer == from && x.local.as_ref().is_some_and(|l| l.0 == t))
                else {
                    return;
                };
                let local = ds.local.as_ref().map(|l| l.1.clone()).expect("filtered");
                match d["s"].as_str().and_then(base64::decode) {
                    Some(bytes) => {
                        ds.diff =
                            Some(match (Snapshot::decode(&local), Snapshot::decode(&bytes)) {
                                (Ok(a), Ok(b)) => diff(&a, &b).into_json(),
                                (Err(e), _) | (_, Err(e)) => json!({ "error": e }),
                            });
                        ds.remote = Some(bytes);
                    }
                    None => {
                        ds.diff = Some(
                            json!({ "error": format!("peer {from} no longer kept its snapshot of tick {t}") }),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    /// Compares what both sides hashed with `peer`, in tick order.
    /// Not while this peer may have been dropped unheard (it just woke):
    /// what it ran past its drop is no desync.
    pub(super) fn compare(&mut self, peer: u32) {
        if self.me.is_some_and(|me| self.stalled(me)) {
            return;
        }
        let Some(theirs) = self.theirs.get_mut(&peer) else {
            return;
        };
        let ticks: Vec<u64> = theirs
            .keys()
            .copied()
            .filter(|t| self.mine.contains_key(t))
            .collect();
        for t in ticks {
            let h = theirs.remove(&t).expect("listed");
            let mine = self.mine[&t].0;
            if mine == h {
                let c = self.compared.entry(peer).or_insert(t);
                *c = (*c).max(t);
                continue;
            }
            if self.desync.is_none() {
                // The diff compares the first snapshot kept at or after
                // the divergent tick: one final now, else the next to be.
                let kept = self
                    .mine
                    .range(t..)
                    .find_map(|(k, (_, s))| Some((*k, s.clone()?)));
                if let Some((k, _)) = &kept {
                    self.out
                        .push((Some(peer), json!({ "k": "snap?", "t": k }), false));
                }
                self.desync = Some(Desync {
                    tick: t,
                    peer,
                    local_hash: mine,
                    remote_hash: h,
                    local: kept,
                    remote: None,
                    diff: None,
                });
                self.desync_event = Some((t, peer, 1));
                self.notes.push(format!(
                    "lockstep: DESYNC at tick {t}: this world hashes {}, peer {peer}'s {}; dump_desync names what differs",
                    hex(mine),
                    hex(h)
                ));
            }
            // After the first divergence everything later differs too.
            theirs.clear();
            break;
        }
    }

    /// Whether every seat occupied at `tick` has its real input for it.
    fn known(&self, tick: u64) -> bool {
        let Some(run) = &self.run else { return true };
        let have = self.inputs.get(&tick);
        (0..run.seats.len()).all(|s| {
            run.hold(s, tick).is_none() || have.is_some_and(|m| m.contains_key(&(s as u32)))
        })
    }

    pub(super) fn advance_confirmed(&mut self) {
        let limit = self.frontier.saturating_add(CONFIRM_AHEAD);
        while self.confirmed_next <= limit && self.known(self.confirmed_next) {
            let Some(next) = self.confirmed_next.checked_add(1) else {
                break;
            };
            self.confirmed_next = next;
        }
    }

    /// The inputs tick `tick` runs with: the real ones, else each seat's
    /// last real input from its holder (empty before the holder's first).
    pub(super) fn inputs_for(&self, tick: u64) -> Vec<Vec<u8>> {
        let run = self.run.as_ref().expect("running");
        let have = self.inputs.get(&tick);
        (0..run.seats.len())
            .map(|s| {
                let seat = s as u32;
                let Some(hold) = run.hold(s, tick) else {
                    return Vec::new();
                };
                if let Some(b) = have.and_then(|m| m.get(&seat)) {
                    return b.clone();
                }
                // A prediction repeats the last state, never its commands.
                let mut b = self
                    .inputs
                    .range(hold.since..tick)
                    .rev()
                    .find_map(|(_, m)| m.get(&seat).cloned())
                    .unwrap_or_default();
                if self.state_bytes > 0 {
                    b.truncate(self.state_bytes);
                }
                b
            })
            .collect()
    }
}
