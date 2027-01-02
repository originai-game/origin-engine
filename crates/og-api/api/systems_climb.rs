//! The records og.systems.climb carries out: an og.Climber vaults low walls, climbs onto ledges and goes up and down an og.Ladder, by recorded clips, with its hands and feet held to the real edges and rungs. Walls and ledges are found from their colliders and need no mark.
#![og::module(climb, core(Climber, Ladder))]

/// What an og.Climber is doing.
pub enum ClimbMove {
    /// Nothing: the game moves it.
    none,
    /// Over a low wall, a hand and a foot on its top.
    vault,
    /// Onto a ledge by its hands.
    climb,
    /// On an og.Ladder.
    ladder,
}

/// A ClimbMove field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ClimbMove)]
pub struct ClimbMove;

/// A person, player or enemy, that vaults, climbs and uses ladders. Put it beside the og.CharacterController and list og.systems.climb after your own systems: `systems: [...yours, ...og.systems.climb]`. While `climb` is true it looks ahead of the entity's +Z for a wall within `reach`. One up to `vaultHeight` and `vaultDepth` with ground behind it is vaulted, a ledge up to `maxHeight` with room to stand is climbed, and an og.Ladder is taken at its foot or from its top. Nothing starts where the body would not fit. From then until `move` is none again the system moves the entity and its clip, whatever the game writes to both; the walk goes on under it.
/// Needs the `everyday` animation pack: `og apply --ops '[{"op":"installPack","kind":"anim","pack":"everyday"}]'`. To the walk of `og api show AnimationGraph` add, for Space to climb what is ahead and to jump elsewhere:
#[doc = r#"```ts
// Where the motor is made, `actor` being the child with the og.Skeleton:
must(w.insert(motor, og.Climber, { body: actor }));
// In the drive system, which also writes og.Climber. `z` is forward less back.
must(w.set(motor, og.Climber, { climb: down('jump') > 0, along: z }));
// A jump only where there is nothing to climb: the system answers the same tick.
// In the game: systems: [drive, ...og.systems.climb]
// A wall is any og.Collider. A ladder says where its rungs are:
const ladder = must(w.spawn({ position: { x: 3, y: 0, z: 5 } }));
must(w.insert(ladder, og.Ladder, { height: 2.9 }));
```"#]
/// An enemy takes the same component. Join the ground before a wall, a ledge or a ladder with its far side by an og.nav link of kind `jump` or `ladder` with `game: true`: as its og.NavAgent comes to the link it climbs by itself, and the system ends the crossing (og.nav.finishLink). With an og.CharacterController give the agent `drive: false` and walk towards its `waypoint` while its status is NAV_MOVING, or both move it. Only a ladder is climbed down; make the link up a ledge one-way.
/// The same ticks give the same moves: everything it knows is in its fields.
#[og::aliases(
    "parkour, mantle, mantling, ledge grab, ledge climb, climb up, climb wall, vault over, vaulting, hurdle, obstacle, hop fence, ladder climbing, climb ladder, traversal, freerunning, Unreal motion warping traversal, Assassin's Creed climbing"
)]
#[og::component]
pub struct Climber {
    /// Look for something to climb and take it. Hold it while running up: the move starts once near enough.
    pub climb: bool,
    /// Up (1) or down (-1) the ladder it is on, at `ladderSpeed`; 0 rests on the nearest rungs. Off at either end.
    #[og::min(-1)]
    #[og::max(1)]
    pub along: f32,
    /// Let go of a ladder: it falls.
    pub release: bool,
    /// The entity with the og.Skeleton, a child of this one; 0 is this one.
    pub body: Entity,
    /// How far ahead a wall may be for a move to start.
    #[og::default(1.6)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(m)]
    #[og::tunable]
    pub reach: f32,
    /// A lower wall is left alone: the controller steps or jumps.
    #[og::default(0.5)]
    #[og::min(0.3)]
    #[og::unit(m)]
    #[og::tunable]
    pub minHeight: f32,
    /// The highest ledge it climbs. Above 2.5 m it leaps farther than people do.
    #[og::default(2.4)]
    #[og::min(0)]
    #[og::max(3)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxHeight: f32,
    /// The highest wall it vaults; 0 vaults none and climbs instead.
    #[og::default(1.25)]
    #[og::min(0)]
    #[og::max(1.6)]
    #[og::unit(m)]
    #[og::tunable]
    pub vaultHeight: f32,
    /// The thickest wall it vaults; a thicker one is climbed.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1.5)]
    #[og::unit(m)]
    #[og::tunable]
    pub vaultDepth: f32,
    /// How fast vaults and climbs play. A vault goes up to half as fast again at a run.
    #[og::default(1.15)]
    #[og::min(0.25)]
    #[og::max(3)]
    #[og::tunable]
    pub speed: f32,
    /// How fast it goes up and down a ladder.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(3)]
    #[og::unit(mps)]
    #[og::tunable]
    pub ladderSpeed: f32,
    /// The collider layers it climbs; 0 is every layer.
    pub mask: u32,
    /// Written: what it is doing.
    #[og::readonly]
    pub r#move: ClimbMove,
    /// Written: the og.Ladder it is on.
    #[og::weak]
    #[og::readonly]
    pub ladder: Entity,
    /// Written: where the face it climbs meets its ground, before it.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub foot: Vector3,
    /// Written: the way it climbs, about +Y.
    #[og::unit(rad)]
    #[og::readonly]
    pub heading: f32,
    /// Written: the top's height over `foot`.
    #[og::unit(m)]
    #[og::readonly]
    pub height: f32,
    /// Written: how thick the vaulted wall is.
    #[og::unit(m)]
    #[og::readonly]
    pub depth: f32,
    /// Written: how far the ground beyond a vaulted wall is over `foot`.
    #[og::unit(m)]
    #[og::readonly]
    pub drop: f32,
    /// Written: how far past the face it comes to stand.
    #[og::unit(m)]
    #[og::readonly]
    pub landing: f32,
    /// Written: the clip it plays: 0 vault, 1 climb, 2 climbHigh, 3 ladder.
    #[og::readonly]
    pub clip: u32,
    /// Written: seconds into the clip.
    #[og::unit(s)]
    #[og::readonly]
    pub time: f32,
    /// Written: how fast the clip plays; below 0 it climbs down from a ladder's top.
    #[og::readonly]
    pub rate: f32,
    /// Written: turns of hands and feet up the ladder, two rungs each.
    #[og::readonly]
    pub rungs: f32,
    /// Written: seconds since the move began.
    #[og::unit(s)]
    #[og::readonly]
    pub since: f32,
    /// Written: how far it still is off the clip's way, which it eases onto.
    #[og::unit(m)]
    #[og::readonly]
    pub off: Vector3,
    /// Written: how far it is still turned from `heading`.
    #[og::unit(rad)]
    #[og::readonly]
    pub turned: f32,
    /// Written: the og.IkChain entities of its hands and feet.
    #[og::weak]
    #[og::readonly]
    pub rightHand: Entity,
    /// Written: see rightHand.
    #[og::weak]
    #[og::readonly]
    pub leftHand: Entity,
    /// Written: see rightHand.
    #[og::weak]
    #[og::readonly]
    pub rightFoot: Entity,
    /// Written: see rightHand.
    #[og::weak]
    #[og::readonly]
    pub leftFoot: Entity,
    /// Written: its og.Collider.mask from before, given back at the end: on the way it passes through what it climbs, and is still hit.
    #[og::readonly]
    pub collides: u32,
    /// Written: its og.CharacterController.gravityScale from before.
    #[og::readonly]
    pub gravity: f32,
    /// Written: its og.CharacterController.footLock from before.
    #[og::readonly]
    pub footLock: bool,
    /// Written: it holds an og.NavAgent with `drive` false on its link: `drive` is true until the move is over.
    #[og::readonly]
    pub held: bool,
}

/// A ladder for an og.Climber, upright: the entity stands at its foot with its +Z towards who climbs it. `height` is where one steps off at the top, level with the floor there. og.procgen.prop's `ladder` has its rungs where the defaults put them; for another give `rungs` and `first`.
#[og::aliases("ladder, rungs, climbable ladder, ladder volume")]
#[og::component]
pub struct Ladder {
    /// From its foot to the floor it leads to.
    #[og::default(2.6)]
    #[og::min(1)]
    #[og::unit(m)]
    pub height: f32,
    /// How many rungs, evenly apart over `height`; 0 is one every 29 cm.
    #[og::min(0)]
    pub rungs: u32,
    /// The lowest rung's height; 0 is six tenths of the way from one to the next.
    #[og::min(0)]
    #[og::unit(m)]
    pub first: f32,
}
