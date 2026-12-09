//! Shared worlds: visitors of one large world see each other's avatars in real time, near them only. Each client runs its own world; a world server (`og world-server`) holds the avatars, checks each move and sends each client those near it; one configured with `"authority": "simulate"` moves every avatar itself from what its client asks for, and the client's own movement is a prediction the engine keeps on the server's (og.SharedCorrected). The game marks its avatar with og.SharedAvatar and moves it as always; every other visitor in sight is an og.RemoteAvatar entity the engine spawns, moves and despawns.
//! The host supplies the connection; game code names no URL or token. What the session delivers is host input, journaled with og.platform.journal.
#![og::module(shared, split(shared), core(SharedAvatar, RemoteAvatar, join, status))]

/// Where this client's session stands (og.SharedWorld.state).
pub enum SharedState {
    /// No session: og.shared.join was never called, or og.shared.leave ended it.
    off,
    /// Joining: the host asked its session provider for a connection and the server has not welcomed this client yet.
    connecting,
    /// In the world: the server took this client in; remote avatars arrive.
    joined,
    /// The connection was lost (or the server moved this client): the engine asks the provider for a new connection, backing off from 250 ms to 4 s for 30 s, and the server keeps this avatar 10 s for it to resume.
    reconnecting,
    /// The provider or the server refused this client, or reconnecting gave up: og.SharedLeft says why.
    refused,
}

/// A SharedState field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SharedState)]
pub struct SharedState;

/// This client's shared-world session: its settings, which the game sets, and where it stands, which the engine writes. Remote avatars are drawn `interpDelayMs` behind the newest server time this client has, between the two states around it.
#[og::aliases(
    "MMO, MMORPG, online presence, see other visitors, shared world, persistent world, open world online, visitors, avatars of others, server authoritative, interest management"
)]
#[og::resource]
pub struct SharedWorld {
    /// How often this client proposes its avatar's state, per second (at most the tick rate).
    #[og::default(20)]
    #[og::min(1)]
    #[og::max(60)]
    pub sendRateHz: u32,
    /// How far behind the newest server time remote avatars are drawn: two snapshots at the server's 20 Hz by default, so a lost one is covered.
    #[og::default(100)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(ms)]
    pub interpDelayMs: u32,
    /// How long a remote avatar whose updates stopped keeps moving along its last velocity before it holds.
    #[og::default(250)]
    #[og::min(0)]
    #[og::max(2000)]
    #[og::unit(ms)]
    pub extrapolateMs: u32,
    /// Where the session stands.
    #[og::readonly]
    pub state: SharedState,
    /// The remote avatars this client holds now (og.RemoteAvatar entities).
    #[og::readonly]
    pub inSight: u32,
}

/// Marks the one entity whose state this client shares: its og.Transform's position and its yaw (the rotation about y), the velocity its moves imply, and the fields of the game's avatar component (og.shared.shape) on the same entity. The first in entity order is the one shared.
#[og::aliases("local avatar, my character online, networked avatar, replicated avatar")]
#[og::component]
pub struct SharedAvatar {
    /// The avatar's kind: which of the server's movement rules it moves by (its top speed). A token that names a kind wins.
    pub kind: u32,
    /// The game's own buttons, a bit each, sent with every proposal to a server that simulates, for the systems the game runs there; the engine gives them no meaning.
    pub buttons: u32,
}

/// Another visitor in sight, written by the engine: it spawns the entity with an og.Transform (and the game's avatar component, og.shared.shape) when the visitor comes into sight, moves it every tick, and despawns it when the visitor leaves. The game adds its own visuals to it. Who it is: og.shared.remote.
#[og::aliases(
    "other visitors online, remote avatar, networked avatar, replicated entity, ghost, proxy"
)]
#[og::component]
pub struct RemoteAvatar {
    /// This client's number for it, while it is in sight.
    #[og::readonly]
    pub id: u32,
    /// Its kind (og.SharedAvatar.kind).
    #[og::readonly]
    pub kind: u32,
    /// The tick it came into sight.
    #[og::unit(ticks)]
    #[og::readonly]
    pub sinceTick: f64,
    /// The tick it last jumped (a teleport: drawn there at once, not moved across); 0 never.
    #[og::unit(ticks)]
    #[og::readonly]
    pub jumpedTick: f64,
}

/// A shared object near this visitor, written by the engine: an entity with an og.Transform and the game's object component (og.shared.shape), spawned when the object comes into sight, rewritten when anyone changes it (og.shared.put), despawned when it leaves sight or is removed. The server owns it: change it with og.shared.put and og.shared.remove, never by writing the entity. Its key: og.shared.object.
#[og::aliases(
    "networked object, replicated object, door state online, persistent world object, server-owned entity"
)]
#[og::component]
pub struct SharedObject {
    /// Its version: 1 when created, one more each change.
    #[og::readonly]
    pub version: u32,
}

/// The server took this client in: sent at the start of the tick after its welcome arrived, and again after a reconnect.
#[og::event]
pub struct SharedJoined {
    /// This player's opaque id, the provider's (at most 63 bytes).
    pub player: String,
    /// This player's display name (at most 63 bytes).
    pub name: String,
    /// Whether the server resumed this avatar from before a lost connection (it stayed where it was for the others).
    pub resumed: bool,
}

/// The session ended: og.shared.leave, a refusal, or reconnecting gave up. Every og.RemoteAvatar despawns the same tick.
#[og::event]
pub struct SharedLeft {
    /// Why: `left` (og.shared.leave), or a code and the provider's or the server's words: `unauthorized`, `full`, `version`, `shape`, `draining`, `unavailable` (no session provider here), `offline` (reconnecting gave up).
    pub reason: String,
}

/// A visitor came into sight: its og.RemoteAvatar entity exists from this tick.
#[og::event]
pub struct PresenceEntered {
    /// Its og.RemoteAvatar entity.
    pub entity: Entity,
    /// Its opaque player id (at most 63 bytes).
    pub player: String,
    /// Its display name (at most 63 bytes).
    pub name: String,
    /// Its kind.
    pub kind: u32,
}

/// A visitor left sight (or the world): its og.RemoteAvatar entity was despawned this tick.
#[og::event]
pub struct PresenceLeft {
    /// The entity it had.
    pub entity: Entity,
    /// Its opaque player id (at most 63 bytes).
    pub player: String,
}

/// The server refused a move of this avatar (faster than its kind allows, or outside the world's bounds) and the engine put it back: at the state the server holds, plus what it moved here since. A game may snap its camera or tell the player. Under a server that simulates (og.shared.status's `authority`), the avatar is where the server moved it, not where it was predicted here: the engine eases it there over about a third of a second, and puts it there at once when it is more than 5 m off.
#[og::event]
pub struct SharedCorrected {
    /// The proposal the correction answers.
    pub sequence: u32,
}

/// A shared object came into sight or changed: its og.SharedObject entity holds the new state from this tick.
#[og::event]
pub struct SharedObjectChanged {
    /// Its og.SharedObject entity.
    pub entity: Entity,
    /// Its key (at most 63 bytes).
    pub key: String,
    /// Its version now.
    pub version: u32,
}

/// A shared object left sight or was removed: its og.SharedObject entity was despawned this tick.
#[og::event]
pub struct SharedObjectGone {
    /// The entity it had.
    pub entity: Entity,
    /// Its key (at most 63 bytes).
    pub key: String,
}

/// The server's answer to this client's og.shared.put or og.shared.remove. Refused when the object's version was not the one expected, it lies outside this visitor's sight, or ops came faster than the server's events a second.
#[og::event]
pub struct SharedOpAnswered {
    /// The op, as og.shared.put or og.shared.remove returned it.
    pub op: u32,
    /// Whether the server applied it.
    pub taken: bool,
    /// The object's version now (0: there is none).
    pub version: u32,
}

/// Where a shared object is, and the version a change expects (og.shared.put).
#[og::desc]
pub struct SharedPutDesc {
    /// Where, in world space; within this visitor's sight.
    pub position: Vector3,
    /// Its rotation about y.
    #[og::unit(rad)]
    pub yaw: f32,
    /// Apply only while the object has this version (0: only if it does not exist yet): two visitors opening one door, the second is refused. Null: whatever it has.
    pub expect: Option<u32>,
}

/// Which shared object an og.SharedObject entity is.
pub struct SharedObjectInfo {
    /// Its key.
    pub key: String,
    /// Its version.
    pub version: u32,
}

/// What the game shares besides the transform (og.shared.shape).
#[og::desc]
pub struct SharedShapeDesc {
    /// The game's component whose fields every state carries (a locomotion mode, an appearance id): on the og.SharedAvatar entity, and written on each og.RemoteAvatar. Its packed bytes are at most 32. Null: none.
    pub avatar: Option<AnyComponent>,
    /// The game's component every shared object carries (a door's open state, a placed block's material): written on each og.SharedObject entity. Its packed bytes are at most 256. Null: no objects.
    pub object: Option<AnyComponent>,
    /// The game's component used as an event record (og.shared.send, og.shared.events): its packed bytes are at most 1024, and an Entity field named `from` is set to the sender's og.RemoteAvatar. Used as a shape only. Null: no events.
    pub event: Option<AnyComponent>,
}

/// Which world to join (og.shared.join).
#[og::desc]
pub struct SharedJoinDesc {
    /// The world's name on the server (at most 64 of letters, digits, `.`, `_` and `-`).
    #[og::default("main")]
    pub world: String,
}

/// Who an og.RemoteAvatar is.
pub struct SharedRemote {
    /// Its opaque player id.
    pub player: String,
    /// Its display name.
    pub name: String,
    /// Its kind.
    pub kind: u32,
    /// The tick it came into sight.
    #[og::unit(ticks)]
    pub sinceTick: f64,
}

/// The session, as a HUD or the probe reads it.
pub struct SharedStatus {
    /// `off`, `connecting`, `joined`, `reconnecting` or `refused`.
    pub state: String,
    /// What carries the session here: the session provider's name (`static` for a fixed endpoint, `player` for the platform's), or `none`.
    pub host: String,
    /// The connection's transport: `ws` (WebSocket) or `wt` (WebTransport, snapshots as datagrams); empty without one.
    pub transport: String,
    /// The world joined.
    pub world: String,
    /// This player's opaque id; empty before the welcome.
    pub player: String,
    /// This player's display name.
    pub name: String,
    /// The remote avatars held.
    pub inSight: u32,
    /// Visitors near this one the server does not send (past its 64 nearest).
    pub others: u32,
    /// The newest server tick received.
    #[og::unit(ticks)]
    pub serverTick: f64,
    /// The server's tick rate.
    pub serverHz: u32,
    /// Who moves this avatar: `validate` (this client, checked by the server) or `simulate` (the server, from the velocity this client's moves ask for, held to the kind's top speed; this client predicts); empty before the welcome.
    pub authority: String,
    /// Proposals sent.
    pub proposals: f64,
    /// Corrections received (og.SharedCorrected).
    pub corrections: u32,
    /// Bytes received in this session.
    #[og::unit(bytes)]
    pub bytesIn: f64,
    /// Bytes sent in this session.
    #[og::unit(bytes)]
    pub bytesOut: f64,
    /// Why the last session ended or was refused; empty while none did.
    pub reason: String,
}

/// Set what the game shares besides the transform: its avatar component and its event component. Call it outside a system before og.shared.join; its fingerprint is checked when joining, so every client of a world needs the same shape. Without a call, the transform alone and no events.
#[og::returns(
    "Refused inside a system, during a session, or for a component whose packed bytes are too many."
)]
pub fn shape(
    /// The world.
    world: World,
    /// The avatar component and the event component.
    desc: SharedShapeDesc,
) -> Result<Void> {
}

/// Join a shared world: the host asks its session provider for a connection (an endpoint and a token the engine never reads), the engine says hello, and og.SharedJoined arrives once the server takes this client in. The og.SharedAvatar entity is what it shares. A lost connection reconnects by itself.
#[og::aliases("connect to server, join online world, go online, enter MMO, MMO login")]
#[og::returns(
    "Refused during a session, with lockstep running (og.Lockstep), or for a world name that is not one. Without a session provider the join is refused when the host answers: og.SharedLeft says `unavailable`."
)]
pub fn join(
    /// The world.
    world: World,
    /// The world to join.
    desc: SharedJoinDesc,
) -> Result<Void> {
}

/// Leave the shared world: the server is told, and every og.RemoteAvatar despawns at the next tick (og.SharedLeft says `left`).
#[og::returns("Refused without a session.")]
pub fn leave(
    /// The world.
    world: World,
) -> Result<Void> {
}

/// Move this avatar anywhere at once (a map click, a portal): its og.Transform is set and the next proposal is a teleport, which the server takes past the speed rule when its policy allows, and remote clients draw at once instead of moving it across.
#[og::returns("Refused without an og.SharedAvatar entity or for a position that is not finite.")]
pub fn teleport(
    /// The world.
    world: World,
    /// Where, in world space.
    position: Vector3,
) -> Result<Void> {
}

/// Send an event to the visitors near this one (those whose sight holds this avatar): reliable, at most 1 KiB, rate-limited by the server. They read it with og.shared.events at the start of the tick after it arrives.
#[og::returns(
    "Refused without a joined session, without an event shape, or for another component."
)]
pub fn send<C: AnyComponent>(
    /// The world.
    world: World,
    /// The event component og.shared.shape named.
    component: C,
    /// Its fields; omitted ones take their defaults (`from` is the engine's).
    value: Partial<Value<C>>,
) -> Result<Void> {
}

/// The events delivered this tick, in the order they arrived, each with `from` set to its sender's og.RemoteAvatar when the component has that field. Callable from a system.
#[og::returns("Refused for another component than the shape's.")]
pub fn events<C: AnyComponent>(
    /// The world.
    world: World,
    /// The event component og.shared.shape named.
    component: C,
) -> Result<List<Value<C>>> {
}

/// Create or change a shared object near this visitor: the server applies it in the order ops arrive, and every visitor near it (this one too) sees its og.SharedObject entity change; og.SharedOpAnswered says whether it was taken. Kept across server restarts when the server keeps a store.
#[og::returns(
    "The op's number (og.SharedOpAnswered.op). Refused without a joined session, without an object shape, for another component, or a key that is not one."
)]
pub fn put<C: AnyComponent>(
    /// The world.
    world: World,
    /// The object's key in this world: 1 to 64 of letters, digits, `.`, `_`, `-`, `:` and `/` (`door/12`).
    key: String,
    /// The object component og.shared.shape named.
    component: C,
    /// Its fields; omitted ones take their defaults.
    value: Partial<Value<C>>,
    /// Where it is, and the version it expects.
    desc: SharedPutDesc,
) -> Result<u32> {
}

/// Remove a shared object near this visitor: its og.SharedObject entity despawns for everyone near it.
#[og::returns(
    "The op's number (og.SharedOpAnswered.op). Refused without a joined session or for a key that is not one."
)]
pub fn remove(
    /// The world.
    world: World,
    /// The object's key.
    key: String,
    /// Only while it has this version; null: whatever it has.
    expect: Option<u32>,
) -> Result<u32> {
}

/// Which shared object an og.SharedObject entity is: its key and version. Null for an entity that is not one.
pub fn object(
    /// The world.
    world: World,
    /// The og.SharedObject entity.
    entity: Entity,
) -> Option<SharedObjectInfo> {
}

/// Who an og.RemoteAvatar is: its player id, name and kind. Null for an entity that is not one.
pub fn remote(
    /// The world.
    world: World,
    /// The og.RemoteAvatar entity.
    entity: Entity,
) -> Option<SharedRemote> {
}

/// The session now: its state, what carries it, the avatars held, the server's tick, and the bytes and corrections so far.
pub fn status(
    /// The world.
    world: World,
) -> SharedStatus {
}
