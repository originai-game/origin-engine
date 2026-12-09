// What the knight can see of the courtyard (og.sight): a sight map over the
// flagstones, not drawn as fog in this third-person view, with the columns
// hiding what stands behind them and the braziers lighting their corners.
// Lock-on and the HUD's boss bar ask it whether the revenant is in view.
import { bool, defineResource, defineSystem, og, u32, type World } from "@origingame/engine";
import { BRAZIERS, COLUMNS } from "./courtyard.ts";
import { must } from "./must.ts";

const KNIGHT_TEAM = 1;

export const Sighted = defineResource("Sighted", { foeVisible: bool(false), cornersExplored: u32(0) });

export function startSight(world: World): void {
  const map = must(world.spawn({ name: "sight-map" }));
  must(world.insert(map, og.Volume, { size: { x: 25, y: 1, z: 25 } }));
  must(world.insert(map, og.SightMap, { cell: 0.5, team: KNIGHT_TEAM, drawn: false }));
  must(world.insert(world.find("knight")!, og.Sight, { team: KNIGHT_TEAM, radius: 16 }));
  for (const [i, [x, z]] of COLUMNS.entries()) {
    const b = must(world.spawn({ name: `sight-blocker-${i}`, position: { x, y: 0, z } }));
    must(world.insert(b, og.Volume, { size: { x: 1.3, y: 4.5, z: 1.3 } }));
    must(world.insert(b, og.SightBlocker, {}));
  }
  for (const [x, z] of BRAZIERS) must(og.sight.reveal(world, KNIGHT_TEAM, { x, y: 0, z }, 2.5));
}

export const Sightlines = defineSystem(
  "Sightlines",
  { reads: [og.Transform, og.SightMap], writes: [Sighted] },
  (_q, _time, world) => {
    const sighted = must(world.resource(Sighted));
    const foe = world.find("revenant-0");
    sighted.foeVisible = foe !== null && must(og.sight.visible(world, KNIGHT_TEAM, must(world.get(foe, og.Transform)).position));
    sighted.cornersExplored = COLUMNS.filter(([x, z]) => must(og.sight.explored(world, KNIGHT_TEAM, { x: x * 0.9, y: 0, z: z * 0.9 }))).length;
    og.assert.always(sighted.cornersExplored === COLUMNS.length, "the braziers keep their corners explored");
    if (sighted.foeVisible) og.assert.reachable("the knight sees the revenant");
  },
);

export function sightFacts(world: World) {
  const s = must(world.resource(Sighted));
  return { foeVisible: s.foeVisible ? 1 : 0, cornersExplored: s.cornersExplored };
}
