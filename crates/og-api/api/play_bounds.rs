#![og::part(play)]

/// The outline of og.WorldBounds.
pub enum BoundsShape {
    /// The box from min to max.
    r#box,
    /// The ellipse that fits min to max along the axes of `plane` (a circle where they are equal; an ellipsoid with xyz).
    ellipse,
    /// The polygon `corners` gives.
    polygon,
}

/// A BoundsShape field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = BoundsShape)]
pub struct BoundsShape;

/// Where the world ends: one region, for every entity. An entity with an og.EdgeRule does what the rule says there, in every build, a published one too. The ground ends by its own recipe: the terrain stage `edge` takes the same shape, min, max and corners and eases it into the sea or up into mountains.
/// Outside publish builds the default invariants check the same region after every tick: a root entity without an og.EdgeRule fails outside it, one with a rule only when the rule was not kept (held and yet outside, or outside longer than `after`). A world that never names it has no bounds and keeps its hash.
#[doc = r#"```ts
import { og, type Entity, type World } from "@origingame/engine";
export function closeWorld(world: World, player: Entity, shell: Entity) {
  const bounds = world.resource(og.WorldBounds);
  if (bounds.ok) Object.assign(bounds.value, {
    shape: "ellipse",
    min: { x: -500, y: -50, z: -500 },
    max: { x: 500, y: 400, z: 500 },
  });
  // Held at the edge; out of the bottom for two seconds, back at the start.
  world.insert(player, og.EdgeRule, { action: "hold", radius: 0.5, below: "back", after: 2, to: { x: 0, y: 2, z: 0 } });
  world.insert(shell, og.EdgeRule, { action: "despawn" });
}
// The ground under it, an island: a stage of og.procgen.landscape and the other terrain recipes.
export const shore = { kind: "edge", shape: "ellipse", height: -20, width: 120, wander: 60 } as const;
```"#]
#[og::aliases(
    "kill zone, kill plane, Unreal KillZ, out of bounds, fell out of the world, level limits, world border, map edge, play area, invisible wall"
)]
#[og::resource]
pub struct WorldBounds {
    /// The lowest corner.
    #[og::default(-1000, -1000, -1000)]
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub min: Vector3,
    /// The highest corner.
    #[og::default(1000, 1000, 1000)]
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub max: Vector3,
    /// Leave the bounds unchecked by the default invariants; an og.EdgeRule still acts.
    pub off: bool,
    /// Its outline.
    pub shape: BoundsShape,
    /// The axes an ellipse or a polygon lies along; the axes left over run from min to max (heights, for xz). A polygon takes xyz as xz. A box ignores it.
    pub plane: WorldOriginPlane,
    /// polygon: up to 32 corners as pairs along the plane's two axes (x, z for xz), in metres from the middle of min and max, in order around it; concave is fine, crossing itself is not. Fewer than three keep the box.
    pub corners: List<f32, 64>,
}

/// What an entity does at the edge of og.WorldBounds.
pub enum EdgeAction {
    /// Stops there and slides along it, as at a wall.
    hold,
    /// Only tells: og.EdgeEvent, og.EdgeRule.place and distance.
    tell,
    /// Comes off it, `restitution` of its speed kept. Needs og.Velocity or a controller; without one it holds.
    bounce,
    /// Pushed back inside from `margin` on, harder the farther it goes; it may stand outside meanwhile. Needs og.Velocity or a controller.
    push,
    /// Comes in on the opposite side (through the middle of an ellipse or a polygon), its velocity kept.
    wrap,
    /// Despawned with everything under it, `after` seconds outside.
    despawn,
    /// Put at `to`, at rest, `after` seconds outside.
    back,
    /// In `below`: whatever `action` is. In `action`: hold.
    same,
}

/// An EdgeAction field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = EdgeAction)]
pub struct EdgeAction;

/// Where an entity is against og.WorldBounds.
pub enum EdgePlace {
    /// Inside, farther than `margin` from the edge.
    inside,
    /// Inside, within `margin` of the edge.
    near,
    /// Past the edge, or held at it.
    out,
}

/// An EdgePlace field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = EdgePlace)]
pub struct EdgePlace;

/// What its entity does at the edge of og.WorldBounds; naming it registers the bounds too. Judged after each physics step by where the entity stands in the world, under a parent as well as a root, however far it went in the tick: a body thrown past the edge in one tick is held at it. Rigid bodies and controllers keep what the edge leaves of their velocity, and a held controller keeps its ground, so it can jump and walk along the edge.
/// wrap and back are cuts: the entity, what is under it and its og.Trail are drawn where it comes in, never across the world (og.render.snap). A late system that moves an entity out is answered at the next tick.
/// It is all world state: saves, replays, rollbacks and every og.net peer agree.
#[og::aliases(
    "invisible wall, out of bounds respawn, return to the battlefield, screen wrap, toroidal world, world border push, clamp position, despawn off screen"
)]
#[og::component]
pub struct EdgeRule {
    /// What it does at the edge.
    pub action: EdgeAction,
    /// What it does under min.y instead: falling out of the bottom.
    #[og::default(same)]
    pub below: EdgeAction,
    /// How far from the edge its middle is stopped, so all of it stays inside.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// How far inside the edge it counts as near, and a push begins.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub margin: f32,
    /// push: the acceleration at the edge, rising evenly from none at `margin` and on to twice this as far outside.
    #[og::default(20)]
    #[og::min(0)]
    #[og::unit(mps2)]
    #[og::tunable]
    pub strength: f32,
    /// bounce: the share of the speed into the edge it comes off with.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub restitution: f32,
    /// despawn, back: how long it may stay outside; coming back in starts it again. 0: at once.
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub after: f32,
    /// back: where in the world it is put.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub to: Vector3,
    /// Written: where it is.
    #[og::readonly]
    pub place: EdgePlace,
    /// Written: how far inside the edge it is, `radius` taken off; negative outside.
    #[og::unit(m)]
    #[og::readonly]
    pub distance: f32,
    /// Written: how long it has been outside, in scaled time.
    #[og::unit(s)]
    #[og::readonly]
    pub outFor: f32,
    /// Written: where it was after the last tick.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub last: Vector3,
    /// Written: whether the rule has run, and `last` holds a place.
    #[og::readonly]
    pub seen: bool,
}

/// An entity with an og.EdgeRule came near the edge, reached or passed it, came back, or was moved by its rule. Sent on the tick it happens, in entity order.
#[og::aliases("on leave area, OnTriggerExit world bounds, left the map, player out of bounds")]
#[og::event]
pub struct EdgeEvent {
    /// The entity; a despawned one is gone when this is read.
    pub entity: Entity,
    /// Where it is now.
    pub place: EdgePlace,
    /// What its rule does there.
    pub action: EdgeAction,
    /// Whether the rule moved it across (wrap), put it back or despawned it on this tick.
    pub acted: bool,
    /// How far inside the edge it was before the rule acted; negative outside.
    #[og::unit(m)]
    pub distance: f32,
    /// The nearest point of the edge then.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// The direction inward there.
    pub normal: Vector3,
}
