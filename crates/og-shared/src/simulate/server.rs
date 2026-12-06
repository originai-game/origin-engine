//! Headless `Authority::Simulate` authoritative world server shard.
//!
//! Decouples the spatial network shard from any specific ECS/physics backend
//! via [`AuthoritativeWorld`], and remains strictly platform-agnostic (zero
//! platform naming; uses generic [`Claims`]).

use crate::config::Config;
use crate::protocol::{
    ACK_WINDOW, Authority, AvatarState, ClientMsg, Hello, MAX_EVENT, MAX_FIELDS, Refusal,
    SECTION_INPUT_COMMAND, ServerMsg, Welcome,
};
use crate::shard::Claims;
use crate::simulate::{AuthoritativeSnapshot, ClientInputFrame, ReplicatedEntityDelta};
use std::collections::{BTreeMap, VecDeque};

/// Result of admitting a player into an [`AuthoritativeWorld`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimAvatarSpawn {
    pub entity_id: u32,
    pub state: AvatarState,
}

/// Snapshot collected from an [`AuthoritativeWorld`] after each fixed tick.
#[derive(Clone, Debug, Default)]
pub struct ReplicatedFrame {
    /// Authoritative state per connected player session.
    pub players: BTreeMap<u64, (u32, AvatarState)>,
    /// Authoritative dynamic non-player entities (NPCs, projectiles, props).
    pub entities: Vec<ReplicatedEntityDelta>,
}

/// Host abstraction for an authoritative simulation world driven by
/// [`SimulateShard`].
pub trait AuthoritativeWorld: Send {
    fn on_player_join(
        &mut self,
        session: u64,
        kind: u32,
        claims: &Claims,
    ) -> Result<SimAvatarSpawn, Refusal>;
    fn on_player_leave(&mut self, session: u64);
    /// Applies one client input frame; never trusts client-proposed positions.
    fn apply_player_input(&mut self, session: u64, input: &ClientInputFrame);
    /// Advances the authoritative simulation by one fixed tick.
    fn step_tick(&mut self, tick: u64);
    /// Exports authoritative quantized states for spatial culling & replication.
    fn collect_replicated(&self, out: &mut ReplicatedFrame);
}

struct SimSession {
    entity_id: u32,
    player: String,
    name: String,
    kind: u32,
    last_input_seq: u32,
    last_propose_seq: u32,
    received: VecDeque<(u32, AvatarState)>,
    out: Vec<Vec<u8>>,
}

/// Headless `Authority::Simulate` shard driving an [`AuthoritativeWorld`].
pub struct SimulateShard<W: AuthoritativeWorld> {
    pub config: Config,
    pub world: W,
    pub tick: u32,
    next_session: u64,
    sessions: BTreeMap<u64, SimSession>,
    frame: ReplicatedFrame,
}

impl<W: AuthoritativeWorld> SimulateShard<W> {
    pub fn new(config: Config, world: W) -> Self {
        Self {
            config,
            world,
            tick: 0,
            next_session: 1,
            sessions: BTreeMap::new(),
            frame: ReplicatedFrame::default(),
        }
    }

    pub fn players(&self) -> usize {
        self.sessions.len()
    }

    /// Admits a client requesting `Authority::Simulate`.
    pub fn hello(&mut self, h: &Hello, claims: Claims) -> Result<u64, (Refusal, String)> {
        if h.engine_build != og_core::build_identity::sim_abi() {
            return Err((
                Refusal::Version,
                "shared-world peers use different simulation ABIs".into(),
            ));
        }
        if h.authority != Authority::Simulate {
            return Err((
                Refusal::Version,
                "this server runs Authority::Simulate; clients must connect with simulate authority"
                    .into(),
            ));
        }
        if claims.world.as_ref().is_some_and(|w| *w != h.world) {
            return Err((
                Refusal::Unauthorized,
                format!("token is not valid for world `{}`", h.world),
            ));
        }
        if !self.config.serves(&h.world) {
            return Err((
                Refusal::NotFound,
                format!("server does not serve world `{}`", h.world),
            ));
        }
        if usize::from(h.fields_len) > MAX_FIELDS {
            return Err((
                Refusal::Invalid,
                format!("at most {MAX_FIELDS} bytes of avatar fields"),
            ));
        }
        if self.sessions.len() >= self.config.max_players {
            return Err((
                Refusal::Full,
                format!("server holds its {} players", self.config.max_players),
            ));
        }

        let sid = self.next_session;
        self.next_session += 1;
        let kind = claims.kind.unwrap_or(h.kind);
        let spawn = self
            .world
            .on_player_join(sid, kind, &claims)
            .map_err(|r| (r, format!("simulation rejected player join: {}", r.code())))?;
        let name = if claims.name.is_empty() {
            claims.player.clone()
        } else {
            claims.name.clone()
        };
        let welcome = ServerMsg::Welcome(Welcome {
            session: sid,
            player: claims.player.clone(),
            name: name.clone(),
            tick: self.tick,
            tick_hz: self.config.tick_hz as u8,
            cell_size: self.config.cell_size as f32,
            max_visible: self.config.max_visible as u16,
            max_event: MAX_EVENT as u16,
            authority: Authority::Simulate,
            resumed: false,
        })
        .to_bytes();

        self.sessions.insert(
            sid,
            SimSession {
                entity_id: spawn.entity_id,
                player: claims.player,
                name,
                kind,
                last_input_seq: 0,
                last_propose_seq: 0,
                received: VecDeque::new(),
                out: vec![welcome],
            },
        );
        Ok(sid)
    }

    pub fn disconnect(&mut self, session: u64) {
        if self.sessions.remove(&session).is_some() {
            self.world.on_player_leave(session);
        }
    }

    pub fn take_out(&mut self, session: u64) -> Vec<Vec<u8>> {
        self.sessions
            .get_mut(&session)
            .map(|s| std::mem::take(&mut s.out))
            .unwrap_or_default()
    }

    /// Processes one client message. Under `Authority::Simulate`, proposed avatar
    /// positions are ignored; only [`SECTION_INPUT_COMMAND`] frames drive simulation.
    pub fn receive(&mut self, session: u64, bytes: &[u8]) -> Result<(), String> {
        let Some(sess) = self.sessions.get(&session) else {
            return Err("no such session".into());
        };
        let msg = ClientMsg::decode(bytes, |s| {
            sess.received
                .iter()
                .find(|(n, _)| *n == s)
                .map(|(_, st)| *st)
        })
        .map_err(|e| e.to_string())?;

        match msg {
            ClientMsg::Hello(_) => return Err("duplicate hello".into()),
            ClientMsg::Propose(p) => {
                let sess = self.sessions.get_mut(&session).unwrap();
                if p.seq > sess.last_propose_seq {
                    sess.last_propose_seq = p.seq;
                    sess.received.push_back((p.seq, p.state));
                    while sess.received.len() > ACK_WINDOW as usize {
                        sess.received.pop_front();
                    }
                }
                // Deliberately ignore p.state! Extract only input command sections.
                for (tag, payload) in &p.sections {
                    if *tag == SECTION_INPUT_COMMAND {
                        let input =
                            ClientInputFrame::from_bytes(payload).map_err(|e| e.to_string())?;
                        if input.input_seq > sess.last_input_seq {
                            sess.last_input_seq = input.input_seq;
                            self.world.apply_player_input(session, &input);
                        }
                    }
                }
            }
            ClientMsg::Ping { time } => {
                let tick = self.tick;
                self.sessions
                    .get_mut(&session)
                    .unwrap()
                    .out
                    .push(ServerMsg::Pong { time, tick }.to_bytes());
            }
            ClientMsg::Leave => self.disconnect(session),
            ClientMsg::Event { .. } | ClientMsg::Object(_) => {}
        }
        Ok(())
    }

    /// Steps the authoritative world by 1 tick and emits spatially culled
    /// [`ServerMsg::AuthoritativeSnapshot`] frames to each connected session.
    pub fn step(&mut self) {
        self.tick += 1;
        self.world.step_tick(u64::from(self.tick));
        self.frame.players.clear();
        self.frame.entities.clear();
        self.world.collect_replicated(&mut self.frame);

        let r = self.config.radius;
        let max_vis = self.config.max_visible;
        let kinds: BTreeMap<u64, u32> = self.sessions.iter().map(|(&s, v)| (s, v.kind)).collect();
        for (&sid, sess) in &mut self.sessions {
            let Some(&(_eid, self_state)) = self.frame.players.get(&sid) else {
                continue;
            };
            let me_cell = self_state.cell;
            let mut visible = Vec::new();
            // Other players in spatial interest radius.
            for (&other_sid, &(other_eid, other_state)) in &self.frame.players {
                if other_sid == sid {
                    continue;
                }
                if near_cell(me_cell, other_state.cell, r) {
                    visible.push(ReplicatedEntityDelta {
                        entity_id: other_eid,
                        kind: kinds.get(&other_sid).copied().unwrap_or(0),
                        removed: false,
                        state: other_state,
                    });
                }
            }
            // Dynamic NPCs / props in spatial interest radius.
            for e in &self.frame.entities {
                if e.removed || near_cell(me_cell, e.state.cell, r) {
                    visible.push(*e);
                }
            }
            if visible.len() > max_vis {
                visible.truncate(max_vis);
            }
            let snap = AuthoritativeSnapshot {
                tick: self.tick,
                ack_input_seq: sess.last_input_seq,
                self_state,
                entities: visible,
            };
            sess.out
                .push(ServerMsg::AuthoritativeSnapshot(snap).to_bytes());
        }
    }

    pub fn session_entity(&self, session: u64) -> Option<u32> {
        self.sessions.get(&session).map(|s| s.entity_id)
    }

    pub fn session_identity(&self, session: u64) -> Option<(&str, &str)> {
        self.sessions
            .get(&session)
            .map(|s| (s.player.as_str(), s.name.as_str()))
    }
}

fn near_cell(a: [i32; 3], b: [i32; 3], r: i32) -> bool {
    (a[0] - b[0]).abs() <= r && (a[2] - b[2]).abs() <= r
}

/// Deterministic 3D AABB wall collider used by [`KinematicColliderWorld`].
#[derive(Clone, Copy, Debug)]
pub struct WallAabb {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// Deterministic reference [`AuthoritativeWorld`] enforcing max movement speed
/// and solid AABB wall collision.
pub struct KinematicColliderWorld {
    pub cell_size: f64,
    pub dt: f64,
    pub max_speed: f64,
    pub player_radius: f64,
    pub walls: Vec<WallAabb>,
    next_entity: u32,
    players: BTreeMap<u64, (u32, [f64; 3], [f32; 3], u16)>,
    pending_inputs: BTreeMap<u64, VecDeque<ClientInputFrame>>,
    pub npcs: Vec<ReplicatedEntityDelta>,
}

impl KinematicColliderWorld {
    pub fn new(cell_size: f64, tick_hz: u32, max_speed: f64) -> Self {
        Self {
            cell_size,
            dt: 1.0 / f64::from(tick_hz.max(1)),
            max_speed,
            player_radius: 0.5,
            walls: Vec::new(),
            next_entity: 1,
            players: BTreeMap::new(),
            pending_inputs: BTreeMap::new(),
            npcs: Vec::new(),
        }
    }

    /// Deterministic kinematic movement + wall slide shared by server & client prediction.
    pub fn step_player_state(
        cell_size: f64,
        dt: f64,
        max_speed: f64,
        radius: f64,
        walls: &[WallAabb],
        state: &mut AvatarState,
        input: &ClientInputFrame,
    ) {
        let mut pos = state.position(cell_size);
        let dx = f64::from(input.move_xy[0]) / 32767.0;
        let dz = f64::from(input.move_xy[1]) / 32767.0;
        let mag = (dx * dx + dz * dz).sqrt().max(1.0);
        let vx = (dx / mag) * max_speed;
        let vz = (dz / mag) * max_speed;

        let next_x = pos[0] + vx * dt;
        if !hits_any_wall([next_x, pos[1], pos[2]], radius, walls) {
            pos[0] = next_x;
        }
        let next_z = pos[2] + vz * dt;
        if !hits_any_wall([pos[0], pos[1], next_z], radius, walls) {
            pos[2] = next_z;
        }
        let yaw = f32::from(input.aim_yaw) / 65536.0 * std::f32::consts::TAU;
        *state = AvatarState::from_world(cell_size, pos, [vx as f32, 0.0, vz as f32], yaw);
    }
}

fn hits_any_wall(pos: [f64; 3], radius: f64, walls: &[WallAabb]) -> bool {
    walls.iter().any(|w| {
        pos[0] + radius > w.min[0]
            && pos[0] - radius < w.max[0]
            && pos[1] + radius > w.min[1]
            && pos[1] - radius < w.max[1]
            && pos[2] + radius > w.min[2]
            && pos[2] - radius < w.max[2]
    })
}

impl AuthoritativeWorld for KinematicColliderWorld {
    fn on_player_join(
        &mut self,
        session: u64,
        _kind: u32,
        _claims: &Claims,
    ) -> Result<SimAvatarSpawn, Refusal> {
        let entity_id = self.next_entity;
        self.next_entity += 1;
        let pos = [0.0, 0.0, 0.0];
        self.players.insert(session, (entity_id, pos, [0.0; 3], 0));
        Ok(SimAvatarSpawn {
            entity_id,
            state: AvatarState::from_world(self.cell_size, pos, [0.0; 3], 0.0),
        })
    }

    fn on_player_leave(&mut self, session: u64) {
        self.players.remove(&session);
        self.pending_inputs.remove(&session);
    }

    fn apply_player_input(&mut self, session: u64, input: &ClientInputFrame) {
        self.pending_inputs
            .entry(session)
            .or_default()
            .push_back(*input);
    }

    fn step_tick(&mut self, _tick: u64) {
        let cell_size = self.cell_size;
        let dt = self.dt;
        let max_speed = self.max_speed;
        let radius = self.player_radius;
        let walls = &self.walls;
        for (&sid, (_eid, pos, vel, yaw)) in &mut self.players {
            let Some(queue) = self.pending_inputs.get_mut(&sid) else {
                *vel = [0.0; 3];
                continue;
            };
            while let Some(input) = queue.pop_front() {
                let mut state = AvatarState::from_world(
                    cell_size,
                    *pos,
                    *vel,
                    f32::from(*yaw) / 65536.0 * std::f32::consts::TAU,
                );
                Self::step_player_state(
                    cell_size, dt, max_speed, radius, walls, &mut state, &input,
                );
                *pos = state.position(cell_size);
                *vel = state.velocity();
                *yaw = state.yaw;
            }
        }
    }

    fn collect_replicated(&self, out: &mut ReplicatedFrame) {
        for (&sid, &(eid, pos, vel, yaw)) in &self.players {
            let state = AvatarState::from_world(
                self.cell_size,
                pos,
                vel,
                f32::from(yaw) / 65536.0 * std::f32::consts::TAU,
            );
            out.players.insert(sid, (eid, state));
        }
        out.entities.extend_from_slice(&self.npcs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Propose;
    use crate::simulate::PredictionRing;

    fn test_hello() -> Hello {
        Hello {
            engine_build: og_core::build_identity::sim_abi().into(),
            token: String::new(),
            world: "arena".into(),
            shape: 0,
            fields_len: 0,
            authority: Authority::Simulate,
            send_hz: 20,
            kind: 0,
            resume: None,
        }
    }

    #[test]
    fn authority_simulate_blocks_wall_clip_and_reconciles_client_prediction() {
        let cfg = Config {
            tick_hz: 20,
            cell_size: 128.0,
            radius: 2,
            ..Config::default()
        };

        let mut world = KinematicColliderWorld::new(cfg.cell_size, cfg.tick_hz, 10.0);
        // Solid wall across x in [2.0, 3.0].
        world.walls.push(WallAabb {
            min: [2.0, -5.0, -10.0],
            max: [3.0, 5.0, 10.0],
        });
        let mut shard = SimulateShard::new(cfg, world);

        let sid = shard
            .hello(
                &test_hello(),
                Claims {
                    player: "p1".into(),
                    name: "Alice".into(),
                    ..Claims::default()
                },
            )
            .unwrap();
        let welcome_msgs = shard.take_out(sid);
        assert_eq!(welcome_msgs.len(), 1);
        match ServerMsg::decode(&welcome_msgs[0]).unwrap() {
            ServerMsg::Welcome(w) => assert_eq!(w.authority, Authority::Simulate),
            other => panic!("expected Welcome, got {other:?}"),
        }

        // Malicious client proposes a teleport past the wall (x = 50.0) while walking right (+X).
        let mut pred_ring = PredictionRing::new();
        let mut client_state = AvatarState::from_world(128.0, [0.0, 0.0, 0.0], [0.0; 3], 0.0);
        let mut last_snap = None;

        for seq in 1..=12u32 {
            let input = ClientInputFrame {
                input_seq: seq,
                client_tick: u64::from(seq),
                buttons: 0,
                move_xy: [32767, 0],
                aim_yaw: 0,
                aim_pitch: 0,
                custom_len: 0,
                custom: [0; 32],
            };
            // Client predicts freely WITHOUT wall knowledge (simulates stale client / cheat attempt).
            let mut pos = client_state.position(128.0);
            pos[0] += 10.0 * (1.0 / 20.0);
            client_state = AvatarState::from_world(128.0, pos, [10.0, 0.0, 0.0], 0.0);
            pred_ring.record(input, client_state);

            let spoofed_state = AvatarState::from_world(128.0, [50.0, 0.0, 0.0], [0.0; 3], 0.0);
            let propose = ClientMsg::Propose(Propose {
                seq,
                base: 0,
                ack_tick: 0,
                ack_bits: 0,
                teleport: true,
                state: spoofed_state,
                sections: vec![input.to_section()],
            });
            shard.receive(sid, &propose.to_bytes()).unwrap();
            shard.step();

            for raw in shard.take_out(sid) {
                if let ServerMsg::AuthoritativeSnapshot(snap) = ServerMsg::decode(&raw).unwrap() {
                    last_snap = Some(snap);
                }
            }
        }

        let snap = last_snap.expect("authoritative snapshot");
        assert_eq!(snap.ack_input_seq, 12);
        let auth_pos = snap.self_state.position(128.0);
        // Server stopped the player strictly in front of the wall at x <= 2.0 - 0.5 = 1.5!
        assert!(
            auth_pos[0] <= 1.51 && auth_pos[0] >= 1.45,
            "authoritative position must stop at wall, got x={}",
            auth_pos[0]
        );

        // Client reconciles using the shared deterministic wall step: error converges < 1e-3 m.
        let walls = shard.world.walls.clone();
        let outcome = pred_ring.reconcile(
            snap.ack_input_seq,
            snap.self_state,
            128.0,
            0.02,
            |st, inp| {
                KinematicColliderWorld::step_player_state(
                    128.0,
                    1.0 / 20.0,
                    10.0,
                    0.5,
                    &walls,
                    st,
                    inp,
                );
            },
        );
        assert!(outcome.corrected);
        let final_pos = outcome.state.position(128.0);
        let residual = (final_pos[0] - auth_pos[0]).abs();
        assert!(
            residual < 1e-3,
            "reconciled position error {residual} must be < 1e-3 m"
        );
    }
}
