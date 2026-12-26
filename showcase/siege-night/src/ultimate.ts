// Cinderfall, the captain's ultimate (KeyV): he coils over his blade for a
// second, cuts, and the ground ahead of him breaks open. The effect
// (content/fx/cinderfall.ts) owns the picture and the moment the world holds
// on the cut; on its "burst" everyone down the crack is struck, thrown and set
// alight, row after row as the fire runs out from him.
import { defineResource, defineSystem, Entity, f32, math, og, u32, type World } from "@origingame/engine";
import { ULTIMATE } from "../lib/moves.ts";
import { Blow, strike } from "./blows.ts";
import { must } from "./must.ts";

/** The captain's time group: his clip is played by ULTIMATE.pace while he casts. */
const GROUP = 2;
/** How large the crack is drawn, against the four metres its effect was written for. */
const SCALE = 1.5;
/** The blows down the crack, each a few ticks after the last. */
const ROWS = 5;
const ROW_TICKS = 4;

export const Ultimate = defineResource("Ultimate", {
  /** The effect of the cast under way. */
  cast: Entity(), heading: f32(0), casts: u32(0),
  /** The next row's tick, and how many have struck. */
  next: u32(0), row: u32(ROWS), x: f32(0), z: f32(0),
});

export function startUltimate(world: World): void {
  const k = world.find("captain")!;
  must(og.input.defineAction(world, { name: "ultimate", label: "Cinderfall", actionMap: "gameplay", bufferTicks: 6, bindings: [{ control: "KeyV" }, { control: "pad.down" }] }));
  const a = must(world.spawn({ name: "captain/ultimate", parent: k, bare: true }));
  must(world.insert(a, og.Ability, { owner: k, action: "ultimate", maxCharges: 1, charges: 1, rechargeTicks: ULTIMATE.recharge, blockTag: "State" }));
  must(world.insert(k, og.TimeGroup, { group: GROUP }));
}

export const Cinderfall = defineSystem(
  "Cinderfall",
  {
    reads: [og.AbilityUsed, og.VfxEvent, og.OrbitCamera, og.Input],
    writes: [Ultimate, Blow, og.TimeGroup, og.TimeGroups, og.Vfx, og.Transform, og.Parent, og.Hurt],
    after: ["og.combat"], state: "session", value: "playing",
  },
  (_q, time, world) => {
    const u = must(world.resource(Ultimate));
    const k = world.find("captain");
    if (k === null) return;
    const effect = must(og.load.vfx(world, "base/fx/cinderfall"));
    const t = must(world.get(k, og.Transform));
    let begun = false;
    for (const used of world.events(og.AbilityUsed)) {
      if (used.ability !== world.find("captain/ultimate")) continue;
      // Down the view: the player aims the crack with the camera.
      const view = must(world.get(k, og.OrbitCamera)).azimuth;
      Object.assign(u, { heading: view + Math.PI, casts: u.casts + 1, x: t.position.x, z: t.position.z });
      begun = true;
      u.cast = must(og.vfx.spawn(world, { asset: effect, position: t.position, quaternion: og.transform.fromHeading(u.heading), scale: SCALE, seed: world.tick, priority: 4 }));
      must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/cinderfall-blade")), parent: world.find("captain/sword")!, seed: world.tick, priority: 4 }));
      og.assert.reachable("the captain casts Cinderfall");
    }
    for (const e of world.events(og.VfxEvent)) if (e.name === "burst" && e.asset === effect) Object.assign(u, { row: 0, next: time.tick });
    if (u.row < ROWS && time.tick >= u.next && time.scaledDt > 0) {
      const along = 1.5 + ((ULTIMATE.range - 1.5) * u.row) / (ROWS - 1);
      const dx = math.sin(u.heading), dz = math.cos(u.heading);
      strike(world, { x: u.x + dx * along, y: 0, z: u.z + dz * along }, { radius: ULTIMATE.width * (0.7 + 0.1 * u.row), damage: ULTIMATE.damage, push: 9, lift: 9 - u.row, burn: 4 });
      u.row += 1;
      u.next = time.tick + ROW_TICKS;
    }

    if (u.cast === 0) return;
    const playing = world.get(u.cast, og.Vfx);
    // (An effect spawned this tick joins the world after it.)
    const elapsed = playing.ok ? playing.value.elapsed : begun ? 0 : Infinity;
    const pace = ULTIMATE.pace.find((p) => elapsed < p.until);
    must(og.time.setGroupScale(world, GROUP, pace?.scale ?? 1));
    if (pace) must(world.set(k, og.Hurt, { invulnerableUntil: Math.max(must(world.get(k, og.Hurt)).invulnerableUntil, time.tick + 2) }));
    else u.cast = 0 as Entity;
  },
);
