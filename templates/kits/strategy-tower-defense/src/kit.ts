import {
  og,
  math,
  defineComponent,
  defineEvent,
  defineResource,
  defineSystem,
  Entity as EntityField,
  f32,
  str,
  TableRow,
  u32,
  type Entity,
  type World,
} from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";
import { clamp, must, position, sound } from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { kitForm, kitView } from "./kit-config.ts";
import { BUILD_PADS, padPos } from "./map-layout.ts";
import { TowerRow } from "./schema/towers.ts";
import { WaveRow } from "./schema/waves.ts";
import { tdHud, type TdCommandSlot } from "./hud-state.ts";

export { TowerRow } from "./schema/towers.ts";
export { WaveRow } from "./schema/waves.ts";

const IS_2D = kitForm === "2d";
const TOTAL_WAVES = 3;
const STARTING_GOLD = 130;
const EARLY_CALL_BONUS = 20;
const WAVE_COUNTDOWN_TICKS = 480; // 8 seconds between waves if not called early
const WAVE_IDS = ["wave-1", "wave-2", "wave-3"] as const;
const TOWER_BASE_IDS = ["arrow-1", "cannon-1", "frost-1"] as const;

const TdUiEvent = defineEvent("TdUiEvent", {
  action: str(32),
  value: str(32),
});

export function sendTdUi(world: World, action: string, value = "") {
  must(og.input.intent(world, TdUiEvent, { action, value }));
}

const TowerUnit = defineComponent("TdTowerUnit", {
  row: TableRow(),
  padIndex: u32(),
  cooldownTicks: u32(),
});

const CreepUnit = defineComponent("TdCreepUnit", {
  bounty: u32(18),
  baseDamage: f32(2),
  baseSpeed: f32(2.8),
  speedStat: EntityField(),
  boss: u32(),
  chilled: u32(),
});

const Run = defineResource("TdRun", {
  gold: u32(STARTING_GOLD),
  wave: u32(1),
  phase: u32(0), // 0 countdown, 1 active, 2 done
  countdownTicks: u32(WAVE_COUNTDOWN_TICKS),
  toSpawn: u32(0),
  spawnTimer: u32(0),
  creepSeq: u32(0),
  aliveCreeps: u32(0),
  selectedPad: u32(0),
  towersBuilt: u32(0),
  towersActive: u32(0),
  upgrades: u32(0),
  sells: u32(0),
  shotsFired: u32(0),
  kills: u32(0),
  splashHits: u32(0),
  chillApps: u32(0),
  breaches: u32(0),
  score: u32(0),
  ended: u32(0),
  hitSeq: u32(0),
  // Camera verification telemetry (read directly from PanCamera & Camera)
  camMoved: u32(0),
  camZoomed: u32(0),
  initCamZoom: f32(1),
  initCamDist: f32(23),
  creepPathed: u32(0),
  maxCreepDist: f32(0),
  earlyCalls: u32(0),
});

function getWaveSpec(world: World, waveNum: number) {
  const id = WAVE_IDS[clamp(waveNum - 1, 0, WAVE_IDS.length - 1)]!;
  const row = must(og.table.row(world, "base/kit/tables/waves", id));
  return must(og.table.get(world, row, WaveRow));
}

function getTowerRowById(world: World, id: string) {
  const row = must(og.table.row(world, "base/kit/tables/towers", id));
  return { row, spec: must(og.table.get(world, row, TowerRow)) };
}

function towerModelPath(kind: string): string {
  if (kind === "cannon") return "base/kit/tower-cannon-model";
  if (kind === "frost") return "base/kit/tower-frost-model";
  return "base/kit/tower-arrow-model";
}

function shotModelPath(kind: string): string {
  if (kind === "cannon") return "base/kit/shot-cannon-model";
  if (kind === "frost") return "base/kit/shot-frost-model";
  return "base/kit/shot-arrow-model";
}

function spawnTowerEntity(world: World, padIndex: number, rowHandle: number, kind: string, tier: number): Entity {
  const pad = BUILD_PADS[padIndex]!;
  const pos = padPos(pad, IS_2D, 0.16);
  const name = `tower-${padIndex}`;
  const scaleFactor = tier >= 2 ? 1.16 : 1.0;

  let entity: Entity;
  if (IS_2D) {
    entity = must(world.spawn({
      name,
      position: { x: pos.x, y: pos.y, z: 0.15 },
      scale: { x: scaleFactor, y: scaleFactor, z: 1 },
    }));
    const bodyColor =
      kind === "cannon"
        ? { r: 0.42, g: 0.44, b: 0.49 }
        : kind === "frost"
          ? { r: 0.84, g: 0.91, b: 0.96 }
          : { r: 0.78, g: 0.80, b: 0.84 };
    const accentColor =
      kind === "cannon"
        ? { r: 0.94, g: 0.48, b: 0.16 }
        : kind === "frost"
          ? { r: 0.24, g: 0.88, b: 1.0 }
          : { r: 0.16, g: 0.48, b: 0.88 };

    const base = must(world.spawn({ parent: entity, position: { x: 0, y: 0, z: 0 } }));
    must(world.insert(base, og.Sprite, { width: 1.15, height: 1.15, color: bodyColor, layer: 1 }));
    const cap = must(world.spawn({ parent: entity, position: { x: 0, y: 0, z: 0.02 } }));
    must(world.insert(cap, og.Sprite, { width: 0.72, height: 0.72, color: accentColor, layer: 2 }));
    const core = must(world.spawn({ parent: entity, position: { x: 0, y: 0, z: 0.04 } }));
    must(world.insert(core, og.Sprite, {
      width: tier >= 2 ? 0.42 : 0.28,
      height: tier >= 2 ? 0.42 : 0.28,
      color: tier >= 2 ? { r: 1.0, g: 0.84, b: 0.22 } : { r: 0.96, g: 0.96, b: 0.98 },
      layer: 3,
    }));
  } else {
    entity = must(world.instantiate(must(og.load.gltf(world, towerModelPath(kind))), {
      name,
      position: pos,
      scale: { x: scaleFactor, y: tier >= 2 ? 1.25 : 1.0, z: scaleFactor },
    }));
  }

  must(world.insert(entity, TowerUnit, {
    row: rowHandle as never,
    padIndex,
    cooldownTicks: 6,
  }));
  return entity;
}

function spawnCreep(world: World, creepId: number, waveSpec: ReturnType<typeof getWaveSpec>, isFinalBoss: boolean): Entity {
  const path = must(og.path.find(world, "creep-lane"));
  const startSample = must(og.path.sample(world, path, 0));
  const hp = isFinalBoss ? Math.round(waveSpec.hp * 1.45) : waveSpec.hp;
  const speed = isFinalBoss ? waveSpec.speed * 0.88 : waveSpec.speed;
  const bounty = isFinalBoss ? waveSpec.bounty + 20 : waveSpec.bounty;
  const name = `creep-${creepId}`;

  let creep: Entity;
  if (IS_2D) {
    creep = must(world.spawn({
      name,
      position: { x: startSample.position.x, y: startSample.position.y, z: 0.22 },
    }));
    const sz = isFinalBoss ? 1.05 : 0.78;
    const body = must(world.spawn({ parent: creep, position: { x: 0, y: 0, z: 0 } }));
    must(world.insert(body, og.Sprite, {
      width: sz,
      height: sz,
      color: isFinalBoss ? { r: 0.22, g: 0.22, b: 0.29 } : { r: 0.88, g: 0.20, b: 0.22 },
      layer: 4,
    }));
    const crest = must(world.spawn({ parent: creep, position: { x: 0, y: 0, z: 0.02 } }));
    must(world.insert(crest, og.Sprite, {
      width: sz * 0.45,
      height: sz * 0.45,
      color: { r: 0.98, g: 0.80, b: 0.24 },
      layer: 5,
    }));
  } else {
    const modelId = waveSpec.boss || isFinalBoss ? "base/kit/boss-model" : "base/kit/creep-model";
    creep = must(world.instantiate(must(og.load.gltf(world, modelId)), {
      name,
      position: startSample.position,
      scale: isFinalBoss ? { x: 1.2, y: 1.2, z: 1.2 } : { x: 1, y: 1, z: 1 },
    }));
  }

  must(world.insert(creep, og.PathFollower, {
    path,
    speed,
    distance: 0,
    loop: false,
    align: !IS_2D,
    playing: true,
  }));
  must(world.insert(creep, og.Health, { value: hp, max: hp }));
  must(world.insert(creep, og.HurtVolume, {
    shape: "sphere",
    radius: isFinalBoss ? 0.82 : 0.68,
    offset: IS_2D ? { x: 0, y: 0, z: 0 } : { x: 0, y: 0.68, z: 0 },
    team: 2,
  }));

  // Child og.Stat lets Frost og.Status + og.Modifier slow PathFollower.speed deterministically.
  const speedStat = must(world.spawn({ parent: creep, bare: true }));
  must(world.insert(speedStat, og.Stat, { base: speed, value: speed }));

  must(world.insert(creep, CreepUnit, {
    bounty,
    baseDamage: waveSpec.baseDamage,
    baseSpeed: speed,
    speedStat,
    boss: isFinalBoss ? 1 : 0,
    chilled: 0,
  }));

  return creep;
}

function fireTowerProjectile(
  world: World,
  tower: Entity,
  spec: ReturnType<typeof getTowerRowById>["spec"],
  targetCreep: Entity,
) {
  const tPos = position(world, tower);
  const cPos = position(world, targetCreep);
  const pf = must(world.get(targetCreep, og.PathFollower));
  const path = must(og.path.find(world, "creep-lane"));
  const pathLen = Math.max(1, must(og.path.length(world, path)));

  const origin = IS_2D
    ? { x: tPos.x, y: tPos.y, z: 0.25 }
    : { x: tPos.x, y: 1.45, z: tPos.z };

  // Predict creep position along its PathFollower lane for crisp projectile interception.
  const dx0 = cPos.x - origin.x;
  const dy0 = (IS_2D ? cPos.y : 0.68) - origin.y;
  const dz0 = (IS_2D ? 0 : cPos.z) - origin.z;
  const rawDist = math.sqrt(dx0 * dx0 + dy0 * dy0 + dz0 * dz0) || 1;
  const flightTime = rawDist / Math.max(1, spec.projectileSpeed);
  const leadT = clamp((pf.distance + pf.speed * flightTime) / pathLen, 0, 1);
  const leadSample = must(og.path.sample(world, path, leadT));
  const aimPos = IS_2D
    ? { x: leadSample.position.x, y: leadSample.position.y, z: 0.25 }
    : { x: leadSample.position.x, y: 0.68, z: leadSample.position.z };

  const dx = aimPos.x - origin.x;
  const dy = aimPos.y - origin.y;
  const dz = aimPos.z - origin.z;
  const len = math.sqrt(dx * dx + dy * dy + dz * dz) || 1;
  const dir = { x: dx / len, y: dy / len, z: dz / len };

  // Face tower toward target in 3D/2.5D.
  if (!IS_2D) {
    const yaw = math.atan2(-dir.x, -dir.z);
    must(world.set(tower, og.Transform, {
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, yaw),
    }));
  }

  let shot: Entity;
  if (IS_2D) {
    shot = must(world.spawn({ position: origin }));
    const color =
      spec.kind === "cannon"
        ? { r: 1.0, g: 0.45, b: 0.14 }
        : spec.kind === "frost"
          ? { r: 0.35, g: 0.94, b: 1.0 }
          : { r: 1.0, g: 0.86, b: 0.25 };
    const size = spec.kind === "cannon" ? 0.42 : 0.30;
    must(world.insert(shot, og.Sprite, { width: size, height: size, color, layer: 7 }));
  } else {
    const yaw = math.atan2(-dir.x, -dir.z);
    shot = must(world.instantiate(must(og.load.gltf(world, shotModelPath(spec.kind))), {
      position: origin,
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, yaw),
    }));
  }

  must(world.insert(shot, og.HitVolume, {
    shape: "sphere",
    radius: spec.kind === "cannon" ? 0.46 : 0.38,
    team: 1,
    active: true,
  }));
  must(world.insert(shot, og.Projectile, {
    damage: spec.damage,
    shooter: tower,
    pierce: 1,
    velocity: {
      x: dir.x * spec.projectileSpeed,
      y: dir.y * spec.projectileSpeed,
      z: dir.z * spec.projectileSpeed,
    },
    lifetimeTicks: 65,
    stopOnCollider: false,
  }));
}

interface TdRunState {
  gold: number;
  wave: number;
  phase: number;
  countdownTicks: number;
  toSpawn: number;
  spawnTimer: number;
  selectedPad: number;
  towersBuilt: number;
  towersActive: number;
  upgrades: number;
  sells: number;
  earlyCalls: number;
}

function tryBuildTower(world: World, r: TdRunState, towerIndex: number): boolean {
  const padIndex = r.selectedPad % BUILD_PADS.length;
  if (world.find(`tower-${padIndex}`) !== null) return false;
  const baseId = TOWER_BASE_IDS[towerIndex]!;
  const { row, spec } = getTowerRowById(world, baseId);
  if (r.gold < spec.cost) return false;

  r.gold -= spec.cost;
  r.towersBuilt++;
  r.towersActive++;
  spawnTowerEntity(world, padIndex, row as unknown as number, spec.kind, spec.tier);
  sound(world);
  og.assert.reachable("tower built");
  return true;
}

function tryUpgradeTower(world: World, r: TdRunState): boolean {
  const padIndex = r.selectedPad % BUILD_PADS.length;
  const existing = world.find(`tower-${padIndex}`);
  if (existing === null || !world.has(existing, TowerUnit)) return false;
  const unitRes = world.get(existing, TowerUnit);
  if (!unitRes.ok) return false;
  const unit = unitRes.value;
  const currentSpec = must(og.table.get(world, unit.row, TowerRow));
  const nextHandle = currentSpec.upgradeRow as unknown as number;
  if (!nextHandle) return false;
  const nextSpec = must(og.table.get(world, currentSpec.upgradeRow, TowerRow));
  if (r.gold < nextSpec.cost) return false;

  r.gold -= nextSpec.cost;
  r.upgrades++;
  must(world.set(existing, TowerUnit, { row: currentSpec.upgradeRow }));
  must(world.set(existing, og.Transform, {
    scale: IS_2D ? { x: 1.18, y: 1.18, z: 1 } : { x: 1.16, y: 1.26, z: 1.16 },
  }));
  if (IS_2D) {
    const crown = must(world.spawn({ parent: existing, position: { x: 0, y: 0, z: 0.06 } }));
    must(world.insert(crown, og.Sprite, { width: 0.44, height: 0.44, color: { r: 1.0, g: 0.84, b: 0.22 }, layer: 4 }));
  }
  sound(world);
  og.assert.reachable("tower upgraded");
  return true;
}

function trySellTower(world: World, r: TdRunState): boolean {
  const padIndex = r.selectedPad % BUILD_PADS.length;
  const existing = world.find(`tower-${padIndex}`);
  if (existing === null || !world.has(existing, TowerUnit)) return false;
  const unitRes = world.get(existing, TowerUnit);
  if (!unitRes.ok) return false;
  const unit = unitRes.value;
  const spec = must(og.table.get(world, unit.row, TowerRow));

  r.gold += spec.sellRefund;
  if (r.towersActive > 0) r.towersActive--;
  r.sells++;
  must(world.despawn(existing));
  sound(world);
  og.assert.reachable("tower sold");
  return true;
}

function startWaveNow(world: World, r: TdRunState, early: boolean) {
  if (r.phase !== 0 || r.wave > TOTAL_WAVES) return;
  const spec = getWaveSpec(world, r.wave);
  if (early) {
    r.gold += EARLY_CALL_BONUS;
    r.earlyCalls++;
    og.assert.reachable("wave called early");
  }
  r.phase = 1;
  r.countdownTicks = 0;
  r.toSpawn = spec.count;
  r.spawnTimer = 1; // spawn first creep on the very next step
  sound(world);
  og.assert.reachable("wave started");
}

function pickPadFromPointer(world: World): number | null {
  const input = must(world.resource(og.Input));
  if (!input.pointerInside || !input.buttonJustPressed("left")) return null;
  const camera = must(world.resource(og.Camera));
  const ray = camera.screenToRay(input.pointer.x, input.pointer.y);
  let hitX: number;
  let hitZ: number;
  if (IS_2D) {
    if (Math.abs(ray.direction.z) < 0.0001) {
      hitX = ray.origin.x;
      hitZ = -ray.origin.y;
    } else {
      const t = -ray.origin.z / ray.direction.z;
      hitX = ray.origin.x + ray.direction.x * t;
      hitZ = -(ray.origin.y + ray.direction.y * t);
    }
  } else {
    if (Math.abs(ray.direction.y) < 0.0001) return null;
    const t = -ray.origin.y / ray.direction.y;
    if (t <= 0) return null;
    hitX = ray.origin.x + ray.direction.x * t;
    hitZ = ray.origin.z + ray.direction.z * t;
  }

  let bestIndex: number | null = null;
  let bestDistSq = 1.45 * 1.45;
  for (const pad of BUILD_PADS) {
    const dx = hitX - pad.x;
    const dz = hitZ - pad.z;
    const d2 = dx * dx + dz * dz;
    if (d2 <= bestDistSq) {
      bestDistSq = d2;
      bestIndex = pad.index;
    }
  }
  return bestIndex;
}

const Play = defineSystem(
  "KitTowerDefense",
  {
    state: "session",
    value: "playing",
    after: ["og.combat", "og.abilities", "og.panCamera"],
    reads: [og.Input, og.PanCamera, TdUiEvent],
    writes: [
      Run,
      ShellAction,
      TowerUnit,
      CreepUnit,
      og.Camera,
      og.Transform,
      og.Parent,
      og.Sprite,
      og.PathFollower,
      og.Health,
      og.Hurt,
      og.Damaged,
      og.Died,
      og.HurtVolume,
      og.HitVolume,
      og.Projectile,
      og.Stat,
      og.Modifier,
      og.Status,
    ],
  },
  (_q, _time, world) => {
    const r = must(world.resource(Run));
    const keep = world.find("kit-keep");
    if (keep === null) return;

    // Adapt 2D orthographic height on narrow portrait viewports without fighting PanCamera.zoom.
    if (IS_2D) {
      const vp = og.ui.viewport(world);
      const aspect = vp.width / Math.max(1, vp.height);
      const targetHeight = aspect < 4 / 3 ? 16.5 * ((4 / 3) / Math.max(0.45, aspect)) : 16.5;
      const cam = must(world.resource(og.Camera));
      if (Math.abs(cam.height - targetHeight) > 0.05) {
        cam.height = targetHeight;
      }
    }

    // Track real PanCamera movement & zoom telemetry for verification.
    const camAnchor = world.find("kit-cam-anchor");
    if (camAnchor !== null) {
      const pan = must(world.get(camAnchor, og.PanCamera));
      const cam = must(world.resource(og.Camera));
      const movedSq = IS_2D
        ? pan.eased.x * pan.eased.x + pan.eased.y * pan.eased.y
        : pan.eased.x * pan.eased.x + pan.eased.z * pan.eased.z;
      if (movedSq > 0.04) {
        r.camMoved = 1;
        og.assert.reachable("camera panned");
      }
      const zoomChanged = IS_2D
        ? Math.abs(cam.zoom - r.initCamZoom) > 0.03
        : Math.abs(pan.distance - r.initCamDist) > 0.35;
      if (zoomChanged) {
        r.camZoomed = 1;
        og.assert.reachable("camera zoomed");
      }
    }

    if (r.ended !== 0) return;

    // 1. Handle pointer pad selection, keyboard actions, and HUD button intents.
    const pickedPad = pickPadFromPointer(world);
    if (pickedPad !== null) {
      r.selectedPad = pickedPad;
    }

    if (og.input.isActionJustPressed(world, "kit.padPrev")) {
      r.selectedPad = (r.selectedPad + BUILD_PADS.length - 1) % BUILD_PADS.length;
    }
    if (og.input.isActionJustPressed(world, "kit.padNext")) {
      r.selectedPad = (r.selectedPad + 1) % BUILD_PADS.length;
    }
    if (og.input.isActionJustPressed(world, "kit.buildArrow")) tryBuildTower(world, r, 0);
    if (og.input.isActionJustPressed(world, "kit.buildCannon")) tryBuildTower(world, r, 1);
    if (og.input.isActionJustPressed(world, "kit.buildFrost")) tryBuildTower(world, r, 2);
    if (og.input.isActionJustPressed(world, "kit.upgrade")) tryUpgradeTower(world, r);
    if (og.input.isActionJustPressed(world, "kit.sell")) trySellTower(world, r);
    if (og.input.isActionJustPressed(world, "kit.sendWave")) startWaveNow(world, r, true);

    for (const ev of world.events(TdUiEvent)) {
      if (ev.action === "build-arrow") tryBuildTower(world, r, 0);
      else if (ev.action === "build-cannon") tryBuildTower(world, r, 1);
      else if (ev.action === "build-frost") tryBuildTower(world, r, 2);
      else if (ev.action === "upgrade") tryUpgradeTower(world, r);
      else if (ev.action === "sell") trySellTower(world, r);
      else if (ev.action === "prev-pad") r.selectedPad = (r.selectedPad + BUILD_PADS.length - 1) % BUILD_PADS.length;
      else if (ev.action === "next-pad") r.selectedPad = (r.selectedPad + 1) % BUILD_PADS.length;
      else if (ev.action === "send-wave") startWaveNow(world, r, true);
    }

    // Move tactical selection cursor to selected build pad.
    const cursor = world.find("kit-cursor");
    if (cursor !== null) {
      const p = padPos(BUILD_PADS[r.selectedPad % BUILD_PADS.length]!, IS_2D, 0);
      must(world.set(cursor, og.Transform, {
        position: IS_2D ? { x: p.x, y: p.y, z: 0.05 } : { x: p.x, y: 0, z: p.z },
      }));
    }

    // 2. Process og.Damaged events from og.Projectile hits -> splash damage + Frost Status slow!
    const hits: DamageHit[] = [];
    for (const dmg of world.events(og.Damaged)) {
      if (!world.has(dmg.target, CreepUnit)) continue;
      r.hitSeq++;
      const cp = position(world, dmg.target);
      hits.push({
        id: `hit-${r.hitSeq}`,
        entity: 0,
        at: `${cp.x.toFixed(2)} ${(cp.y + (IS_2D ? 0.5 : 1.35)).toFixed(2)} ${cp.z.toFixed(2)}`,
        amount: Math.max(1, Math.round(dmg.amount)),
        kind: dmg.amount >= 4 ? "crit" : "",
      });

      if (dmg.source !== 0 && world.has(dmg.source, TowerUnit)) {
        const unit = must(world.get(dmg.source, TowerUnit));
        const spec = must(og.table.get(world, unit.row, TowerRow));

        // Splash blast from Siege Mortar (swing === 0 marks direct projectile hit; swing === 1 marks splash).
        if (spec.splashRadius > 0 && dmg.swing === 0) {
          const splashSq = spec.splashRadius * spec.splashRadius;
          const splashDmg = spec.damage * 0.65;
          for (let id = 0; id < r.creepSeq; id++) {
            const other = world.find(`creep-${id}`);
            if (other === null || other === dmg.target || !world.has(other, og.Health)) continue;
            const oh = must(world.get(other, og.Health));
            if (oh.dead) continue;
            const op = position(world, other);
            const dx = op.x - cp.x;
            const dy = IS_2D ? op.y - cp.y : 0;
            const dz = IS_2D ? 0 : op.z - cp.z;
            if (dx * dx + dy * dy + dz * dz <= splashSq) {
              og.combat.damage(world, {
                target: other,
                amount: splashDmg,
                source: dmg.source,
                swing: 1,
                point: op,
              });
              r.splashHits++;
              og.assert.reachable("splash damage landed");
            }
          }
        }

        // Frost chill Status + Modifier on creep's speed og.Stat.
        if (spec.slowFactor > 0 && spec.slowTicks > 0) {
          const creep = must(world.get(dmg.target, CreepUnit));
          const ch = must(world.get(dmg.target, og.Health));
          if (!ch.dead && creep.speedStat !== 0) {
            const status = must(world.spawn({ parent: dmg.target, bare: true }));
            must(world.insert(status, og.Status, {
              kind: "chill",
              stacking: "refresh",
              ticks: spec.slowTicks,
              stacks: 1,
              maxStacks: 1,
              periodTicks: 0,
            }));
            const mod = must(world.spawn({ parent: status, bare: true }));
            must(world.insert(mod, og.Modifier, {
              stat: creep.speedStat,
              op: "percent",
              amount: -spec.slowFactor,
            }));
            must(world.set(dmg.target, CreepUnit, { chilled: 1 }));
            r.chillApps++;
            og.assert.reachable("frost slow applied");
          }
        }
      }
    }

    // 3. Process og.Died events -> creep kills (gold + score) & Citadel Keep defeat.
    for (const death of world.events(og.Died)) {
      if (death.entity === keep) {
        r.ended = 2;
        const keepHealth = must(world.get(keep, og.Health));
        finishKitRun(world, {
          won: false,
          title: "kit.td.outcome.defeat",
          grade: "C",
          score: r.score,
          best: r.score,
          stats: [
            { id: "kills", name: "kit.td.stat.kills", value: r.kills, best: false },
            { id: "towers", name: "kit.td.stat.towers", value: r.towersBuilt, best: false },
            { id: "keepHp", name: "kit.td.stat.keepHp", value: Math.round(keepHealth.value), best: false },
          ],
        });
        og.assert.reachable("citadel fell");
        return;
      }
      if (!world.has(death.entity, CreepUnit)) continue;
      const creep = must(world.get(death.entity, CreepUnit));
      r.gold += creep.bounty;
      r.kills++;
      r.score += creep.bounty * 10;
      if (r.aliveCreeps > 0) r.aliveCreeps--;
      if (creep.speedStat !== 0 && world.alive(creep.speedStat)) {
        must(world.despawn(creep.speedStat));
      }
      must(world.despawn(death.entity));
      sound(world);
      og.assert.reachable("creep defeated");
    }

    // 4. Advance wave countdown & dynamic creep spawning at West Gate (no hidden waiting creeps!).
    let spawnedThisTick = 0;
    if (r.phase === 0) {
      if (r.countdownTicks > 0) {
        r.countdownTicks--;
      }
      if (r.countdownTicks === 0) {
        startWaveNow(world, r, false);
      }
    } else if (r.phase === 1) {
      if (r.toSpawn > 0) {
        if (r.spawnTimer > 0) r.spawnTimer--;
        if (r.spawnTimer === 0) {
          const waveSpec = getWaveSpec(world, r.wave);
          const isFinalBoss = waveSpec.boss && r.toSpawn === 1;
          spawnCreep(world, r.creepSeq, waveSpec, isFinalBoss);
          r.creepSeq++;
          spawnedThisTick++;
          r.toSpawn--;
          r.spawnTimer = waveSpec.spawnIntervalTicks;
        }
      }
    }

    // 5. Sync creep speeds from og.Stat (Status slow!), track PathFollower progress & Keep breaches.
    let liveCount = 0;
    const liveCreeps: { entity: Entity; dist: number; x: number; y: number; z: number }[] = [];
    for (let id = 0; id < r.creepSeq; id++) {
      const creepEntity = world.find(`creep-${id}`);
      if (creepEntity === null || !world.has(creepEntity, CreepUnit)) continue;
      const hpRes = world.get(creepEntity, og.Health);
      if (!hpRes.ok) continue;
      if (hpRes.value.dead) {
        // Keep wave open until og.Died awards bounty and despawns this creep next tick.
        liveCount++;
        continue;
      }
      const pfRes = world.get(creepEntity, og.PathFollower);
      const creepRes = world.get(creepEntity, CreepUnit);
      if (!pfRes.ok || !creepRes.ok) continue;
      const pf = pfRes.value;
      const creep = creepRes.value;

      if (pf.distance > 0.5) {
        r.creepPathed = 1;
        if (pf.distance > r.maxCreepDist) r.maxCreepDist = pf.distance;
        og.assert.reachable("creep followed path");
      }

      if (pf.finished) {
        // Creep reached Citadel Keep -> deal damage via og.combat.damage to Keep's og.Health!
        r.breaches++;
        og.combat.damage(world, {
          target: keep,
          amount: creep.baseDamage,
          source: creepEntity,
        });
        og.camera.shake(world, 0.35);
        sound(world);
        if (creep.speedStat !== 0 && world.alive(creep.speedStat)) {
          must(world.despawn(creep.speedStat));
        }
        must(world.despawn(creepEntity));
        og.assert.reachable("keep breached");
        continue;
      }

      // Apply engine-computed og.Stat (with active Frost og.Status modifiers) to PathFollower.speed.
      if (creep.speedStat !== 0 && world.alive(creep.speedStat)) {
        const statRes = world.get(creep.speedStat, og.Stat);
        if (statRes.ok) {
          const desiredSpeed = Math.max(0.75, statRes.value.value);
          if (Math.abs(pf.speed - desiredSpeed) > 0.01) {
            must(world.set(creepEntity, og.PathFollower, { speed: desiredSpeed }));
          }
        }
      }

      const cp = position(world, creepEntity);
      liveCount++;
      liveCreeps.push({ entity: creepEntity, dist: pf.distance, x: cp.x, y: cp.y, z: cp.z });
    }
    r.aliveCreeps = liveCount + spawnedThisTick;

    // 6. Towers acquire furthest-along-path living creep in range and fire og.Projectile bolts!
    for (let i = 0; i < BUILD_PADS.length; i++) {
      const tower = world.find(`tower-${i}`);
      if (tower === null || !world.has(tower, TowerUnit)) continue;
      const unitRes = world.get(tower, TowerUnit);
      if (!unitRes.ok) continue;
      const unit = unitRes.value;
      if (unit.cooldownTicks > 0) {
        must(world.set(tower, TowerUnit, { cooldownTicks: unit.cooldownTicks - 1 }));
        continue;
      }
      const spec = must(og.table.get(world, unit.row, TowerRow));
      const tp = position(world, tower);
      const rangeSq = spec.range * spec.range;

      let bestTarget: Entity | null = null;
      let bestProgress = -1;
      for (let j = 0; j < liveCreeps.length; j++) {
        const c = liveCreeps[j]!;
        const dx = c.x - tp.x;
        const dy = IS_2D ? c.y - tp.y : 0;
        const dz = IS_2D ? 0 : c.z - tp.z;
        if (dx * dx + dy * dy + dz * dz <= rangeSq && c.dist > bestProgress) {
          bestProgress = c.dist;
          bestTarget = c.entity;
        }
      }

      if (bestTarget !== null) {
        fireTowerProjectile(world, tower, spec, bestTarget);
        must(world.set(tower, TowerUnit, { cooldownTicks: spec.fireTicks }));
        r.shotsFired++;
      }
    }

    // 7. Wave completion & victory routing (check Keep still alive).
    const keepHealth = must(world.get(keep, og.Health));
    if (!keepHealth.dead && r.phase === 1 && r.toSpawn === 0 && r.aliveCreeps === 0) {
      if (r.wave >= TOTAL_WAVES) {
        r.phase = 2;
        r.ended = 1;
        r.score += Math.round(keepHealth.value) * 150 + r.gold * 2;
        const grade = keepHealth.value >= keepHealth.max ? "S" : keepHealth.value >= keepHealth.max - 2 ? "A" : "B";
        finishKitRun(world, {
          won: true,
          title: "kit.td.outcome.victory",
          grade,
          score: r.score,
          best: r.score,
          stats: [
            { id: "kills", name: "kit.td.stat.kills", value: r.kills, best: true },
            { id: "towers", name: "kit.td.stat.towers", value: r.towersBuilt, best: false },
            { id: "upgrades", name: "kit.td.stat.upgrades", value: r.upgrades, best: false },
            { id: "keepHp", name: "kit.td.stat.keepHp", value: Math.round(keepHealth.value), best: false },
            { id: "gold", name: "kit.td.stat.gold", value: r.gold, best: false },
          ],
        });
        og.assert.reachable("all waves cleared");
      } else {
        r.wave++;
        r.phase = 0;
        r.countdownTicks = WAVE_COUNTDOWN_TICKS;
      }
    }

    // 8. Push reactive HUD presentation snapshot.
    const activeWaveSpec = getWaveSpec(world, Math.min(r.wave, TOTAL_WAVES));
    const selPad = r.selectedPad % BUILD_PADS.length;
    const selTower = world.find(`tower-${selPad}`);
    const selTowerUnitRes = selTower !== null && world.has(selTower, TowerUnit) ? world.get(selTower, TowerUnit) : null;
    const selTowerUnit = selTowerUnitRes && selTowerUnitRes.ok ? selTowerUnitRes.value : null;
    const selTowerSpec = selTowerUnit !== null ? must(og.table.get(world, selTowerUnit.row, TowerRow)) : null;
    const upgradeHandle = selTowerSpec ? (selTowerSpec.upgradeRow as unknown as number) : 0;
    const upgradeSpec = upgradeHandle ? must(og.table.get(world, selTowerSpec!.upgradeRow, TowerRow)) : null;

    const arrowSpec = getTowerRowById(world, "arrow-1").spec;
    const cannonSpec = getTowerRowById(world, "cannon-1").spec;
    const frostSpec = getTowerRowById(world, "frost-1").spec;

    const commands: TdCommandSlot[] = [
      {
        id: "build-arrow",
        nameKey: "kit.td.cmd.arrow",
        detailKey: arrowSpec.descKey,
        glyph: arrowSpec.glyph,
        key: "1",
        enabled: selTower === null,
        affordable: r.gold >= arrowSpec.cost,
        cost: `${arrowSpec.cost}`,
        active: false,
        reasonKey: selTower !== null ? "kit.td.reason.occupied" : r.gold < arrowSpec.cost ? "kit.td.reason.gold" : "",
        reasonCost: arrowSpec.cost,
      },
      {
        id: "build-cannon",
        nameKey: "kit.td.cmd.cannon",
        detailKey: cannonSpec.descKey,
        glyph: cannonSpec.glyph,
        key: "2",
        enabled: selTower === null,
        affordable: r.gold >= cannonSpec.cost,
        cost: `${cannonSpec.cost}`,
        active: false,
        reasonKey: selTower !== null ? "kit.td.reason.occupied" : r.gold < cannonSpec.cost ? "kit.td.reason.gold" : "",
        reasonCost: cannonSpec.cost,
      },
      {
        id: "build-frost",
        nameKey: "kit.td.cmd.frost",
        detailKey: frostSpec.descKey,
        glyph: frostSpec.glyph,
        key: "3",
        enabled: selTower === null,
        affordable: r.gold >= frostSpec.cost,
        cost: `${frostSpec.cost}`,
        active: false,
        reasonKey: selTower !== null ? "kit.td.reason.occupied" : r.gold < frostSpec.cost ? "kit.td.reason.gold" : "",
        reasonCost: frostSpec.cost,
      },
      {
        id: "upgrade",
        nameKey: "kit.td.cmd.upgrade",
        detailKey: upgradeSpec ? upgradeSpec.descKey : "kit.td.reason.maxed",
        glyph: "star",
        key: "U",
        enabled: selTower !== null && upgradeSpec !== null,
        affordable: upgradeSpec !== null && r.gold >= upgradeSpec.cost,
        cost: upgradeSpec ? `${upgradeSpec.cost}` : "",
        active: false,
        reasonKey:
          selTower === null
            ? "kit.td.reason.empty"
            : upgradeSpec === null
              ? "kit.td.reason.maxed"
              : r.gold < upgradeSpec.cost
                ? "kit.td.reason.gold"
                : "",
        reasonCost: upgradeSpec?.cost ?? 0,
      },
      {
        id: "sell",
        nameKey: "kit.td.cmd.sell",
        detailKey: "kit.td.reason.empty",
        glyph: "close",
        key: "R",
        enabled: selTower !== null,
        affordable: true,
        cost: selTowerSpec ? `+${selTowerSpec.sellRefund}` : "",
        active: false,
        reasonKey: selTower === null ? "kit.td.reason.empty" : "",
        reasonCost: 0,
      },
      {
        id: "prev-pad",
        nameKey: "kit.td.cmd.prevPad",
        detailKey: "",
        glyph: "chevronLeft",
        key: "Q",
        enabled: true,
        affordable: true,
        cost: "",
        active: false,
        reasonKey: "",
        reasonCost: 0,
      },
      {
        id: "next-pad",
        nameKey: "kit.td.cmd.nextPad",
        detailKey: "",
        glyph: "chevronRight",
        key: "E",
        enabled: true,
        affordable: true,
        cost: "",
        active: false,
        reasonKey: "",
        reasonCost: 0,
      },
      {
        id: "send-wave",
        nameKey: "kit.td.cmd.sendWave",
        detailKey: "",
        glyph: "play",
        key: "Spc",
        enabled: r.phase === 0 && r.wave <= TOTAL_WAVES,
        affordable: true,
        cost: r.phase === 0 ? `+${EARLY_CALL_BONUS}` : "",
        active: r.phase === 1,
        reasonKey: "",
        reasonCost: 0,
      },
    ];

    must(tdHud(world).update((prev) => ({
      gold: r.gold,
      keepHp: Math.max(0, Math.round(keepHealth.value)),
      keepMax: Math.max(1, Math.round(keepHealth.max)),
      wave: Math.min(r.wave, TOTAL_WAVES),
      waves: TOTAL_WAVES,
      waveNameKey: activeWaveSpec.nameKey,
      waveEnemyKey: activeWaveSpec.enemyKey,
      waveEnemyCount: r.phase === 1 ? r.toSpawn + r.aliveCreeps : activeWaveSpec.count,
      waveBoss: activeWaveSpec.boss,
      phase: r.phase === 2 ? "done" : r.phase === 1 ? "active" : "countdown",
      countdownSec: Math.ceil(r.countdownTicks / 60),
      countdownTotal: Math.round(WAVE_COUNTDOWN_TICKS / 60),
      canCallEarly: r.phase === 0 && r.wave <= TOTAL_WAVES,
      earlyBonus: EARLY_CALL_BONUS,
      kills: r.kills,
      selectedPad: selPad,
      selectedTowerNameKey: selTowerSpec ? selTowerSpec.nameKey : "",
      selectedTowerTier: selTowerSpec ? selTowerSpec.tier : 0,
      commands,
      hits: hits.length ? [...prev.hits.slice(-4), ...hits] : prev.hits.slice(-4),
      ended: r.ended,
    })));
  },
);

export const kit = {
  resources: [Run],
  systems: [...og.systems.cameras, ...og.systems.abilities, ...og.systems.combat, Play],
  commands: {
    td_ui: (world: World, args: readonly string[]) => sendTdUi(world, args[0] ?? "", args[1] ?? ""),
  },
  start(world: World) {
    // Load checked tower & wave tables (TowerRow carries self-referencing upgradeRow TableRow refs).
    must(og.table.load(world, "base/kit/tables/towers", TowerRow));
    must(og.table.load(world, "base/kit/tables/waves", WaveRow));

    // Define PanCamera pan/zoom + tower defense actions.
    must(og.input.defineAction(world, {
      name: "kit.pan",
      label: "Pan Camera",
      kind: "axis2",
      bindings: [
        { up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" },
        { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" },
        { control: "pad.leftXY" },
        { control: "pad.dpad" },
      ],
    }));
    must(og.input.defineAction(world, {
      name: "kit.zoom",
      label: "Zoom Camera",
      kind: "axis",
      bindings: [
        { negative: "KeyZ", positive: "KeyX" },
        { negative: "Equal", positive: "Minus" },
        { control: "wheel.y", scale: -2.0 },
      ],
    }));
    for (const spec of [
      { name: "kit.buildArrow", label: "Build Arrow Tower", bindings: [{ control: "Digit1" }] },
      { name: "kit.buildCannon", label: "Build Siege Mortar", bindings: [{ control: "Digit2" }] },
      { name: "kit.buildFrost", label: "Build Frost Obelisk", bindings: [{ control: "Digit3" }] },
      { name: "kit.upgrade", label: "Upgrade Tower", bindings: [{ control: "KeyU" }, { control: "Digit4" }, { control: "pad.y" }] },
      { name: "kit.sell", label: "Sell Tower", bindings: [{ control: "KeyR" }, { control: "Backspace" }, { control: "pad.b" }] },
      { name: "kit.padPrev", label: "Previous Pad", bindings: [{ control: "KeyQ" }, { control: "BracketLeft" }, { control: "pad.leftBumper" }] },
      { name: "kit.padNext", label: "Next Pad", bindings: [{ control: "KeyE" }, { control: "Tab" }, { control: "pad.rightBumper" }] },
      { name: "kit.sendWave", label: "Send Wave", bindings: [{ control: "Space" }, { control: "pad.a" }] },
    ]) {
      must(og.input.defineAction(world, { name: spec.name, label: spec.label, kind: "button", bindings: spec.bindings }));
    }

    // Configure Camera & PanCamera per supported view (2D ortho vs Isometric 2.5D vs Third-Person 3D).
    const camera = must(world.resource(og.Camera));
    const anchor = world.find("kit-cam-anchor");
    const r = must(world.resource(Run));
    if (IS_2D) {
      camera.orthographic = true;
      camera.height = 16.5;
      camera.zoom = 1.0;
      camera.position = { x: 0, y: 0, z: 20 };
      camera.background = { r: 0.42, g: 0.62, b: 0.80 };
      r.initCamZoom = 1.0;
      r.initCamDist = 20;
      if (anchor !== null) {
        must(world.set(anchor, og.PanCamera, {
          minZoom: 0.65,
          maxZoom: 1.85,
          boundsMin: { x: -6.5, y: -4.5 },
          boundsMax: { x: 6.5, y: 4.5 },
          primed: false,
        }));
      }
    } else if (kitView === "isometric-2.5d") {
      camera.orthographic = false;
      camera.fov = 34;
      camera.zoom = 1.0;
      camera.background = { r: 0.56, g: 0.76, b: 0.94 };
      r.initCamZoom = 1.0;
      r.initCamDist = 24.5;
      if (anchor !== null) {
        must(world.set(anchor, og.PanCamera, {
          distance: 24.5,
          minDistance: 14,
          maxDistance: 35,
          pitch: 0.85,
          yaw: 0.40,
          boundsMin: { x: -6.5, y: -4.5 },
          boundsMax: { x: 6.5, y: 4.5 },
          primed: false,
        }));
      }
    } else {
      // third-person-3d tactical angled overlook
      camera.orthographic = false;
      camera.fov = 44;
      camera.zoom = 1.0;
      camera.background = { r: 0.56, g: 0.76, b: 0.94 };
      r.initCamZoom = 1.0;
      r.initCamDist = 21.0;
      if (anchor !== null) {
        must(world.set(anchor, og.PanCamera, {
          distance: 21.0,
          minDistance: 12,
          maxDistance: 32,
          pitch: 0.72,
          yaw: 0.0,
          boundsMin: { x: -6.5, y: -4.5 },
          boundsMax: { x: 6.5, y: 4.5 },
          primed: false,
        }));
      }
    }

    tdHud(world);
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    const keep = world.find("kit-keep");
    const keepHp = keep !== null ? Math.round(must(world.get(keep, og.Health)).value) : 0;
    const anchor = world.find("kit-cam-anchor");
    const pan = anchor !== null ? must(world.get(anchor, og.PanCamera)) : null;
    const cam = must(world.resource(og.Camera));
    return {
      gold: r.gold,
      keepHp,
      wave: r.wave,
      phase: r.phase,
      selectedPad: r.selectedPad,
      towersBuilt: r.towersBuilt,
      towersActive: r.towersActive,
      upgrades: r.upgrades,
      sells: r.sells,
      shotsFired: r.shotsFired,
      kills: r.kills,
      splashHits: r.splashHits,
      chillApps: r.chillApps,
      breaches: r.breaches,
      earlyCalls: r.earlyCalls,
      score: r.score,
      ended: r.ended,
      camMoved: r.camMoved,
      camZoomed: r.camZoomed,
      camX: pan ? Math.round(pan.eased.x * 100) / 100 : 0,
      camZoom: IS_2D ? Math.round(cam.zoom * 100) / 100 : Math.round((pan?.distance ?? 0) * 100) / 100,
      creepPathed: r.creepPathed,
      maxCreepDist: Math.round(r.maxCreepDist * 10) / 10,
      missingRows: og.table.missing(world).length,
    };
  },
};
