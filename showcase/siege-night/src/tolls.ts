// The Three Tolls, the city's last word (KeyV). The captain calls to the
// bell, and with each stroke of it the horde staggers as the sound goes over
// it and the city looses one thing it has left: every bow on the wall, the
// ditch of pitch across the pass, the great stones of the keep. The bell the
// horde is after is what does it: the more of it they have broken, the fewer
// strokes are in it.
import { defineResource, defineSystem, math, og, u32, type Vector3, type World } from "@origingame/engine";
import { groundHeight, pass } from "../lib/ground.ts";
import { BELL } from "../lib/plan.ts";
import { DITCH, TOLLS, strokes } from "../lib/tolls.ts";
import { Blow, Stand, strike } from "./blows.ts";
import { Bolt, shoot } from "./bolts.ts";
import { Boulder, Engines, POSTS, fling } from "./engines.ts";
import { Bowman, bowmen, looses } from "./garrison.ts";
import { BELL_HEALTH, Horde, Raider } from "./horde.ts";
import { must } from "./must.ts";
import { Warlord, warlordAt } from "./warlord.ts";

export const Tolls = defineResource("Tolls", {
  /** The tick of the call, 0 when none is under way; its strokes, and how many have been struck. */
  called: u32(0), strokes: u32(0), struck: u32(0),
  /** The last stroke's tick, by which the bell swings. */
  at: u32(0), casts: u32(0),
  /** The ditch: the tick it was lit; 0 when it is dark. */
  lit: u32(0),
});

const STRETCHES = Math.round((2 * DITCH.half) / DITCH.stretch) + 1;
const stretch = (i: number) => pass(DITCH.along, -DITCH.half + i * DITCH.stretch);
const chance = (seed: number, salt: number) => { const v = math.sin(seed * 12.9898 + salt * 78.233) * 43758.5453; return v - Math.floor(v); };

export function startTolls(world: World): void {
  const k = world.find("captain")!;
  // Asked for in the middle of a shove, it is said when the shove is done.
  must(og.input.defineAction(world, { name: "tolls", label: "Three Tolls", actionMap: "gameplay", bufferTicks: 40, bindings: [{ control: "KeyV" }, { control: "pad.down" }] }));
  must(world.insert(must(world.spawn({ name: "captain/tolls", parent: k, bare: true })), og.Ability, { owner: k, action: "tolls", maxCharges: 1, charges: 0, rechargeTicks: TOLLS.recharge, blockTag: "State" }));
  // Seen all night, a black line across the way they come.
  for (let i = 0; i < STRETCHES; i++) {
    const p = stretch(i);
    const e = must(world.spawn({ name: `ditch-${i}`, position: { x: p.x, y: groundHeight(p.x, p.z), z: p.z }, quaternion: og.transform.fromHeading(math.atan2(stretch(1).x - stretch(0).x, stretch(1).z - stretch(0).z) - Math.PI / 2) }));
    must(world.insert(e, og.Vfx, { asset: must(og.load.vfx(world, "base/fx/ditch")), seed: i, startTick: world.tick }));
  }
}

export const TheTolls = defineSystem(
  "TheTolls",
  {
    reads: [og.AbilityUsed, og.Time, Horde], writes: [Tolls, Stand, Engines, Blow, og.Camera],
    access: { read: [Warlord, Raider], write: [Bolt, Bowman, Boulder, og.Transform, og.Mesh, og.Vfx, og.Parent, og.Hurt, og.Health, og.Ability] },
    after: ["Captain"], state: "session", value: "playing",
  },
  (_q, time, world) => {
    const s = must(world.resource(Tolls));
    const tick = time.tick, k = world.find("captain")!;
    if (time.scaledDt === 0) return;
    if (s.casts === 0 && s.called === 0) {
      // The first comes sooner than the rest.
      const a = must(world.get(world.find("captain/tolls")!, og.Ability));
      if (a.charges === 0 && a.rechargedTicks >= TOLLS.first) must(world.set(world.find("captain/tolls")!, og.Ability, { charges: 1, rechargedTicks: 0 }));
    }
    for (const used of world.events(og.AbilityUsed)) if (used.ability === world.find("captain/tolls")) {
      Object.assign(s, { called: tick, strokes: strokes(must(world.resource(Horde)).bell / BELL_HEALTH), struck: 0, casts: s.casts + 1 });
      og.assert.reachable("the captain calls the Three Tolls");
    }
    if (s.called > 0) {
      const age = tick - s.called;
      must(world.set(k, og.Hurt, { invulnerableUntil: Math.max(must(world.get(k, og.Hurt)).invulnerableUntil, tick + 30) }));
      if (s.struck < s.strokes && age === TOLLS.call + s.struck * TOLLS.apart) {
        s.at = tick;
        must(world.resource(Stand)).tolled = tick;
        s.struck += 1;
        const { value, max, dead } = must(world.get(k, og.Health));
        if (!dead) must(world.set(k, og.Health, { value: Math.min(max, value + TOLLS.heart) }));
        must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/toll")), position: { x: BELL.x, y: 0, z: BELL.z }, seed: tick, priority: 5, significanceRadius: TOLLS.reach }));
        if (s.struck === 2) s.lit = tick + 24;
        else if (s.struck === 3) stones(world);
      }
      if (s.struck === 1) arrows(world, tick, tick - s.at, s.casts);
      if (age > TOLLS.call + (s.strokes - 1) * TOLLS.apart + TOLLS.after) s.called = 0;
    }
    must(world.resource(Stand)).calling = s.called > 0;
    if (s.lit > 0) ditch(world, tick, s.lit);
    if (s.lit > 0 && tick > s.lit + STRETCHES * 4 + DITCH.ticks) s.lit = 0;
    // The bell swings on its yoke, and stills.
    const since = s.at === 0 ? 1e4 : (tick - s.at) / 60;
    if (since < 6) must(world.set(world.find("bell")!, og.Transform, { quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, 0.95 * math.exp(-since * 0.55) * math.sin(since * 4.6 + 0.6)) }));
  },
);

/** Where the host is, man by man, on whichever side of the wall. */
const host = (world: World): Vector3[] => must(og.play.entitiesWith(world, "Raider")).filter((e) => must(world.get(e, Raider)).hp > 0).map((e) => must(world.get(e, og.Transform)).position);

/** Every bow on the wall: most of it on the host's heads, the rest over the mouth of the pass, near to far; those loosed `since` ticks after the stroke. */
function arrows(world: World, tick: number, since: number, cast: number): void {
  if (since > 10 + TOLLS.loosing) return;
  const men = bowmen(world), foes = host(world);
  if (men.length === 0) return;
  for (let i = 0; i < TOLLS.bolts; i++) {
    const m = men[i % men.length]!, id = i + cast * 977;
    const near = i / TOLLS.bolts;
    if (since !== 4 + Math.floor(near * TOLLS.loosing + chance(id, 3) * 6)) continue;
    const foe = i % 4 === 3 ? undefined : foes[Math.floor(chance(id, 4) * foes.length)];
    const p = foe ? { x: foe.x + (chance(id, 1) - 0.5) * 4, z: foe.z + (chance(id, 2) - 0.5) * 4 } : pass(4 + near * 44 + chance(id, 1) * 6, (chance(id, 2) - 0.5) * 42);
    shoot(world, m.from, p.x, p.z, tick, id);
    if (i < men.length) looses(world, m.e, tick);
  }
}
/** The fire runs along the ditch from its west end, and stands. */
function ditch(world: World, tick: number, lit: number): void {
  for (let i = 0; i < STRETCHES; i++) {
    const p = stretch(i), age = tick - lit - i * 4;
    if (age < 0 || age > DITCH.ticks) continue;
    if (age === 0) must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/ditch-fire")), position: { x: p.x, y: groundHeight(p.x, p.z), z: p.z }, quaternion: must(world.get(world.find(`ditch-${i}`)!, og.Transform)).quaternion, params: [i % 3 === 1 ? 1 : 0], seed: i + tick, priority: 4, significanceRadius: 9 }));
    if (age % 15 === 0) strike(world, { x: p.x, y: 0, z: p.z }, { radius: DITCH.radius, damage: DITCH.damage, burn: 4 });
  }
  if (tick === lit) og.assert.reachable("the ditch is lit");
}
/** One for the Bellbreaker, then where the host stands thick, well apart and clear of the wall, the last of them on the horde's engines. */
function stones(world: World): void {
  const giant = warlordAt(world), marks: { x: number; z: number }[] = giant ? [giant] : [];
  for (const f of host(world)) if (marks.length < TOLLS.stones - POSTS.length && Math.abs(f.z) > 6 && marks.every((m) => (m.x - f.x) ** 2 + (m.z - f.z) ** 2 > TOLLS.stoneRadius ** 2)) marks.push({ x: f.x, z: f.z });
  for (let i = 0; i < TOLLS.stones; i++) {
    const p = POSTS[i - TOLLS.stones + POSTS.length] ?? marks[i] ?? pass(DITCH.along + 5 + i * 6, (i % 2 === 0 ? -1 : 1) * (5 + 6 * chance(i, 5)));
    fling(world, i, p.x, p.z, { flight: 78 + i * TOLLS.stoneApart, arc: 22, radius: TOLLS.stoneRadius, damage: TOLLS.stoneDamage });
  }
  og.assert.reachable("the third stroke looses the stones");
}

export function tollFacts(world: World) { const s = must(world.resource(Tolls)); return { tollsCalled: s.casts, tollsStruck: s.struck, ditchLit: s.lit > 0 ? 1 : 0 }; }
