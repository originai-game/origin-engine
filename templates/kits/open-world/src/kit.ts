import { og, math, defineResource, defineSystem, f32, u32, type Entity, type World } from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";
import type { RadarBlip } from "@origingame/engine/ui/components/shooter/radar.tsx";
import type { CompassPoi } from "@origingame/engine/ui/components/world/compass.tsx";
import { must, clamp, position, sound } from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { registerRigInput } from "./rig/input.ts";
import { attachRigCamera, rigCameraSystems, rigMeta, rigMoveDirection, rigUpdatePointerLock } from "./rig/rig.ts";
import { RelicRow } from "./schema/relics.ts";
import { openWorldHud } from "./hud-state.ts";

export { RelicRow } from "./schema/relics.ts";

const MOVE_SPEED = 5.4;
const DASH_MULT = 2.05;
const STAMINA_MAX = 100;
const STAMINA_REGEN_PER_SEC = 22;
const PULSE_RANGE = 4.5;
const WORLD_W = 32;
const WORLD_H = 28;

const ZONES = [
  { entity: "zone-outpost", bit: 1 << 0, nameKey: "kit.openworld.zone.outpost" },
  { entity: "zone-grove", bit: 1 << 1, nameKey: "kit.openworld.zone.grove" },
  { entity: "zone-ruins", bit: 1 << 2, nameKey: "kit.openworld.zone.ruins" },
  { entity: "zone-watchtower", bit: 1 << 3, nameKey: "kit.openworld.zone.watchtower" },
] as const;

const BEACONS = [
  { entity: "beacon-grove", bit: 1 << 0, nameKey: "kit.openworld.beacon.grove", label: "G" },
  { entity: "beacon-ruins", bit: 1 << 1, nameKey: "kit.openworld.beacon.ruins", label: "R" },
  { entity: "beacon-watchtower", bit: 1 << 2, nameKey: "kit.openworld.beacon.watchtower", label: "W" },
] as const;

const RELIC_ENTITIES = ["relic-0", "relic-1", "relic-2"] as const;
const GUARDIAN_ENTITIES = ["guardian-0", "guardian-1"] as const;

// 2D obstacle layout mirrored from forms/2d/content/kit/backdrop.ts for deterministic grid pathfinding.
const OBSTACLES_2D = [
  { x: -3.4, y: 4.6, hw: 0.6, hh: 0.6 },
  { x: 3.4, y: 4.6, hw: 0.6, hh: 0.6 },
  { x: -3.4, y: 9.2, hw: 0.6, hh: 0.6 },
  { x: 3.4, y: 9.2, hw: 0.6, hh: 0.6 },
  { x: 11.2, y: -0.6, hw: 1.75, hh: 1.5 },
] as const;

const Run = defineResource("OpenWorldRun", {
  discoveredMask: u32(),
  zonesDiscovered: u32(),
  beaconsMask: u32(),
  beaconsLit: u32(),
  relics: u32(),
  relicPoints: u32(),
  dashes: u32(),
  dashTicks: u32(),
  pulses: u32(),
  guardianHits: u32(),
  guardiansDefeated: u32(),
  aiDetections: u32(),
  aiNavPlans: u32(),
  stamina: u32(100),
  bannerKind: u32(),
  bannerTarget: u32(),
  bannerTicks: u32(),
  ended: u32(),
  hitSeq: u32(),
  faceX: f32(),
  faceZ: f32(-1),
});

function build2dWorldGrid(world: World) {
  const width = 64;
  const height = 56;
  const cellSize = 0.5;
  const originX = -16;
  const originY = -14;
  const costs = new Uint8Array(width * height);
  costs.fill(1);
  for (let row = 0; row < height; row++) {
    const cy = originY + (row + 0.5) * cellSize;
    for (let col = 0; col < width; col++) {
      const cx = originX + (col + 0.5) * cellSize;
      if (col <= 1 || col >= width - 2 || row <= 1 || row >= height - 2) {
        costs[row * width + col] = 0;
        continue;
      }
      for (const box of OBSTACLES_2D) {
        if (Math.abs(cx - box.x) <= box.hw && Math.abs(cy - box.y) <= box.hh) {
          costs[row * width + col] = 0;
          break;
        }
      }
    }
  }
  return must(og.nav.grid(world, {
    width,
    height,
    cellSize,
    origin: { x: originX, y: originY },
    costs,
  }));
}

function statValue(world: World, statEntity: Entity | null, fallback: number): number {
  if (statEntity === null) return fallback;
  const s = world.get(statEntity, og.Stat);
  if (!s.ok) return fallback;
  return s.value.value > 0 ? s.value.value : s.value.base;
}

function abilityView(
  a: { charges: number; maxCharges: number; rechargeTicks: number; rechargedTicks: number; lockTicks: number; lockLeftTicks: number; cost: number } | null,
  stamina: number,
) {
  if (!a) {
    return { cooldown: 0, time: "", ready: false, leftSec: 0, totalSec: 1, charges: 0, maxCharges: 0 };
  }
  const rechargeLeft = a.charges < a.maxCharges ? Math.max(0, a.rechargeTicks - a.rechargedTicks) : 0;
  let cooldown = 0;
  let time = "";
  let leftSec = 0;
  let totalSec = Math.max(1, a.rechargeTicks) / 60;
  if (a.charges === 0 && a.rechargeTicks > 0) {
    cooldown = rechargeLeft / a.rechargeTicks;
    time = `${Math.ceil(rechargeLeft / 60)}`;
    leftSec = rechargeLeft / 60;
  } else if (a.lockLeftTicks > 0 && a.lockTicks > 0) {
    cooldown = a.lockLeftTicks / a.lockTicks;
    time = `${Math.ceil(a.lockLeftTicks / 60)}`;
    leftSec = a.lockLeftTicks / 60;
    totalSec = a.lockTicks / 60;
  }
  const ready = a.charges > 0 && a.lockLeftTicks === 0 && stamina >= a.cost;
  return { cooldown, time, ready, leftSec, totalSec, charges: a.charges, maxCharges: a.maxCharges };
}

function normRadarX(x: number) {
  return clamp((x + WORLD_W / 2) / WORLD_W, 0.04, 0.96);
}

function normRadarY(p: { y: number; z: number }) {
  return clamp(rigMeta.is2d ? (WORLD_H / 2 - p.y) / WORLD_H : (p.z + WORLD_H / 2) / WORLD_H, 0.04, 0.96);
}

function headingRadians(world: World, hero: Entity, r: { faceX: number; faceZ: number }) {
  if (rigMeta.view === "first-person-3d") {
    const fp = world.get(hero, og.FirstPersonCamera);
    if (fp.ok) return -fp.value.yaw;
  }
  if (rigMeta.view === "third-person-3d") {
    const orbit = world.get(hero, og.OrbitCamera);
    if (orbit.ok) return -orbit.value.azimuth;
  }
  return math.atan2(r.faceX, -r.faceZ);
}

const Explore = defineSystem("KitOpenWorld", {
  state: "session",
  value: "playing",
  after: ["og.interact", "og.inventory", "og.combat", "og.abilities"],
  reads: [
    og.Input, og.Camera, og.OrbitCamera, og.FirstPersonCamera,
    og.Contact, og.SensorEntered, og.Interacted, og.Interactor,
    og.PickedUp, og.Damaged, og.Died, og.AbilityUsed, og.Perception, og.NavAgent,
  ],
  writes: [
    Run, ShellAction, og.Transform, og.CharacterController, og.Interactable, og.Toggle,
    og.Container, og.ItemStack, og.Health, og.Hurt, og.Damaged, og.Died,
    og.Ability, og.AbilityUsed, og.Stat, og.AiAgent, og.PointerLock,
  ],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  rigUpdatePointerLock(world);

  const statStamina = world.find("kit-player/stat-stamina");
  const dashAbility = world.find("kit-player/ability-dash");
  const pulseAbility = world.find("kit-player/ability-pulse");
  const hits: DamageHit[] = [];

  if (statStamina !== null && time.scaledDt > 0) {
    const stam = world.get(statStamina, og.Stat);
    if (stam.ok && stam.value.base < STAMINA_MAX) {
      must(world.set(statStamina, og.Stat, { base: Math.min(STAMINA_MAX, stam.value.base + STAMINA_REGEN_PER_SEC * time.scaledDt) }));
    }
  }

  // Handle Wind Dash and Resonant Pulse abilities (owner resolved from og.Parent -> hero).
  const at = position(world, hero);
  for (const used of world.events(og.AbilityUsed)) {
    if (used.owner !== hero) continue;
    if (used.ability === dashAbility) {
      r.dashTicks = 18;
      r.dashes++;
      sound(world);
      og.assert.reachable("dash used");
    } else if (used.ability === pulseAbility) {
      r.pulses++;
      sound(world);
      og.camera.shake(world, 0.22);
      og.assert.reachable("pulse cast");
      for (const gName of GUARDIAN_ENTITIES) {
        const g = world.find(gName);
        if (g === null) continue;
        const gp = position(world, g);
        const dx = gp.x - at.x;
        const dy = rigMeta.is2d ? gp.y - at.y : gp.z - at.z;
        const dist = math.sqrt(dx * dx + dy * dy);
        if (dist <= PULSE_RANGE) {
          og.combat.damage(world, { target: g, amount: 2, source: hero });
          const nx = dist > 0.05 ? dx / dist : 0;
          const ny = dist > 0.05 ? dy / dist : (rigMeta.is2d ? 1 : -1);
          if (rigMeta.is2d) {
            must(world.set(g, og.Transform, { position: { x: clamp(gp.x + nx * 1.4, -14.5, 14.5), y: clamp(gp.y + ny * 1.4, -12.5, 12.5), z: 0 } }));
          } else {
            must(world.set(g, og.Transform, { position: { x: clamp(gp.x + nx * 1.4, -14.5, 14.5), y: gp.y, z: clamp(gp.z + ny * 1.4, -12.5, 12.5) } }));
          }
        }
      }
    }
  }

  // Movement via active spatial rig with dash multiplier.
  const move = rigMoveDirection(world, hero);
  const speed = r.dashTicks > 0 ? MOVE_SPEED * DASH_MULT : MOVE_SPEED;
  if (r.dashTicks > 0) r.dashTicks--;

  if (rigMeta.is2d) {
    const nx = clamp(at.x + move.x * speed * time.scaledDt, -14.8, 14.8);
    const ny = clamp(at.y + move.y * speed * time.scaledDt, -12.8, 12.8);
    must(world.set(hero, og.Transform, { position: { x: nx, y: ny, z: 0 } }));
    if (Math.abs(move.x) + Math.abs(move.y) > 0.1) {
      r.faceX = move.x;
      r.faceZ = -move.y;
    }
  } else {
    must(world.set(hero, og.CharacterController, {
      move: { x: move.x * speed, y: 0, z: move.z * speed },
      jump: false,
    }));
    if (Math.abs(move.x) + Math.abs(move.z) > 0.1) {
      r.faceX = move.x;
      r.faceZ = move.z;
      if (!rigMeta.isFirstPerson) {
        must(world.set(hero, og.Transform, {
          quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, math.atan2(-r.faceX, -r.faceZ)),
        }));
      }
    }
  }

  // Regional landmark discovery via sensor Collider trigger zones (SensorEntered + sensorContents).
  const enteredSensors = new Set<number>();
  for (const ev of world.events(og.SensorEntered)) {
    if (ev.other === hero) enteredSensors.add(ev.sensor as number);
  }
  for (let i = 0; i < ZONES.length; i++) {
    const zone = ZONES[i]!;
    if ((r.discoveredMask & zone.bit) !== 0) continue;
    const zoneEntity = world.find(zone.entity);
    if (zoneEntity === null) continue;
    let inside = enteredSensors.has(zoneEntity as number);
    if (!inside) {
      const occupants = og.physics.sensorContents(world, zoneEntity);
      if (occupants.ok && occupants.value.includes(hero)) inside = true;
    }
    if (inside) {
      r.discoveredMask |= zone.bit;
      r.zonesDiscovered++;
      r.bannerKind = 1;
      r.bannerTarget = i;
      r.bannerTicks = 135;
      sound(world);
      og.assert.reachable("zone discovered");
    }
  }

  // Beacon activation via og.Interactor + og.Toggle.
  for (const ev of world.events(og.Interacted)) {
    if (ev.interactor !== hero) continue;
    for (let i = 0; i < BEACONS.length; i++) {
      const b = BEACONS[i]!;
      const beaconEntity = world.find(b.entity);
      if (beaconEntity === null || ev.target !== beaconEntity) continue;
      const toggle = world.get(beaconEntity, og.Toggle);
      if (toggle.ok && toggle.value.on && (r.beaconsMask & b.bit) === 0) {
        r.beaconsMask |= b.bit;
        r.beaconsLit++;
        r.bannerKind = 2;
        r.bannerTarget = i;
        r.bannerTicks = 135;
        must(world.set(beaconEntity, og.Interactable, { disabled: true }));
        const flame = world.find(`${b.entity}/flame`);
        if (flame !== null) {
          must(world.set(flame, og.Transform, { scale: { x: 1, y: 1, z: 1 } }));
        }
        const hp = must(world.get(hero, og.Health));
        if (hp.value < hp.max) {
          og.combat.heal(world, { target: hero, amount: 1 });
          r.hitSeq++;
          const hpAt = position(world, hero);
          hits.push({
            id: `heal-${r.hitSeq}`,
            entity: 0,
            at: `${hpAt.x.toFixed(2)} ${(hpAt.y + 1.0).toFixed(2)} ${hpAt.z.toFixed(2)}`,
            amount: 1,
            kind: "heal",
          });
        }
        sound(world);
        og.assert.reachable("beacon lit");
      }
    }
  }

  // Relic gathering via og.Pickup + auto-loaded TableRow + og.Container / og.Collector.
  for (const picked of world.events(og.PickedUp)) {
    if (picked.collector !== hero) continue;
    const rowInfo = og.table.get(world, picked.item, RelicRow);
    const pts = rowInfo.ok ? rowInfo.value.points : 150;
    r.relics += picked.count;
    r.relicPoints += pts * picked.count;
    sound(world);
    og.assert.reachable("relic gathered");
  }

  // Combat feedback & guardian death.
  for (const dmg of world.events(og.Damaged)) {
    r.hitSeq++;
    const p = position(world, dmg.target);
    if (dmg.target === hero) {
      og.camera.shake(world, 0.3);
    } else {
      r.guardianHits++;
      og.time.hitStop(world, 3);
      og.camera.shake(world, 0.2);
    }
    hits.push({
      id: `dmg-${r.hitSeq}`,
      entity: 0,
      at: `${p.x.toFixed(2)} ${(p.y + (rigMeta.is2d ? 0.6 : 1.2)).toFixed(2)} ${p.z.toFixed(2)}`,
      amount: Math.round(dmg.amount),
      kind: dmg.amount >= 2 ? "crit" : "",
    });
  }
  for (const death of world.events(og.Died)) {
    if (death.entity === hero) continue;
    r.guardiansDefeated++;
    must(world.despawn(death.entity));
    sound(world);
    og.assert.reachable("guardian defeated");
  }

  // Observe patrolling World Guardians (AiAgent + Perception + NavAgent) and contact damage.
  const heroNow = position(world, hero);
  let totalNavPlans = 0;
  const blips: RadarBlip[] = [];
  for (let i = 0; i < GUARDIAN_ENTITIES.length; i++) {
    const gName = GUARDIAN_ENTITIES[i]!;
    const g = world.find(gName);
    if (g === null) continue;
    const gp = position(world, g);
    const perc = world.get(g, og.Perception);
    if (perc.ok && ((perc.value.sees && perc.value.target === hero) || perc.value.heard)) {
      r.aiDetections++;
      og.assert.reachable("guardian perceived player");
    }
    const nav = world.get(g, og.NavAgent);
    if (nav.ok) totalNavPlans += nav.value.plans;

    const dx = heroNow.x - gp.x;
    const dy = rigMeta.is2d ? heroNow.y - gp.y : heroNow.z - gp.z;
    if (math.sqrt(dx * dx + dy * dy) < 1.15) {
      og.combat.damage(world, { target: hero, amount: 1, source: g });
    }
    blips.push({ id: gName, kind: "foe", x: normRadarX(gp.x), y: normRadarY(gp), label: `G${i + 1}`, pinned: true });
  }
  if (totalNavPlans > r.aiNavPlans) {
    r.aiNavPlans = totalNavPlans;
    og.assert.reachable("guardian patrolled");
  }

  // Collect compass POIs and radar blips for beacons & remaining relics.
  const pois: CompassPoi[] = [];
  for (let i = 0; i < BEACONS.length; i++) {
    const b = BEACONS[i]!;
    const be = world.find(b.entity);
    if (be === null) continue;
    const bp = position(world, be);
    const lit = (r.beaconsMask & b.bit) !== 0;
    const dx = bp.x - heroNow.x;
    const dz = rigMeta.is2d ? -(bp.y - heroNow.y) : bp.z - heroNow.z;
    const dist = math.sqrt(dx * dx + dz * dz);
    const bearing = math.atan2(dx, -dz);
    if (!lit) {
      pois.push({
        id: b.entity,
        bearing,
        distance: Math.round(dist),
        kind: "objective",
        icon: "star",
        label: b.label,
      });
    }
    blips.push({
      id: b.entity,
      kind: lit ? "ally" : "objective",
      x: normRadarX(bp.x),
      y: normRadarY(bp),
      label: b.label,
      pinned: true,
    });
  }
  for (const rName of RELIC_ENTITIES) {
    const re = world.find(rName);
    if (re === null) continue;
    const rp = position(world, re);
    const dx = rp.x - heroNow.x;
    const dz = rigMeta.is2d ? -(rp.y - heroNow.y) : rp.z - heroNow.z;
    const dist = math.sqrt(dx * dx + dz * dz);
    pois.push({
      id: rName,
      bearing: math.atan2(dx, -dz),
      distance: Math.round(dist),
      kind: "loot",
      icon: "gem",
      label: rName,
    });
    blips.push({
      id: rName,
      kind: "ally",
      x: normRadarX(rp.x),
      y: normRadarY(rp),
      label: "*",
      pinned: false,
    });
  }

  if (r.bannerTicks > 0) r.bannerTicks--;

  const hpComp = must(world.get(hero, og.Health));
  const health = Math.max(0, Math.round(hpComp.value));
  const healthMax = Math.max(1, Math.round(hpComp.max || 6));
  const staminaNow = Math.max(0, Math.min(STAMINA_MAX, Math.round(statValue(world, statStamina, STAMINA_MAX))));
  r.stamina = staminaNow;

  // Outcome routing: Victory when all 3 beacons are lit; Game Over on zero health.
  if (health <= 0 && !r.ended) {
    r.ended = 2;
    const score = r.beaconsLit * 300 + r.relicPoints + r.zonesDiscovered * 50;
    finishKitRun(world, {
      won: false,
      title: "kit.openworld.defeat",
      grade: "",
      score,
      best: score,
      stats: [
        { id: "beacons", name: "kit.openworld.stat.beacons", value: r.beaconsLit, best: false },
        { id: "zones", name: "kit.openworld.stat.zones", value: r.zonesDiscovered, best: false },
        { id: "relics", name: "kit.openworld.stat.relics", value: r.relics, best: false },
      ],
    });
  } else if (r.beaconsLit >= BEACONS.length && !r.ended) {
    r.ended = 1;
    og.assert.reachable("open world victory");
    const score = r.beaconsLit * 300 + r.relicPoints + r.zonesDiscovered * 100 + r.guardiansDefeated * 150;
    const grade = r.relics >= RELIC_ENTITIES.length && r.zonesDiscovered >= ZONES.length ? "S" : "A";
    finishKitRun(world, {
      won: true,
      title: "kit.openworld.victory",
      grade,
      score,
      best: score,
      stats: [
        { id: "beacons", name: "kit.openworld.stat.beacons", value: r.beaconsLit, best: true },
        { id: "zones", name: "kit.openworld.stat.zones", value: r.zonesDiscovered, best: false },
        { id: "relics", name: "kit.openworld.stat.relics", value: r.relics, best: false },
        { id: "guardians", name: "kit.openworld.stat.guardians", value: r.guardiansDefeated, best: false },
      ],
    });
  }

  const dashComp = dashAbility !== null ? world.get(dashAbility, og.Ability) : null;
  const pulseComp = pulseAbility !== null ? world.get(pulseAbility, og.Ability) : null;
  const dashUi = abilityView(dashComp?.ok ? dashComp.value : null, staminaNow);
  const pulseUi = abilityView(pulseComp?.ok ? pulseComp.value : null, staminaNow);

  const interactor = world.get(hero, og.Interactor);
  const focus = interactor.ok ? interactor.value.focus : 0;
  let focusNameKey = "kit.openworld.beacon.grove";
  let focusValid = false;
  if (focus !== 0) {
    for (const b of BEACONS) {
      if (world.find(b.entity) === focus) {
        focusNameKey = b.nameKey;
        focusValid = true;
        break;
      }
    }
  }

  const heading = headingRadians(world, hero, r);
  const bannerTitleKey = r.bannerKind === 2
    ? (BEACONS[r.bannerTarget]?.nameKey ?? "kit.openworld.beacon.grove")
    : (ZONES[r.bannerTarget]?.nameKey ?? "kit.openworld.zone.outpost");
  const bannerSubtitleKey = r.bannerKind === 2
    ? "kit.openworld.banner.beaconLit"
    : "kit.openworld.banner.discovered";

  must(openWorldHud(world).update((prev) => ({
    vitals: {
      name: "Wayfarer",
      portrait: 0,
      level: 1,
      health,
      healthMax,
      mana: staminaNow,
      manaMax: STAMINA_MAX,
      plate: "small",
      down: health === 0,
    },
    heading,
    pois,
    radar: {
      centerX: normRadarX(heroNow.x),
      centerY: normRadarY(heroNow),
      zoom: 0.72,
      heading: heading * 57.2957795,
      blips,
    },
    steps: [
      { id: "zones", textKey: "kit.openworld.step.zones", done: r.zonesDiscovered >= ZONES.length, tag: `${r.zonesDiscovered} / ${ZONES.length}` },
      { id: "beacons", textKey: "kit.openworld.step.beacons", done: r.beaconsLit >= BEACONS.length, tag: `${r.beaconsLit} / ${BEACONS.length}` },
      { id: "relics", textKey: "kit.openworld.step.relics", done: r.relics >= RELIC_ENTITIES.length, tag: `${r.relics} / ${RELIC_ENTITIES.length}` },
    ],
    abilities: [
      {
        id: "pulse",
        nameKey: "kit.openworld.ability.pulse",
        glyph: "bolt",
        key: og.input.glyph(world, "kit.pulse")?.text ?? "J",
        cooldown: pulseUi.cooldown,
        time: pulseUi.time,
        count: pulseUi.charges,
        ready: pulseUi.ready,
        disabled: !pulseUi.ready,
      },
      {
        id: "dash",
        nameKey: "kit.openworld.ability.dash",
        glyph: "chevronRight",
        key: og.input.glyph(world, "kit.dash")?.text ?? "Q",
        cooldown: dashUi.cooldown,
        time: dashUi.time,
        count: dashUi.charges,
        ready: dashUi.ready,
        disabled: !dashUi.ready,
      },
    ],
    dashTouch: { left: dashUi.leftSec, total: dashUi.totalSec, charges: dashUi.charges, max: dashUi.maxCharges, disabled: !dashUi.ready },
    pulseTouch: { left: pulseUi.leftSec, total: pulseUi.totalSec, charges: pulseUi.charges, max: pulseUi.maxCharges, disabled: !pulseUi.ready },
    banner: {
      visible: r.bannerTicks > 0,
      titleKey: bannerTitleKey,
      subtitleKey: bannerSubtitleKey,
    },
    prompt: {
      visible: focusValid,
      entity: focus as number,
      verbKey: "kit.openworld.prompt.ignite",
      nameKey: focusNameKey,
    },
    hits: hits.length ? [...prev.hits.slice(-4), ...hits] : prev.hits.slice(-4),
  })));
});

export const kit = {
  resources: [Run],
  systems: [...rigCameraSystems, ...og.systems.interact, ...og.systems.inventory, ...og.systems.combat, ...og.systems.abilities, Explore],
  start(world: World) {
    registerRigInput(world, [
      { name: "kit.interact", label: "Ignite Beacon", bindings: [{ control: "KeyE" }, { control: "pad.y" }], bufferTicks: 6 },
      { name: "kit.dash", label: "Wind Dash", bindings: [{ control: "ShiftLeft" }, { control: "KeyQ" }, { control: "pad.b" }], bufferTicks: 6 },
      { name: "kit.pulse", label: "Resonant Pulse", bindings: [{ control: "KeyJ" }, { control: "Space" }, { control: "mouse.left" }, { control: "pad.x" }], bufferTicks: 6 },
    ]);
    openWorldHud(world);

    // TableRow scene refs on relic pickups auto-load base/kit/tables/relics automatically.
    const hero = world.find("kit-player")!;
    attachRigCamera(world, hero, {
      height: 15,
      distance: 7.4,
      polar: 1.22,
      eyeHeight: rigMeta.isFirstPerson ? 1.45 : 1.25,
      shoulderX: 0.35,
      shoulderY: 0.2,
      offset: { x: 0, y: 15.5, z: 12.5 },
      lookOffset: { x: 0, y: 0.6, z: 0 },
    });

    if (rigMeta.is2d) {
      const nav2d = build2dWorldGrid(world);
      for (const gName of GUARDIAN_ENTITIES) {
        const g = world.find(gName);
        if (g !== null) must(world.set(g, og.NavAgent, { nav: nav2d }));
      }
    }
  },
  commands: {},
  facts(world: World) {
    const r = must(world.resource(Run));
    const hero = world.find("kit-player")!;
    let containerItems = 0;
    for (const slotEntity of og.inventory.slots(world, hero)) {
      const stack = world.get(slotEntity, og.ItemStack);
      if (stack.ok) containerItems += stack.value.count;
    }
    let togglesOn = 0;
    for (const b of BEACONS) {
      const be = world.find(b.entity);
      if (be !== null) {
        const toggle = world.get(be, og.Toggle);
        if (toggle.ok && toggle.value.on) togglesOn++;
      }
    }
    return {
      zonesDiscovered: r.zonesDiscovered,
      beaconsLit: r.beaconsLit,
      togglesOn,
      relics: r.relics,
      containerItems,
      relicPoints: r.relicPoints,
      missingRows: og.table.missing(world).length,
      dashes: r.dashes,
      pulses: r.pulses,
      aiDetections: r.aiDetections,
      aiNavPlans: r.aiNavPlans,
      guardianHits: r.guardianHits,
      guardiansDefeated: r.guardiansDefeated,
      stamina: r.stamina,
      health: Math.round(must(world.get(hero, og.Health)).value),
      ended: r.ended,
    };
  },
};
