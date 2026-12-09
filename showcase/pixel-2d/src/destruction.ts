// What breaks. The rockfall past the shrine is a heap of loose stone, one
// cell a texel (og.PixelTerrain), across the way to the arena: a blade's
// blow blasts its face (og.destruction.explode2d), a dash into it bores
// through (a ray finds the face, og.destruction.carve2d), a struck piece
// splits (og.destruction.fracture2d), and the way is clear once no cell at
// a runner's height is left (og.destruction.cell2d). The meadow's crates
// are dynamic bodies a runner shoves along; a blow knocks one with an
// impulse and the second breaks it.
import { og, defineComponent, defineResource, defineSystem, LOCK_ROTATION_Z, u32, type Entity, type World } from "@origingame/engine";
import { grain, texels } from "./art.ts";
import { burst, FxCue } from "./fx.ts";
import { Runner } from "./runner.ts";
import { BIT, GROUND, LAYER, PLACE, must } from "./state.ts";

/** The heap's left edge and size in cells, and the meadow's crates. */
const HEAP = { x: PLACE.rubble - 1.6, w: 52, h: 44 };
const CRATES = [12.5, 21.5, 85.5];

/** A crate: the blows it has taken. */
export const Crate = defineComponent("CavernCrate", { blows: u32() });

/** The rubble's pieces thrown, blows, bores and whether the way is clear; crates broken, and ticks a runner spent shoving one. */
export const Rubble = defineResource("CavernRubble", { pieces: u32(), blows: u32(), bores: u32(), splits: u32(), cleared: u32(), crates: u32(), shoves: u32() });

export function startDestruction(world: World): void {
  const px = texels(world);
  const heap = must(world.spawn({ name: "rubble", position: { x: HEAP.x, y: GROUND, z: 0 } }));
  must(world.insert(heap, og.PixelTerrain, {
    width: HEAP.w, height: HEAP.h, cellSize: 1 / px, chunk: 16, ground: 0, bedrock: 0, seed: 7,
    color: { r: 0.33, g: 0.35, b: 0.46 }, bedrockColor: { r: 0.2, g: 0.21, b: 0.3 }, grain: grain(world), layer: LAYER.rubble,
    minPiece: 6, maxPieces: 24, layers: BIT.rubble, mask: BIT.solid | BIT.rubble | BIT.runner,
  }));
  // Three boulders' worth of stone.
  for (const [dx, dy, r] of [[1.6, 0.4, 1.35], [0.9, 0.9, 0.9], [2.3, 1.1, 0.95], [1.5, 1.8, 0.8]] as const) {
    must(og.destruction.fill2d(world, heap, { point: { x: HEAP.x + dx, y: GROUND + dy, z: 0 }, radius: r }));
  }
  const props = must(og.load.flipbook(world, "base/sprites/props"));
  CRATES.forEach((x, i) => {
    const crate = must(world.spawn({ name: `crate-${i}`, position: { x, y: GROUND + 0.55, z: 0 } }));
    must(world.insert(crate, og.RigidBody, { kind: "dynamic", mass: 12, lock: LOCK_ROTATION_Z }));
    must(world.insert(crate, og.Collider, { shape: "box", size: { x: 1.1, y: 1.1, z: 1 }, layers: BIT.body, mask: BIT.solid | BIT.body | BIT.runner | BIT.rubble, friction: 0.8 }));
    must(world.insert(crate, og.Velocity, {}));
    must(world.insert(crate, Crate, {}));
    const look = must(world.spawn({ name: `crate-${i}/look`, parent: crate, position: { x: 0, y: -0.55, z: 0 } }));
    must(world.insert(look, og.Sprite, { width: props.frameWidth / px, height: props.frameHeight / px, layer: LAYER.props }));
    must(world.insert(look, og.Flipbook, { sheet: props.sheet, clip: og.anim.clip(props, "crate"), playing: false }));
  });
}

/** Blows, dashes and splits on the rubble; blows on crates. */
export const Breakage = defineSystem(
  "Breakage",
  {
    reads: [og.HitEvent, og.PixelDetached, og.Contact],
    writes: [Rubble, Crate, FxCue],
    access: { read: [Runner, og.Transform, og.PixelPiece, og.PixelTerrain, og.Parent], write: [og.Velocity], resources: [og.ArtPixels] },
    state: "session",
    value: "playing",
  },
  (_q, _t, world) => {
    const log = must(world.resource(Rubble));
    const heap = world.find("rubble");
    if (heap === null) return;
    // A loose piece collides through colliders under it, the heap through its chunks' colliders, children of the terrain.
    const parentOf = (e: Entity): Entity | null => (world.has(e, og.Parent) ? must(world.get(e, og.Parent)).entity : null);
    const pieceOf = (e: Entity): Entity | null => {
      if (world.has(e, og.PixelPiece)) return e;
      const up = parentOf(e);
      return up !== null && world.has(up, og.PixelPiece) ? up : null;
    };
    const isHeap = (e: Entity) => e === heap || parentOf(e) === heap;
    // A swing strikes each chunk and each part of a piece it meets: one blast, one split each.
    const split = new Set<Entity>();
    let blasted = false;
    for (const d of world.events(og.PixelDetached)) {
      if (d.piece === 0) continue;
      log.pieces += 1;
      og.assert.reachable("the rubble breaks into pieces");
    }
    // A runner pressing against a crate shoves it (its og.PlatformerController's push).
    for (const c of world.events(og.Contact)) {
      if (c.sensor !== 0 || !((world.has(c.a, Runner) && world.has(c.b, Crate)) || (world.has(c.b, Runner) && world.has(c.a, Crate)))) continue;
      log.shoves += 1;
      og.assert.reachable("a runner shoves a crate");
    }
    for (const hit of world.events(og.HitEvent)) {
      if (!world.has(hit.owner, Runner)) continue;
      if (isHeap(hit.target)) {
        if (blasted) continue;
        blasted = true;
        log.blows += 1;
        must(og.destruction.explode2d(world, { point: hit.point, radius: 0.9, debris: 0.6, pieceCells: 30, speed: 5 }));
        must(og.camera.shake(world, 0.3));
        og.assert.reachable("a blade blasts the rubble");
      } else if (pieceOf(hit.target) !== null) {
        const piece = pieceOf(hit.target)!;
        if (split.has(piece) || must(world.get(piece, og.PixelPiece)).cells < 12) continue;
        split.add(piece);
        must(og.destruction.fracture2d(world, piece, { pieces: 3 }));
        log.splits += 1;
        og.assert.reachable("a struck piece splits");
      } else if (world.has(hit.target, Crate)) {
        const crate = must(world.get(hit.target, Crate));
        const at = must(world.get(hit.target, og.Transform)).position;
        if (crate.blows === 0) {
          must(world.set(hit.target, Crate, { blows: 1 }));
          // A hop away from the blade, short enough that the next swing reaches it.
          const away = at.x >= must(world.get(hit.owner, og.Transform)).position.x ? 1 : -1;
          must(og.physics.applyImpulse(world, hit.target, { x: away * 15, y: 45, z: 0 }));
          burst(world, "hit", hit.point.x, hit.point.y);
          og.assert.reachable("a blow knocks a crate");
        } else {
          burst(world, "poof", at.x, at.y);
          must(world.despawn(hit.target));
          log.crates += 1;
          og.assert.reachable("a crate breaks");
        }
      }
    }
    // A dashing runner bores into the heap's face where its ray meets it.
    for (const seat of [0, 1]) {
      const runner = world.find(seat === 0 ? "hero" : "hero-2");
      if (runner === null) continue;
      const r = must(world.get(runner, Runner));
      if (r.dashing === 0) continue;
      const feet = must(world.get(runner, og.Transform)).position;
      const ray = must(og.physics.castRay(world, { origin: { x: feet.x, y: feet.y + 1, z: 0 }, direction: { x: r.facing, y: 0, z: 0 }, maxDistance: 1.5, filter: { mask: BIT.rubble } }));
      if (ray === null || !isHeap(ray.entity)) continue;
      must(og.destruction.carve2d(world, heap, { point: ray.point, radius: 0.8 }));
      log.bores += 1;
      og.assert.reachable("a dash bores into the rubble");
    }
    // The way is clear once a runner's height holds no stone across the heap.
    if (log.cleared === 0) {
      let solid = 0;
      for (let x = HEAP.x + 0.1; x < HEAP.x + HEAP.w / texels(world); x += 0.25) {
        for (const y of [GROUND + 0.5, GROUND + 1.2, GROUND + 1.9]) if (must(og.destruction.cell2d(world, heap, { x, y, z: 0 })) !== 0) solid += 1;
      }
      if (solid === 0) {
        log.cleared = 1;
        og.assert.reachable("the way through the rubble is clear");
      }
    }
  },
);

export function destructionFacts(world: World) {
  const log = must(world.resource(Rubble));
  return { rubblePieces: log.pieces, rubbleBlows: log.blows, rubbleBores: log.bores, rubbleSplits: log.splits, rubbleCleared: log.cleared, cratesBroken: log.crates, crateShoves: log.shoves };
}
