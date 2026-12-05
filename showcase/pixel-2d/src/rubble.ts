// The rockfall past the shrine: a heap of loose stone across the path
// (og.PixelTerrain, one cell a texel) that blocks the way to the arena.
// The hero's blows blast it (og.destruction.explode2d): the first throws
// pieces off its face, the second clears the way.
import { og } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { ATTACK } from "./hero.ts";
import { HERO_LAYER, LAYER, PLACE, Run, TEXELS, must } from "./world.ts";

/** The heap's box: its left edge, the ground it stands on, its size in cells (a texel each). */
const HEAP = { x: PLACE.rubble - 1.6, y: 5, w: 52, h: 44 };

export function buildRubble(world: World): void {
  const heap = must(world.spawn({ name: "rubble", position: { x: HEAP.x, y: HEAP.y, z: 0 } }));
  must(world.insert(heap, og.PixelTerrain, {
    width: HEAP.w, height: HEAP.h, cellSize: 1 / TEXELS, chunk: 16, ground: 0, bedrock: 0, seed: 7,
    color: { r: 0.33, g: 0.35, b: 0.46 }, bedrockColor: { r: 0.2, g: 0.21, b: 0.3 }, grain: 0.3, layer: LAYER.props + 1,
    minPiece: 6, maxPieces: 24,
    // On its own layer over the level: its pieces fall on the ground and never touch the hero.
    layers: 4, mask: 1 | 4,
  }));
  // What holds the hero at the heap's face until it is cleared.
  const block = must(world.spawn({ name: "rubble/block", position: { x: HEAP.x + 1.6, y: HEAP.y + 1.4, z: 0 } }));
  must(world.insert(block, og.Collider, { shape: "box", size: { x: 2.6, y: 2.8, z: 1 }, layers: HERO_LAYER }));
  // A heap of three boulders' worth of stone.
  for (const [dx, dy, r] of [[1.6, 0.4, 1.35], [0.9, 0.9, 0.9], [2.3, 1.1, 0.95], [1.5, 1.8, 0.8]] as const) {
    must(og.destruction.fill2d(world, heap, { point: { x: HEAP.x + dx, y: HEAP.y + dy, z: 0 }, radius: r }));
  }
}

/** A blow on the heap: blasts it. Counts the pieces it throws. */
export function stepRubble(world: World, blow: { x: number; y: number; dir: number } | null): void {
  const run = must(world.resource(Run));
  for (const d of world.events(og.PixelDetached)) {
    if (d.piece === 0) continue;
    run.rubble++;
    og.assert.reachable("the rubble breaks into pieces");
  }
  if (!blow || run.rubbleCleared || blow.dir < 0) return;
  const face = HEAP.x + 0.2;
  if (face - blow.x > ATTACK.reach || face - blow.x < -0.5) return;
  run.rubbleHits++;
  if (run.rubbleHits === 1) {
    must(og.destruction.explode2d(world, { point: { x: face + 0.4, y: HEAP.y + 1.1, z: 0 }, radius: 0.9, debris: 0.9, pieceCells: 30, speed: 9 }));
  } else {
    must(og.destruction.explode2d(world, { point: { x: PLACE.rubble, y: HEAP.y + 0.9, z: 0 }, radius: 2.4, debris: 0.5, pieceCells: 40, speed: 12 }));
    run.rubbleCleared = 1;
    const block = world.find("rubble/block");
    if (block !== null) must(world.despawn(block));
  }
  must(og.camera.shake(world, 0.35));
}
