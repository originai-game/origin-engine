// Cinderfall, the knight's ultimate (KeyV): he coils over his blade for a
// second, cuts, and the ground ahead of him breaks open. The effect
// (content/fx/cinderfall.ts) owns the picture, its sounds and the moment the
// world holds on the cut; this owns what it does to the duel: the knight
// stands and takes no blow while it lasts, on the effect's own clock, and what
// stands down the crack is struck and thrown on the effect's "burst".
import { defineResource, defineSystem, Entity, f32, math, og, u32, type World } from "@origingame/engine";
import { ULTIMATE } from "../lib/moves.ts";
import { ignite } from "./afflictions.ts";
import { LAYER_PROPS } from "./courtyard.ts";
import { must } from "./must.ts";
import { Revenant, stagger } from "./revenant.ts";

const REACH = { damage: 64, range: 8, width: 2.6, staggerTicks: 110, shove: 7, throwSpeed: 8, lift: 6 } as const;
/** The knight's time group: his clip is played by ULTIMATE.pace while he casts. */
const GROUP = 2;

export const Ultimate = defineResource("Ultimate", { /** The effect of the cast under way. */ cast: Entity(), heading: f32(0), casts: u32(0), struck: u32(0) });

export function startUltimate(world: World): void {
  const k = world.find("knight")!;
  must(og.input.defineAction(world, { name: "ultimate", label: "Cinderfall", actionMap: "gameplay", bufferTicks: 6, bindings: [{ control: "KeyV" }, { control: "pad.down" }] }));
  const a = must(world.spawn({ name: "knight/ultimate", parent: k, bare: true }));
  must(world.insert(a, og.Ability, { owner: k, action: "ultimate", maxCharges: 1, charges: 1, rechargeTicks: ULTIMATE.recharge, blockTag: "State" }));
  must(world.insert(k, og.TimeGroup, { group: GROUP }));
}


const effect = (world: World, id: string) => must(og.load.vfx(world, `base/fx/${id}`));

export const Cinderfall = defineSystem(
  "Cinderfall",
  {
    reads: [og.AbilityUsed, og.VfxEvent, og.Attack],
    writes: [Ultimate, og.TimeGroup, og.TimeGroups, og.Vfx, og.Transform, og.Parent, og.Hurt, og.Health, og.Guard, og.Damaged, og.Parried, og.PoiseBroken, og.Died, og.RigidBody, og.Velocity, Revenant, og.AiAgent, og.PointLight, og.Status, og.Modifier, og.NavAgent],
    after: ["og.combat"],
    state: "session",
    value: "playing",
  },
  (_q, time, world) => {
    const u = must(world.resource(Ultimate));
    const k = world.find("knight");
    if (k === null) return;
    const at = must(world.get(k, og.Transform)).position;
    let begun = false;
    for (const used of world.events(og.AbilityUsed)) {
      if (used.ability !== world.find("knight/ultimate")) continue;
      const ahead = og.transform.forward(must(world.get(k, og.Transform)).quaternion);
      const [foe] = must(og.play.candidates(world, { from: at, forward: ahead, range: REACH.range, with: "Revenant", limit: 1 }));
      const to = foe ? must(world.get(foe.entity, og.Transform)).position : { x: at.x + ahead.x, y: at.y, z: at.z + ahead.z };
      u.heading = math.atan2(to.x - at.x, to.z - at.z);
      u.casts += 1;
      begun = true;
      u.cast = must(og.vfx.spawn(world, { asset: effect(world, "cinderfall"), position: at, quaternion: og.transform.fromHeading(u.heading), seed: world.tick, priority: 4 }));
      must(og.vfx.spawn(world, { asset: effect(world, "cinderfall-blade"), parent: world.find("knight/sword")!, seed: world.tick, priority: 4 }));
      og.assert.reachable("the knight casts Cinderfall");
    }

    for (const e of world.events(og.VfxEvent)) {
      if (e.name !== "burst" || e.asset !== effect(world, "cinderfall")) continue;
      const dir = { x: math.sin(u.heading), y: 0, z: math.cos(u.heading) };
      const down = (p: { x: number; z: number }) => {
        const x = p.x - at.x;
        const z = p.z - at.z;
        const along = x * dir.x + z * dir.z;
        return along > 0 && along <= REACH.range && Math.abs(x * dir.z - z * dir.x) <= REACH.width;
      };
      const foe = world.find("revenant-0");
      if (foe !== null) {
        const p = must(world.get(foe, og.Transform)).position;
        if (down(p) && !must(world.get(foe, og.Health)).dead) {
          must(og.combat.damage(world, { target: foe, amount: REACH.damage, source: k, point: { x: p.x, y: p.y + 1, z: p.z }, normal: { x: -dir.x, y: 0, z: -dir.z }, bypassInvulnerability: true }));
          stagger(world, foe, REACH.staggerTicks);
          ignite(world, foe);
          must(world.set(foe, og.NavAgent, { pushVelocity: { x: dir.x * REACH.shove, y: 0, z: dir.z * REACH.shove } }));
          u.struck += 1;
          og.assert.reachable("Cinderfall strikes the revenant");
        }
      }
      const centre = { x: at.x + dir.x * 4, y: at.y + 1, z: at.z + dir.z * 4 };
      for (const prop of must(og.physics.overlap(world, { shape: { shape: "sphere", radius: 4 }, position: centre, filter: { mask: LAYER_PROPS } }))) {
        if (!world.has(prop, og.RigidBody)) continue;
        const mass = must(world.get(prop, og.RigidBody)).mass;
        must(og.physics.applyImpulse(world, prop, { x: dir.x * REACH.throwSpeed * mass, y: REACH.lift * mass, z: dir.z * REACH.throwSpeed * mass }));
      }
    }

    // He stands through it, unhurt, for as long as the effect's clock says.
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

export function ultimateFacts(world: World) {
  const u = must(world.resource(Ultimate));
  return { ultimates: u.casts, ultimateStruck: u.struck, ultimateCasting: u.cast !== 0 };
}
