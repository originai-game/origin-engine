// The engine features this scene stands for, each asserted through its
// play: what tests/fixtures/side-scroller, top-down, pixel-font and the
// acceptance platformer used to show on their own.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

/** A run may draw its frames on the CPU. */
const SLOW = 900_000;

test("sprite animation graph: the hero's states follow its run, and a slash plays through and hands back", async () => {
  const run = await runPlaytest({
    require: ["the hero's graph slashes"],
    commands: [
      "2:expect:state:heroState==1", // running across the meadow
      "2.7:expect:state:heroState==2", // rising off the mound's hop
      "3:expect:state:heroState==3", // falling from its top
      "3.5:expect:state:heroState==1", // landed running
      // The first slime: the route stands and strikes, the slash plays, and the graph hands back to the run.
      "7.1:expect:state:heroState==5",
      "7.3:expect:state:heroState==1",
      "9:expect:state:attacks>=1",
      "9:expect:state:strikes==$attacks",
      "9.05:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
}, SLOW);

test("flipbook events: the run's step frames fire steps, and the slash's hit frame lands every blow", async () => {
  const run = await runPlaytest({
    require: ["the hero steps", "the slash bites", "slime struck"],
    commands: [
      "5:expect:state:steps>=10",
      "16:expect:state:kills==3",
      // One bite per slash: the blow lands on the hit frame, never off it.
      "16:expect:state:strikes==$attacks",
      "16.05:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
}, SLOW);

test("pixel terrain: the hero's blows blast the rockfall into pieces and clear the way", async () => {
  const run = await runPlaytest({
    require: ["the rubble breaks into pieces"],
    commands: [
      "16.5:expect:state:rubbleCleared==0",
      "16.5:expect:state:x<106",
      "18.5:expect:state:rubble>=10",
      "18.5:expect:state:rubbleCleared==1",
      // Past the heap, towards the arena.
      "20:expect:state:x>110",
      "20.05:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
}, SLOW);

test("tilemap tiles: the hero stands on the earth terrain's grass top, and the broken guardian opens the arena wall", async () => {
  const run = await runPlaytest({
    require: ["the arena wall opens"],
    commands: [
      // Earth auto-tiled from bitmask16: open above, filled east, south and west (2 + 4 + 8).
      "1:expect:state:footing==14",
      // The wall's stone, then its doorway cleared by og.tilemap.setTile.
      "30:expect:state:wall>=16",
      "30:expect:state:door==0",
      "34:expect:state:door==27",
      "34:expect:state:wall==-1",
      "34.05:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
}, SLOW);

test("tile collision: og.physics.castRay hits each solid cell's full face", async () => {
  // [what, ray x,y,dx,dy, the axis, where its face is] (content/tiles/level.ts: the map's top at y 22, one metre a cell).
  const rays: Array<[string, string, "x" | "y", number]> = [
    ["the meadow's top, a cell's right edge", "10.9,10,0,-1", "y", 5],
    ["the meadow's top, the next cell's left edge", "11.1,10,0,-1", "y", 5],
    ["the ruins' step, its face near its top", "60,7.9,1,0", "x", 66],
    ["the ruins' step, its face near the ground", "60,5.1,1,0", "x", 66],
    ["the high ledge's underside", "77,6,0,1", "y", 9],
    ["the high ledge's top, its right edge", "80.9,15,0,-1", "y", 11],
    ["the broken column's face", "81.5,5.5,1,0", "x", 83],
  ];
  const at = (i: number, d = 0) => (0.5 + i * 0.05 + d).toFixed(2);
  const run = await runPlaytest({
    commands: [...rays.flatMap(([, ray], i) => [`${at(i)}:ray:${ray}`, `${at(i, 0.02)}:get:Pixel2dRay:ray-${i}.json`]), `${at(rays.length)}:quit`].join(";"),
  });
  rays.forEach(([what, , axis, want], i) => {
    const got = run.json<{ value: { hit: number; x: number; y: number } }>(`ray-${i}.json`).value;
    expect(got.hit, what).toBe(1);
    expect(Math.abs(got[axis] - want), what).toBeLessThanOrEqual(0.01);
  });
}, SLOW);

test("layered og.Vfx: the shrine's glow draws in the sprite order at the effects' layer, in front of the tiles and backdrops", async () => {
  const run = await runPlaytest({
    require: ["shrine woke"],
    commands: ["18:get:shrine/glow.og.Vfx:glow.json", "18:get:ambient-fireflies-15.og.Vfx:fireflies.json", "18.05:quit"].join(";"),
  });
  const glow = run.json<{ value: { layered: boolean; layer: number } }>("glow.json").value;
  // LAYER in src/world.ts: the level's tiles draw at 0 to 4, the backdrops at -100 to -94, the effects at 12.
  expect({ layered: glow.layered, layer: glow.layer }).toEqual({ layered: true, layer: 12 });
  const fireflies = run.json<{ value: { layered: boolean; layer: number } }>("fireflies.json").value;
  expect({ layered: fireflies.layered, layer: fireflies.layer }).toEqual({ layered: true, layer: -6 });
}, SLOW);

test("tile set conform: the tile set's keyed flipbook #sheet is conformed to 16 texels a tile, and the HUD's pixel font loads", async () => {
  const run = await runPlaytest({
    commands: [
      // 64 source pixels a tile, conformed to the look's ArtPixels.unit (16) texels a metre at map unit 1.
      "0.1:expect:state:tileTexels==16",
      "0.1:expect:state:hudFont==1",
      "0.15:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
}, SLOW);
