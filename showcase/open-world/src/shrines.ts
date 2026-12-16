import { bool, defineComponent, defineEvent, defineResource, defineSystem, Entity, og, TableRow, u32, type World } from "@origingame/engine";
import { groundAt } from "./island.ts";
import { SHRINES, Satchel, satchelCount } from "./relics.ts";
import { Wayshrine } from "./schema/shrines.ts";
import { LAMP_INTENSITY } from "../lib/lamp.ts";

const WARD_RADIUS = 6.5;
/** Ticks the use action is held on a wayshrine to kindle it. */
const KINDLE_HOLD = 45;
/** The collision layer the wards sense on; the explorer's capsule is on layer 2. */
const SENSE_LAYER = 4;

/** A wayshrine: its row of base/tables/shrines, whether the explorer found and kindled it, and its beacon and flame. */
export const Shrine = defineComponent("Shrine", {
  row: TableRow(),
  index: u32(0),
  discovered: bool(false),
  kindled: bool(false),
  beacon: Entity(),
  flame: Entity(),
});

/** The expedition's tally of wayshrines, and the one the explorer stands at (0: none). */
export const Expedition = defineResource("Expedition", {
  discoveredCount: u32(0),
  kindledCount: u32(0),
  totalShrines: u32(0),
  atShrine: Entity(),
});

/** Sent when a wayshrine is kindled with its relic. */
export const ShrineKindled = defineEvent("ShrineKindled", { shrine: Entity(), index: u32() });

/** The wayshrines of base/tables/shrines, each with a ward (a sensor) and a beacon. */
export function startShrines(world: World): void {
  const rows = og.table.rows(world, SHRINES);
  if (!rows.ok) throw new Error(rows.reason);
  const monolith = og.load.gltf(world, "base/models/wayshrine");
  const ringTex = og.load.texture(world, "base/textures/shrine-ring");
  const embersEmitter = og.load.emitter(world, "base/fx/shrine-embers");
  const orb = og.render.sphereGeometry(world, { radius: 0.16 });
  for (const [i, row] of rows.value.entries()) {
    const data = og.table.get(world, row, Wayshrine);
    if (!data.ok) continue;
    const { x, z, flame } = data.value;
    const shrine = world.spawn({ name: `shrine-${i}`, position: { x, y: groundAt(world, x, z), z } });
    if (!shrine.ok) continue;
    const stone = monolith.ok ? world.instantiate(monolith.value, { name: `shrine-${i}/monolith`, parent: shrine.value, position: { x: 0, y: -0.08, z: 0 } }) : null;
    // The wayshrines are what the island is read by: they keep their finer levels of detail twice as far.
    if (stone?.ok) world.set(stone.value, og.Model, { lodBias: 2 });
    const beacon = world.spawn({ name: `shrine-${i}/beacon`, parent: shrine.value, position: { x: 0, y: 3.1, z: 0 } });
    if (beacon.ok) world.insert(beacon.value, og.PointLight, { color: { r: 0.25, g: 0.92, b: 0.82 }, intensity: LAMP_INTENSITY, distance: 18 });
    // The flame the relic lights, folded to nothing until then.
    const lit = world.spawn({ name: `shrine-${i}/flame`, parent: shrine.value, position: { x: 0, y: 3.38, z: 0 }, scale: { x: 0.001, y: 0.001, z: 0.001 } });
    const glow = og.render.standardMaterial(world, { color: flame, emissive: flame, emissiveIntensity: 0.58, roughness: 0.4 });
    if (lit.ok && orb.ok && glow.ok) world.insert(lit.value, og.Mesh, { geometry: orb.value, material: glow.value });
    // Rising embers drifting above the kindled brazier bowl.
    const embers = world.spawn({ name: `shrine-${i}/embers`, parent: shrine.value, position: { x: 0, y: 3.25, z: 0 } });
    if (embers.ok && embersEmitter.ok) world.insert(embers.value, og.ParticleSystem, { emitter: embersEmitter.value, visible: false, startTick: 4294967295 });
    // A carved rune ring projected softly on the ground round the plinth once the shrine burns.
    const ring = world.spawn({ name: `shrine-${i}/ring`, parent: shrine.value, position: { x: 0, y: 1, z: 0 }, quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -Math.PI / 2), scale: { x: 6.2, y: 6.2, z: 3 } });
    if (ring.ok) {
      world.insert(ring.value, og.Decal, {
        texture: ringTex.ok ? ringTex.value : (0 as never),
        color: flame,
        emissive: { r: flame.r * 0.08, g: flame.g * 0.08, b: flame.b * 0.08 },
        opacity: 0,
        visible: false,
        angleFade: 60,
      });
    }
    // The grass keeps off the shrine's steps and no further: a wider clearing shows as a bare square round them.
    const steps = world.spawn({ name: `shrine-${i}/steps`, parent: shrine.value });
    if (steps.ok) world.insert(steps.value, og.CoverClearing, { size: { x: 2.3, y: 3, z: 2.3 } });
    world.insert(shrine.value, og.Collider, { shape: "sphere", radius: WARD_RADIUS, sensor: true, layers: SENSE_LAYER, mask: 2 });
    world.insert(shrine.value, og.Interactable, { holdTicks: KINDLE_HOLD, disabled: true });
    world.insert(shrine.value, og.WindMotor, { kind: "omni", radius: 1, bandWidth: 5, strength: 0 });
    world.insert(shrine.value, Shrine, { row, index: i, beacon: beacon.ok ? beacon.value : (0 as Entity), flame: lit.ok ? lit.value : (0 as Entity) });
  }
  const exp = world.resource(Expedition);
  if (exp.ok) exp.value.totalShrines = rows.value.length;
}

/** A wayshrine is found the first time the explorer walks into its ward; the one the explorer stands in is the HUD's. */
export const ShrineWards = defineSystem(
  "ShrineWards",
  {
    reads: [og.SensorEntered, og.Contact, Shrine],
    writes: [Shrine, Expedition, og.PointLight],
    state: "session",
    value: "playing",
  },
  (_q, _time, world) => {
    const exp = world.resource(Expedition);
    const explorer = world.find("explorer");
    if (!exp.ok || explorer === null) return;
    for (const entered of world.events(og.SensorEntered)) {
      if (entered.other !== explorer) continue;
      const shrine = world.get(entered.sensor, Shrine);
      if (!shrine.ok || shrine.value.discovered) continue;
      world.set(entered.sensor, Shrine, { discovered: true });
      world.set(shrine.value.beacon, og.PointLight, { color: { r: 1, g: 0.82, b: 0.35 }, intensity: 2 * LAMP_INTENSITY, distance: 24 });
      exp.value.discoveredCount += 1;
      og.assert.reachable("a wayshrine is discovered", { index: shrine.value.index });
    }
    exp.value.atShrine = 0 as Entity;
    for (let i = 0; i < exp.value.totalShrines; i++) {
      const shrine = world.find(`shrine-${i}`);
      const inside = shrine === null ? null : og.physics.sensorContents(world, shrine);
      if (shrine !== null && inside?.ok && inside.value.includes(explorer)) exp.value.atShrine = shrine;
    }
  },
);

/** A discovered wayshrine can be kindled only while the satchel holds its relic. */
export const ShrineReadiness = defineSystem(
  "ShrineReadiness",
  { reads: [Shrine, Expedition, Satchel, og.Container, og.ItemStack], writes: [og.Interactable], before: ["og.interact"] },
  (_q, _time, world) => {
    const exp = world.resource(Expedition);
    for (let i = 0; exp.ok && i < exp.value.totalShrines; i++) {
      const shrine = world.find(`shrine-${i}`);
      const s = shrine === null ? null : world.get(shrine, Shrine);
      if (shrine === null || !s?.ok) continue;
      const data = og.table.get(world, s.value.row, Wayshrine);
      const ready = s.value.discovered && !s.value.kindled && data.ok && satchelCount(world, data.value.relic) > 0;
      world.set(shrine, og.Interactable, { disabled: !ready });
    }
  },
);

/** Holding use on a ready wayshrine spends its relic and lights it. */
export const ShrineKindling = defineSystem(
  "ShrineKindling",
  {
    reads: [og.Interacted, Satchel],
    writes: [Shrine, Expedition, ShrineKindled, og.Container, og.ItemStack, og.PointLight, og.Transform, og.Decal, og.WindMotor, og.Vfx, og.ParticleSystem],
    after: ["og.interact"],
  },
  (_q, _time, world) => {
    const exp = world.resource(Expedition);
    const satchel = world.resource(Satchel);
    if (!exp.ok || !satchel.ok) return;
    for (const used of world.events(og.Interacted)) {
      const shrine = world.get(used.target, Shrine);
      if (!shrine.ok || shrine.value.kindled) continue;
      const data = og.table.get(world, shrine.value.row, Wayshrine);
      if (!data.ok) continue;
      const spent = og.inventory.remove(world, satchel.value.satchel, data.value.relic, 1);
      og.assert.always(spent.ok, "a wayshrine is kindled only with its own relic", { index: shrine.value.index });
      if (!spent.ok) continue;
      lightShrine(world, used.target);
      // Only a new kindling rolls a wave through the meadow, never a restored shrine.
      const wave = og.tween.to(world, { entity: used.target, component: og.WindMotor, field: "radius", to: 16, duration: 1.6, ease: "none" });
      if (!wave.ok) throw new Error(wave.reason);
      const fade = og.tween.fromTo(world, { entity: used.target, component: og.WindMotor, field: "strength", from: 22, to: 0, duration: 1.6, ease: "power2.in" });
      if (!fade.ok) throw new Error(fade.reason);
      const seeds = og.load.vfx(world, "base/fx/kindling");
      const foot = world.get(used.target, og.Transform);
      if (!seeds.ok) throw new Error(seeds.reason);
      if (!foot.ok) throw new Error(foot.reason);
      const burst = og.vfx.spawn(world, { asset: seeds.value, source: used.target, position: foot.value.position });
      if (!burst.ok) throw new Error(burst.reason);
      exp.value.kindledCount += 1;
      og.assert.always(exp.value.kindledCount <= exp.value.discoveredCount, "only a discovered wayshrine is kindled");
      world.emit(ShrineKindled, { shrine: used.target, index: shrine.value.index });
      og.assert.reachable("a wayshrine is kindled", { index: shrine.value.index });
      og.assert.sometimes(exp.value.kindledCount === exp.value.totalShrines, "every wayshrine is kindled");
    }
  },
);

/** A wayshrine lit: kindled, its beacon turned to its flame's colour and brightened, its flame grown and bobbing. */
export function lightShrine(world: World, entity: Entity): void {
  const shrine = world.get(entity, Shrine);
  const data = shrine.ok ? og.table.get(world, shrine.value.row, Wayshrine) : null;
  if (!shrine.ok || !data?.ok) return;
  world.set(entity, Shrine, { kindled: true, discovered: true });
  world.set(shrine.value.beacon, og.PointLight, { color: data.value.flame });
  og.tween.to(world, { entity: shrine.value.beacon, component: og.PointLight, field: "intensity", to: 8 * LAMP_INTENSITY, duration: 1.2, ease: "power2.out" });
  og.tween.to(world, { entity: shrine.value.beacon, component: og.PointLight, field: "distance", to: 40, duration: 1.2, ease: "power2.out" });
  og.tween.to(world, { entity: shrine.value.flame, field: "scale", to: 1, duration: 0.9, ease: "back.out" });
  const ring = world.find(`shrine-${shrine.value.index}/ring`);
  if (ring !== null) {
    world.set(ring, og.Decal, { visible: true });
    og.tween.to(world, { entity: ring, component: og.Decal, field: "opacity", to: 0.38, duration: 1.5, ease: "power2.out" });
  }
  const embers = world.find(`shrine-${shrine.value.index}/embers`);
  if (embers !== null) world.set(embers, og.ParticleSystem, { visible: true, startTick: world.tick });
  og.tween.to(world, { entity: shrine.value.flame, field: "position.y", to: 3.68, duration: 1.6, ease: "power1.inOut", delay: 0.9, repeat: -1, yoyo: true });
}

/** Every wayshrine's place and state, for the compass and the minimap. */
export function shrinePositions(world: World): ReadonlyArray<{ id: string; title: string; x: number; z: number; discovered: boolean; kindled: boolean }> {
  const out: Array<{ id: string; title: string; x: number; z: number; discovered: boolean; kindled: boolean }> = [];
  const exp = world.resource(Expedition);
  for (let i = 0; exp.ok && i < exp.value.totalShrines; i++) {
    const e = world.find(`shrine-${i}`);
    const t = e === null ? null : world.get(e, og.Transform);
    const s = e === null ? null : world.get(e, Shrine);
    const data = s?.ok ? og.table.get(world, s.value.row, Wayshrine) : null;
    if (t?.ok && s?.ok && data?.ok) {
      out.push({ id: `shrine-${i}`, title: data.value.name, x: t.value.position.x, z: t.value.position.z, discovered: s.value.discovered, kindled: s.value.kindled });
    }
  }
  return out;
}

export function shrineFacts(world: World) {
  const exp = world.resource(Expedition);
  const explorer = world.find("explorer");
  const me = explorer === null ? null : world.get(explorer, og.Interactor);
  const focus = me?.ok && me.value.focus !== 0 ? world.get(me.value.focus, Shrine) : null;
  const at = exp.ok && exp.value.atShrine !== 0 ? world.get(exp.value.atShrine, Shrine) : null;
  return {
    discoveredCount: exp.ok ? exp.value.discoveredCount : 0,
    kindledCount: exp.ok ? exp.value.kindledCount : 0,
    totalShrines: exp.ok ? exp.value.totalShrines : 0,
    atShrine: at?.ok ? at.value.index + 1 : 0,
    focusShrine: focus?.ok ? focus.value.index + 1 : 0,
    kindleProgress: me?.ok ? me.value.progress : 0,
  };
}
