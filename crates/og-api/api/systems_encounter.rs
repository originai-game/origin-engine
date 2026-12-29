//! The records og.systems.encounter carries out: an og.Encounter spends its og.EncounterWave budgets on og.EncounterKind enemies at places its og.EncounterSpawns allows, paced by time, by who is left and, with og.EncounterPacing, by how the players fare; og.Goal says what wins or loses it, and og.Respawn brings each player back at the last og.RespawnPoint of theirs.
//! The engine spawns each enemy as an entity with an og.Transform and an og.EncounterMember naming its kind; the game's hook on that component (defineHook, `add`) gives it its body, health and mind. Every number is the game's: a wave without a budget sends nobody. All of it is world state, drawn on forks of og.Rng, so saves, replays and lockstep peers agree. The ground is the x, z plane.
#![og::module(
    encounter,
    core(
        Encounter,
        EncounterWave,
        EncounterKind,
        EncounterSpawns,
        EncounterMember,
        EncounterPlayer,
        Goal,
        Respawn,
        RespawnPoint,
        view
    )
)]

/// How far an og.Encounter is.
pub enum EncounterState {
    /// Not begun: og.Encounter.active is false.
    waiting,
    /// Its waves come and its goals count.
    running,
    /// Every goal it needs is done; without goals, its waves are spent and nobody of them is left.
    won,
    /// A goal it needs failed, or every og.EncounterPlayer is down for good.
    lost,
}

/// An EncounterState field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = EncounterState)]
pub struct EncounterState;

/// Why a place was refused for an enemy, in the order the checks run.
pub enum SpawnRefusal {
    /// It was not.
    none,
    /// There is no place to try: no row of the table has the kind of place asked for, or there is neither a table nor a `nav`.
    noPlace,
    /// Nearer to a player than og.EncounterSpawns.minDistance.
    near,
    /// Further from every player than og.EncounterSpawns.maxDistance.
    far,
    /// As many of the encounter stand there as the place's capacity, or one stands on the very point.
    full,
    /// Not on `nav`: a wall, a hole, off the level.
    unwalkable,
    /// A collider is in the way of a body of the kind's size.
    blocked,
    /// A player sees it.
    seen,
    /// No path over `nav` leads from it to the nearest player.
    unreachable,
}

/// A SpawnRefusal field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SpawnRefusal)]
pub struct SpawnRefusal;

/// A fight in waves: its og.EncounterWave entities in order, spent on enemies by og.systems.encounter while it runs. An og.EncounterSpawns on the same entity says where they come from, an og.EncounterPacing how the players' state changes the pace, and og.Goal entities that name it what wins or loses it.
#[og::aliases(
    "wave spawner, enemy waves, spawn director, AI director, horde mode, survival mode, tower defence waves, encounter manager, spawn manager, enemy spawner"
)]
#[og::component]
pub struct Encounter {
    /// Its og.EncounterWave entities, in order.
    pub waves: List<Entity, 32>,
    /// It begins once this is true; false holds a running one where it is (a cutscene).
    #[og::default(true)]
    pub active: bool,
    /// After the last wave the last one comes again, without end.
    pub endless: bool,
    /// An endless encounter's last wave is this many times as rich each time it comes again.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub growth: f32,
    /// The most of it alive at once; 0 sets no limit.
    #[og::min(0)]
    #[og::tunable]
    pub maxAlive: u32,
    /// Each og.EncounterPlayer after the first adds this share to every budget and income.
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub perPlayer: f32,
    /// One that seeks (og.NavAgent) and has neither moved half a metre nor arrived for this long, out of every player's sight and minDistance, is put at a new place, so a wave never waits for one that is stuck; 0 leaves it.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub strandedTicks: u32,
    /// Written: how far it is.
    #[og::readonly]
    pub state: EncounterState,
    /// Written: the wave it is at, from 0; an endless one counts on past the last.
    #[og::readonly]
    pub wave: u32,
    /// Written: moving ticks since that wave began.
    #[og::unit(ticks)]
    #[og::readonly]
    pub waveTicks: u32,
    /// Written: what that wave has left to spend.
    #[og::readonly]
    pub purse: f32,
    /// Written: ticks until its next group.
    #[og::readonly]
    pub wait: f32,
    /// Written: the last wave has nothing more to send.
    #[og::readonly]
    pub spent: bool,
    /// Written: how many of it live.
    #[og::readonly]
    pub alive: u32,
    /// Written: how many have come; those not alive have fallen or were despawned.
    #[og::readonly]
    pub spawned: u32,
    /// Written: how many were put at a new place (strandedTicks).
    #[og::readonly]
    pub moved: u32,
    /// Written: what most of the places last tried were refused for; none once one is found.
    #[og::readonly]
    pub refusal: SpawnRefusal,
    /// Written: moving ticks an enemy has waited for a place.
    #[og::unit(ticks)]
    #[og::readonly]
    pub refusedTicks: u32,
    /// Written: how many places the last search refused, by SpawnRefusal's order.
    #[og::readonly]
    pub refused: List<u32, 9>,
    /// Written: random draws taken, so a restored world draws on.
    #[og::readonly]
    pub draws: u32,
}

/// One wave: what it may spend, in groups of how many and how often, and when the next one comes. It is spent once its purse holds less than its cheapest kind costs and its income has ended.
#[og::aliases("wave definition, enemy wave, spawn budget, wave budget, intensity curve, threat budget")]
#[og::component]
pub struct EncounterWave {
    /// The og.EncounterKind entities it draws from.
    pub kinds: List<Entity, 16>,
    /// What it has to spend as it begins.
    #[og::min(0)]
    #[og::tunable]
    pub budget: f32,
    /// What it gains each second for `incomeTicks`, times the pace: a stream of enemies instead of a block of them.
    #[og::min(0)]
    #[og::tunable]
    pub income: f32,
    /// How long the income lasts, from the first group on.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub incomeTicks: u32,
    /// Ticks from its beginning to its first group.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub restTicks: u32,
    /// How many come together, from one place when they fit there.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(64)]
    #[og::tunable]
    pub group: u32,
    /// Ticks from one group to the next, at a pace of 1.
    #[og::default(60)]
    #[og::min(1)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub everyTicks: u32,
    /// Once spent, the next wave begins when at most this many of the encounter are alive (0: when it is cleared).
    #[og::min(0)]
    #[og::tunable]
    pub nextAtAlive: u32,
    /// The wave ends this long after it began, spent or not, and the next begins; 0 waits.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub nextAfterTicks: u32,
    /// The entity whose og.EncounterSpawns it uses; 0 the encounter's own.
    pub spawns: Entity,
}

/// A kind of enemy as an encounter buys it. What it is made of is the game's: its hook on og.EncounterMember reads which kind it is.
#[og::aliases("enemy type, enemy archetype, spawn cost, spawn weight, spawn table entry")]
#[og::component]
pub struct EncounterKind {
    /// What one takes from the wave's purse; at 0 it never comes.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub cost: f32,
    /// Its share of the draws among the kinds that can come.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub weight: f32,
    /// The first wave it comes in, from 0.
    #[og::min(0)]
    #[og::tunable]
    pub fromWave: u32,
    /// The most of this kind alive at once; 0 sets no limit.
    #[og::min(0)]
    #[og::tunable]
    pub maxAlive: u32,
    /// The radius a place must have free for it.
    #[og::default(0.4)]
    #[og::min(0.05)]
    #[og::max(20)]
    #[og::unit(m)]
    pub radius: f32,
    /// The height a place must have free for it.
    #[og::default(1.8)]
    #[og::min(0.1)]
    #[og::max(40)]
    #[og::unit(m)]
    pub height: f32,
    /// It opens doors: a place behind shut ones will do, each comes with an og.NavFilter whose `opensDoors` is true, and at a shut og.Door on its way og.encounter opens it and leaves it open; og.systems.interact turns the leaf and opens the link. A door that follows a `toggle` or has no og.Door is the game's to open: before one it waits, and counts as stuck (Encounter.strandedTicks). A hook that inserts an og.NavFilter of its own replaces this one: set `opensDoors` in it too. False: a shut door is a wall, and a place behind it refused as unreachable.
    pub opensDoors: bool,
    /// Written: how many of it live, over every encounter.
    #[og::readonly]
    pub alive: u32,
    /// Written: how many of it have come.
    #[og::readonly]
    pub spawned: u32,
}

/// Where enemies may come from: the og.Spot rows of `table` whose kind is `place`, or, without a table, anywhere on `nav` between `minDistance` and `maxDistance` of a player. A place is taken only if it passes every check; when none does nobody is spawned, og.Encounter.refusal and og.encounter.view say why, and it is tried again a moment later.
#[og::aliases(
    "spawn point, spawn zone, spawn area, spawn rules, off-screen spawning, spawn out of sight, spawn behind player"
)]
#[og::component]
pub struct EncounterSpawns {
    /// The og.table of og.Spot rows, loaded with og.table.load or og.table.replace; empty looks on `nav` round the players.
    pub table: str<96>,
    /// Which rows: those whose og.Spot.kind is this.
    pub place: str<32>,
    /// Where the table's zero is: a row's position counts from here, so a room placed somewhere else brings its table along. og.WorldOrigin moves it with the world.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub origin: Vector3,
    /// The grid or navmesh a place must be on, with a path to the nearest player; 0 checks neither.
    pub nav: Navigation,
    /// At least this far from every player.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub minDistance: f32,
    /// At most this far from some player; 0 sets no limit, but without a table a limit is needed.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// How far a player sees: nearer than this, a place in view is refused; 0 lets enemies appear in view.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub sight: f32,
    /// The width of a player's view, about the way its og.Transform faces (+Z); 360 is all round, which holds however fast the player turns. The camera is not asked: it is each machine's own.
    #[og::default(360)]
    #[og::min(0)]
    #[og::max(360)]
    #[og::unit(deg)]
    #[og::tunable]
    pub sightCone: f32,
    /// Collision layers whose fixed colliders hide a place and whose colliders of any kind block one; 0 is every layer.
    pub mask: u32,
    /// How many places one enemy tries in a tick.
    #[og::default(12)]
    #[og::min(1)]
    #[og::max(256)]
    pub tries: u32,
}

/// Lets the players' state change the pace, beside og.Encounter. Stress goes from 0 to 1: the most any living player has of `missingHealth` times the share of health it lacks plus `recentHurt` times the share it lost lately, plus `killRate` times the kills a second. The pace, `eager` at stress 0 and `calm` at 1, speeds up or slows down groups and income.
#[og::aliases(
    "dynamic difficulty, adaptive difficulty, Left 4 Dead AI Director, intensity, rubber banding, difficulty scaling, tension curve, build up peak relax"
)]
#[og::component]
pub struct EncounterPacing {
    /// Stress for a player without health.
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub missingHealth: f32,
    /// Stress for a player who lately lost its whole health (og.EncounterPlayer.fade).
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub recentHurt: f32,
    /// Stress for one kill a second; below 0, players who kill fast are sent more.
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub killRate: f32,
    /// Seconds a kill counts in the rate.
    #[og::default(8)]
    #[og::min(0.1)]
    #[og::max(600)]
    #[og::unit(s)]
    #[og::tunable]
    pub fade: f32,
    /// The pace at stress 0.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::tunable]
    pub eager: f32,
    /// The pace at stress 1.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::tunable]
    pub calm: f32,
    /// From this stress on nobody comes, until it falls to `resumeAt`; 0 never rests.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub restAt: f32,
    /// The stress at which a rest ends.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub resumeAt: f32,
    /// The longest a rest lasts, so that players who cannot heal are not left waiting; the next begins only once the stress has been below `restAt`. 0: until `resumeAt`, however long.
    #[og::default(1800)]
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub maxRestTicks: u32,
    /// Written: the stress now.
    #[og::readonly]
    pub stress: f32,
    /// Written: the pace now; 0 while it rests.
    #[og::default(1)]
    #[og::readonly]
    pub pace: f32,
    /// Written: it rests.
    #[og::readonly]
    pub resting: bool,
    /// Written: how long the last rest was, until the stress has been below `restAt`.
    #[og::readonly]
    #[og::unit(ticks)]
    pub restedTicks: u32,
    /// Written: kills a second.
    #[og::readonly]
    pub kills: f32,
}

/// An enemy an encounter sent, on its entity: og.systems.encounter spawns it at a place and the game's hook on this component dresses it, `defineHook("Dress", og.EncounterMember, { on: "add", writes: [...] }, (world, entity) => ...)`. An enemy the game placed itself joins when it is given one. It counts as alive until its og.Health is dead or it is despawned.
#[og::aliases("spawned enemy, on enemy spawned, wave enemy, dress spawned entity")]
#[og::component]
pub struct EncounterMember {
    /// Its og.Encounter.
    pub encounter: Entity,
    /// Its og.EncounterKind.
    pub kind: Entity,
    /// The wave it came in.
    pub wave: u32,
    /// Written: it has been counted.
    #[og::readonly]
    pub counted: bool,
    /// Written: where it was when it last moved.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub from: Vector3,
    /// Written: moving ticks it has seeked without moving from there.
    #[og::unit(ticks)]
    #[og::readonly]
    pub stillTicks: u32,
}

/// One of the players encounters are for, on an entity with an og.Transform and an og.Health: enemies come out of its sight, its state paces them, and goals count who stands where.
#[og::component]
pub struct EncounterPlayer {
    /// Its eyes are this far above its position.
    #[og::default(1.6)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::unit(m)]
    pub eyeHeight: f32,
    /// Seconds over which health lost lately is forgotten.
    #[og::default(8)]
    #[og::min(0.1)]
    #[og::max(600)]
    #[og::unit(s)]
    #[og::tunable]
    pub fade: f32,
    /// Written: the share of its health lost lately.
    #[og::readonly]
    pub hurt: f32,
    /// Written: its health a tick ago.
    #[og::readonly]
    pub health: f32,
}

/// What an og.Goal asks for.
pub enum GoalKind {
    /// `target` enemies of its encounter fall, or of the kind `of` over every encounter; a target of 0 is every one of its encounter, once the waves are spent.
    eliminate,
    /// A player stands in the area for `ticks`.
    hold,
    /// `subject` comes to the area alive.
    escort,
    /// A player comes to the area, or with `everyone` all who live.
    reach,
    /// The players' containers hold `target` of `item`.
    collect,
    /// `ticks` pass.
    survive,
}

/// A GoalKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = GoalKind)]
pub struct GoalKind;

/// How far an og.Goal is.
pub enum GoalState {
    /// Its encounter has not begun, or the goal it comes `after` is not over.
    waiting,
    /// It counts.
    active,
    /// It was met.
    done,
    /// Its subject was lost or its time ran out.
    failed,
}

/// A GoalState field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = GoalState)]
pub struct GoalState;

/// Something the players are to do. Its area is a box of `size` standing on its og.Transform, as an og.Spot's stands on its position, or the og.Spot row it names. Whatever its kind, it fails when its `subject` dies or its `limitTicks` run out. With `quest` and `step`, og.story's quest counts along: name the quest's objective and give it the same target (1 for hold, escort, reach and survive).
#[og::aliases(
    "objective, mission objective, win condition, lose condition, defend point, king of the hill, capture point, escort mission, payload, extraction, survive timer, kill count, fetch quest"
)]
#[og::component]
pub struct Goal {
    /// What it asks for.
    pub kind: GoalKind,
    /// The og.Encounter it wins or loses; 0 stands alone and always counts.
    pub encounter: Entity,
    /// The og.Goal that must be over first: done, or failed when it is optional.
    pub after: Entity,
    /// The encounter is won without it, and not lost by it.
    pub optional: bool,
    /// How many, for eliminate and collect.
    #[og::min(0)]
    #[og::tunable]
    pub target: u32,
    /// How long, for hold and survive.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub ticks: u32,
    /// The og.EncounterKind that counts, for eliminate; 0 is any.
    pub of: Entity,
    /// The row of the item table, for collect.
    pub item: TableRow,
    /// Who is escorted, or what must not be lost: an entity with an og.Health.
    pub subject: Entity,
    /// Its area's width, height and depth, standing on its og.Transform and turned with it.
    #[og::unit(m)]
    pub size: Vector3,
    /// The og.Spot row that is its area instead (og.table.row), in the frame of its og.Transform; one without a size is as large as `size`.
    pub spot: TableRow,
    /// Reach and hold need every living player in the area, not one.
    pub everyone: bool,
    /// Hold does not count while an enemy of the encounter stands in the area.
    pub contested: bool,
    /// What hold loses each tick nobody holds it; 0 keeps what it has.
    #[og::min(0)]
    #[og::tunable]
    pub decay: f32,
    /// It fails this long after it began to count; 0 never.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub limitTicks: u32,
    /// The id of the og.story quest it counts in; empty for none. A goal that is not optional fails the quest with it.
    pub quest: str<64>,
    /// The quest's objective.
    pub step: str<64>,
    /// Written: how far it is.
    #[og::readonly]
    pub state: GoalState,
    /// Written: what is done of `target` or of `ticks`; for escort and reach, 1 when done.
    #[og::readonly]
    pub count: f32,
    /// Written: moving ticks since it began to count.
    #[og::unit(ticks)]
    #[og::readonly]
    pub elapsedTicks: u32,
    /// Written: how many had fallen when it began to count.
    #[og::readonly]
    pub base: u32,
    /// Written: how many the quest has been told.
    #[og::readonly]
    pub told: u32,
}

/// Brings an entity with an og.Health back when it dies, each on its own: `waitTicks` later it stands at its own last og.RespawnPoint (before it touched one, where it first stood), revived. For a retry of the whole world, og.RespawnPoint.save keeps a checkpoint and world.restoreCheckpoint returns to it.
#[og::aliases(
    "respawn, revive, lives, extra lives, death and respawn, spawn protection, player death, co-op respawn"
)]
#[og::component]
pub struct Respawn {
    /// How many times it comes back; -1 without end.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub lives: i32,
    /// Moving ticks from its death to its return.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub waitTicks: u32,
    /// Ticks it cannot be hurt after its return, on its og.Hurt.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub safeTicks: u32,
    /// The share of og.Health.max it returns with.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(1)]
    #[og::tunable]
    pub health: f32,
    /// The radius it needs free where it returns; where others stand, it returns beside them.
    #[og::default(0.4)]
    #[og::min(0.05)]
    #[og::max(20)]
    #[og::unit(m)]
    pub radius: f32,
    /// The height it needs free.
    #[og::default(1.8)]
    #[og::min(0.1)]
    #[og::max(40)]
    #[og::unit(m)]
    pub height: f32,
    /// Written: where it returns to.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub position: Vector3,
    /// Written: the way it faces there, about +Y.
    #[og::unit(rad)]
    #[og::readonly]
    pub yaw: f32,
    /// Written: the og.RespawnPoint it last took; 0 before the first.
    #[og::readonly]
    pub point: Entity,
    /// Written: it has a place to return to.
    #[og::readonly]
    pub placed: bool,
    /// Written: moving ticks it has been down.
    #[og::unit(ticks)]
    #[og::readonly]
    pub downTicks: u32,
    /// Written: it is dead and has no life left.
    #[og::readonly]
    pub out: bool,
}

/// A place players come back to: an entity with an og.Respawn that enters the box of `size` standing on this og.Transform returns here from then on, facing its way.
#[og::aliases("checkpoint, save point, bonfire, spawn point, flag checkpoint, last checkpoint")]
#[og::component]
pub struct RespawnPoint {
    /// Its width, height and depth.
    #[og::default(2, 2, 2)]
    #[og::unit(m)]
    pub size: Vector3,
    /// The og.Spot row that is its place instead (og.table.row), in the frame of its og.Transform; one without a size is as large as `size`.
    pub spot: TableRow,
    /// One with a lower order never replaces one with a higher: going back does not set a player back.
    #[og::min(0)]
    pub order: u32,
    /// The name of a checkpoint of the whole world saved when it is first taken (world.saveCheckpoint); world.restoreCheckpoint of that name is the retry. Empty saves none.
    pub save: str<32>,
    /// Written: someone has taken it.
    #[og::readonly]
    pub taken: bool,
}

/// An encounter was won or lost. Read the tick after.
#[og::aliases("on wave complete, on victory, on defeat, all waves cleared")]
#[og::event]
pub struct EncounterEnded {
    /// The og.Encounter.
    pub encounter: Entity,
    /// Won, else lost.
    pub won: bool,
}

/// An encounter's next wave began. Read the tick after.
#[og::aliases("on wave start, next wave, wave number")]
#[og::event]
pub struct EncounterWaveStarted {
    /// The og.Encounter.
    pub encounter: Entity,
    /// Which wave, from 0.
    pub wave: u32,
}

/// An og.Goal began to count, was done or failed. Read the tick after.
#[og::aliases("on objective complete, objective failed, objective updated")]
#[og::event]
pub struct GoalChanged {
    /// The og.Goal.
    pub goal: Entity,
    /// What it is now.
    pub state: GoalState,
}

/// An og.Respawn brought its entity back. Read the tick after.
#[og::aliases("on respawn, player respawned, revived")]
#[og::event]
pub struct Respawned {
    /// Who.
    pub entity: Entity,
    /// Where it stands.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub position: Vector3,
    /// The lives it has left; -1 without end.
    pub lives: i32,
}

/// A goal as a HUD shows it (og.encounter.view).
pub struct GoalView {
    /// The og.Goal.
    pub goal: Entity,
    /// What it asks for.
    pub kind: GoalKind,
    /// How far it is.
    pub state: GoalState,
    /// 0 to 1.
    pub progress: f32,
    /// What is done: a count, or seconds for hold and survive.
    pub count: f32,
    /// What is asked: a count, or seconds.
    pub target: f32,
    /// Seconds until it fails; 0 without a limit.
    pub left: f32,
    /// The encounter is won without it.
    pub optional: bool,
}

/// An encounter as a HUD or a developer reads it (og.encounter.view).
pub struct EncounterView {
    /// How far it is.
    pub state: EncounterState,
    /// The wave it is at, from 1.
    pub wave: u32,
    /// How many waves it declares; an endless one goes on past them.
    pub waves: u32,
    /// How many live.
    pub alive: u32,
    /// How many have fallen.
    pub fallen: u32,
    /// The players' stress, 0 to 1 (og.EncounterPacing).
    pub stress: f32,
    /// The pace now.
    pub pace: f32,
    /// Why no enemy comes though one is due: how many places were tried and what refused each, in words for a developer. Empty when nothing holds it up.
    pub held: String,
    /// Its goals, in entity order.
    pub goals: List<GoalView>,
}

/// What an encounter is at, for a HUD, and what holds it up, for whoever builds it.
#[og::aliases("wave counter, enemies remaining, why are no enemies spawning, debug spawner, wave progress")]
#[og::reads(Encounter, EncounterPacing, Goal)]
#[og::host(false)]
#[og::returns("Null for an entity without og.Encounter.")]
pub fn view(
    /// The world.
    world: World,
    /// The og.Encounter.
    encounter: Entity,
) -> Option<EncounterView> {
}
