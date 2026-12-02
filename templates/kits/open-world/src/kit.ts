import { og, math, defineResource, defineSystem, f32, u32, type Entity, type World } from "@origingame/engine";
import type { RadarBlip } from "@origingame/engine/ui/components/shooter/radar.tsx";
import type { CompassPoi } from "@origingame/engine/ui/components/world/compass.tsx";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
import {
  must,
  clamp,
  position,
  playSfx,
  spawnVfx,
  pushDamageNumber,
  stepDamageNumbers,
  formatWorldPoint,
  loadBestScore,
  pollBestScore,
  saveBestScore,
  type FloatingNumber,
} from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { registerRigInput } from "./rig/input.ts";
import { attachRigCamera, rigCameraSystems, rigMeta, rigMoveDirection, rigUpdatePointerLock } from "./rig/rig.ts";
import { RelicRow } from "./schema/relics.ts";
import { openWorldHud, type OpenWorldBuffBadge, type OpenWorldLootItem, type OpenWorldWaypoint } from "./hud-state.ts";

export { RelicRow } from "./schema/relics.ts";

const MOVE_SPEED = 5.4;
const DASH_MULT = 2.05;
const STAMINA_MAX = 100;
const STAMINA_REGEN_PER_SEC = 22;
const BASE_MAX_HEALTH = 6;
const PULSE_RANGE = 4.5;
const PULSE_DAMAGE = 2;
const PULSE_KNOCKBACK = 1.4;
const WORLD_W = 32;
const WORLD_H = 28;
const WORLD_INNER_HX = 15.2;
const WORLD_INNER_HY = 13.2;
const PLAYER_2D_HW = 0.375;
const PLAYER_2D_HH = 0.425;
const GUARDIAN_RADIUS = 0.55;
const BEST_SCORE_KEY = "kit.openworld.best";
const LOOT_TOAST_TTL = 210;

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

// Solid landmark obstacle boxes shared across 2D collision, 2D nav grid, and 2D/3D Pulse knockback
// (stored in 2D coordinates where y = -3D z, matching backdrop.ts and forms/2d/content/kit/backdrop.ts).
const SOLID_BOXES = [
  { x: -3.4, y: 4.6, hw: 0.45, hh: 0.45 },
  { x: 3.4, y: 4.6, hw: 0.45, hh: 0.45 },
  { x: -3.4, y: 9.2, hw: 0.45, hh: 0.45 },
  { x: 3.4, y: 9.2, hw: 0.45, hh: 0.45 },
  { x: 11.2, y: -0.6, hw: 1.55, hh: 1.3 },
] as const;

const Run = defineResource("OpenWorldRun", {
  discoveredMask: u32(),
  zonesDiscovered: u32(),
  beaconsMask: u32(),
  beaconsLit: u32(),
  relics: u32(),
  relicPoints: u32(),
  relicBuffMask: u32(),
  dashes: u32(),
  dashTicks: u32(),
  pulses: u32(),
  guardianHits: u32(),
  guardiansDefeated: u32(),
  aiDetections: u32(),
  aiNavPlans: u32(),
  stamina: u32(100),
  maxHealth: u32(BASE_MAX_HEALTH),
  speedX10: u32(54),
  staminaRegen: u32(STAMINA_REGEN_PER_SEC),
  pulseRangeX10: u32(45),
  pulseDamage: u32(PULSE_DAMAGE),
  bannerKind: u32(),
  bannerTarget: u32(),
  bannerTicks: u32(),
  ended: u32(),
  hitSeq: u32(),
  lootSeq: u32(),
  hurtSeq: u32(),
  bestScore: u32(),
  bestReq: u32(),
  bestLoaded: u32(),
  faceX: f32(),
  faceZ: f32(-1),
});

function overlapsAnySolid(x: number, y: number, hw: number, hh: number): boolean {
  for (const b of SOLID_BOXES) {
    if (Math.abs(x - b.x) < b.hw + hw && Math.abs(y - b.y) < b.hh + hh) {
      return true;
    }
  }
  return false;
}

/** Deterministic 2D AABB sliding movement against perimeter bounds and landmark obstacles. */
function moveWithObstacles2D(
  fromX: number,
  fromY: number,
  toX: number,
  toY: number,
  hw: number,
  hh: number,
): { readonly x: number; readonly y: number } {
  const maxX = WORLD_INNER_HX - hw;
  const maxY = WORLD_INNER_HY - hh;
  let x = clamp(toX, -maxX, maxX);
  for (const b of SOLID_BOXES) {
    if (Math.abs(x - b.x) < b.hw + hw && Math.abs(fromY - b.y) < b.hh + hh) {
      x = fromX >= b.x ? b.x + b.hw + hw : b.x - b.hw - hw;
    }
  }
  x = clamp(x, -maxX, maxX);

  let y = clamp(toY, -maxY, maxY);
  for (const b of SOLID_BOXES) {
    if (Math.abs(x - b.x) < b.hw + hw && Math.abs(y - b.y) < b.hh + hh) {
      y = fromY >= b.y ? b.y + b.hh + hh : b.y - b.hh - hh;
    }
  }
  y = clamp(y, -maxY, maxY);

  // Fallback push-out in case a corner squeeze leaves any residual penetration.
  for (const b of SOLID_BOXES) {
    const ox = b.hw + hw - Math.abs(x - b.x);
    const oy = b.hh + hh - Math.abs(y - b.y);
    if (ox > 0 && oy > 0) {
      if (ox < oy) x += x >= b.x ? ox : -ox;
      else y += y >= b.y ? oy : -oy;
    }
  }
  return { x: clamp(x, -maxX, maxX), y: clamp(y, -maxY, maxY) };
}

/** Step-marched knockback in 2D map coordinates (y = -3D z) that stops cleanly before walls/obstacles. */
function knockbackInMapSpace(
  startX: number,
  startY: number,
  dirX: number,
  dirY: number,
  distance: number,
  radius: number,
): { readonly x: number; readonly y: number } {
  const maxX = WORLD_INNER_HX - radius;
  const maxY = WORLD_INNER_HY - radius;
  const steps = 10;
  let bestX = clamp(startX, -maxX, maxX);
  let bestY = clamp(startY, -maxY, maxY);
  for (let i = 1; i <= steps; i++) {
    const frac = i / steps;
    const cx = clamp(startX + dirX * distance * frac, -maxX, maxX);
    const cy = clamp(startY + dirY * distance * frac, -maxY, maxY);
    if (overlapsAnySolid(cx, cy, radius, radius)) break;
    bestX = cx;
    bestY = cy;
  }
  return { x: bestX, y: bestY };
}

function build2dWorldGrid(world: World) {
  const width = 64;
  const height = 56;
  const cellSize = 0.5;
  const originX = -16;
  const originY = -14;
  const navPad = 0.2;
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
      for (const box of SOLID_BOXES) {
        if (Math.abs(cx - box.x) <= box.hw + navPad && Math.abs(cy - box.y) <= box.hh + navPad) {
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

function addStatModifier(world: World, hero: Entity, statEntity: Entity | null, amount: number): void {
  if (statEntity === null || amount === 0) return;
  const mod = must(world.spawn({ parent: hero, bare: true }));
  must(world.insert(mod, og.Modifier, { stat: statEntity, op: "add", amount }));
}

function activeBuffBadges(buffMask: number): OpenWorldBuffBadge[] {
  const out: OpenWorldBuffBadge[] = [];
  if ((buffMask & (1 << 0)) !== 0) {
    out.push({ id: "amber", labelKey: "kit.openworld.buff.amber", tone: "gold" });
  }
  if ((buffMask & (1 << 1)) !== 0) {
    out.push({ id: "moss", labelKey: "kit.openworld.buff.moss", tone: "success" });
  }
  if ((buffMask & (1 << 2)) !== 0) {
    out.push({ id: "starlight", labelKey: "kit.openworld.buff.starlight", tone: "epic" });
  }
  return out;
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
    og.PickedUp, og.Damaged, og.Died, og.AbilityUsed, og.Perception, og.NavAgent, og.PointLight,
  ],
  writes: [
    Run, ShellAction, og.Transform, og.CharacterController, og.Interactable, og.Toggle,
    og.Container, og.ItemStack, og.Parent, og.Health, og.Hurt, og.Damaged, og.Died,
    og.Ability, og.AbilityUsed, og.Stat, og.Modifier, og.AiAgent, og.PointerLock, og.Vfx, og.PointLight,
  ],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  rigUpdatePointerLock(world);

  // Load persisted exploration best score lazily on playing ticks (never baked into reset snapshot).
  if (r.bestLoaded === 0) {
    if (r.bestReq === 0) {
      r.bestReq = loadBestScore(world, BEST_SCORE_KEY);
      if (r.bestReq === 0) r.bestLoaded = 1;
    } else {
      const polled = pollBestScore(world, r.bestReq, r.bestScore);
      if (polled.done) {
        r.bestScore = polled.best;
        r.bestReq = 0;
        r.bestLoaded = 1;
      }
    }
  }

  const statStamina = world.find("kit-player/stat-stamina");
  const statSpeed = world.find("kit-player/stat-speed");
  const statStaminaRegen = world.find("kit-player/stat-stamina-regen");
  const statMaxHealth = world.find("kit-player/stat-max-health");
  const statPulseRange = world.find("kit-player/stat-pulse-range");
  const statPulseDamage = world.find("kit-player/stat-pulse-damage");
  const dashAbility = world.find("kit-player/ability-dash");
  const pulseAbility = world.find("kit-player/ability-pulse");

  const newHits: Array<{ id: string; at: { x: number; y: number; z: number }; amount: number; kind?: string }> = [];
  const newLoot: OpenWorldLootItem[] = [];
  let hurtFlash = "";

  // Read live engine-computed og.Stat values (base + relic og.Modifier buffs).
  const moveSpeed = statValue(world, statSpeed, MOVE_SPEED);
  const staminaRegen = statValue(world, statStaminaRegen, STAMINA_REGEN_PER_SEC);
  const maxHpVal = Math.max(1, Math.round(statValue(world, statMaxHealth, BASE_MAX_HEALTH)));
  const pulseRange = statValue(world, statPulseRange, PULSE_RANGE);
  const pulseDamage = Math.max(1, Math.round(statValue(world, statPulseDamage, PULSE_DAMAGE)));

  r.speedX10 = Math.round(moveSpeed * 10);
  r.staminaRegen = Math.round(staminaRegen);
  r.maxHealth = maxHpVal;
  r.pulseRangeX10 = Math.round(pulseRange * 10);
  r.pulseDamage = pulseDamage;

  // Sync relic max-health og.Modifier into og.Health (healing immediately by the gained max HP).
  const hpBeforeSync = must(world.get(hero, og.Health));
  if (hpBeforeSync.max !== maxHpVal && !hpBeforeSync.dead) {
    const delta = maxHpVal - hpBeforeSync.max;
    const nextHp = clamp(delta > 0 ? hpBeforeSync.value + delta : hpBeforeSync.value, 1, maxHpVal);
    must(world.set(hero, og.Health, { max: maxHpVal, value: nextHp }));
    if (delta > 0) {
      r.hitSeq++;
      const p = position(world, hero);
      newHits.push({
        id: `heal-${r.hitSeq}`,
        at: { x: p.x, y: p.y + (rigMeta.is2d ? 0.65 : 1.25), z: p.z },
        amount: delta,
        kind: "heal",
      });
    }
  }

  if (statStamina !== null && time.scaledDt > 0) {
    const stam = world.get(statStamina, og.Stat);
    if (stam.ok && stam.value.base < STAMINA_MAX) {
      must(world.set(statStamina, og.Stat, { base: Math.min(STAMINA_MAX, stam.value.base + staminaRegen * time.scaledDt) }));
    }
  }

  // Handle Wind Dash and Resonant Pulse abilities (owner resolved from og.Parent -> hero).
  const at = position(world, hero);
  for (const used of world.events(og.AbilityUsed)) {
    if (used.owner !== hero) continue;
    if (used.ability === dashAbility) {
      r.dashTicks = 18;
      r.dashes++;
      playSfx(world, "dash");
      og.camera.punch(world, -0.06);
      spawnVfx(world, "pickup-burst", { x: at.x, y: at.y + (rigMeta.is2d ? 0 : 0.45), z: at.z }, {
        scale: 0.55,
        tint: { r: 0.62, g: 0.92, b: 1.0 },
      });
      og.assert.reachable("dash used");
    } else if (used.ability === pulseAbility) {
      r.pulses++;
      playSfx(world, "ui", { pitch: 0.72, gain: 1.15 });
      og.camera.shake(world, 0.22);
      spawnVfx(world, "burst-ring", { x: at.x, y: at.y + (rigMeta.is2d ? 0 : 0.35), z: at.z }, {
        scale: pulseRange / 2.2,
        tint: { r: 0.36, g: 0.86, b: 1.0 },
      });
      og.assert.reachable("pulse cast");
      for (const gName of GUARDIAN_ENTITIES) {
        const g = world.find(gName);
        if (g === null) continue;
        const gp = position(world, g);
        const dx = gp.x - at.x;
        const dy = rigMeta.is2d ? gp.y - at.y : gp.z - at.z;
        const dist = math.sqrt(dx * dx + dy * dy);
        if (dist <= pulseRange) {
          og.combat.damage(world, { target: g, amount: pulseDamage, source: hero });
          const nx = dist > 0.05 ? dx / dist : 0;
          const ny = dist > 0.05 ? dy / dist : (rigMeta.is2d ? 1 : -1);
          // Convert to 2D map coordinates (y2d = -z3d) and step-march knockback against solid walls/obstacles.
          const mapStartY = rigMeta.is2d ? gp.y : -gp.z;
          const mapDirY = rigMeta.is2d ? ny : -ny;
          const knocked = knockbackInMapSpace(gp.x, mapStartY, nx, mapDirY, PULSE_KNOCKBACK, GUARDIAN_RADIUS);
          if (rigMeta.is2d) {
            must(world.set(g, og.Transform, { position: { x: knocked.x, y: knocked.y, z: 0 } }));
          } else {
            must(world.set(g, og.Transform, { position: { x: knocked.x, y: gp.y, z: -knocked.y } }));
          }
        }
      }
    }
  }

  // Movement via active spatial rig with relic speed buff and dash multiplier.
  const move = rigMoveDirection(world, hero);
  const speed = r.dashTicks > 0 ? moveSpeed * DASH_MULT : moveSpeed;
  if (r.dashTicks > 0) r.dashTicks--;

  if (rigMeta.is2d) {
    const resolved = moveWithObstacles2D(
      at.x,
      at.y,
      at.x + move.x * speed * time.scaledDt,
      at.y + move.y * speed * time.scaledDt,
      PLAYER_2D_HW,
      PLAYER_2D_HH,
    );
    must(world.set(hero, og.Transform, { position: { x: resolved.x, y: resolved.y, z: 0 } }));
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
      playSfx(world, "ui", { pitch: 1.15 });
      og.assert.reachable("zone discovered");
    }
  }

  // Beacon activation via og.Interactor + og.Toggle with smooth flame scale, light glow, and VFX.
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
        const bp = position(world, beaconEntity);
        const flame = world.find(`${b.entity}/flame`);
        if (flame !== null) {
          og.tween.to(world, {
            entity: flame,
            component: og.Transform,
            field: "scale",
            to: rigMeta.is2d ? [1.2, 1.2, 1] : [1.15, 1.25, 1.15],
            duration: 0.45,
            ease: "back.out",
          });
        }
        if (rigMeta.is2d) {
          const glow = world.find(`${b.entity}/glow`);
          if (glow !== null) {
            og.tween.to(world, {
              entity: glow,
              component: og.Transform,
              field: "scale",
              to: [1.15, 1.15, 1],
              duration: 0.5,
              ease: "power2.out",
            });
          }
        } else {
          const light = world.find(`${b.entity}/light`);
          if (light !== null && world.get(light, og.PointLight).ok) {
            og.tween.to(world, {
              entity: light,
              component: og.PointLight,
              field: "intensity",
              to: 14,
              duration: 0.5,
              ease: "power2.out",
            });
          }
        }
        spawnVfx(world, "burst-ring", { x: bp.x, y: bp.y + (rigMeta.is2d ? 0 : 0.4), z: bp.z }, {
          scale: 1.9,
          tint: { r: 1.0, g: 0.84, b: 0.28 },
        });
        spawnVfx(world, "pickup-burst", { x: bp.x, y: bp.y + (rigMeta.is2d ? 0 : 2.3), z: bp.z }, {
          scale: 1.35,
          tint: { r: 1.0, g: 0.92, b: 0.42 },
        });
        og.camera.shake(world, 0.16);
        const hp = must(world.get(hero, og.Health));
        if (hp.value < hp.max) {
          og.combat.heal(world, { target: hero, amount: 1 });
          r.hitSeq++;
          const hpAt = position(world, hero);
          newHits.push({
            id: `heal-${r.hitSeq}`,
            at: { x: hpAt.x, y: hpAt.y + (rigMeta.is2d ? 0.65 : 1.0), z: hpAt.z },
            amount: 1,
            kind: "heal",
          });
        }
        playSfx(world, "beacon", { combo: r.beaconsLit });
        og.assert.reachable("beacon lit");
      }
    }
  }

  // Relic gathering via og.Pickup + TableRow + passive og.Modifier stat buffs.
  for (const picked of world.events(og.PickedUp)) {
    if (picked.collector !== hero) continue;
    const rowInfo = og.table.get(world, picked.item, RelicRow);
    const pts = rowInfo.ok ? rowInfo.value.points : 150;
    r.relics += picked.count;
    r.relicPoints += pts * picked.count;

    let tint = { r: 1.0, g: 0.82, b: 0.28 };
    if (rowInfo.ok) {
      const row = rowInfo.value;
      if (row.speedBonus > 0) {
        addStatModifier(world, hero, statSpeed, row.speedBonus * picked.count);
        r.relicBuffMask |= 1 << 0;
        tint = { r: 1.0, g: 0.78, b: 0.22 };
      }
      if (row.staminaRegenBonus > 0) {
        addStatModifier(world, hero, statStaminaRegen, row.staminaRegenBonus * picked.count);
        r.relicBuffMask |= 1 << 0;
      }
      if (row.maxHealthBonus > 0) {
        addStatModifier(world, hero, statMaxHealth, row.maxHealthBonus * picked.count);
        r.relicBuffMask |= 1 << 1;
        tint = { r: 0.32, g: 0.92, b: 0.48 };
      }
      if (row.pulseRangeBonus > 0) {
        addStatModifier(world, hero, statPulseRange, row.pulseRangeBonus * picked.count);
        r.relicBuffMask |= 1 << 2;
        tint = { r: 0.62, g: 0.48, b: 1.0 };
      }
      if (row.pulseDamageBonus > 0) {
        addStatModifier(world, hero, statPulseDamage, row.pulseDamageBonus * picked.count);
        r.relicBuffMask |= 1 << 2;
      }
      r.lootSeq++;
      newLoot.push({
        id: `loot-${r.lootSeq}`,
        nameKey: row.nameKey || "kit.openworld.relic.amber",
        buffKey: row.buffKey || "kit.openworld.buff.amber",
        glyph: row.icon || "gem",
        rarity: row.rarity || "rare",
        ttl: LOOT_TOAST_TTL,
      });
    }
    const hpAt = position(world, hero);
    spawnVfx(world, "pickup-burst", { x: hpAt.x, y: hpAt.y + (rigMeta.is2d ? 0 : 0.7), z: hpAt.z }, {
      scale: 1.15,
      tint,
    });
    playSfx(world, "pickup", { combo: r.relics });
    og.assert.reachable("relic gathered");
  }

  // Combat feedback, hit-spark VFX, and guardian death.
  for (const dmg of world.events(og.Damaged)) {
    r.hitSeq++;
    const p = position(world, dmg.target);
    if (dmg.target === hero) {
      r.hurtSeq++;
      hurtFlash = `hurt-${r.hurtSeq}`;
      og.camera.shake(world, 0.3);
      playSfx(world, "hurt");
    } else {
      r.guardianHits++;
      og.time.hitStop(world, 3);
      og.camera.shake(world, 0.2);
      playSfx(world, "hit", { combo: r.guardianHits });
      spawnVfx(world, "hit-spark", { x: p.x, y: p.y + (rigMeta.is2d ? 0 : 0.9), z: p.z }, {
        scale: 1.05,
        tint: { r: 1.0, g: 0.56, b: 0.24 },
      });
    }
    newHits.push({
      id: `dmg-${r.hitSeq}`,
      at: { x: p.x, y: p.y + (rigMeta.is2d ? 0.6 : 1.2), z: p.z },
      amount: Math.round(dmg.amount),
      kind: dmg.amount >= 2 ? "crit" : "",
    });
  }
  for (const death of world.events(og.Died)) {
    if (death.entity === hero) continue;
    const dp = position(world, death.entity);
    r.guardiansDefeated++;
    spawnVfx(world, "burst-ring", { x: dp.x, y: dp.y + (rigMeta.is2d ? 0 : 0.6), z: dp.z }, {
      scale: 1.1,
      tint: { r: 1.0, g: 0.36, b: 0.22 },
    });
    must(world.despawn(death.entity));
    playSfx(world, "kill");
    og.assert.reachable("guardian defeated");
  }

  // Observe patrolling World Guardians (AiAgent + Perception + NavAgent), contact damage, and overhead bars.
  const heroNow = position(world, hero);
  let totalNavPlans = 0;
  const blips: RadarBlip[] = [];
  const guardianBars: OverheadBar[] = [];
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
    const ghp = world.get(g, og.Health);
    if (ghp.ok) {
      guardianBars.push({
        id: gName,
        entity: g as number,
        at: formatWorldPoint(gp),
        value: Math.max(0, Math.round(ghp.value.value)),
        max: Math.max(1, Math.round(ghp.value.max || 4)),
        side: "enemy",
      });
    }
    blips.push({ id: gName, kind: "foe", x: normRadarX(gp.x), y: normRadarY(gp), label: `G${i + 1}`, pinned: true });
  }
  if (totalNavPlans > r.aiNavPlans) {
    r.aiNavPlans = totalNavPlans;
    og.assert.reachable("guardian patrolled");
  }

  // Resolve interactor focus before building waypoints so the focused shrine hides its waypoint cleanly.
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

  // Collect compass POIs (unlit beacons), radar blips (beacons + relics), and nearest-beacon Waypoint.
  const pois: CompassPoi[] = [];
  let nearestWaypoint: OpenWorldWaypoint | null = null;
  let nearestWaypointDist = Infinity;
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
      const roundedDist = Math.round(dist);
      pois.push({
        id: b.entity,
        bearing,
        distance: roundedDist,
        kind: "objective",
        icon: "star",
        label: b.label,
      });
      if (be !== focus && dist >= 3.0 && dist < nearestWaypointDist) {
        nearestWaypointDist = dist;
        nearestWaypoint = {
          id: b.entity,
          entity: be as number,
          nameKey: b.nameKey,
          distance: `${roundedDist}`,
          range: dist <= 6 ? "near" : dist >= 16 ? "far" : "mid",
        };
      }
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
  const waypoints: OpenWorldWaypoint[] = nearestWaypoint ? [nearestWaypoint] : [];
  for (const rName of RELIC_ENTITIES) {
    const re = world.find(rName);
    if (re === null) continue;
    const rp = position(world, re);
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
  const healthMax = Math.max(1, Math.round(hpComp.max || BASE_MAX_HEALTH));
  const staminaNow = Math.max(0, Math.min(STAMINA_MAX, Math.round(statValue(world, statStamina, STAMINA_MAX))));
  r.stamina = staminaNow;

  // Outcome routing: Victory when all 3 beacons are lit; Game Over on zero health.
  if (health <= 0 && !r.ended) {
    r.ended = 2;
    const score = r.beaconsLit * 300 + r.relicPoints + r.zonesDiscovered * 50;
    const saved = saveBestScore(world, score, r.bestScore, BEST_SCORE_KEY);
    r.bestScore = saved.best;
    playSfx(world, "lose");
    finishKitRun(world, {
      won: false,
      title: "kit.openworld.defeat",
      grade: "",
      score,
      best: saved.best,
      stats: [
        { id: "score", name: "kit.openworld.stat.score", value: score, best: saved.isNewBest },
        { id: "beacons", name: "kit.openworld.stat.beacons", value: r.beaconsLit, best: false },
        { id: "zones", name: "kit.openworld.stat.zones", value: r.zonesDiscovered, best: false },
        { id: "relics", name: "kit.openworld.stat.relics", value: r.relics, best: false },
      ],
    });
  } else if (r.beaconsLit >= BEACONS.length && !r.ended) {
    r.ended = 1;
    og.assert.reachable("open world victory");
    const score = r.beaconsLit * 300 + r.relicPoints + r.zonesDiscovered * 100 + r.guardiansDefeated * 150;
    const saved = saveBestScore(world, score, r.bestScore, BEST_SCORE_KEY);
    r.bestScore = saved.best;
    playSfx(world, "win");
    const grade = r.relics >= RELIC_ENTITIES.length && r.zonesDiscovered >= ZONES.length ? "S" : "A";
    finishKitRun(world, {
      won: true,
      title: "kit.openworld.victory",
      grade,
      score,
      best: saved.best,
      stats: [
        { id: "score", name: "kit.openworld.stat.score", value: score, best: saved.isNewBest },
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

  const heading = headingRadians(world, hero, r);
  const bannerTitleKey = r.bannerKind === 2
    ? (BEACONS[r.bannerTarget]?.nameKey ?? "kit.openworld.beacon.grove")
    : (ZONES[r.bannerTarget]?.nameKey ?? "kit.openworld.zone.outpost");
  const bannerSubtitleKey = r.bannerKind === 2
    ? "kit.openworld.banner.beaconLit"
    : "kit.openworld.banner.discovered";

  must(openWorldHud(world).update((prev) => {
    let nextHits: FloatingNumber[] = stepDamageNumbers(prev.hits);
    for (const h of newHits) {
      nextHits = pushDamageNumber(nextHits, h, { max: 10, tick: time.tick });
    }
    const steppedLoot: OpenWorldLootItem[] = [];
    for (const item of prev.lootFeed) {
      if (item.ttl > 1) steppedLoot.push({ ...item, ttl: item.ttl - 1 });
    }
    const nextLoot = newLoot.length > 0 ? [...newLoot, ...steppedLoot].slice(0, 3) : steppedLoot;

    return {
      vitals: {
        health,
        healthMax,
        stamina: staminaNow,
        staminaMax: STAMINA_MAX,
        buffs: activeBuffBadges(r.relicBuffMask),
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
      waypoints,
      guardianBars,
      lootFeed: nextLoot,
      hitFlash: hurtFlash || prev.hitFlash,
      hits: nextHits,
    };
  }));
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
    const hp = must(world.get(hero, og.Health));
    const p = position(world, hero);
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
    let guardianInsideSolid = 0;
    for (const gName of GUARDIAN_ENTITIES) {
      const g = world.find(gName);
      if (g === null) continue;
      const gp = position(world, g);
      const gy = rigMeta.is2d ? gp.y : -gp.z;
      if (
        Math.abs(gp.x) > WORLD_INNER_HX - GUARDIAN_RADIUS + 0.05 ||
        Math.abs(gy) > WORLD_INNER_HY - GUARDIAN_RADIUS + 0.05 ||
        overlapsAnySolid(gp.x, gy, GUARDIAN_RADIUS - 0.05, GUARDIAN_RADIUS - 0.05)
      ) {
        guardianInsideSolid++;
      }
    }
    const heroMapY = rigMeta.is2d ? p.y : -p.z;
    const playerInsideSolid = overlapsAnySolid(p.x, heroMapY, PLAYER_2D_HW - 0.05, PLAYER_2D_HH - 0.05) ? 1 : 0;
    const playerInBounds = Math.abs(p.x) <= WORLD_INNER_HX && Math.abs(heroMapY) <= WORLD_INNER_HY ? 1 : 0;

    return {
      zonesDiscovered: r.zonesDiscovered,
      beaconsLit: r.beaconsLit,
      togglesOn,
      relics: r.relics,
      containerItems,
      relicPoints: r.relicPoints,
      relicBuffMask: r.relicBuffMask,
      speedX10: r.speedX10,
      staminaRegen: r.staminaRegen,
      maxHealth: Math.round(hp.max),
      pulseRangeX10: r.pulseRangeX10,
      pulseDamage: r.pulseDamage,
      missingRows: og.table.missing(world).length,
      dashes: r.dashes,
      pulses: r.pulses,
      aiDetections: r.aiDetections,
      aiNavPlans: r.aiNavPlans,
      guardianHits: r.guardianHits,
      guardiansDefeated: r.guardiansDefeated,
      guardianInsideSolid,
      playerInsideSolid,
      playerInBounds,
      bannerVisible: r.bannerTicks > 0 ? 1 : 0,
      bestScore: r.bestScore,
      stamina: r.stamina,
      health: Math.round(hp.value),
      ended: r.ended,
    };
  },
};
