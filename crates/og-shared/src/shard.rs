//! One world server's state, with no IO: the server
//! hands it what each connection said and takes what to send each one.
//!
//! Each tick ([`Shard::step`], `tickHz` a second) it lets lingering avatars
//! go, rebuilds the interest grid, and for every connected client:
//!
//! - every [`REFRESH_TICKS`] ticks (staggered by session), picks its set:
//!   the avatars of its world within `radius` cells of its own (on x and
//!   z), and those already in the set within `radius + 1` (hysteresis),
//!   nearest first, at most `maxVisible` (members count as a little nearer,
//!   so the set does not churn at its edge); on the other ticks only a
//!   member whose avatar went leaves;
//! - sends `leave` for each that left the set and `enter`, whole, for each
//!   that came in;
//! - raises each member's priority by its rank's weight (the nearest 16 by
//!   1, the next 24 by ½, the rest by ¼: 20, 10 and 5 updates a second at
//!   20 Hz) and writes, highest first, those at 1 or more into the
//!   snapshot until its share of `bytesPerSecond` is spent (Tribes 2's
//!   accumulator); one that did not fit keeps its priority and goes first
//!   next time;
//! - writes each as a delta over its baseline (protocol.rs's rule), and
//!   leaves out one with nothing new.
//!
//! A proposal is checked before it is taken: inside the bounds, a velocity
//! the kind may have, the game's field bytes the hello named, and a move
//! no longer than the avatar's movement credit, which grows by `maxSpeed`
//! a second up to half a second's worth (so proposals that arrive bunched
//! pass, and a steady speed past `maxSpeed` does not). A teleport skips the
//! credit when the teleport policy allows. A refused proposal is not taken,
//! and the client hears a `correct` with the last state taken (at most four
//! a second).
//!
//! Under `"authority": "simulate"` no proposed place is taken but an
//! avatar's first and a teleport the policy allows. The shard hands each
//! proposal's input to its [`Simulator`], steps it once a tick and takes
//! every avatar's state from it; the state a proposal carries is the
//! client's prediction, and one further from the server's than the avatar
//! goes in two ticks at its top speed is answered with a `correct` (as
//! often at most). The game's fields and an orientation past the yaw are
//! the client's still.

use crate::config::{Config, TeleportPolicy};
use crate::protocol::{
    ACK_WINDOW, Authority, AvatarState, ClientMsg, Enter, Hello, Input, MAX_EVENT, MAX_FIELDS,
    ObjectOp, Propose, Refusal, SECTION_INPUT, ServerMsg, SharedObject, SnapshotHead, Welcome,
    mask,
};
use crate::sim::{EcsSimulator, Pose, Simulator};
use crate::view::{acked, baseline_index};
use crate::wire::Writer;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::hash::{BuildHasherDefault, Hasher};

/// FxHash's mix (rustc's hasher): keys here are random session ids and small
/// integers, never chosen by a client, so a fast unkeyed hash is enough.
#[derive(Default, Clone, Copy)]
struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(u64::from(*b));
        }
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(u64::from(v));
    }
    fn write_i32(&mut self, v: i32) {
        self.write_u64(u64::from(v as u32));
    }
}

type Fast<K, V> = HashMap<K, V, BuildHasherDefault<Mix>>;

/// Who a verified token says the client is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Claims {
    /// The player's opaque, game-scoped id.
    pub player: String,
    /// The display name; the player id when empty.
    pub name: String,
    /// The avatar kind the token fixes, over the hello's.
    pub kind: Option<u32>,
    /// The only world the token is good for.
    pub world: Option<String>,
}

/// Counters for metrics and the load test.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub joins: u64,
    pub refusals: u64,
    pub proposals: u64,
    pub rejected: u64,
    pub corrections: u64,
    pub events: u64,
    pub enters: u64,
    pub leaves: u64,
    pub updates: u64,
    pub ops: u64,
    pub ops_refused: u64,
}

/// A change to the shared objects, for a store to keep ([`Shard::take_changes`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Put { world: String, object: SharedObject },
    Remove { world: String, key: String },
}

/// One world's shared objects, by key, and the keys in each cell (x, z).
#[derive(Default)]
struct Objects {
    by_key: BTreeMap<String, SharedObject>,
    cells: HashMap<(i32, i32), BTreeSet<String>>,
}

impl Objects {
    fn put(&mut self, o: SharedObject) {
        if let Some(old) = self.by_key.get(&o.key) {
            let c = (old.place.cell[0], old.place.cell[2]);
            if let Some(set) = self.cells.get_mut(&c) {
                set.remove(&o.key);
            }
        }
        self.cells
            .entry((o.place.cell[0], o.place.cell[2]))
            .or_default()
            .insert(o.key.clone());
        self.by_key.insert(o.key.clone(), o);
    }

    fn remove(&mut self, key: &str) -> Option<SharedObject> {
        let o = self.by_key.remove(key)?;
        if let Some(set) = self.cells.get_mut(&(o.place.cell[0], o.place.cell[2])) {
            set.remove(key);
        }
        Some(o)
    }
}

/// Maximum shared objects stored in a single world.
const MAX_OBJECTS_PER_WORLD: usize = 4096;
/// Maximum distinct worlds holding shared objects.
const MAX_OBJECT_WORLDS: usize = 1024;
/// Maximum queued outbound messages per connected viewer.
const MAX_VIEWER_OUT: usize = 256;
/// Maximum remembered disconnect positions for `TeleportPolicy::None`.
const MAX_LAST_STATES: usize = 16_384;
/// Maximum client pings answered per second per session.
const PINGS_PER_SECOND: f32 = 4.0;

fn near(a: [i32; 3], b: [i32; 3], r: i32) -> bool {
    (i64::from(a[0]) - i64::from(b[0])).abs() <= i64::from(r)
        && (i64::from(a[2]) - i64::from(b[2])).abs() <= i64::from(r)
}

struct Avatar {
    world: u32,
    /// The world's name (shared objects are kept by it, past its last member).
    world_name: String,
    player: String,
    name: String,
    kind: u32,
    fields_len: u8,
    state: Option<AvatarState>,
    /// Counts the jumps (the first state, teleports), so each viewer marks one once.
    jumps: u32,
    /// The first tick whose state has its current fields.
    fields_at: u32,
    credit: f32,
    last_seq: u32,
    received: VecDeque<(u32, AvatarState)>,
    events: f32,
    pings: f32,
    last_correct: Option<u32>,
    /// Simulated: the newest proposal's number and the state its client
    /// predicted, until the tick that judges it.
    predicted: Option<(u32, AvatarState)>,
    /// Its place in the tick's dense state ([`Cur`]).
    slot: u32,
}

/// An avatar's state this tick, by slot: what a client's update reads, kept
/// small and dense so the 1.3 million updates a second at 2000 clients read
/// one cache-friendly array instead of a map of whole avatars.
#[derive(Clone, Copy, Default)]
struct Cur {
    jumps: u32,
    fields_at: u32,
    state: Option<AvatarState>,
}

/// How many of its last send ticks the server keeps of an avatar for a
/// client: acknowledgements lag a round trip, a few ticks; past these an
/// update goes `WHOLE`.
const SENT: usize = 4;

/// Ticks of an avatar's state the shard keeps, per slot: a baseline is at
/// most `ACK_WINDOW` older than an acknowledgement that is itself at most
/// `ACK_WINDOW` old.
const RING: usize = 2 * ACK_WINDOW as usize + 2;

/// The ticks a client was last sent one avatar at, oldest first. The states
/// they carried are the avatar's at those ticks, in the shard's ring: one
/// copy per avatar instead of one per client (per-client copies were 32 MB
/// walked every tick at 2000 clients). A tick is kept as its low 16 bits:
/// none is older than `2 * ACK_WINDOW` plus a refresh (dropped on the set's
/// refresh), so the tick it names is the latest one with those bits.
#[derive(Clone, Copy)]
struct Sent {
    len: u8,
    ticks: [u16; SENT],
}

impl Sent {
    fn new() -> Sent {
        Sent {
            len: 0,
            ticks: [0; SENT],
        }
    }

    /// The ticks, as of `now`.
    fn ticks(&self, now: u32) -> impl DoubleEndedIterator<Item = u32> + ExactSizeIterator + '_ {
        self.ticks[..usize::from(self.len)]
            .iter()
            .map(move |&t| now.wrapping_sub(u32::from((now as u16).wrapping_sub(t))))
    }

    /// Drop the first `n` entries.
    fn drop_front(&mut self, n: usize) {
        let len = usize::from(self.len);
        self.ticks.copy_within(n..len, 0);
        self.len = (len - n) as u8;
    }

    fn push(&mut self, tick: u32) {
        if usize::from(self.len) == SENT {
            self.drop_front(1);
        }
        self.ticks[usize::from(self.len)] = tick as u16;
        self.len += 1;
    }
}

/// An avatar in a client's set.
#[derive(Clone, Copy)]
struct Seen {
    id: u16,
    /// Its place by distance when the set was last chosen.
    rank: u16,
    enter_tick: u32,
    sent: Sent,
    /// The avatar's jump count when last sent, low bits: compared for a change only.
    jumps: u16,
    priority: f32,
    /// Its avatar's slot and the generation that held it when it entered.
    slot: u32,
    generation: u32,
}

struct Viewer {
    connected: bool,
    lost_at: u32,
    ack: Option<(u32, u32)>,
    /// Its set, nearest first as of the last choice: a small dense array
    /// (a map of 64 entries per client was 16 MB walked every tick at 2000
    /// clients); avatars are matched to it by slot and generation.
    set: Vec<Seen>,
    next_id: u16,
    out: Vec<Vec<u8>>,
    /// Avatars within the radius not in the set, as of the last tick.
    others: u32,
    /// The most bytes one snapshot may take: its transport's datagram
    /// (WebTransport), else unbounded but for the byte budget.
    cap: usize,
    /// The shared objects it holds, by key, and the version it was sent.
    objects: HashMap<String, u32>,
}

struct WorldShape {
    shape: u64,
    fields_len: u8,
    members: usize,
}

pub struct Shard {
    pub config: Config,
    pub tick: u32,
    pub stats: Stats,
    draining: bool,
    avatars: Fast<u64, Avatar>,
    viewers: Fast<u64, Viewer>,
    worlds: HashMap<String, (u32, WorldShape)>,
    next_world: u32,
    grid: Grid,
    session_seed: u64,
    session_count: u64,
    /// Sessions the server should close (replaced by a newer join of their player).
    closed: Vec<u64>,
    /// Each slot's generation (bumped when it is given out) and the free ones.
    slot_gens: Vec<u32>,
    free_slots: Vec<u32>,
    cur: Vec<Cur>,
    /// By slot, what every client checks of every member each tick, apart
    /// so it stays in cache: the generation of the avatar holding it if it
    /// has a state (0: none) and its world.
    alive: Vec<(u32, u32)>,
    /// The last `RING` ticks' states by slot, at `[tick % RING][slot]`: a
    /// row per tick, so the baselines a tick reads (a few ticks back) are a
    /// few contiguous rows, not a cache miss each.
    ring: Vec<Vec<Motion>>,
    /// Shared objects by world name; they outlive their world's members.
    objects: HashMap<String, Objects>,
    /// Per world and object key, the connected viewer sessions currently holding
    /// that object (enables O(local_viewers) `object_op` broadcast).
    object_holders: HashMap<String, HashMap<String, BTreeSet<u64>>>,
    /// Changes to them since the last [`Shard::take_changes`].
    changes: Vec<Change>,
    /// Last accepted avatar state per `(world, player)` when `TeleportPolicy::None`
    /// is active, so disconnect+reconnect with `resume: None` cannot bypass speed checks.
    last_states: HashMap<(String, String), AvatarState>,
    /// What moves the avatars when the authority is `simulate`.
    simulator: Option<Box<dyn Simulator>>,
}

/// What a baseline needs of a past state: its motion. Whether its fields
/// differ from now is [`Cur::fields_at`] against its tick, so the ring
/// holds 32 bytes a state instead of 68 (the read every update makes).
#[derive(Clone, Copy, Default)]
struct Motion {
    cell: [i32; 3],
    pos: [u16; 3],
    vel: [i16; 3],
    yaw: u16,
    quat_packed: Option<u32>,
}

impl Motion {
    fn of(s: &AvatarState) -> Motion {
        Motion {
            cell: s.cell,
            pos: s.pos,
            vel: s.vel,
            yaw: s.yaw,
            quat_packed: s.quat_packed,
        }
    }

    /// The state with this motion and `now`'s fields.
    fn with_fields_of(self, now: &AvatarState) -> AvatarState {
        AvatarState {
            cell: self.cell,
            pos: self.pos,
            vel: self.vel,
            yaw: self.yaw,
            quat_packed: self.quat_packed,
            ..*now
        }
    }
}

/// The avatars in each cell of each world: session, slot and position.
/// Spatial interest grid keyed by client-influenced `(world, cell_x, cell_z)`.
/// Uses `std::collections::HashMap` (SipHash) to prevent algorithmic HashDoS.
type Grid = HashMap<(u32, i32, i32), Vec<(u64, u32, [f64; 3])>>;

/// How often a client's set is chosen again, in ticks (5 Hz at 20 Hz).
pub const REFRESH_TICKS: u64 = 4;

/// The rank weights of the rate tiers.
fn weight(rank: usize) -> f32 {
    match rank {
        0..16 => 1.0,
        16..40 => 0.5,
        _ => 0.25,
    }
}

fn splitmix(x: u64) -> u64 {
    og_core::hash::splitmix64(x)
}

/// A state as the simulator takes it.
fn pose_of(s: &AvatarState, cell_size: f64) -> Pose {
    Pose {
        position: s.position(cell_size),
        velocity: s.velocity(),
        yaw: s.yaw(),
    }
}

fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3)
        .map(|i| {
            let d = a[i] - b[i];
            d * d
        })
        .sum()
}

impl Shard {
    /// A shard; `seed` makes its session ids hard to guess. One whose
    /// `config` says `simulate` moves its avatars in an [`EcsSimulator`].
    pub fn new(config: Config, seed: u64) -> Shard {
        let simulator = (config.authority == Authority::Simulate).then(|| {
            let sim = EcsSimulator::new(&config).expect("an empty world takes one system");
            Box::new(sim) as Box<dyn Simulator>
        });
        Shard::build(config, seed, simulator)
    }

    /// A shard that simulates with `simulator` (a game's own, or an
    /// [`EcsSimulator`] it added systems to), whatever `config` says of the
    /// authority.
    pub fn with_simulator(mut config: Config, seed: u64, simulator: Box<dyn Simulator>) -> Shard {
        config.authority = Authority::Simulate;
        Shard::build(config, seed, Some(simulator))
    }

    fn build(config: Config, seed: u64, simulator: Option<Box<dyn Simulator>>) -> Shard {
        Shard {
            config,
            tick: 1,
            stats: Stats::default(),
            draining: false,
            avatars: Fast::default(),
            viewers: Fast::default(),
            worlds: HashMap::new(),
            next_world: 0,
            grid: Grid::default(),
            session_seed: seed,
            session_count: 0,
            closed: Vec::new(),
            slot_gens: Vec::new(),
            free_slots: Vec::new(),
            cur: Vec::new(),
            alive: Vec::new(),
            ring: vec![Vec::new(); RING],
            objects: HashMap::new(),
            object_holders: HashMap::new(),
            changes: Vec::new(),
            last_states: HashMap::new(),
            simulator,
        }
    }

    /// Where every avatar of a simulating shard's world `world` was as
    /// `tick` ended, by session, for the last [`crate::sim::HISTORY`]
    /// ticks: what a late shot is judged against. Empty for an older tick,
    /// for a world no one is in, and always under `validate`.
    pub fn rewind_positions(&self, world: &str, tick: u32) -> Vec<(u64, [f64; 3])> {
        match (self.simulator.as_ref(), self.worlds.get(world)) {
            (Some(s), Some((w, _))) => s.rewind_positions(*w, tick),
            _ => Vec::new(),
        }
    }

    /// Clients present, connected or lingering.
    pub fn players(&self) -> usize {
        self.avatars.len()
    }

    pub fn connected(&self) -> usize {
        self.viewers.values().filter(|v| v.connected).count()
    }

    pub fn draining(&self) -> bool {
        self.draining
    }

    /// Refuse new clients from now on and tell each connected one to move.
    pub fn drain(&mut self, reason: &str) {
        self.draining = true;
        let moving = ServerMsg::Moving {
            reason: reason.into(),
        }
        .to_bytes();
        for v in self.viewers.values_mut().filter(|v| v.connected) {
            v.push_out(moving.clone());
        }
    }

    /// Take a client in after its token was verified. The welcome is
    /// already queued; the error is the refusal to send.
    pub fn hello(&mut self, h: &Hello, c: Claims) -> Result<u64, (Refusal, String)> {
        let refused = |this: &mut Shard, r: Refusal, m: String| {
            this.stats.refusals += 1;
            Err((r, m))
        };
        if h.engine_build != og_core::build_identity::sim_abi() {
            return refused(
                self,
                Refusal::Version,
                "shared-world peers use different simulation ABIs".into(),
            );
        }
        if self.draining {
            return refused(
                self,
                Refusal::Draining,
                "the server is draining: connect again through the provider".into(),
            );
        }
        if self.config.authority == Authority::Simulate && h.authority != Authority::Simulate {
            return refused(
                self,
                Refusal::Version,
                "this server simulates movement; the client sends no input for it".into(),
            );
        }
        if c.world.as_ref().is_some_and(|w| *w != h.world) {
            return refused(
                self,
                Refusal::Unauthorized,
                format!("the token is not good for world `{}`", h.world),
            );
        }
        if !self.config.serves(&h.world) {
            return refused(
                self,
                Refusal::NotFound,
                format!("this server serves no world `{}`", h.world),
            );
        }
        if usize::from(h.fields_len) > MAX_FIELDS {
            return refused(
                self,
                Refusal::Invalid,
                format!("at most {MAX_FIELDS} bytes of the game's fields"),
            );
        }
        if let Some((_, w)) = self.worlds.get(&h.world)
            && (w.shape != h.shape || w.fields_len != h.fields_len)
        {
            return refused(
                self,
                Refusal::Shape,
                "the game's avatar shape differs from the world's".into(),
            );
        }
        // A lost client coming back takes its avatar again.
        if let Some(sid) = h.resume
            && self.avatars.get(&sid).is_some_and(|a| {
                a.player == c.player
                    && self
                        .worlds
                        .get(&h.world)
                        .is_some_and(|(i, _)| *i == a.world)
            })
        {
            let v = self
                .viewers
                .get_mut(&sid)
                .expect("every avatar has a viewer");
            if v.connected {
                self.closed.push(sid);
            }
            *v = Viewer::new();
            self.stats.joins += 1;
            let a = &self.avatars[&sid];
            let welcome = self.welcome(sid, a, true);
            self.viewers.get_mut(&sid).unwrap().push_out(welcome);
            return Ok(sid);
        }
        // A player joins once: a second join replaces the first.
        if let Some(old) = self
            .avatars
            .iter()
            .find(|(_, a)| a.player == c.player)
            .map(|(s, _)| *s)
        {
            self.remove(old);
            self.closed.push(old);
        }
        if self.avatars.len() >= self.config.max_players {
            return refused(
                self,
                Refusal::Full,
                format!("the server holds its {} players", self.config.max_players),
            );
        }
        let world = match self.worlds.get_mut(&h.world) {
            Some((i, w)) => {
                w.members += 1;
                *i
            }
            None => {
                let i = self.next_world;
                self.next_world += 1;
                self.worlds.insert(
                    h.world.clone(),
                    (
                        i,
                        WorldShape {
                            shape: h.shape,
                            fields_len: h.fields_len,
                            members: 1,
                        },
                    ),
                );
                i
            }
        };
        let sid = loop {
            self.session_count += 1;
            let s = splitmix(self.session_seed ^ self.session_count) | 1;
            if !self.avatars.contains_key(&s) {
                break s;
            }
        };
        let name = if c.name.is_empty() {
            c.player.clone()
        } else {
            c.name
        };
        let kind = c.kind.unwrap_or(h.kind);
        let cap = self.credit_cap(kind);
        let slot = self.free_slots.pop().unwrap_or_else(|| {
            self.slot_gens.push(0);
            (self.slot_gens.len() - 1) as u32
        });
        self.slot_gens[slot as usize] += 1;
        let initial_state = if self.config.teleport == TeleportPolicy::None {
            self.last_states
                .get(&(h.world.clone(), c.player.clone()))
                .copied()
                .filter(|st| st.fields_len == h.fields_len)
        } else {
            None
        };
        let a = Avatar {
            slot,
            world,
            world_name: h.world.clone(),
            player: c.player,
            name,
            kind,
            fields_len: h.fields_len,
            state: initial_state,
            jumps: 0,
            fields_at: 0,
            credit: cap,
            last_seq: 0,
            received: VecDeque::new(),
            events: self.config.events_per_second as f32,
            pings: PINGS_PER_SECOND,
            last_correct: None,
            predicted: None,
        };
        if let (Some(sim), Some(st)) = (self.simulator.as_mut(), a.state) {
            sim.on_join(
                sid,
                a.world,
                self.config.rules(kind),
                pose_of(&st, self.config.cell_size),
            );
        }
        let welcome = self.welcome(sid, &a, false);
        let mut v = Viewer::new();
        v.push_out(welcome);
        self.avatars.insert(sid, a);
        self.viewers.insert(sid, v);
        self.stats.joins += 1;
        Ok(sid)
    }

    fn welcome(&self, session: u64, a: &Avatar, resumed: bool) -> Vec<u8> {
        ServerMsg::Welcome(Welcome {
            session,
            player: a.player.clone(),
            name: a.name.clone(),
            tick: self.tick,
            tick_hz: self.config.tick_hz as u8,
            cell_size: self.config.cell_size as f32,
            max_visible: self.config.max_visible as u16,
            max_event: MAX_EVENT as u16,
            authority: self.config.authority,
            resumed,
        })
        .to_bytes()
    }

    fn credit_cap(&self, kind: u32) -> f32 {
        self.config.rules(kind).max_speed * 0.5 + 1.0
    }

    fn record_last_state(&mut self, world_name: &str, player: &str, state: Option<AvatarState>) {
        if self.config.teleport != TeleportPolicy::None {
            return;
        }
        let Some(st) = state else {
            return;
        };
        let key = (world_name.to_string(), player.to_string());
        if !self.last_states.contains_key(&key)
            && self.last_states.len() >= MAX_LAST_STATES
            && let Some(evict) = self.last_states.keys().next().cloned()
        {
            self.last_states.remove(&evict);
        }
        self.last_states.insert(key, st);
    }

    /// The connection of `session` is gone: its avatar lingers for `lingerTicks`.
    pub fn disconnect(&mut self, session: u64) {
        let info = self
            .avatars
            .get(&session)
            .map(|a| (a.world_name.clone(), a.player.clone(), a.state));
        if let Some((ref world, ref player, state)) = info {
            self.record_last_state(world, player, state);
        }
        let world_name = info.map(|(w, _, _)| w);
        // A lingering avatar stands where it is: its client asks for nothing.
        if let Some(sim) = self.simulator.as_mut()
            && let Some(p) = sim.pose(session)
        {
            let still = Input {
                yaw: p.yaw,
                ..Input::default()
            };
            sim.on_input(session, still, p.position[1]);
        }
        if let Some(v) = self.viewers.get_mut(&session) {
            v.connected = false;
            v.lost_at = self.tick;
            v.out.clear();
            v.set.clear();
            if let Some(w) = world_name.as_deref()
                && let Some(wh) = self.object_holders.get_mut(w)
            {
                for key in v.objects.keys() {
                    if let Some(set) = wh.get_mut(key) {
                        set.remove(&session);
                    }
                }
            }
            v.objects.clear();
        }
    }

    fn remove(&mut self, session: u64) {
        if let Some(a) = self.avatars.remove(&session) {
            if let Some(sim) = self.simulator.as_mut() {
                sim.on_leave(session);
            }
            self.record_last_state(&a.world_name, &a.player, a.state);
            self.free_slots.push(a.slot);
            if let Some(v) = self.viewers.remove(&session)
                && let Some(wh) = self.object_holders.get_mut(&a.world_name)
            {
                for key in v.objects.keys() {
                    if let Some(set) = wh.get_mut(key) {
                        set.remove(&session);
                    }
                }
            }
            let name = self
                .worlds
                .iter()
                .find(|(_, (i, _))| *i == a.world)
                .map(|(n, _)| n.clone());
            if let Some(n) = name {
                let w = &mut self.worlds.get_mut(&n).unwrap().1;
                w.members -= 1;
                if w.members == 0 {
                    self.worlds.remove(&n);
                }
            }
        }
    }

    /// Sessions to close now; their connections were replaced.
    pub fn take_closed(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.closed)
    }

    /// What to send `session` now.
    pub fn take_out(&mut self, session: u64) -> Vec<Vec<u8>> {
        self.viewers
            .get_mut(&session)
            .map(|v| std::mem::take(&mut v.out))
            .unwrap_or_default()
    }

    /// The sessions connected now.
    /// Hold each snapshot to `bytes` (a datagram's size): what does not fit
    /// waits, highest priority first, as the byte budget makes it wait.
    pub fn cap_snapshots(&mut self, session: u64, bytes: usize) {
        if let Some(v) = self.viewers.get_mut(&session) {
            v.cap = bytes;
        }
    }

    pub fn sessions(&self) -> impl Iterator<Item = u64> + '_ {
        self.viewers
            .iter()
            .filter(|(_, v)| v.connected)
            .map(|(s, _)| *s)
    }

    /// The avatars `session` holds now (its set's size) and those in its area not in it.
    pub fn in_sight(&self, session: u64) -> (usize, u32) {
        self.viewers
            .get(&session)
            .map_or((0, 0), |v| (v.set.len(), v.others))
    }

    /// A message from `session`'s connection. An error is a malformed message:
    /// the server closes the connection.
    pub fn receive(&mut self, session: u64, bytes: &[u8]) -> Result<(), String> {
        let Some(a) = self.avatars.get(&session) else {
            return Err("no such session".into());
        };
        let msg = ClientMsg::decode(bytes, |s| {
            a.received.iter().find(|(n, _)| *n == s).map(|(_, st)| *st)
        })
        .map_err(|e| e.to_string())?;
        match msg {
            ClientMsg::Hello(_) => return Err("a second hello".into()),
            ClientMsg::Propose(p) => {
                self.stats.proposals += 1;
                let v = self.viewers.get_mut(&session).unwrap();
                if p.ack_tick > 0
                    && v.ack.is_none_or(|(n, _)| p.ack_tick > n)
                    && p.ack_tick <= self.tick
                {
                    v.ack = Some((p.ack_tick, p.ack_bits));
                }
                let a = self.avatars.get_mut(&session).unwrap();
                if p.seq <= a.last_seq {
                    return Ok(());
                }
                a.last_seq = p.seq;
                a.received.push_back((p.seq, p.state));
                while a.received.len() > ACK_WINDOW as usize {
                    a.received.pop_front();
                }
                if self.simulator.is_some() {
                    self.simulate(session, &p);
                } else {
                    self.check(session, p.seq, p.state, p.teleport);
                }
            }
            ClientMsg::Event { channel, data } => {
                let a = self.avatars.get_mut(&session).unwrap();
                if a.events < 1.0 || a.state.is_none() {
                    return Ok(());
                }
                a.events -= 1.0;
                self.stats.events += 1;
                self.deliver(session, channel, &data);
            }
            ClientMsg::Ping { time } => {
                let a = self.avatars.get_mut(&session).unwrap();
                if a.pings < 1.0 {
                    return Ok(());
                }
                a.pings -= 1.0;
                let tick = self.tick;
                self.viewers
                    .get_mut(&session)
                    .unwrap()
                    .push_out(ServerMsg::Pong { time, tick }.to_bytes());
            }
            ClientMsg::Leave => self.remove(session),
            ClientMsg::Object(op) => self.object_op(session, op),
        }
        Ok(())
    }

    fn check(&mut self, session: u64, seq: u32, s: AvatarState, teleport: bool) {
        let cs = self.config.cell_size;
        let tick = self.tick;
        let cap_rule = self.config.rules(self.avatars[&session].kind);
        let cap = self.credit_cap(self.avatars[&session].kind);
        let (bmin, bmax, policy) = (
            self.config.bounds_min,
            self.config.bounds_max,
            self.config.teleport,
        );
        let correct_every = (self.config.tick_hz / 4).max(1);
        let a = self.avatars.get_mut(&session).unwrap();
        let pos = s.position(cs);
        let speed = s.velocity().iter().map(|v| v * v).sum::<f32>().sqrt();
        let fits = (0..3).all(|i| (bmin[i]..=bmax[i]).contains(&pos[i]))
            && speed <= cap_rule.max_speed * 1.25 + 1.0
            && s.fields_len == a.fields_len;
        let take = fits
            && match a.state {
                None => true,
                Some(_) if teleport => policy == TeleportPolicy::Any,
                Some(prev) => {
                    let d = dist2(pos, prev.position(cs)).sqrt() as f32;
                    if d <= a.credit + 0.01 {
                        a.credit -= d;
                        true
                    } else {
                        false
                    }
                }
            };
        if take {
            if a.state.is_none() || teleport {
                a.jumps += 1;
                a.credit = cap;
            }
            if a.state.is_none_or(|p| p.fields() != s.fields()) {
                a.fields_at = tick + 1;
            }
            a.state = Some(s);
            return;
        }
        self.stats.rejected += 1;
        if let Some(prev) = a.state
            && a.last_correct.is_none_or(|t| tick - t >= correct_every)
        {
            a.last_correct = Some(tick);
            self.stats.corrections += 1;
            let m = ServerMsg::Correct { seq, state: prev }.to_bytes();
            self.viewers.get_mut(&session).unwrap().push_out(m);
        }
    }

    /// A proposal to a shard that simulates: a first place or an allowed
    /// teleport is where the avatar stands from now on; any other hands its
    /// input on and leaves its state to be judged as a prediction when the
    /// tick has moved the avatar. Other field bytes than the hello named
    /// are not taken; nor is a first place or a teleport outside the bounds,
    /// while a prediction outside them is one the tick corrects.
    fn simulate(&mut self, session: u64, p: &Propose) {
        let cs = self.config.cell_size;
        let tick = self.tick;
        let (bmin, bmax) = (self.config.bounds_min, self.config.bounds_max);
        let policy = self.config.teleport;
        let Some(sim) = self.simulator.as_mut() else {
            return;
        };
        let a = self.avatars.get_mut(&session).unwrap();
        let rules = self.config.rules(a.kind);
        let s = p.state;
        let pos = s.position(cs);
        let inside = (0..3).all(|i| (bmin[i]..=bmax[i]).contains(&pos[i]));
        if s.fields_len != a.fields_len {
            self.stats.rejected += 1;
            return;
        }
        let Some(prev) = a.state else {
            // A first place outside the world is no place.
            if !inside {
                self.stats.rejected += 1;
                return;
            }
            a.jumps += 1;
            a.fields_at = tick + 1;
            a.state = Some(s);
            sim.on_join(session, a.world, rules, pose_of(&s, cs));
            return;
        };
        // The fields and the full orientation are the client's own.
        if prev.fields() != s.fields() {
            a.fields_at = tick + 1;
        }
        a.state = Some(AvatarState {
            quat_packed: s.quat_packed,
            ..Motion::of(&prev).with_fields_of(&s)
        });
        if p.teleport && policy == TeleportPolicy::Any && inside {
            a.jumps += 1;
            a.state = Some(s);
            a.predicted = None;
            sim.on_join(session, a.world, rules, pose_of(&s, cs));
            return;
        }
        let input = p
            .sections
            .iter()
            .find(|(tag, _)| *tag == SECTION_INPUT)
            .and_then(|(_, b)| Input::from_bytes(b));
        if let Some(input) = input {
            // A prediction outside the world still says what its player
            // wants; the height it claims there is not one to stand at.
            let height = if inside { pos[1] } else { prev.position(cs)[1] };
            sim.on_input(session, input, height);
        }
        // Wherever it says it is, the tick holds it against where it is
        // (`simulate_tick`): a prediction outside the world is corrected.
        a.predicted = Some((p.seq, s));
    }

    /// One tick of the simulator, and every avatar's state from it. A
    /// prediction further from it than the avatar goes in two ticks at its
    /// top speed is corrected. A simulator that fails drains the shard.
    fn simulate_tick(&mut self) {
        let Some(sim) = self.simulator.as_mut() else {
            return;
        };
        if let Err(e) = sim.step(self.tick) {
            if !self.draining {
                self.drain(&format!("the server's simulation stopped: {e}"));
            }
            return;
        }
        let Some(sim) = self.simulator.as_ref() else {
            return;
        };
        let cs = self.config.cell_size;
        let tick = self.tick;
        let hz = self.config.tick_hz as f32;
        let correct_every = (self.config.tick_hz / 4).max(1);
        let (bmin, bmax) = (self.config.bounds_min, self.config.bounds_max);
        for (sid, a) in self.avatars.iter_mut() {
            let (Some(prev), Some(pose)) = (a.state, sim.pose(*sid)) else {
                continue;
            };
            let now = AvatarState::from_world(cs, pose.position, pose.velocity, pose.yaw);
            let state = AvatarState {
                quat_packed: prev.quat_packed,
                ..Motion::of(&now).with_fields_of(&prev)
            };
            a.state = Some(state);
            let Some((seq, predicted)) = a.predicted.take() else {
                continue;
            };
            // No one to correct: a session held for its client to come back
            // takes its place from the welcome that resumes it.
            if !self.viewers.get(sid).is_some_and(|v| v.connected) {
                continue;
            }
            // Outside the world is off however near: the simulator holds
            // the avatar inside, and a client that stopped there would stay.
            let at = predicted.position(cs);
            let inside = (0..3).all(|i| (bmin[i]..=bmax[i]).contains(&at[i]));
            let off = dist2(at, pose.position).sqrt() as f32;
            if inside && off <= self.config.rules(a.kind).max_speed * 2.0 / hz + 0.05 {
                continue;
            }
            self.stats.rejected += 1;
            if a.last_correct.is_none_or(|t| tick - t >= correct_every) {
                a.last_correct = Some(tick);
                self.stats.corrections += 1;
                let m = ServerMsg::Correct { seq, state }.to_bytes();
                if let Some(v) = self.viewers.get_mut(sid) {
                    v.push_out(m);
                }
            }
        }
    }

    /// An event from `from` to every connected client whose set holds it.
    fn deliver(&mut self, from: u64, channel: u8, data: &[u8]) {
        let a = &self.avatars[&from];
        let Some(s) = a.state else { return };
        let (w, r) = (a.world, self.config.radius + 1);
        let (slot, generation) = (a.slot, self.slot_gens[a.slot as usize]);
        for dx in -r..=r {
            let Some(cx) = s.cell[0].checked_add(dx) else {
                continue;
            };
            for dz in -r..=r {
                let Some(cz) = s.cell[2].checked_add(dz) else {
                    continue;
                };
                for (sid, _, _) in self.grid.get(&(w, cx, cz)).into_iter().flatten() {
                    if let Some(v) = self.viewers.get_mut(sid)
                        && v.connected
                        && let Some(seen) = v
                            .set
                            .iter()
                            .find(|x| x.slot == slot && x.generation == generation)
                    {
                        v.push_out(
                            ServerMsg::Event {
                                from: seen.id,
                                channel,
                                data: data.to_vec(),
                            }
                            .to_bytes(),
                        );
                    }
                }
            }
        }
    }

    /// One tick: lingering avatars go, and every connected client gets its
    /// leaves, enters and snapshot. Clients are independent, so they are
    /// split across the machine's cores.
    pub fn step(&mut self) {
        self.tick += 1;
        let tick = self.tick;
        let linger = self.config.linger_ticks;
        let gone: Vec<u64> = self
            .viewers
            .iter()
            .filter(|(_, v)| !v.connected && tick - v.lost_at > linger)
            .map(|(s, _)| *s)
            .collect();
        for s in gone {
            self.remove(s);
        }
        let hz = self.config.tick_hz as f32;
        for a in self.avatars.values_mut() {
            let rules = self.config.rules(a.kind);
            a.credit = (a.credit + rules.max_speed / hz).min(rules.max_speed * 0.5 + 1.0);
            a.events = (a.events + self.config.events_per_second as f32 / hz)
                .min(self.config.events_per_second as f32);
            a.pings = (a.pings + PINGS_PER_SECOND / hz).min(PINGS_PER_SECOND);
        }
        self.simulate_tick();
        for cell in self.grid.values_mut() {
            cell.clear();
        }
        let cs = self.config.cell_size;
        for (sid, a) in &self.avatars {
            if let Some(s) = a.state {
                self.grid
                    .entry((a.world, s.cell[0], s.cell[2]))
                    .or_default()
                    .push((*sid, a.slot, s.position(cs)));
            }
        }
        self.grid.retain(|_, c| !c.is_empty());
        self.cur.clear();
        self.cur.resize(self.slot_gens.len(), Cur::default());
        self.alive.clear();
        self.alive.resize(self.slot_gens.len(), (0, 0));
        for a in self.avatars.values() {
            self.cur[a.slot as usize] = Cur {
                jumps: a.jumps,
                fields_at: a.fields_at,
                state: a.state,
            };
            if a.state.is_some() {
                self.alive[a.slot as usize] = (self.slot_gens[a.slot as usize], a.world);
            }
        }
        let row = &mut self.ring[tick as usize % RING];
        row.resize(self.slot_gens.len(), Motion::default());
        for a in self.avatars.values() {
            if let Some(st) = a.state {
                row[a.slot as usize] = Motion::of(&st);
            }
        }
        self.objects_tick();
        let ctx = TickCtx {
            ring: &self.ring,
            cur: &self.cur,
            alive: &self.alive,
            slot_gens: &self.slot_gens,
            avatars: &self.avatars,
            grid: &self.grid,
            config: &self.config,
            tick,
        };
        let mut viewers: Vec<(u64, &mut Viewer)> = self
            .viewers
            .iter_mut()
            .filter(|(_, v)| v.connected)
            .map(|(s, v)| (*s, v))
            .collect();
        // A persistent work-stealing pool: no thread is made per tick, and a
        // thread the OS preempts (socket work shares these cores) holds up
        // only the clients it has taken.
        let counts = if viewers.len() >= 128 {
            use rayon::prelude::*;
            viewers
                .par_iter_mut()
                .with_min_len(16)
                .map(|(sid, v)| {
                    SCRATCH.with_borrow_mut(|scratch| ctx.viewer_tick(*sid, v, scratch))
                })
                .reduce(|| [0u64; 3], |a, c| [a[0] + c[0], a[1] + c[1], a[2] + c[2]])
        } else {
            SCRATCH.with_borrow_mut(|scratch| {
                viewers.iter_mut().fold([0u64; 3], |acc, (sid, v)| {
                    let c = ctx.viewer_tick(*sid, v, scratch);
                    [acc[0] + c[0], acc[1] + c[1], acc[2] + c[2]]
                })
            })
        };
        self.stats.enters += counts[0];
        self.stats.leaves += counts[1];
        self.stats.updates += counts[2];
    }
}

/// Shared objects: server-owned, changed by clients'
/// ops in the order they arrive, and sent through the same interest area as
/// avatars. A client may change an object only within its radius (where it
/// was and where it goes), at most `eventsPerSecond` ops a second with its
/// events, and only while the object has the version it expects, if it
/// names one. Every client that holds the object, or now has it within its
/// radius, hears the new state at once; one whose sight it left hears it
/// gone. Each client's set of objects is chosen again on its refresh ticks:
/// those within `radius` cells come in, those past `radius + 1` go.
impl Shard {
    /// The objects a store kept, before the first join.
    pub fn load_objects(&mut self, objects: impl IntoIterator<Item = (String, SharedObject)>) {
        for (world, o) in objects {
            self.objects.entry(world).or_default().put(o);
        }
    }

    /// The changes since the last call, in order, for a store.
    pub fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    /// The object `key` of `world`, as the shard holds it.
    pub fn object(&self, world: &str, key: &str) -> Option<&SharedObject> {
        self.objects.get(world)?.by_key.get(key)
    }

    /// Returns sessions currently indexed in `self.grid` within `radius` cells
    /// of `cell` in `world_id`.
    fn sessions_near(&self, world_id: u32, cell: [i32; 3], radius: i32) -> Vec<u64> {
        let mut out = Vec::new();
        for dx in -radius..=radius {
            let Some(cx) = cell[0].checked_add(dx) else {
                continue;
            };
            for dz in -radius..=radius {
                let Some(cz) = cell[2].checked_add(dz) else {
                    continue;
                };
                if let Some(entries) = self.grid.get(&(world_id, cx, cz)) {
                    for &(sid, _, _) in entries {
                        out.push(sid);
                    }
                }
            }
        }
        out
    }

    fn object_op(&mut self, session: u64, op: ObjectOp) {
        let r = self.config.radius;
        let (cs, bmin, bmax) = (
            self.config.cell_size,
            self.config.bounds_min,
            self.config.bounds_max,
        );
        let a = self.avatars.get_mut(&session).expect("checked by receive");
        let world_id = a.world;
        let world = a.world_name.clone();
        let world_objects = self.objects.get(&world);
        let current = world_objects.and_then(|w| w.by_key.get(&op.key)).cloned();
        let have = current.as_ref().map_or(0, |o| o.version);
        let me = a.state.map(|s| s.cell);
        let capacity_ok = if op.set.is_some() && current.is_none() {
            match world_objects {
                Some(w) => w.by_key.len() < MAX_OBJECTS_PER_WORLD,
                None => self.objects.len() < MAX_OBJECT_WORLDS,
            }
        } else {
            true
        };
        let next_version = have.checked_add(1);
        let fits = crate::protocol::object_key(&op.key)
            && capacity_ok
            && (op.set.is_none() || next_version.is_some())
            && op.expect.is_none_or(|v| v == have)
            && me.is_some_and(|me| {
                current.as_ref().is_none_or(|o| near(me, o.place.cell, r))
                    && op.set.as_ref().is_none_or(|(p, _)| {
                        let at = p.position(cs);
                        near(me, p.cell, r) && (0..3).all(|i| (bmin[i]..=bmax[i]).contains(&at[i]))
                    })
            })
            && (op.set.is_some() || current.is_some())
            && a.events >= 1.0;
        let answer = |taken, version| {
            ServerMsg::Op {
                seq: op.seq,
                taken,
                version,
            }
            .to_bytes()
        };
        if !fits {
            self.stats.ops_refused += 1;
            let m = answer(false, have);
            self.viewers.get_mut(&session).unwrap().push_out(m);
            return;
        }
        a.events -= 1.0;
        self.stats.ops += 1;
        let objects = self.objects.entry(world.clone()).or_default();
        let (version, now) = match op.set {
            Some((place, data)) => {
                let o = SharedObject {
                    key: op.key.clone(),
                    version: next_version.expect("checked above"),
                    place,
                    data,
                };
                objects.put(o.clone());
                self.changes.push(Change::Put {
                    world: world.clone(),
                    object: o.clone(),
                });
                (o.version, Some(o))
            }
            None => {
                objects.remove(&op.key);
                if objects.by_key.is_empty() {
                    self.objects.remove(&world);
                }
                self.changes.push(Change::Remove {
                    world: world.clone(),
                    key: op.key.clone(),
                });
                (0, None)
            }
        };
        let m = answer(true, version);
        self.viewers.get_mut(&session).unwrap().push_out(m);
        // O(local_viewers): notify only viewers in grid neighborhood + prior holders.
        let (whole, gone) = (
            now.as_ref()
                .map(|o| ServerMsg::Object(o.clone()).to_bytes()),
            ServerMsg::ObjectGone {
                key: op.key.clone(),
            }
            .to_bytes(),
        );
        let old_holders = self
            .object_holders
            .get_mut(&world)
            .and_then(|wh| wh.remove(&op.key))
            .unwrap_or_default();
        let mut new_holders = BTreeSet::new();
        if let (Some(o), Some(msg)) = (&now, &whole) {
            let mut candidates = self.sessions_near(world_id, o.place.cell, r);
            // Include the sender (and any existing holders that moved before next step).
            candidates.push(session);
            candidates.extend(old_holders.iter().copied());
            candidates.sort_unstable();
            candidates.dedup();
            for sid in candidates {
                let Some(a) = self.avatars.get(&sid) else {
                    continue;
                };
                let Some(cell) = a.state.map(|s| s.cell) else {
                    continue;
                };
                if a.world_name != world || !near(cell, o.place.cell, r) {
                    continue;
                }
                if let Some(v) = self.viewers.get_mut(&sid)
                    && v.connected
                {
                    v.objects.insert(op.key.clone(), o.version);
                    v.push_out(msg.clone());
                    new_holders.insert(sid);
                }
            }
        }
        for sid in old_holders {
            if new_holders.contains(&sid) {
                continue;
            }
            if let Some(v) = self.viewers.get_mut(&sid)
                && v.connected
                && v.objects.remove(&op.key).is_some()
            {
                v.push_out(gone.clone());
            }
        }
        if !new_holders.is_empty() {
            self.object_holders
                .entry(world)
                .or_default()
                .insert(op.key, new_holders);
        }
    }

    /// Each client on its refresh tick: the objects within its radius it
    /// does not hold come in; those it holds past `radius + 1` go.
    fn objects_tick(&mut self) {
        // No objects: none is held either (a removal told its holders).
        if self.objects.is_empty() {
            return;
        }
        let (tick, r) = (self.tick, self.config.radius);
        for (sid, v) in self.viewers.iter_mut().filter(|(_, v)| v.connected) {
            if !(v.objects.is_empty() || sid.wrapping_add(u64::from(tick)) % REFRESH_TICKS == 0) {
                continue;
            }
            let a = &self.avatars[sid];
            let Some(cell) = a.state.map(|s| s.cell) else {
                continue;
            };
            let objects = self.objects.get(&a.world_name);
            let mut removed_keys = Vec::new();
            v.objects.retain(|key, _| {
                let keep = objects
                    .and_then(|w| w.by_key.get(key))
                    .is_some_and(|o| near(cell, o.place.cell, r + 1));
                if !keep {
                    removed_keys.push(key.clone());
                    push_out(
                        &mut v.out,
                        ServerMsg::ObjectGone { key: key.clone() }.to_bytes(),
                    );
                }
                keep
            });
            if !removed_keys.is_empty()
                && let Some(wh) = self.object_holders.get_mut(&a.world_name)
            {
                for key in removed_keys {
                    if let Some(set) = wh.get_mut(&key) {
                        set.remove(sid);
                    }
                }
            }
            let Some(objects) = objects else { continue };
            for dx in -r..=r {
                let Some(cx) = cell[0].checked_add(dx) else {
                    continue;
                };
                for dz in -r..=r {
                    let Some(cz) = cell[2].checked_add(dz) else {
                        continue;
                    };
                    let Some(keys) = objects.cells.get(&(cx, cz)) else {
                        continue;
                    };
                    for key in keys {
                        if !v.objects.contains_key(key) {
                            let o = &objects.by_key[key];
                            v.objects.insert(key.clone(), o.version);
                            v.push_out(ServerMsg::Object(o.clone()).to_bytes());
                            self.object_holders
                                .entry(a.world_name.clone())
                                .or_default()
                                .entry(key.clone())
                                .or_default()
                                .insert(*sid);
                        }
                    }
                }
            }
        }
    }
}

impl Shard {
    /// Touch what the next step reads, on the pool that runs it: a step
    /// after a tick's idle gap otherwise starts on parked pool threads and
    /// cold caches, and took about three times one run back to back (p99
    /// 20 ms against 3.5 ms at 2000 clients on 4 vCPU). Changes nothing.
    pub fn warm(&self) {
        // What the pool's threads read, apart from the simulator (theirs to
        // neither read nor share).
        let (slot_gens, ring, tick) = (&self.slot_gens, &self.ring, self.tick);
        let touch = |v: &Viewer| {
            let mut n = 0u64;
            for seen in &v.set {
                n = n.wrapping_add(u64::from(
                    slot_gens.get(seen.slot as usize).copied().unwrap_or(0),
                ));
                if let Some(at) = seen.sent.ticks(tick + 1).last()
                    && let Some(m) = ring[at as usize % RING].get(seen.slot as usize)
                {
                    n = n.wrapping_add(u64::from(m.yaw));
                }
            }
            n
        };
        let viewers: Vec<&Viewer> = self.viewers.values().filter(|v| v.connected).collect();
        let n: u64 = if viewers.len() >= 128 {
            use rayon::prelude::*;
            viewers.par_iter().with_min_len(16).map(|v| touch(v)).sum()
        } else {
            viewers.iter().map(|v| touch(v)).sum()
        };
        std::hint::black_box(n);
    }
}

/// A thread's reused buffers for client ticks.
#[derive(Default)]
struct Scratch {
    /// Distance (squared, members' shortened), session and slot.
    candidates: Vec<(f64, u64, u32)>,
    /// Priority bits above `u32::MAX - index in the set`: sorted descending,
    /// the highest priority first and the nearer of equals first.
    due: Vec<u64>,
    body: Vec<u8>,
    /// By slot: the `stamp` of the set choice that marked it a member, and
    /// its index in the set then.
    mark: Vec<(u32, u16)>,
    stamp: u32,
    keep: Vec<bool>,
    spare: Vec<Seen>,
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Scratch> = std::cell::RefCell::default();
}

/// What one tick's clients read: shared, never written while they run.
struct TickCtx<'a> {
    cur: &'a [Cur],
    alive: &'a [(u32, u32)],
    ring: &'a [Vec<Motion>],
    slot_gens: &'a [u32],
    avatars: &'a Fast<u64, Avatar>,
    grid: &'a Grid,
    config: &'a Config,
    tick: u32,
}

impl TickCtx<'_> {
    /// One client's tick: its set, its leaves and enters, its snapshot.
    /// Returns the enters, leaves and updates it sent.
    fn viewer_tick(&self, sid: u64, v: &mut Viewer, scratch: &mut Scratch) -> [u64; 3] {
        let (tick, cs) = (self.tick, self.config.cell_size);
        let (r, max_visible) = (self.config.radius, self.config.max_visible);
        let budget = (self.config.bytes_per_second / self.config.tick_hz as usize).min(v.cap);
        let me = &self.avatars[&sid];
        let (mut enters, mut leaves, mut updates) = (0, 0, 0);
        // Who is in sight: chosen again every REFRESH_TICKS ticks, staggered
        // by session, and every tick while the set is empty. Between, a
        // member keeps its rank, and one whose avatar went (or moved to
        // another world) leaves at once.
        let refresh = v.set.is_empty() || sid.wrapping_add(u64::from(tick)) % REFRESH_TICKS == 0;
        if refresh {
            scratch.stamp = scratch.stamp.wrapping_add(1).max(1);
            if scratch.stamp == 1 {
                scratch.mark.clear();
            }
            let stamp = scratch.stamp;
            let mark = &mut scratch.mark;
            if mark.len() < self.slot_gens.len() {
                mark.resize(self.slot_gens.len(), (0, 0));
            }
            for (i, seen) in v.set.iter().enumerate() {
                if self.slot_gens[seen.slot as usize] == seen.generation {
                    mark[seen.slot as usize] = (stamp, i as u16);
                }
            }
            let candidates = &mut scratch.candidates;
            candidates.clear();
            let mut within = 0u32;
            if let Some(s) = me.state {
                let here = s.position(cs);
                for dx in -(r + 1)..=(r + 1) {
                    let Some(cx) = s.cell[0].checked_add(dx) else {
                        continue;
                    };
                    for dz in -(r + 1)..=(r + 1) {
                        let Some(cz) = s.cell[2].checked_add(dz) else {
                            continue;
                        };
                        let ring = dx.abs().max(dz.abs());
                        let Some(cell) = self.grid.get(&(me.world, cx, cz)) else {
                            continue;
                        };
                        for &(other, slot, pos) in cell {
                            if other == sid {
                                continue;
                            }
                            let member = mark[slot as usize].0 == stamp;
                            if ring > r && !member {
                                continue;
                            }
                            if ring <= r {
                                within += 1;
                            }
                            let d = dist2(here, pos);
                            candidates.push((if member { d * 0.8 } else { d }, other, slot));
                        }
                    }
                }
            }
            let by =
                |a: &(f64, u64, u32), b: &(f64, u64, u32)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
            if candidates.len() > max_visible {
                candidates.select_nth_unstable_by(max_visible, by);
                candidates.truncate(max_visible);
            }
            candidates.sort_unstable_by(by);
            // The members that stay, then leaves (in the old order), then
            // the new set in rank order with its enters.
            let old = std::mem::take(&mut v.set);
            let keep = &mut scratch.keep;
            keep.clear();
            keep.resize(old.len(), false);
            for &(_, _, slot) in candidates.iter() {
                let (st, i) = mark[slot as usize];
                if st == stamp {
                    keep[usize::from(i)] = true;
                }
            }
            for (seen, _) in old.iter().zip(keep.iter()).filter(|(_, k)| !**k) {
                v.push_out(ServerMsg::Leave { id: seen.id }.to_bytes());
                leaves += 1;
            }
            let mut set = std::mem::take(&mut scratch.spare);
            set.clear();
            for (rank, &(_, s, slot)) in candidates.iter().enumerate() {
                let (st, i) = mark[slot as usize];
                if st == stamp {
                    let mut seen = old[usize::from(i)];
                    seen.rank = rank as u16;
                    seen.priority += weight(rank);
                    set.push(seen);
                    continue;
                }
                let id = loop {
                    let id = v.next_id;
                    v.next_id = v.next_id.wrapping_add(1);
                    let kept = old.iter().zip(keep.iter()).any(|(x, k)| *k && x.id == id);
                    if !kept && !set.iter().any(|x| x.id == id) {
                        break id;
                    }
                };
                let a = &self.avatars[&s];
                v.push_out(
                    ServerMsg::Enter(Enter {
                        id,
                        tick,
                        player: a.player.clone(),
                        name: a.name.clone(),
                        kind: a.kind,
                        state: a.state.unwrap(),
                    })
                    .to_bytes(),
                );
                set.push(Seen {
                    id,
                    rank: rank as u16,
                    enter_tick: tick,
                    sent: Sent::new(),
                    priority: 0.0,
                    jumps: a.jumps as u16,
                    slot,
                    generation: self.slot_gens[slot as usize],
                });
                enters += 1;
            }
            v.set = set;
            scratch.spare = old;
            v.others = within.saturating_sub(v.set.len() as u32);
        } else {
            let world = me.world;
            v.set.retain(|x| {
                let gone = self.alive[x.slot as usize] != (x.generation, world);
                if gone {
                    push_out(&mut v.out, ServerMsg::Leave { id: x.id }.to_bytes());
                    leaves += 1;
                }
                !gone
            });
            for seen in v.set.iter_mut() {
                seen.priority += weight(usize::from(seen.rank));
            }
        }
        // The snapshot.
        let base = v.ack.filter(|(n, _)| tick - n <= ACK_WINDOW);
        let due = &mut scratch.due;
        due.clear();
        due.extend(
            v.set
                .iter()
                .enumerate()
                .filter(|(_, x)| x.priority >= 1.0)
                .map(|(i, x)| {
                    u64::from(x.priority.to_bits()) << 32 | u64::from(u32::MAX - i as u32)
                }),
        );
        due.sort_unstable_by(|a, b| b.cmp(a));
        let mut body = Writer {
            buf: std::mem::take(&mut scratch.body),
        };
        body.buf.clear();
        let mut count = 0;
        for &k in due.iter() {
            let seen = &mut v.set[(u32::MAX - k as u32) as usize];
            let a = &self.cur[seen.slot as usize];
            let state = a.state.unwrap();
            let b = base.and_then(|(n, bits)| {
                let ticks = seen.sent.ticks(tick);
                let i = baseline_index(ticks, seen.enter_tick, n, |t| acked(n, bits, t))?;
                seen.sent.drop_front(i);
                // The row of a tick it was sent at holds its slot.
                let at = seen.sent.ticks(tick).next()?;
                Some((self.ring[at as usize % RING][seen.slot as usize], at))
            });
            let fields_moved = b.is_some_and(|(_, at)| a.fields_at > at);
            let b = b.map(|(motion, _)| motion.with_fields_of(&state));
            let jump = a.jumps as u16 != seen.jumps;
            let mut m = state.diff(b.as_ref());
            if fields_moved {
                m |= mask::FIELDS;
            }
            if m == 0 && !jump {
                seen.priority = 0.0;
                continue;
            }
            if jump {
                m |= mask::JUMP;
            }
            if b.is_none() {
                m |= mask::WHOLE;
            }
            let before = body.len();
            body.varint(u64::from(seen.id));
            body.u8(m);
            state.write_parts(m & mask::STATE, b.as_ref(), &mut body);
            if count > 0 && body.len() + 16 > budget {
                body.buf.truncate(before);
                break;
            }
            seen.jumps = a.jumps as u16;
            seen.priority = 0.0;
            seen.sent.push(tick);
            count += 1;
        }
        // What a send no longer needs is dropped as baselines are found; this
        // drops what is past the window, on the ticks the set is chosen.
        let floor = tick.saturating_sub(2 * ACK_WINDOW);
        for seen in v.set.iter_mut().filter(|_| refresh) {
            let old = seen.sent.ticks(tick).take_while(|t| *t < floor).count();
            seen.sent.drop_front(old);
        }
        updates += count as u64;
        let mut w = Writer {
            buf: Vec::with_capacity(16 + body.len()),
        };
        SnapshotHead {
            tick,
            base: base.map(|(n, _)| n),
            ack_seq: me.last_seq,
            others: v.others,
        }
        .write(count, &mut w);
        w.buf.extend_from_slice(&body.buf);
        scratch.body = body.buf;
        v.push_out(w.buf);
        [enters, leaves, updates]
    }
}

impl Viewer {
    fn new() -> Viewer {
        Viewer {
            connected: true,
            lost_at: 0,
            ack: None,
            set: Vec::new(),
            next_id: 0,
            out: Vec::new(),
            others: 0,
            cap: usize::MAX,
            objects: HashMap::new(),
        }
    }

    fn push_out(&mut self, msg: Vec<u8>) {
        push_out(&mut self.out, msg);
    }
}

fn push_out(out: &mut Vec<Vec<u8>>, msg: Vec<u8>) {
    if out.len() < MAX_VIEWER_OUT {
        out.push(msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Place, Propose};

    fn make_hello(world: &str) -> Hello {
        Hello {
            engine_build: og_core::build_identity::sim_abi().into(),
            token: String::new(),
            world: world.into(),
            shape: 0,
            fields_len: 0,
            authority: Authority::Validate,
            send_hz: 20,
            kind: 0,
            resume: None,
        }
    }

    #[test]
    fn grid_indexed_object_op_notifies_only_local_viewers_and_prior_holders() {
        let cfg = Config {
            cell_size: 100.0,
            radius: 1,
            bounds_min: [-10_000.0; 3],
            bounds_max: [10_000.0; 3],
            ..Config::default()
        };
        let mut shard = Shard::new(cfg, 42);

        let near_a = shard
            .hello(
                &make_hello("w"),
                Claims {
                    player: "a".into(),
                    ..Claims::default()
                },
            )
            .unwrap();
        let near_b = shard
            .hello(
                &make_hello("w"),
                Claims {
                    player: "b".into(),
                    ..Claims::default()
                },
            )
            .unwrap();
        let far_c = shard
            .hello(
                &make_hello("w"),
                Claims {
                    player: "c".into(),
                    ..Claims::default()
                },
            )
            .unwrap();

        let place_at = |shard: &mut Shard, sid: u64, x: f64| {
            let st = AvatarState::from_world(100.0, [x, 0.0, 0.0], [0.0; 3], 0.0);
            let p = ClientMsg::Propose(Propose {
                seq: 1,
                base: 0,
                ack_tick: 0,
                ack_bits: 0,
                teleport: false,
                state: st,
                sections: Vec::new(),
            });
            shard.receive(sid, &p.to_bytes()).unwrap();
        };
        place_at(&mut shard, near_a, 10.0);
        place_at(&mut shard, near_b, 20.0);
        place_at(&mut shard, far_c, 5000.0);
        shard.step();
        let _ = shard.take_out(near_a);
        let _ = shard.take_out(near_b);
        let _ = shard.take_out(far_c);

        // near_a creates an object at x=15 (cell 0); near_b is in cell 0, far_c is in cell 50.
        let put = ClientMsg::Object(ObjectOp {
            seq: 1,
            key: "lamp".into(),
            expect: Some(0),
            set: Some((
                Place::from_world(100.0, [15.0, 0.0, 0.0], 0.0),
                vec![1, 2, 3],
            )),
        });
        shard.receive(near_a, &put.to_bytes()).unwrap();

        let msgs_b: Vec<ServerMsg> = shard
            .take_out(near_b)
            .into_iter()
            .map(|b| ServerMsg::decode(&b).unwrap())
            .collect();
        let msgs_c: Vec<ServerMsg> = shard
            .take_out(far_c)
            .into_iter()
            .map(|b| ServerMsg::decode(&b).unwrap())
            .collect();
        assert!(
            msgs_b
                .iter()
                .any(|m| matches!(m, ServerMsg::Object(o) if o.key == "lamp")),
            "nearby viewer must receive object update"
        );
        assert!(
            msgs_c.is_empty(),
            "distant viewer must not receive object update: {msgs_c:?}"
        );

        // Remove the object: near_b (prior holder) gets ObjectGone, far_c still gets nothing.
        let _ = shard.take_out(near_a);
        let rem = ClientMsg::Object(ObjectOp {
            seq: 2,
            key: "lamp".into(),
            expect: Some(1),
            set: None,
        });
        shard.receive(near_a, &rem.to_bytes()).unwrap();
        let gone_b: Vec<ServerMsg> = shard
            .take_out(near_b)
            .into_iter()
            .map(|b| ServerMsg::decode(&b).unwrap())
            .collect();
        assert!(
            gone_b
                .iter()
                .any(|m| matches!(m, ServerMsg::ObjectGone { key } if key == "lamp")),
            "prior holder must receive ObjectGone"
        );
        assert!(shard.take_out(far_c).is_empty());
    }

    #[test]
    fn disconnect_reconnect_under_teleport_none_cannot_teleport() {
        let cfg = Config {
            cell_size: 100.0,
            radius: 1,
            teleport: TeleportPolicy::None,
            bounds_min: [-10_000.0; 3],
            bounds_max: [10_000.0; 3],
            ..Config::default()
        };
        let mut shard = Shard::new(cfg, 7);
        let sid1 = shard
            .hello(
                &make_hello("w"),
                Claims {
                    player: "alice".into(),
                    ..Claims::default()
                },
            )
            .unwrap();
        let start = AvatarState::from_world(100.0, [0.0, 0.0, 0.0], [0.0; 3], 0.0);
        shard
            .receive(
                sid1,
                &ClientMsg::Propose(Propose {
                    seq: 1,
                    base: 0,
                    ack_tick: 0,
                    ack_bits: 0,
                    teleport: false,
                    state: start,
                    sections: Vec::new(),
                })
                .to_bytes(),
            )
            .unwrap();
        shard.disconnect(sid1);

        // Reconnect with `resume: None` and try to jump 5000m away.
        let sid2 = shard
            .hello(
                &make_hello("w"),
                Claims {
                    player: "alice".into(),
                    ..Claims::default()
                },
            )
            .unwrap();
        let _ = shard.take_out(sid2);
        let far = AvatarState::from_world(100.0, [5000.0, 0.0, 0.0], [0.0; 3], 0.0);
        shard
            .receive(
                sid2,
                &ClientMsg::Propose(Propose {
                    seq: 1,
                    base: 0,
                    ack_tick: 0,
                    ack_bits: 0,
                    teleport: false,
                    state: far,
                    sections: Vec::new(),
                })
                .to_bytes(),
            )
            .unwrap();
        assert_eq!(
            shard.stats.rejected, 1,
            "teleport across reconnect must be rejected"
        );
        let msgs: Vec<ServerMsg> = shard
            .take_out(sid2)
            .into_iter()
            .map(|b| ServerMsg::decode(&b).unwrap())
            .collect();
        assert!(
            msgs.iter().any(|m| matches!(m, ServerMsg::Correct { .. })),
            "rejected jump must emit Correct: {msgs:?}"
        );
    }

    fn propose_input(shard: &mut Shard, sid: u64, seq: u32, at: [f64; 3], input: Option<Input>) {
        let p = Propose {
            seq,
            base: 0,
            ack_tick: 0,
            ack_bits: 0,
            teleport: false,
            state: AvatarState::from_world(100.0, at, [0.0; 3], 0.0),
            sections: input
                .map(|i| (SECTION_INPUT, i.to_bytes().to_vec()))
                .into_iter()
                .collect(),
        };
        shard
            .receive(sid, &ClientMsg::Propose(p).to_bytes())
            .unwrap();
    }

    fn corrections(shard: &mut Shard, sid: u64, cell_size: f64) -> Vec<(u32, [f64; 3])> {
        shard
            .take_out(sid)
            .into_iter()
            .filter_map(|b| match ServerMsg::decode(&b).unwrap() {
                ServerMsg::Correct { seq, state } => Some((seq, state.position(cell_size))),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_simulating_server_moves_the_avatar_itself_and_corrects_a_prediction_that_strays() {
        let cfg = Config {
            cell_size: 100.0,
            authority: Authority::Simulate,
            teleport: TeleportPolicy::None,
            bounds_min: [-10_000.0; 3],
            bounds_max: [10_000.0; 3],
            kinds: vec![(0, crate::config::KindRules { max_speed: 10.0 })],
            ..Config::default()
        };
        let mut shard = Shard::new(cfg, 7);
        let claims = || Claims {
            player: "alice".into(),
            ..Claims::default()
        };
        // A client that sends no input is not taken.
        let refused = shard.hello(&make_hello("w"), claims());
        assert!(matches!(refused, Err((Refusal::Version, _))), "{refused:?}");
        let hello = Hello {
            authority: Authority::Simulate,
            ..make_hello("w")
        };
        let sid = shard.hello(&hello, claims()).unwrap();
        let welcome = ServerMsg::decode(&shard.take_out(sid)[0]).unwrap();
        assert!(matches!(
            welcome,
            ServerMsg::Welcome(Welcome {
                authority: Authority::Simulate,
                ..
            })
        ));
        // Its first place is where it starts; then it walks 5 m/s along x
        // for a second, predicting what the server makes of it.
        propose_input(&mut shard, sid, 1, [0.0; 3], None);
        let walk = Input {
            move_x: 5.0,
            ..Input::default()
        };
        let mut was = Vec::new();
        for k in 1..=20u32 {
            propose_input(
                &mut shard,
                sid,
                k + 1,
                [0.25 * f64::from(k), 0.0, 0.0],
                Some(walk),
            );
            shard.step();
            was.push((shard.tick, 0.25 * f64::from(k)));
        }
        assert!(corrections(&mut shard, sid, 100.0).is_empty());
        assert_eq!((shard.stats.rejected, shard.stats.corrections), (0, 0));
        for (tick, x) in was {
            assert_eq!(
                shard.rewind_positions("w", tick),
                vec![(sid, [x, 0.0, 0.0])]
            );
        }
        // It says it is 5 km away and asks for 1000 m/s: it goes its kind's
        // 10 m/s for the tick, and hears where it is.
        let cheat = Input {
            move_x: 1000.0,
            ..Input::default()
        };
        propose_input(&mut shard, sid, 22, [5000.0, 0.0, 0.0], Some(cheat));
        shard.step();
        let told = corrections(&mut shard, sid, 100.0);
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(told[0].0, 22);
        assert!((told[0].1[0] - 5.5).abs() < 0.002, "{told:?}");
        assert_eq!(
            shard.rewind_positions("w", shard.tick),
            vec![(sid, [5.5, 0.0, 0.0])]
        );
        assert_eq!((shard.stats.rejected, shard.stats.corrections), (1, 1));
        // It stops; then it says it stands outside the world. That is no
        // place: the avatar stays, and its client hears where it is.
        propose_input(&mut shard, sid, 23, [5.5, 0.0, 0.0], Some(Input::default()));
        for _ in 0..5 {
            shard.step();
        }
        assert!(corrections(&mut shard, sid, 100.0).is_empty());
        propose_input(
            &mut shard,
            sid,
            24,
            [0.0, 20_000.0, 0.0],
            Some(Input::default()),
        );
        shard.step();
        let told = corrections(&mut shard, sid, 100.0);
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(told[0].0, 24);
        assert!((told[0].1[0] - 5.5).abs() < 0.002, "{told:?}");
        assert!(told[0].1[1].abs() < 0.002, "{told:?}");
        assert_eq!((shard.stats.rejected, shard.stats.corrections), (2, 2));
        // Lost, it stands still while it lingers; gone, it is nowhere.
        shard.disconnect(sid);
        shard.step();
        assert_eq!(
            shard.rewind_positions("w", shard.tick),
            vec![(sid, [5.5, 0.0, 0.0])]
        );
        shard.receive(sid, &ClientMsg::Leave.to_bytes()).unwrap();
        shard.step();
        assert!(shard.rewind_positions("w", shard.tick).is_empty());
    }

    #[test]
    fn a_simulating_server_corrects_a_stop_just_past_the_edge_and_keeps_its_worlds_apart() {
        let cfg = Config {
            cell_size: 100.0,
            authority: Authority::Simulate,
            bounds_min: [-10.0; 3],
            bounds_max: [10.0; 3],
            kinds: vec![(0, crate::config::KindRules { max_speed: 10.0 })],
            ..Config::default()
        };
        let mut shard = Shard::new(cfg, 7);
        let join = |shard: &mut Shard, world: &str, player: &str| {
            let hello = Hello {
                authority: Authority::Simulate,
                ..make_hello(world)
            };
            let claims = Claims {
                player: player.into(),
                ..Claims::default()
            };
            let sid = shard.hello(&hello, claims).unwrap();
            shard.take_out(sid);
            sid
        };
        let (alice, bob) = (join(&mut shard, "w", "alice"), join(&mut shard, "v", "bob"));
        propose_input(&mut shard, alice, 1, [9.5, 0.0, 0.0], None);
        propose_input(&mut shard, bob, 1, [-3.0, 0.0, 0.0], None);
        // She walks out past the edge and stops 0.4 m beyond it: nearer the
        // avatar the server holds at the edge than a prediction may stray,
        // and still no place, so she hears where she is.
        let walk = Input {
            move_x: 10.0,
            ..Input::default()
        };
        propose_input(&mut shard, alice, 2, [9.99, 0.0, 0.0], Some(walk));
        shard.step();
        assert!(corrections(&mut shard, alice, 100.0).is_empty());
        propose_input(
            &mut shard,
            alice,
            3,
            [10.4, 0.0, 0.0],
            Some(Input::default()),
        );
        shard.step();
        let told = corrections(&mut shard, alice, 100.0);
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(told[0].0, 3);
        assert!((told[0].1[0] - 10.0).abs() < 0.002, "{told:?}");
        // Each world's avatars are its own.
        let who = |shard: &Shard, world: &str| -> Vec<u64> {
            let there = shard.rewind_positions(world, shard.tick);
            there.into_iter().map(|(session, _)| session).collect()
        };
        assert_eq!(who(&shard, "w"), vec![alice]);
        assert_eq!(who(&shard, "v"), vec![bob]);
        assert!(who(&shard, "none").is_empty());
        // Lost, she is told nothing while her session waits for her.
        shard.disconnect(alice);
        let (rejected, sent) = (shard.stats.rejected, shard.stats.corrections);
        shard.avatars.get_mut(&alice).unwrap().predicted = Some((
            9,
            AvatarState::from_world(100.0, [50.0, 0.0, 0.0], [0.0; 3], 0.0),
        ));
        for _ in 0..6 {
            shard.step();
        }
        assert_eq!(
            (shard.stats.rejected, shard.stats.corrections),
            (rejected, sent)
        );
    }

    #[test]
    fn a_validating_server_takes_a_client_built_to_send_input_and_reads_none_of_it() {
        let mut shard = Shard::new(
            Config {
                cell_size: 100.0,
                ..Config::default()
            },
            7,
        );
        let hello = Hello {
            authority: Authority::Simulate,
            ..make_hello("w")
        };
        let sid = shard.hello(&hello, Claims::default()).unwrap();
        let welcome = ServerMsg::decode(&shard.take_out(sid)[0]).unwrap();
        assert!(matches!(
            welcome,
            ServerMsg::Welcome(Welcome {
                authority: Authority::Validate,
                ..
            })
        ));
        // The place proposed is the place taken, whatever the input says.
        let run = Input {
            move_x: 50.0,
            ..Input::default()
        };
        propose_input(&mut shard, sid, 1, [3.0, 0.0, 4.0], Some(run));
        shard.step();
        shard.step();
        let proposed = AvatarState::from_world(100.0, [3.0, 0.0, 4.0], [0.0; 3], 0.0);
        assert_eq!(shard.avatars[&sid].state, Some(proposed));
        assert!(shard.rewind_positions("w", shard.tick).is_empty());
    }

    #[test]
    fn extreme_cells_and_ping_flood_do_not_overflow_or_unboundedly_queue() {
        assert!(!near([i32::MAX, 0, 0], [i32::MIN, 0, 0], 1));
        assert!(near(
            [i32::MAX, 0, i32::MIN],
            [i32::MAX - 1, 0, i32::MIN + 1],
            1
        ));

        let cfg = Config {
            cell_size: 1.0,
            radius: 2,
            bounds_min: [f64::NEG_INFINITY; 3],
            bounds_max: [f64::INFINITY; 3],
            ..Config::default()
        };
        let mut shard = Shard::new(cfg, 99);
        let sid = shard
            .hello(
                &make_hello("w"),
                Claims {
                    player: "edge".into(),
                    ..Claims::default()
                },
            )
            .unwrap();
        let _ = shard.take_out(sid);

        // Place avatar at i32::MAX cell and step + deliver event: must not overflow.
        let mut st = AvatarState::from_world(1.0, [0.0, 0.0, 0.0], [0.0; 3], 0.0);
        st.cell = [i32::MAX, 0, i32::MIN];
        shard
            .receive(
                sid,
                &ClientMsg::Propose(Propose {
                    seq: 1,
                    base: 0,
                    ack_tick: 0,
                    ack_bits: 0,
                    teleport: false,
                    state: st,
                    sections: Vec::new(),
                })
                .to_bytes(),
            )
            .unwrap();
        shard.step();
        shard
            .receive(
                sid,
                &ClientMsg::Event {
                    channel: 0,
                    data: vec![1],
                }
                .to_bytes(),
            )
            .unwrap();
        let _ = shard.take_out(sid);

        // Flood 1000 pings in one tick: rate-limited to PINGS_PER_SECOND (4).
        for i in 0..1000u32 {
            shard
                .receive(sid, &ClientMsg::Ping { time: i }.to_bytes())
                .unwrap();
        }
        let pongs = shard.take_out(sid);
        assert!(
            pongs.len() <= PINGS_PER_SECOND as usize,
            "ping flood must be rate-limited, got {}",
            pongs.len()
        );
    }
}
