import { og, defineResource, defineSystem, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { must, setup, rect, move, pressed, sound, cyan, gold } from "./kit-support.ts";
import { puzzleHud } from "./hud-state.ts";

// The board's row-major cells are snapshot state; level layout is ordinary source.
const WALLS = [0, 1, 2, 3, 4, 5, 9, 10, 14, 15, 19, 20, 21, 22, 23, 24];
const GOALS = [8, 18];
const Run = defineResource("PuzzleRun", { player: u32(11), a: u32(12), b: u32(17), moves: u32(), won: u32() });
const xy = (cell: number) => ({ x: (cell % 5 - 2) * 1.5, y: (2 - Math.floor(cell / 5)) * 1.5 });
const Play = defineSystem("KitPuzzle", { state: "session", value: "playing", reads: [og.Input], writes: [Run, og.Transform] }, (_q, _time, world) => {
  const r = must(world.resource(Run)); if (r.won) return;
  const delta = pressed(world, "left") ? -1 : pressed(world, "right") ? 1 : pressed(world, "up") ? -5 : pressed(world, "down") ? 5 : 0;
  if (delta) {
    const to = r.player + delta, crate = r.a === to ? "a" : r.b === to ? "b" : null;
    const beyond = to + delta;
    if (!WALLS.includes(to) && (!crate || (!WALLS.includes(beyond) && r.a !== beyond && r.b !== beyond))) {
      if (crate) { r[crate] = beyond; sound(world); og.assert.reachable("crate pushed"); }
      r.player = to; r.moves++;
    }
  }
  for (const [name, cell] of [["kit-player", r.player], ["crate-a", r.a], ["crate-b", r.b]] as const) { const p = xy(cell); move(world, world.find(name)!, p.x, p.y); }
  if (GOALS.includes(r.a) && GOALS.includes(r.b)) { r.won = 1; og.assert.reachable("puzzle solved"); }
  must(puzzleHud(world).set({ moves: r.moves, won: !!r.won,
    goals: GOALS.map((cell, i) => ({ id: i === 0 ? "North goal" : "South goal", occupied: r.a === cell || r.b === cell })),
  }));
});
export const kit = {
  resources: [Run], systems: [Play], commands: {},
  start(world: World) {
    setup(world); puzzleHud(world);
    WALLS.forEach((c, i) => { const p = xy(c); rect(world, `wall-${i}`, p.x, p.y, 1.4, 1.4, { r: 0.3, g: 0.4, b: 0.5 }); });
    GOALS.forEach((c, i) => { const p = xy(c); rect(world, `goal-${i}`, p.x, p.y, 1.35, 1.35, { r: 0.1, g: 0.55, b: 0.25 }); });
    for (const [name, cell, color] of [["kit-player", 11, cyan], ["crate-a", 12, gold], ["crate-b", 17, gold]] as const) { const p = xy(cell); rect(world, name, p.x, p.y, 0.8, 0.8, color); }
  },
  facts(world: World) { const r = must(world.resource(Run)); return { moves: r.moves, won: r.won, crate: r.a }; },
};
