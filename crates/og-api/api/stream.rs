//! Named groups load one pack each, by priority within a memory budget (256 MiB by default). What the game asks for (og.stream.request, og.scene.preload) is world state: a snapshot holds it and a restore puts it back. When a pack lands is host input, never saved, hashed or replayed. Resident means pack readiness. Until its group is resident and its textures are prepared a grouped model is drawn nowhere, neither on og.Model nor in the copies og.CoverModel places; StreamStatus.ready is presentation-only and nondeterministic. Physics collides with its proxy meshes, independent of texture progress.
//! World cells (og.StreamCell) stream entities: a cell's sub-scene spawns while an og.StreamAnchor is near and despawns when none is, decided from world state as each tick starts; its state is world state.
#![og::module(stream, core(StreamCell, StreamAnchor, CellMember, PersistentId, StreamState))]

/// A world cell: loads its sub-scene's entities while an og.StreamAnchor is near its box, and despawns them when none is (the module's doc). Its box (or sphere) is the og.Volume on its entity; without one the cell is a point at the entity's position. The volume's `fade` is not read: `load` and `unload` are the cell's distances.
#[og::aliases(
    "open world streaming, load parts of the world near the player, level streaming, world partition"
)]
#[og::component]
pub struct StreamCell {
    /// The sub-scene it loads: set from the entity's `scene "<id>"` line when its scene spawns, or og.load.scene's handle for a cell spawned by game code. 0: none (the cell never loads).
    pub scene: Asset,
    /// Loads while an anchor is within this distance of the box (0: only while one is inside it).
    #[og::min(0)]
    #[og::unit(m)]
    pub load: f32,
    /// Unloads once every anchor is farther than this from the box, so an anchor on the edge does not load and unload it every tick; 0: 1.25 × load. Less than `load` is taken as `load`.
    #[og::min(0)]
    #[og::unit(m)]
    pub unload: f32,
    /// Loaded whatever the anchors while true (a cell game code needs, such as a quest's destination); set it false and the anchors decide again.
    pub pin: bool,
    /// Keep what happened in it: on unload its entities as they are are kept in the world's og.cells state (in snapshots, saves and the hash) and come back so when it loads again. False: it loads as authored every time.
    pub persist: bool,
    /// When true alongside `persist`, dynamically spawned root entities without `og.CellMember` (excluding `og.StreamCell` and `og.StreamAnchor`) that lie inside this cell's bounds on unload are captured and persisted with the cell.
    pub autoCapture: bool,
    /// The most of its entities spawned per tick while it loads (0: all in one tick, as every cell wanted when the world's first or second tick starts). `loaded` turns true, and CellEvent is sent, in the tick its last entity spawns; a cell unwanted before then despawns what it spawned and sends nothing.
    pub budget: u32,
    /// Written by the engine: true while the sub-scene's entities are in the world and its asset group is resident. A queued or failed group leaves the cell unloaded, logs the reason once and never holds the world's tick.
    #[og::readonly]
    pub loaded: bool,
}

/// What loads cells: every entity with one (the player, a vehicle, each player of a networked game) loads the cells within their StreamCell.load of it, from its world position. Without any anchor the og.Camera resource's position anchors (refused in an og.net session).
#[og::component]
pub struct StreamAnchor {
    /// Added to every cell's load and unload distances for this anchor: a fast vehicle reaches further than a walker.
    #[og::min(0)]
    #[og::unit(m)]
    pub reach: f32,
    /// The fastest it moves, for reading ahead: a cell's asset group is fetched once this anchor is within the cell's load distance plus reach plus 2 seconds at this speed. Read only for fetching, never by a tick (0: fetched at the load distance).
    #[og::min(0)]
    #[og::unit(mps)]
    pub maxSpeed: f32,
}

/// Which cell an entity came from: every entity a cell's sub-scene spawns carries one, and when the cell unloads every entity naming it, with its descendants, is despawned, wherever it has moved. Remove it from an entity to keep it past its cell's unload (an item the player picked up); the cell spawns the item again from its sub-scene when it loads again.
#[og::component]
pub struct CellMember {
    /// The cell's entity.
    #[og::readonly]
    pub cell: Entity,
}

/// Stable 64-bit identity that survives StreamCell unload/reload and save/restore across entity slot re-allocation.
#[og::component]
pub struct PersistentId {
    /// High 32 bits of the persistent identity.
    pub hi: u32,
    /// Low 32 bits of the persistent identity.
    pub lo: u32,
}

/// A cell loaded or unloaded: sent in the tick it happened, before any system runs, so the tick's systems read it with the cell's entities already spawned (or despawned).
#[og::event]
pub struct CellEvent {
    /// The cell's entity.
    pub cell: Entity,
    /// True: its sub-scene's entities spawned; false: its members and their descendants were despawned.
    pub loaded: bool,
    /// How many entities spawned or were despawned.
    pub entities: u32,
}

/// Where a streaming group is.
pub enum StreamState {
    /// Not wanted; models stay hidden, textures use stand-ins and sounds play silence.
    unloaded,
    /// Wanted, waiting for room in the memory budget.
    queued,
    /// Admitted: its pack is being read (its memory already counts).
    loading,
    /// Its pack is available. Textures may still be preparing; StreamStatus.ready is presentation readiness. Its tick is host input: the same on every native run, not on the web; simulation that must match across hosts waits on a cell group.
    resident,
    /// Its pack could not be read, or it alone needs more than the budget (StreamStatus.reason says which).
    failed,
}

/// `StreamEvent.state`: the group is unloaded (StreamState unloaded).
pub const STREAM_UNLOADED: u32 = 0;

/// `StreamEvent.state`: the group waits for room in the budget (StreamState queued).
pub const STREAM_QUEUED: u32 = 1;

/// `StreamEvent.state`: the group's pack is being read (StreamState loading).
pub const STREAM_LOADING: u32 = 2;

/// `StreamEvent.state`: the group's pack is available (StreamState resident), independently of texture worker progress.
pub const STREAM_RESIDENT: u32 = 3;

/// `StreamEvent.state`: the group failed (StreamState failed; og.stream.status says why).
pub const STREAM_FAILED: u32 = 4;

/// A group changed state: sent by og.stream at the start of the tick after the change. Session state, like the group's state: not saved, hashed or replayed, and when a pack lands is host input (natively the same on every run, on the web not). Show it; never decide simulation on it.
#[og::event]
pub struct StreamEvent {
    /// The group's name (at most 63 bytes).
    pub group: String,
    /// Its new state: STREAM_UNLOADED, STREAM_QUEUED, STREAM_LOADING, STREAM_RESIDENT or STREAM_FAILED (StreamState's order).
    pub state: u32,
}

/// One streaming group.
pub struct StreamStatus {
    /// Its name.
    pub name: String,
    /// The scene that declares it.
    pub scene: String,
    /// Where it is.
    pub state: StreamState,
    /// Presentation only, nondeterministic. True when resident, all model/proxy textures are prepared and their fade-in has finished; cell groups include shared-group models and ordinary sub-scenes, not nested cells. Not saved or hashed. Never drive gameplay, ticks or simulation with this value.
    pub ready: bool,
    /// Whether something wants it now: a request, the scene in place or the one og.scene.change waits to place, a timeline preparing its scene, or its trigger. World state, but for a distance or volume trigger, which follows the camera (og.Camera, session state).
    pub wanted: bool,
    /// Whether og.stream.request or og.scene.preload asked for it (until og.stream.release or og.scene.release). World state: a system may decide on it.
    pub requested: bool,
    /// Higher loads first and is evicted last.
    pub priority: i32,
    /// manual, distance, volume or cell.
    pub trigger: String,
    /// What its assets take once loaded, in bytes.
    #[og::unit(bytes)]
    pub memory: f64,
    /// Its pack's size, in bytes.
    #[og::unit(bytes)]
    pub bytes: f64,
    /// Bytes of its pack received: as they arrive while loading (on the web, from the fetch's body), its size once resident, 0 otherwise.
    #[og::unit(bytes)]
    pub received: f64,
    /// received over bytes, 0 to 1: 1 once resident. For a loading screen's bar; never decide a tick on it in a networked game.
    #[og::min(0)]
    #[og::max(1)]
    pub progress: f32,
    /// Its asset ids.
    pub assets: List<String>,
    /// Why it is queued or failed; empty otherwise.
    pub reason: String,
    /// The tick of its last change.
    pub since: f64,
    /// How many times it became resident.
    pub loads: u32,
    /// The bytes of its assets kept for the frame after it unloaded (counted in StreamBudget.used until let go); 0 otherwise.
    #[og::unit(bytes)]
    pub kept: f64,
}

/// The streaming memory budget and every group.
pub struct StreamBudget {
    /// The bytes resident and loading groups may take.
    #[og::unit(bytes)]
    pub budget: f64,
    /// The bytes they take now, with what unloaded groups keep for the frame.
    #[og::unit(bytes)]
    pub used: f64,
    /// Of `used`, the bytes of assets kept for the frame after their group unloaded (an array a sprite still draws, the map the frame is lit by, ...).
    #[og::unit(bytes)]
    pub kept: f64,
    /// The most they ever took (never above the budget at the time).
    #[og::unit(bytes)]
    pub peak: f64,
    /// Every group, by name.
    pub groups: List<StreamStatus>,
}

/// One streaming group's state. `requested` is world state, and `wanted` too but for a distance or volume group; `state`, `progress`, `received`, `since`, `loads`, `reason` and `kept` follow when packs land (host input) and `ready` the texture workers: show them, never decide simulation on them. Resident and StreamEvent describe pack readiness, not texture completion.
#[og::returns("Refused for a group no scene declares.")]
pub fn status(
    /// The world.
    world: World,
    /// The group's name, as its scene declares it.
    group: String,
) -> Result<StreamStatus> {
}

/// Ask for a group (any trigger) until og.stream.release: it loads from the next tick boundary, within the budget by its priority. The request is world state: a snapshot holds it and a restore puts the requests back as they were, so a group asked for after the snapshot unloads. Inside a system it is made as the system returns.
#[og::returns("Refused for a group no scene declares.")]
pub fn request(
    /// The world.
    world: World,
    /// The group's name.
    group: String,
) -> Result<Void> {
}

/// Stop asking for a group; it unloads at the next tick boundary unless something else wants it (StreamStatus.wanted). Inside a system it is made as the system returns.
#[og::returns("Refused for a group no scene declares.")]
pub fn release(
    /// The world.
    world: World,
    /// The group's name.
    group: String,
) -> Result<Void> {
}

/// The memory budget, what the groups take now, the peak and every group.
#[og::returns("The budget and the groups; refused only for a world that does not exist.")]
pub fn budget(
    /// The world.
    world: World,
) -> Result<StreamBudget> {
}

/// Set the memory budget from the next tick boundary; a lower one evicts the lowest-priority groups until the rest fit.
#[og::returns("Refused for a negative or non-finite size.")]
pub fn setBudget(
    /// The world.
    world: World,
    /// The bytes resident groups may take.
    bytes: f64,
) -> Result<Void> {
}
