// The city's own men. Bowmen stand along the wall-walk and loose where the
// captain points (KeyQ): a bay that falls takes its bowmen with it. The
// reserve comes to his standard where he plants it (KeyF): seven spears in a
// line, which the horde must stop before and hew at, and by which he mends.
import { bool, defineComponent, defineResource, defineSystem, f32, math, og, u32, vec3, type Entity, type Vector3, type World } from "@origingame/engine";
import { BAYS, GATE, WALL } from "../lib/plan.ts";
import { Timber } from "../lib/timber.ts";
import { Bolt, shoot } from "./bolts.ts";
import { Blow, LINE_HALF, Stand, strike } from "./blows.ts";
import { solid } from "./field.ts";
import { wood } from "./fortress.ts";
import { VIEW_FAR, VIEW_NEAR } from "./layers.ts";
import { must } from "./must.ts";
import { Rampart, WEAK } from "./walls.ts";
import { Warlord, warlordAt } from "./warlord.ts";

export const VOLLEY = { recharge: 420, wide: 15, deep: 5.5, each: 2, loosing: 26 } as const;
export const LINE = { recharge: 1800, ticks: 1200, bears: 2400, men: 7, ahead: 2.4, mend: 10, mendWithin: 6.5 } as const;
/** A spear's thrust: how often, how hard, how far before the line. */
const THRUST = { every: 54, ahead: 1.9, radius: 1, damage: 17, push: 2.6 } as const;

export const Bowman = defineComponent("Bowman", {
  /** The weak bay he stands on, by WEAK's order; -1 on what does not fall. */
  bay: f32(-1), seed: u32(0), loosed: u32(0), falls: u32(0),
});
export const Spearman = defineComponent("Spearman", { place: f32(0), seed: u32(0) });
export const Garrison = defineResource("Garrison", { volleys: u32(0), bowmen: u32(0), lines: u32(0), planted: bool(false), aimX: f32(0), aimZ: f32(-20) });

const CLIP = { aim: "Pistol_Idle_Loop", loose: "Pistol_Shoot", stand: "Idle_Shield_Loop" } as const;
function pose(world: World, what: keyof typeof CLIP, seed: number) {
  const rig = must(og.load.animation(world, "base/models/captain"));
  const clip = rig.clips.find((c) => c.name === CLIP[what]);
  if (!clip) throw new Error(`base/models/captain has no clip ${CLIP[what]}`);
  const now = must(world.resource(og.Time)).elapsed;
  return { skeleton: rig.skeleton, clip: clip.clip, loop: what !== "loose", speed: 1, offset: what === "loose" ? -now : (seed * 0.37) % clip.duration, fade: 0.12 };
}
/** One of the city's men: the captain's harness, without his colours. */
function man(world: World, name: string, at: Vector3, heading: number, what: keyof typeof CLIP, seed: number): Entity {
  const shade = 0.5 + 0.22 * (((seed * 3571) % 1000) / 1000), size = 0.96 + 0.07 * (((seed * 6151) % 1000) / 1000);
  const e = must(world.spawn({ name, position: at, quaternion: og.transform.fromHeading(heading), scale: { x: size, y: size, z: size } }));
  must(world.insert(e, og.Model, { asset: must(og.load.gltf(world, "base/models/captain")), tint: { r: shade * 0.8, g: shade * 0.92, b: shade * 1.15 } }));
  must(world.insert(e, og.CrowdAnimation, pose(world, what, seed)));
  return e;
}
/** Something he holds, where the pose has his hands. */
function gives(world: World, to: Entity, pattern: string, position: Vector3, name?: string): Entity {
  const e = must(world.spawn({ ...(name ? { name } : {}), parent: to, position }));
  for (const part of ["", "/face"]) {
    const from = world.find(`${pattern}${part}`);
    if (from === null) continue;
    const m = must(world.get(from, og.Mesh));
    const on = part === "" ? e : must(world.spawn({ parent: e }));
    must(world.insert(on, og.Mesh, { geometry: m.geometry, material: m.material, castShadow: true, receiveShadow: true }));
  }
  return e;
}

export function startGarrison(world: World): void {
  const oak = wood(world, { r: 0.13, g: 0.085, b: 0.05 });
  const hide = (name: string, t: Timber, material: typeof oak) => { const e = must(world.spawn({ name, position: { x: 0, y: -50, z: 0 } })); must(world.insert(e, og.Mesh, { geometry: solid(world, t), material, castShadow: true })); };
  hide("bow-pattern", new Timber().box([-0.025, -0.03, -0.3], [0.025, 0.03, 0.42]).limb([0, 0, 0.36], [-0.34, 0, 0.2], 0.02, 0.012, 5).limb([0, 0, 0.36], [0.34, 0, 0.2], 0.02, 0.012, 5).limb([-0.34, 0, 0.2], [0, 0.02, 0.02], 0.004, 0.004, 3).limb([0.34, 0, 0.2], [0, 0.02, 0.02], 0.004, 0.004, 3), oak);
  const iron = must(og.render.standardMaterial(world, { color: { r: 0.42, g: 0.43, b: 0.45 }, metalness: 1, roughness: 0.4 }));
  hide("spear-pattern", new Timber().limb([0, 0, -1.3], [0, 0, 1.75], 0.02, 0.018, 6), oak);
  hide("spear-pattern/face", new Timber().limb([0, 0, 1.7], [0, 0, 1.82], 0.02, 0.045, 5).limb([0, 0, 1.82], [0, 0, 2.12], 0.045, 0, 5), iron);

  let seed = 0;
  const stand = (x: number, y: number, z: number, bay: number) => {
    const e = man(world, `bowman-${seed}`, { x, y, z }, Math.PI, "aim", seed);
    must(world.insert(e, Bowman, { bay, seed }));
    gives(world, e, "bow-pattern", { x: -0.12, y: 1.42, z: 0.5 });
    seed += 1;
  };
  // Between the merlons, a step back from the parapet.
  for (const b of BAYS) for (const dx of [-3, -1, 1, 3]) stand(b.x + dx, WALL.walk, -0.35, WEAK.findIndex((w) => w.id === b.id));
  for (let i = 0; i < 6; i++) stand(-GATE.half + 1 + i * 1.84, 9.6, -1.85, -1);

  const k = world.find("captain")!;
  const ability = (name: string, action: string, key: string, pad: string, rechargeTicks: number, label: string) => {
    must(og.input.defineAction(world, { name: action, label, actionMap: "gameplay", bufferTicks: 6, bindings: [{ control: key }, { control: pad }] }));
    must(world.insert(must(world.spawn({ name, parent: k, bare: true })), og.Ability, { owner: k, action, maxCharges: 1, charges: 1, rechargeTicks, blockTag: "State" }));
  };
  ability("captain/volley", "volley", "KeyQ", "pad.rightBumper", VOLLEY.recharge, "Volley");
  ability("captain/standard", "standard", "KeyF", "pad.up", LINE.recharge, "Plant the Standard");
}

/** As near his line of sight as this, in radians, the Bellbreaker is what he means. */
const MEANT = 0.6;
/** Where the captain looks on the field: the giant when he is before him, else the view's ray on the ground, kept within the engines' reach. */
export function sight(world: World): { x: number; z: number } {
  const camera = must(world.resource(og.Camera));
  const f = vec3.applyQuaternion({ x: 0, y: 0, z: -1 }, camera.quaternion);
  const k = must(world.get(world.find("captain")!, og.Transform)).position;
  const giant = warlordAt(world);
  if (giant) {
    const off = math.atan2(giant.x - k.x, giant.z - k.z) - math.atan2(f.x, f.z);
    if (math.cos(off) > math.cos(MEANT)) return giant;
  }
  const flat = math.sqrt(f.x * f.x + f.z * f.z) || 1;
  const drop = f.y < -0.02 ? (camera.position.y - k.y) / -f.y : 1e3;
  const reach = Math.min(VIEW_FAR, Math.max(VIEW_NEAR, drop * flat));
  return { x: Math.max(-110, Math.min(38, camera.position.x + (f.x / flat) * reach)), z: camera.position.z + (f.z / flat) * reach };
}

const chance = (seed: number, salt: number) => { const v = math.sin(seed * 12.9898 + salt * 78.233) * 43758.5453; return v - Math.floor(v); };
/** Those who still stand on the wall, and where they shoot from. */
export function bowmen(world: World): { e: Entity; seed: number; from: Vector3 }[] {
  return must(og.play.entitiesWith(world, "Bowman")).flatMap((e) => {
    const b = must(world.get(e, Bowman));
    if (b.falls !== 0) return [];
    const p = must(world.get(e, og.Transform)).position;
    return [{ e, seed: b.seed, from: { x: p.x, y: p.y + 1.5, z: p.z - 0.5 } }];
  });
}
/** He looses, and winds again. */
export function looses(world: World, e: Entity, at: number): void { must(world.set(e, Bowman, { loosed: at })); }

/** The city's banner on its pole, planted behind the line. */
function standard(world: World, x: number, z: number, heading: number): void {
  const pole = must(world.get(world.find("captain/banner")!, og.Mesh)), cloth = must(world.get(world.find("captain/banner/cloth")!, og.Cloth));
  const e = must(world.spawn({ name: "standard", position: { x, y: 0.9, z }, quaternion: og.transform.fromHeading(heading), scale: { x: 1.4, y: 1.6, z: 1.4 } }));
  must(world.insert(e, og.Mesh, { geometry: pole.geometry, material: pole.material, castShadow: true }));
  const c = must(world.spawn({ name: "standard/cloth", parent: e, position: { x: 0, y: 1.78, z: -0.11 }, quaternion: og.transform.fromHeading(Math.PI) }));
  must(world.insert(c, og.Cloth, { columns: 7, rows: 13, spacing: 0.13, density: 0.7, drag: 0.4, lift: 0.12, bending: 0.03, radius: 0, material: cloth.material, simulation: "visual" }));
}

export const GarrisonOrders = defineSystem(
  "Garrison",
  {
    reads: [og.AbilityUsed, og.Camera, og.Time], writes: [Garrison, Stand, Rampart, Blow, og.Camera],
    access: { write: [Bowman, Spearman, Bolt, og.Transform, og.CrowdAnimation, og.Model, og.Mesh, og.Vfx, og.Parent, og.Health, og.Cloth], read: [og.Hurt, Warlord] },
    after: ["Captain"], state: "session", value: "playing",
  },
  (_q, time, world) => {
    if (time.scaledDt === 0) return;
    const tick = time.tick, g = must(world.resource(Garrison)), s = must(world.resource(Stand));
    const k = world.find("captain")!;
    const at = must(world.get(k, og.Transform));
    for (const used of world.events(og.AbilityUsed)) {
      if (used.ability === world.find("captain/volley")) {
        const to = sight(world), men = bowmen(world);
        const ox = to.x - at.position.x, oz = to.z - at.position.z, d = math.sqrt(ox * ox + oz * oz) || 1;
        Object.assign(g, { volleys: g.volleys + 1, aimX: to.x, aimZ: to.z });
        for (const m of men) for (let j = 0; j < VOLLEY.each; j++) {
          const id = m.seed * 7 + j + g.volleys * 131;
          const across = (chance(id, 1) - 0.5) * VOLLEY.wide, along = (chance(id, 2) - 0.5) * VOLLEY.deep;
          const loose = tick + 6 + Math.floor(chance(id, 3) * 10) + j * VOLLEY.loosing / 2;
          shoot(world, m.from, to.x + (oz / d) * across + (ox / d) * along, to.z - (ox / d) * across + (oz / d) * along, loose, id);
          if (j === 0) looses(world, m.e, loose);
        }
        og.assert.reachable("the wall looses a volley");
      } else if (used.ability === world.find("captain/standard")) {
        const f = vec3.applyQuaternion({ x: 0, y: 0, z: 1 }, at.quaternion);
        const x = at.position.x + f.x * LINE.ahead, z = at.position.z + f.z * LINE.ahead;
        Object.assign(s, { lineX: x, lineZ: z, lineDx: f.x, lineDz: f.z, line: LINE.bears, until: tick + LINE.ticks });
        Object.assign(g, { lines: g.lines + 1, planted: true });
        const heading = math.atan2(f.x, f.z);
        for (let i = 0; i < LINE.men; i++) {
          const o = -LINE_HALF + 0.55 + (i * (2 * LINE_HALF - 1.1)) / (LINE.men - 1);
          const e = man(world, `spearman-${i}`, { x: x + f.z * o, y: 0, z: z - f.x * o }, heading, "stand", 60 + i);
          must(world.insert(e, Spearman, { place: o, seed: i }));
          gives(world, e, "pavise-pattern", { x: 0.02, y: 0.72, z: 0.52 });
          gives(world, e, "spear-pattern", { x: -0.3, y: 1.18, z: 0.5 }, `spearman-${i}/spear`);
        }
        standard(world, x - f.x * 0.9, z - f.z * 0.9, heading);
        must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/stone-dust")), position: { x, y: 0, z }, scale: 1.6, seed: tick, priority: 2 }));
        must(og.camera.shake(world, 0.2));
        og.assert.reachable("the reserve forms its line");
      }
    }

    // The wall's men: they wind, they loose, and they fall with what they stand on.
    const wall = must(world.resource(Rampart));
    let up = 0;
    for (const e of must(og.play.entitiesWith(world, "Bowman"))) {
      const b = must(world.get(e, Bowman));
      if (b.falls !== 0) {
        const t = must(world.get(e, og.Transform)), age = tick - b.falls;
        if (age > 240) must(world.despawn(e));
        else must(world.set(e, og.Transform, { position: { x: t.position.x, y: Math.max(0.2, WALL.walk - 9 * (age / 60) ** 2), z: t.position.z + 0.02 }, quaternion: og.transform.fromAxisAngle({ x: 0.9, y: 0.3, z: 0.3 }, Math.min(1.5, age * 0.05)) }));
        continue;
      }
      if (b.bay >= 0 && (wall.open & (1 << b.bay)) !== 0) { must(world.set(e, Bowman, { falls: tick })); continue; }
      up += 1;
      if (b.loosed === tick) must(world.set(e, og.CrowdAnimation, pose(world, "loose", b.seed)));
      else if (b.loosed + 42 === tick) must(world.set(e, og.CrowdAnimation, pose(world, "aim", b.seed)));
    }
    g.bowmen = up;

    if (!g.planted) return;
    // The line: it thrusts, it bears what leans on it, it mends the captain, and it goes.
    s.line = Math.max(0, s.line);
    if (s.line === 0 || tick >= s.until) {
      for (const e of [...must(og.play.entitiesWith(world, "Spearman")), world.find("standard")!]) must(world.despawn(e));
      if (s.line === 0) must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/fx/stone-dust")), position: { x: s.lineX, y: 0.4, z: s.lineZ }, scale: 2, seed: tick, priority: 2 }));
      s.line = 0;
      g.planted = false;
      return;
    }
    for (const e of must(og.play.entitiesWith(world, "Spearman"))) {
      const m = must(world.get(e, Spearman));
      const u = ((tick + m.seed * 17) % THRUST.every) / THRUST.every;
      const out = u < 0.16 ? math.sin((u / 0.16) * Math.PI / 2) : Math.max(0, 1 - (u - 0.16) / 0.3);
      must(world.set(world.find(`spearman-${m.seed}/spear`)!, og.Transform, { position: { x: -0.3, y: 1.18, z: 0.5 + 0.75 * out } }));
      if ((tick + m.seed * 17) % THRUST.every === 8) strike(world, { x: s.lineX + s.lineDz * m.place + s.lineDx * THRUST.ahead, y: 0, z: s.lineZ - s.lineDx * m.place + s.lineDz * THRUST.ahead }, { radius: THRUST.radius, damage: THRUST.damage, push: THRUST.push, dir: { x: s.lineDx, z: s.lineDz }, cone: -0.99 });
    }
    const health = must(world.get(k, og.Health));
    if (!health.dead && (at.position.x - s.lineX) ** 2 + (at.position.z - s.lineZ) ** 2 < LINE.mendWithin ** 2) must(world.set(k, og.Health, { value: Math.min(health.max, health.value + LINE.mend * time.scaledDt) }));
  },
);

export function garrisonFacts(world: World) {
  const g = must(world.resource(Garrison)), s = must(world.resource(Stand));
  return { volleys: g.volleys, bowmen: g.bowmen, lines: g.lines, line: Math.round(s.line) };
}
