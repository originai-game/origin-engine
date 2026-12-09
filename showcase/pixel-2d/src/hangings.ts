// What hangs and moves in og.Wind: vines from the ruins' high ledge
// (og.Rope, drawn at the look's line width) and the shrine's banner
// (og.Cloth pinned along its top). The vines' tips are read back
// (og.physics.ropePoints) to know how far the wind carries them.
import { og, defineResource, defineSystem, f32, PIN_TOP, type World } from "@origingame/engine";
import { lineWidth } from "./art.ts";
import { levelObjects } from "./level.ts";
import { LEVEL_TOP, must } from "./state.ts";

/** How far the first vine's tip has swung from under its root, at most. */
export const Sway = defineResource("CavernSway", { reach: f32() });

/** The high ledge's underside (content/tiles/level.ts: stone rows 11 to 12, columns 74 to 80). */
const LEDGE = { y: LEVEL_TOP - 13, xs: [74.6, 76.4, 78.3, 79.8], lengths: [2.4, 3.1, 2.2, 2.8] };

export function startHangings(world: World): void {
  const width = lineWidth(world);
  LEDGE.xs.forEach((x, i) => {
    const vine = must(world.spawn({ name: `vine-${i}`, position: { x, y: LEDGE.y, z: 0 } }));
    must(world.insert(vine, og.Rope, {
      segments: 12, length: LEDGE.lengths[i]!, mass: 0.05, damping: 1.2, radius: 0.06, width,
      color: { r: 0.22, g: 0.42, b: 0.2 },
    }));
  });
  const shrine = levelObjects(world, "shrine")[0]!;
  const banner = must(world.spawn({ name: "banner", position: { x: shrine.x + 1.6, y: shrine.y + 3.4, z: 0 } }));
  must(world.insert(banner, og.Cloth, { columns: 6, rows: 10, spacing: 0.14, pins: PIN_TOP, drag: 0.6, lift: 0.3, gust: 0.8, density: 0.3 }));
}

/** How far the wind carries the vines. */
export const VineSway = defineSystem("VineSway", { reads: [og.Rope], writes: [Sway] }, (_q, _t, world) => {
  const vine = world.find("vine-0");
  if (vine === null) return;
  // Refused until the rope has taken its first step.
  const points = og.physics.ropePoints(world, vine);
  const tip = points.ok ? points.value[points.value.length - 1] : undefined;
  if (!tip) return;
  const sway = must(world.resource(Sway));
  sway.reach = Math.max(sway.reach, Math.abs(tip.x - LEDGE.xs[0]!));
  if (sway.reach > 0.15) og.assert.reachable("the wind carries the vines");
});

export function hangingFacts(world: World) {
  return { vineReach: Number(must(world.resource(Sway)).reach.toFixed(3)) };
}
