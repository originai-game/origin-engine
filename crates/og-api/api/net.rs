//! Deterministic lockstep over a room: every peer runs the whole world, and what crosses the room is each player's input, one per tick, and the world's hash. Turn it on with og.Lockstep and join a room (og.platform.roomJoin); once the room holds `players` peers the authority (the lowest peer number) starts, and tick t runs when every seated player's input for t is in (in rollback, on a prediction re-run when the input differs).
//! Systems read og.PlayerInput and give this peer's input with og.net.submit; og.Desync reports the first tick whose hashes differ.
#![og::module(
    net,
    split(net),
    core(Lockstep, PlayerInput, SeatDropped, SeatRejoined, submit)
)]

/// How a room's peers take their ticks (og.Lockstep.mode).
pub enum NetMode {
    /// Each tick waits until every seated player's input for it is in: no prediction, no rollback; a late input holds the world.
    lockstep,
    /// A tick runs on a missing input predicted as the player's last, up to maxPredictionTicks past the last tick whose inputs are all in; when the real input differs the world is rewound to its snapshot and the ticks re-run within the frame (GGPO-style). A geometry, material, render target, terrain or instance set a system makes then takes the handle it had, on every peer; one the re-run no longer makes is freed, and one destroyed goes once its tick is final. Hashes and og.Desync cover the confirmed world. A sound only the prediction played is cut off, and one the prediction missed starts late, by at most 100 ms: later than that, a loop, or a sound with nine tenths of it still to come, joins at its playhead, and a shorter one is not heard on this peer, though the world plays it on every peer alike (og.SoundStarted, AudioEvent.played). inputDelayTicks and maxPredictionTicks bound how late an input comes.
    rollback,
}

/// A NetMode field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = NetMode)]
pub struct NetMode;

/// Lockstep's settings and this peer's place. The game sets enabled, players, inputDelayTicks and hashEveryTicks (the authority's are the room's once it starts: changes while running wait for the next start); the engine sets localPlayer and running. It is this peer's own: never hashed, never compared.
#[og::aliases(
    "deterministic lockstep, input sync, RTS networking, peer to peer simulation, same simulation on every peer, only inputs sent"
)]
#[og::resource]
pub struct Lockstep {
    /// Whether the world takes its ticks in lockstep when in a room.
    pub enabled: bool,
    /// The seats: the peers lockstep waits for before it starts, and whose inputs each tick waits for.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(16)]
    pub players: u32,
    /// This peer's seat, the og.PlayerInput.player its input drives; `players` while it watches (a peer beyond the seats). 0 before the start.
    #[og::readonly]
    pub localPlayer: u32,
    /// Ticks between a player's input and the tick it acts on: the time the input has to cross the room.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(30)]
    #[og::unit(ticks)]
    pub inputDelayTicks: u32,
    /// How often the peers exchange their world hashes, in ticks (every tick is hashed, so the first divergent tick is exact); 0 compares nothing.
    #[og::default(10)]
    #[og::min(0)]
    #[og::max(600)]
    #[og::unit(ticks)]
    pub hashEveryTicks: u32,
    /// Whether lockstep runs: the room filled the seats and the authority started (until this peer leaves the room or turns it off).
    #[og::readonly]
    pub running: bool,
    /// lockstep (the default: every tick waits for every input) or rollback (ticks run on predicted inputs and are rewound when an input differs; set before the room starts, the authority's is the room's).
    pub mode: NetMode,
    /// Milliseconds a running peer may stay silent before its seat is dropped (og.SeatDropped); 0 never drops a peer still in the room, so the room waits for it as long as it takes. Only a run on real time counts it: `og test`, `og run --headless` and `og render` take it as 0 whatever the game sets, so a peer slow to compile or draw keeps its seat there. A dropped peer holds its world this long for the room's, then plays on alone with `running` false until it comes; when peers hear each other only one way, those the run cannot go on with leave it for good and play on alone, instead of all waiting for ever. The authority's is the room's.
    #[og::default(5000)]
    #[og::min(0)]
    #[og::max(600000)]
    #[og::unit(ms)]
    pub stallTimeoutMs: u32,
    /// Whether a dropped player that comes back (also under a new peer number after a lost connection, or as a newcomer of the same name) takes its seat again (og.SeatRejoined); when off, a seat once dropped stays empty and newcomers take only seats never held. The authority's is the room's.
    #[og::default(true)]
    pub rejoin: bool,
    /// In rollback, the most ticks this peer runs past the last tick whose inputs are all in before it waits (a peer also predicts no further than it can re-simulate in half a frame).
    #[og::default(8)]
    #[og::min(1)]
    #[og::max(30)]
    #[og::unit(ticks)]
    pub maxPredictionTicks: u32,
}

/// One player's input for this tick, the same on every peer: the engine writes every field but `player` at the start of each tick from the seat's input (zero for a seat nobody holds, and before its holder's first input). Its packed bytes are what crosses the room, read through this layout.
#[og::component]
pub struct PlayerInput {
    /// The seat whose input this entity carries (0 to og.Lockstep.players - 1); the game sets it when it spawns the player.
    pub player: u32,
    /// The buttons held, one bit each, as the game numbers them (bit 0 fire, bit 1 dash, ...).
    pub buttons: u32,
    /// The move axis, left -1 to right 1.
    #[og::min(-1)]
    #[og::max(1)]
    pub x: f32,
    /// The move axis, back -1 to forward 1.
    #[og::min(-1)]
    #[og::max(1)]
    pub y: f32,
    /// A second axis (aim, a cursor's world x), as the game uses it.
    pub aimX: f32,
    /// A second axis (aim, a cursor's world y), as the game uses it.
    pub aimY: f32,
    /// The tick these values are for: the tick now, once the engine wrote them.
    #[og::unit(tick)]
    #[og::readonly]
    pub tick: u32,
}

/// This peer's world and another's differ: sent once, at the start of the tick after the hashes showed it. The probe's `desync` dump (`dump_desync`) names the component and field that differ, once the other peer's snapshot of that tick arrived.
#[og::aliases("desync, out of sync, divergence, hash mismatch, simulation drift")]
#[og::event]
pub struct Desync {
    /// The first divergent tick: the world after it differs (og.Time.tick of the snapshots compared).
    pub tick: u32,
    /// The first peer whose world differs from this one.
    pub peer: u32,
    /// How many peers' worlds differ from this one.
    pub peers: u32,
}

/// A seat's player was dropped: it left the room, or stalled past og.Lockstep.stallTimeoutMs. Sent at the start of the first tick the seat is empty, the same tick on every peer (a hashed event: the confirmed world holds it); from then on its og.PlayerInput is the zero value until og.SeatRejoined.
#[og::event]
pub struct SeatDropped {
    /// The seat, og.PlayerInput.player.
    pub seat: u32,
    /// The peer that held it.
    pub peer: u32,
    /// The first tick the seat is empty (og.Time.tick now).
    pub tick: u32,
    /// Whether the peer left the room (else it stalled and may come back).
    pub left: bool,
}

/// A seat held before is taken again, by its returning player (og.Lockstep.rejoin) or a newcomer: sent at the start of the first tick of its new holder's input, the same tick on every peer (hashed).
#[og::event]
pub struct SeatRejoined {
    /// The seat.
    pub seat: u32,
    /// The peer that holds it now.
    pub peer: u32,
    /// The first tick of its input (og.Time.tick now).
    pub tick: u32,
}

/// A running peer has sent nothing for a second (or half of stallTimeoutMs, if shorter): for a "waiting for player" message. This peer's own (wall time decides it): never hashed, and a peer that speaks again is reported again the next time it falls silent.
#[og::event]
pub struct PeerStalled {
    /// The silent peer.
    pub peer: u32,
    /// Its seat; og.Lockstep.players for a spectator.
    pub seat: u32,
    /// How long it has been silent, in milliseconds.
    #[og::unit(ms)]
    pub silentMs: u32,
}

/// This peer's player's input: og.PlayerInput's fields but `player` and `tick`.
#[og::desc]
pub struct InputDesc {
    /// The buttons held, one bit each.
    pub buttons: u32,
    /// The move axis, -1 to 1.
    pub x: f32,
    /// The move axis, -1 to 1.
    pub y: f32,
    /// A second axis.
    pub aimX: f32,
    /// A second axis.
    pub aimY: f32,
}

/// A game's own input shape (og.net.shape): the record each seat's input fills in place of og.PlayerInput, and the commands a seat gives on single ticks (an RTS's orders).
#[og::desc]
pub struct NetShapeDesc {
    /// The component every seat's input fills, one entity per player, in place of og.PlayerInput: a game's own with a u32 `player` field (the seat, set by the game); a u32 `tick`, when it has one, is written as og.PlayerInput's is. og.net.submitInput gives this peer's. Null keeps og.PlayerInput.
    pub input: Option<AnyComponent>,
    /// The component whose values are the commands (og.net.command, read with og.net.commands): a game's own with a u32 `player` field, which the engine sets to the seat that gave the command. Used as a record shape only: no entity needs to carry it. Null: no commands.
    pub command: Option<AnyComponent>,
    /// The most commands one seat gives for one tick; og.net.command refuses one more.
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(256)]
    pub maxCommands: u32,
}

/// One peer's hold on a seat.
pub struct LockstepSeat {
    /// The seat.
    pub seat: u32,
    /// The peer that holds (or held) it.
    pub peer: u32,
    /// The first tick of its input.
    #[og::unit(ticks)]
    pub since: f64,
    /// The last tick of its input, once it was dropped.
    #[og::unit(ticks)]
    pub until: Option<f64>,
    /// Whether it was dropped because it left the room (else it stalled).
    pub left: bool,
}

/// Lockstep on this peer, as the probe and a HUD read it.
pub struct LockstepStatus {
    /// Whether lockstep runs.
    pub running: bool,
    /// This peer's number; null in no room.
    pub peer: Option<u32>,
    /// The peers present, by number.
    pub peers: List<u32>,
    /// The tick lockstep started (or this peer joined it) at.
    #[og::unit(ticks)]
    pub startTick: Option<f64>,
    /// The seats, while running.
    pub players: Option<u32>,
    /// Every seat's holds, in order.
    pub seats: List<LockstepSeat>,
    /// The running peers without a seat.
    pub spectators: List<u32>,
    /// The seats whose input for the next tick has not arrived.
    pub waitingFor: List<u32>,
    /// Tick boundaries this peer waited at for an input.
    pub waits: f64,
    /// The first divergent tick, once og.Desync was sent.
    pub desync: Option<u32>,
    /// Whether the room runs in rollback (og.Lockstep.mode, the authority's).
    pub rollback: bool,
    /// The room's maxPredictionTicks while running in rollback; 0 in lockstep.
    #[og::unit(ticks)]
    pub maxPredictionTicks: Option<u32>,
    /// The last tick whose every seat's input has arrived.
    #[og::unit(ticks)]
    pub confirmedTick: Option<f64>,
    /// The last tick whose world is final: run on real inputs only, the world og.net.finalHash and the hashes the peers compare cover.
    #[og::unit(ticks)]
    pub finalTick: Option<f64>,
    /// The last tick through which every other running peer has all of this peer's inputs (each input message acknowledges); null alone or before the start.
    #[og::unit(ticks)]
    pub acknowledged: Option<f64>,
    /// Ticks the world now runs past its last confirmed tick (0 in lockstep).
    #[og::unit(ticks)]
    pub predictedTicks: u32,
    /// Rewinds this peer made since lockstep started.
    pub rollbacks: f64,
    /// Ticks this peer ran again after a rewind.
    #[og::unit(ticks)]
    pub resimulatedTicks: f64,
    /// The running peers silent for a second or more (og.PeerStalled).
    pub stalled: List<u32>,
    /// Seats (and spectators) this peer has seen dropped since it joined the room.
    pub drops: f64,
    /// The bytes of the snapshots kept for a rewind: one per tick not yet final.
    #[og::unit(bytes)]
    pub snapshotBytes: f64,
}

/// Give this peer's player's input: in lockstep, for the tick inputDelayTicks ticks from the one running (sent to every peer when the tick ends); otherwise, for the next tick. It holds until the next call. Callable from a system.
#[og::returns("Refused for an axis that is not finite.")]
pub fn submit(
    /// The world.
    world: World,
    /// The buttons and axes.
    input: InputDesc,
) -> Result<Void> {
}

/// Give the room a game's own input shape: a component of the game's in place of og.PlayerInput, and commands (an RTS's orders, a card played, a unit built) that act on one tick only, never repeated by a prediction. Call it in setup or start, outside a system and before the room starts, the same on every peer: a peer whose shape differs is refused the room's start. Without a call, og.PlayerInput and no commands.
#[og::returns(
    "Refused inside a system, while lockstep runs, or for a component that is not a game's own with a u32 `player` field."
)]
pub fn shape(
    /// The world.
    world: World,
    /// The input component, the command component and the most commands per tick.
    desc: NetShapeDesc,
) -> Result<Void> {
}

/// Give this peer's player's input when og.net.shape named an input component: its fields as og.net.submit's (`player` and `tick` are the engine's). It holds until the next call. Callable from a system.
#[og::returns("Refused for another component than the shape's, or a field that does not fit.")]
pub fn submitInput<C: AnyComponent>(
    /// The world.
    world: World,
    /// The input component og.net.shape named.
    component: C,
    /// Its fields; omitted ones take their defaults.
    value: Partial<Value<C>>,
) -> Result<Void> {
}

/// Give a command for this peer's player: in lockstep, for the tick inputDelayTicks ticks on (with this tick's input), sent once and read on every peer by og.net.commands at that tick; alone, or with lockstep off, at the next tick. Given while a rollback re-simulates a tick it is ignored (its first run gave it already). Callable from a system.
#[og::returns(
    "Refused with no command shape, for another component, or past maxCommands this tick."
)]
pub fn command<C: AnyComponent>(
    /// The world.
    world: World,
    /// The command component og.net.shape named.
    component: C,
    /// Its fields (`player` is the engine's).
    value: Partial<Value<C>>,
) -> Result<Void> {
}

/// The commands every seat gave for the tick now running, the same list on every peer: by seat, then in the order given, each with `player` set to its seat. Empty without a command shape. Callable from a system.
#[og::returns("Refused for another component than the shape's.")]
pub fn commands<C: AnyComponent>(
    /// The world.
    world: World,
    /// The command component og.net.shape named.
    component: C,
) -> Result<List<Value<C>>> {
}

/// Lockstep on this peer: running, the seats and who it waits for.
pub fn status(
    /// The world.
    world: World,
) -> LockstepStatus {
}

/// Whether the tick running is a rollback's re-simulation: the world was rewound and this tick runs again, so its presentation already happened once. The engine already plays each sound once and snaps the view; a game's own presentation checks this. False in lockstep and alone. Callable from a system.
pub fn resimulating(
    /// The world.
    world: World,
) -> bool {
}

/// The shared hash (og.net.hash) of the final world of `tick`, hex: the world every peer agrees on once each input for the ticks before it arrived, kept for the last 1024 final ticks while hashing (hashEveryTicks above 0). In lockstep every tick run is final; in rollback a tick is final some ticks after it first ran. Null before the tick is final, after it is no longer kept, or outside lockstep.
pub fn finalHash(
    /// The world.
    world: World,
    /// The tick, in ticks: the world after tick - 1 ran, as og.Time.tick reads.
    tick: f64,
) -> Option<String> {
}

/// The world's shared hash now, hex: the hash lockstep compares, which leaves this peer's session out (og.Input, og.Lockstep, input and room events, the UI's focus, ...). Two peers at the same tick agree on it exactly when their simulations agree; the world dump's `hash` covers everything and differs between peers.
pub fn hash(
    /// The world.
    world: World,
) -> String {
}
