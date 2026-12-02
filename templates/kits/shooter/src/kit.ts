import { og, math, defineResource, defineSystem, f32, u32, type World } from "@origingame/engine";
import {
  loadBestScore,
  must,
  playSfx,
  pollBestScore,
  pushDamageNumber,
  position,
  saveBestScore,
  spawnVfx,
  stepDamageNumbers,
  type FloatingNumber,
} from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { actionHeld, actionPressed, registerRigInput } from "./rig/input.ts";
import {
  attachRigCamera,
  rigAimDirection,
  rigCameraSystems,
  rigMeta,
  rigMoveDirection,
  rigSetAimLead,
  rigUpdatePointerLock,
} from "./rig/rig.ts";
import {
  fireWeapon,
  getWeapon,
  getWeaponAmmo,
  initWeaponSlots,
  loadWeaponTable,
  resupplyAllWeapons,
  setWeaponAmmo,
  WEAPON_IDS,
  WeaponSlot,
} from "./gameplay/weapons.ts";
import {
  advanceWaveTargets,
  ARCHETYPE_HEAVY,
  COVERS_2D,
  Enemy,
  loadEnemyTable,
  resolve2dMove,
  setupWaveTargets,
  spawnSupplyDrop,
  spawnWaveTarget,
  TOTAL_TARGETS,
} from "./gameplay/waves.ts";
import { shooterHud, type TimedDamageDir, type TimedPickupItem } from "./hud-state.ts";
import { SupplyRow } from "./schema/pickups.ts";

export { WeaponRow } from "./schema/weapons.ts";
export { EnemyRow } from "./schema/enemies.ts";
export { SupplyRow } from "./schema/pickups.ts";

const MOVE_SPEED = 6.2;
const DASH_MULT = 2.6;
const BEST_SCORE_KEY = "kit.shooter.best";

const HIT_NONE = 0;
const HIT_NORMAL = 1;
const HIT_KILL = 2;

const Run = defineResource("ShooterRun", {
  ticks: u32(),
  kills: u32(),
  heavyKills: u32(),
  heaviesSpawned: u32(),
  score: u32(),
  breaches: u32(),
  spawned: u32(),
  dropSeq: u32(),
  pickups: u32(),
  dashTicks: u32(),
  dashes: u32(),
  weaponIndex: u32(),
  weaponSwaps: u32(),
  reloadTicks: u32(),
  spawnIn: f32(),
  ended: u32(),
  aimX: f32(),
  aimY: f32(),
  aimZ: f32(-1),
  lastAimX: f32(),
  lastAimY: f32(),
  lastAimZ: f32(-1),
  aims: u32(),
  shots: u32(),
  wallHits: u32(),
  aiDetections: u32(),
  aiNavPlans: u32(),
  enemyShots: u32(),
  hitTicks: u32(),
  hitKind: u32(),
  hitSeq: u32(),
  hurtSeq: u32(),
  healthGhost: f32(5),
});

interface BestScoreCache {
  readonly best: number;
  readonly req: number;
  readonly loaded: boolean;
}

function bestScoreStore(world: World) {
  const scope = og.ui.scope(world, "shooter-best");
  return {
    scope,
    cache: scope.writable<BestScoreCache>("cache", { best: 0, req: 0, loaded: false }),
  };
}

function syncBestScore(world: World): number {
  const { scope, cache } = bestScoreStore(world);
  const cur = scope.get(cache);
  if (cur.loaded) return cur.best;
  if (cur.req === 0) {
    const req = loadBestScore(world, BEST_SCORE_KEY);
    cache.set({ best: cur.best, req, loaded: req === 0 });
    return cur.best;
  }
  const polled = pollBestScore(world, cur.req, cur.best);
  if (polled.done) {
    cache.set({ best: polled.best, req: 0, loaded: true });
    return polled.best;
  }
  return cur.best;
}

function recordBestScore(world: World, score: number): { best: number; isNewBest: boolean } {
  const { scope, cache } = bestScoreStore(world);
  const cur = scope.get(cache);
  const saved = saveBestScore(world, score, cur.best, BEST_SCORE_KEY);
  cache.set({ best: saved.best, req: cur.req, loaded: cur.loaded });
  return { best: saved.best, isNewBest: saved.isNewBest };
}

function stepTimed<T extends { readonly ttl: number }>(list: readonly T[]): T[] {
  const out: T[] = [];
  for (const item of list) {
    const ttl = item.ttl - 1;
    if (ttl > 0) out.push({ ...item, ttl });
  }
  return out;
}

function incomingHitAngle(
  heroPos: { x: number; y: number; z: number },
  sourcePos: { x: number; y: number; z: number },
  aimX: number,
  aimY: number,
  aimZ: number,
): number {
  if (rigMeta.is2d) {
    const fx = aimX;
    const fy = aimY;
    const rx = fy;
    const ry = -fx;
    const dx = sourcePos.x - heroPos.x;
    const dy = sourcePos.y - heroPos.y;
    return math.atan2(dx * rx + dy * ry, dx * fx + dy * fy);
  }
  const fx = aimX;
  const fz = aimZ;
  const rx = -fz;
  const rz = fx;
  const dx = sourcePos.x - heroPos.x;
  const dz = sourcePos.z - heroPos.z;
  return math.atan2(dx * rx + dz * rz, dx * fx + dz * fz);
}

const Drive = defineSystem("KitShooter", {
  state: "session",
  value: "playing",
  after: ["og.inventory", "og.combat", "og.abilities"],
  reads: [
    og.Input,
    og.Camera,
    og.OrbitCamera,
    og.FirstPersonCamera,
    og.Perception,
    og.HitEvent,
    og.Damaged,
    og.Died,
    og.AbilityUsed,
    og.PickedUp,
  ],
  writes: [
    Run,
    Enemy,
    WeaponSlot,
    ShellAction,
    og.AiAgent,
    og.NavAgent,
    og.Ability,
    og.AbilityUsed,
    og.Transform,
    og.CharacterController,
    og.Health,
    og.Hurt,
    og.Damaged,
    og.Died,
    og.HurtVolume,
    og.HitVolume,
    og.Projectile,
    og.Sprite,
    og.PointerLock,
    og.Follow2D,
    og.FollowCamera,
    og.Container,
    og.ItemStack,
    og.Parent,
    og.Pickup,
    og.Collider,
    og.Vfx,
  ],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  r.ticks++;
  syncBestScore(world);
  rigUpdatePointerLock(world);

  const newHits: { at: { x: number; y: number; z: number }; amount: number; kind?: string }[] = [];
  const newDirs: TimedDamageDir[] = [];
  const newPickups: TimedPickupItem[] = [];
  let hurtFlash = "";

  // Wall & cover impact detection.
  for (const hit of world.events(og.HitEvent)) {
    if (hit.hurt === 0 && hit.target !== hero && !world.has(hit.target, og.Health)) {
      r.wallHits++;
      spawnVfx(world, "hit-spark", hit.point, {
        scale: 0.5,
        tint: { r: 0.96, g: 0.82, b: 0.36 },
      });
      og.assert.reachable("shot stopped on collider");
    }
  }

  // Handle combat supply drops collected via og.Pickup + TableRow ref.
  for (const picked of world.events(og.PickedUp)) {
    if (picked.collector !== hero) continue;
    const rowInfo = og.table.get(world, picked.item, SupplyRow);
    if (!rowInfo.ok) continue;
    must(og.inventory.remove(world, hero, picked.item, picked.count));
    r.pickups++;
    og.assert.reachable("supply collected");

    const hpPos = position(world, hero);
    if (rowInfo.value.kind === "medkit") {
      og.combat.heal(world, { target: hero, amount: rowInfo.value.healAmount });
      playSfx(world, "pickup", { pitch: 1.12 });
      spawnVfx(world, "pickup-burst", hpPos, { scale: 0.9, tint: { r: 0.2, g: 0.92, b: 0.54 } });
      newHits.push({
        at: { x: hpPos.x, y: hpPos.y + (rigMeta.is2d ? 0.65 : 1.35), z: hpPos.z },
        amount: rowInfo.value.healAmount,
        kind: "heal",
      });
      newPickups.push({
        id: `pk-${r.ticks}-${r.pickups}`,
        name: rowInfo.value.nameKey,
        glyph: rowInfo.value.glyph,
        quantity: rowInfo.value.healAmount,
        rarity: rowInfo.value.rarity,
        ttl: 150,
      });
    } else if (rowInfo.value.kind === "ammo") {
      const gained = resupplyAllWeapons(world, rowInfo.value.ammoPacks);
      playSfx(world, "pickup", { pitch: 0.96 });
      spawnVfx(world, "pickup-burst", hpPos, { scale: 0.9, tint: { r: 1, g: 0.78, b: 0.22 } });
      newPickups.push({
        id: `pk-${r.ticks}-${r.pickups}`,
        name: rowInfo.value.nameKey,
        glyph: rowInfo.value.glyph,
        quantity: gained,
        rarity: rowInfo.value.rarity,
        ttl: 150,
      });
    }
  }

  // Track enemies killed this tick so we don't stack both hit + kill SFX redundantly.
  const killedThisTick = new Set<number>();
  for (const death of world.events(og.Died)) {
    if (world.has(death.entity, Enemy)) killedThisTick.add(death.entity as number);
  }

  // Damage events (single source of truth for both projectile AND hitscan floating numbers).
  const heroPosBefore = position(world, hero);
  for (const dmg of world.events(og.Damaged)) {
    if (dmg.target === hero) {
      r.hurtSeq++;
      hurtFlash = `hurt-${r.hurtSeq}`;
      playSfx(world, "hurt");
      og.camera.shake(world, 0.35);
      if (!rigMeta.isFirstPerson) {
        og.tween.flash(world, { entity: hero, color: { r: 1, g: 0.22, b: 0.22 }, amount: 0.85, duration: 0.16 });
      }
      let angle = 0;
      if (dmg.source && world.has(dmg.source, og.Transform)) {
        angle = incomingHitAngle(heroPosBefore, position(world, dmg.source), r.aimX, r.aimY, r.aimZ);
      }
      newDirs.push({
        id: `dir-${r.hurtSeq}`,
        angle,
        strength: 0.9,
        kind: "normal",
        ttl: 36,
      });
      continue;
    }
    if (!world.has(dmg.target, Enemy)) continue;
    r.hitSeq++;
    r.hitTicks = 10;
    if (r.hitKind !== HIT_KILL) r.hitKind = HIT_NORMAL;
    const p = position(world, dmg.target);
    if (!killedThisTick.has(dmg.target as number)) {
      playSfx(world, "hit", { pitch: dmg.amount >= 2 ? 1.15 : 1.0 });
      og.tween.flash(world, { entity: dmg.target, color: { r: 1, g: 1, b: 1 }, amount: 0.9, duration: 0.12 });
      spawnVfx(world, "hit-spark", {
        x: p.x,
        y: p.y + (rigMeta.is2d ? 0 : 1.0),
        z: p.z,
      }, { scale: 0.75 });
    }
    newHits.push({
      at: { x: p.x, y: p.y + (rigMeta.is2d ? 0.65 : 1.55), z: p.z },
      amount: Math.round(dmg.amount),
      kind: dmg.amount >= 2 ? "crit" : "",
    });
  }

  // Death events (kill confirm, burst VFX, combo SFX, and supply drops).
  for (const death of world.events(og.Died)) {
    if (!world.has(death.entity, Enemy)) continue;
    const enemy = must(world.get(death.entity, Enemy));
    const isHeavy = enemy.archetype === ARCHETYPE_HEAVY;
    const dp = position(world, death.entity);
    r.kills++;
    r.score += enemy.points || 100;
    if (isHeavy) {
      r.heavyKills++;
      og.assert.reachable("heavy eliminated");
    }
    r.hitSeq++;
    r.hitTicks = 16;
    r.hitKind = HIT_KILL;
    spawnVfx(world, "burst-ring", {
      x: dp.x,
      y: dp.y + (rigMeta.is2d ? 0 : 0.8),
      z: dp.z,
    }, {
      scale: isHeavy ? 1.4 : 1.0,
      tint: isHeavy ? { r: 0.75, g: 0.35, b: 1 } : { r: 1, g: 0.48, b: 0.22 },
    });
    playSfx(world, "kill", { combo: r.kills, pitch: isHeavy ? 0.85 : 1.0 });
    og.camera.shake(world, isHeavy ? 0.24 : 0.14);
    og.time.hitStop(world, 3);

    // Spawn combat supply drop on kill (heavies and even kills drop medkits; odd kills drop ammo).
    r.dropSeq++;
    const dropKind = isHeavy || r.kills % 2 === 0 ? "medkit" : "ammo";
    spawnSupplyDrop(world, dp, dropKind, r.dropSeq);

    must(world.despawn(death.entity));
    og.assert.reachable("a target was shot");
  }

  // Dash ability activation.
  const dashEntity = world.find("kit-dash")!;
  for (const event of world.events(og.AbilityUsed)) {
    if (event.ability === dashEntity) {
      r.dashTicks = 10;
      r.dashes++;
      playSfx(world, "dash");
      spawnVfx(world, "burst-ring", position(world, hero), {
        scale: 0.65,
        tint: { r: 0.3, g: 0.84, b: 1 },
      });
      og.assert.reachable("dash used");
    }
  }

  // Player movement (3D/2.5D via CharacterController + south wall; 2D via cover-colliding resolver).
  const move = rigMoveDirection(world, hero);
  const speed = r.dashTicks ? MOVE_SPEED * DASH_MULT : MOVE_SPEED;
  if (r.dashTicks) r.dashTicks--;

  if (rigMeta.is2d) {
    const p = position(world, hero);
    const next = resolve2dMove(
      p.x,
      p.y,
      p.x + move.x * speed * time.scaledDt,
      p.y + move.y * speed * time.scaledDt,
      0.38,
    );
    must(world.set(hero, og.Transform, { position: { x: next.x, y: next.y, z: 0 } }));
  } else {
    must(world.set(hero, og.CharacterController, {
      move: { x: move.x * speed, y: 0, z: move.z * speed },
      jump: false,
    }));
  }

  const at = position(world, hero);
  const muzzleOrigin = rigMeta.is2d
    ? { x: at.x, y: at.y, z: 0 }
    : { x: at.x, y: at.y + (rigMeta.isFirstPerson ? 0.45 : 0.3), z: at.z };
  const aim = rigAimDirection(world, hero, muzzleOrigin, { x: r.aimX, y: r.aimY, z: r.aimZ });
  const deltaAim = Math.abs(aim.dir.x - r.lastAimX) + Math.abs(aim.dir.y - r.lastAimY) + Math.abs(aim.dir.z - r.lastAimZ);
  if (deltaAim > 0.03) {
    r.aims++;
    r.lastAimX = aim.dir.x;
    r.lastAimY = aim.dir.y;
    r.lastAimZ = aim.dir.z;
    og.assert.reachable("aim changed");
  }
  r.aimX = aim.dir.x;
  r.aimY = aim.dir.y;
  r.aimZ = aim.dir.z;

  if (!rigMeta.is2d && !rigMeta.isFirstPerson) {
    must(world.set(hero, og.Transform, {
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, math.atan2(-r.aimX, -r.aimZ)),
    }));
  }
  rigSetAimLead(world, hero, r.aimX * 1.4, rigMeta.is2d ? r.aimY * 1.4 : 0, rigMeta.is2d ? 0 : r.aimZ * 1.4);

  // Weapon swap.
  const fireEntity = world.find("kit-fire")!;
  if (actionPressed(world, "kit.weapon")) {
    r.weaponIndex = (r.weaponIndex + 1) % WEAPON_IDS.length;
    r.weaponSwaps++;
    r.reloadTicks = 0;
    const nextSpec = getWeapon(world, r.weaponIndex).spec;
    must(world.set(fireEntity, og.Ability, { rechargeTicks: nextSpec.fireTicks }));
    playSfx(world, "ui", { pitch: 1.18 });
    og.assert.reachable("weapon switched");
  }

  // Reload & firing (single-fire weapons require fresh press; auto weapons fire while held).
  const { spec: weapon } = getWeapon(world, r.weaponIndex);
  let { mag, reserve: res } = getWeaponAmmo(world, r.weaponIndex);
  if (r.reloadTicks) {
    r.reloadTicks--;
    if (!r.reloadTicks) {
      const rounds = Math.min(weapon.magazine - mag, res);
      mag += rounds;
      res -= rounds;
      setWeaponAmmo(world, r.weaponIndex, mag, res);
      playSfx(world, "pickup", { pitch: 1.35, gain: 0.72 });
    }
  } else if ((actionPressed(world, "kit.reload") || !mag) && mag < weapon.magazine && res > 0) {
    r.reloadTicks = weapon.reloadTicks;
    playSfx(world, "ui", { pitch: 0.82 });
  }

  const fireInput = weapon.mode === "single"
    ? actionPressed(world, "kit.fire")
    : actionHeld(world, "kit.fire");
  if (fireInput && mag > 0 && !r.reloadTicks && og.abilities.ready(world, fireEntity)) {
    must(og.abilities.use(world, fireEntity));
    mag--;
    r.shots++;
    setWeaponAmmo(world, r.weaponIndex, mag, res);
    const shotResult = fireWeapon(world, hero, muzzleOrigin, aim.dir, r.weaponIndex, r.shots);
    if (shotResult.hitWall) {
      r.wallHits++;
      og.assert.reachable("shot stopped on collider");
    }
  }

  // Wave director spawning.
  r.spawnIn -= time.scaledDt;
  if (r.spawnIn <= 0 && r.spawned < TOTAL_TARGETS) {
    const wasHeavy = spawnWaveTarget(world, r.spawned);
    if (wasHeavy) {
      r.heaviesSpawned++;
      og.assert.reachable("heavy spawned");
    }
    r.spawned++;
    r.spawnIn = r.spawned % 3 === 0 ? 2.4 : 0.9;
  }

  const waveStep = advanceWaveTargets(world, hero, r.spawned, r.dropSeq, aim.dir);
  r.breaches += waveStep.breaches;
  if (waveStep.detections > 0) {
    r.aiDetections += waveStep.detections;
    og.assert.reachable("enemy perceived player");
  }
  if (waveStep.navPlans > r.aiNavPlans) {
    r.aiNavPlans = waveStep.navPlans;
    og.assert.reachable("enemy planned nav path");
  }
  if (waveStep.enemyShots > 0) {
    r.enemyShots += waveStep.enemyShots;
    og.assert.reachable("enemy fired");
  }

  const healthComp = must(world.get(hero, og.Health));
  const health = Math.max(0, Math.round(healthComp.value));
  const healthMax = Math.max(1, Math.round(healthComp.max || 5));
  if (health > r.healthGhost) r.healthGhost = health;
  else if (r.healthGhost > health) r.healthGhost = Math.max(health, r.healthGhost - 2.2 * time.scaledDt);

  // Victory & defeat checks with persisted best score.
  if (health <= 0) {
    r.ended = 2;
    playSfx(world, "lose");
    const saved = recordBestScore(world, r.score);
    finishKitRun(world, {
      won: false,
      title: "kit.shooter.defeat",
      grade: "",
      score: r.score,
      best: saved.best,
      stats: [
        { id: "kills", name: "kit.shooter.stat.kills", value: r.kills, best: false },
        { id: "shots", name: "kit.shooter.stat.shots", value: r.shots, best: false },
        { id: "pickups", name: "kit.shooter.stat.pickups", value: r.pickups, best: false },
      ],
    });
  } else if (r.kills + r.breaches >= TOTAL_TARGETS) {
    r.ended = 1;
    playSfx(world, "win");
    og.assert.reachable("shooter cleared");
    const saved = recordBestScore(world, r.score);
    const grade = r.breaches === 0 ? "S" : r.breaches <= 1 ? "A" : "B";
    finishKitRun(world, {
      won: true,
      title: "kit.shooter.victory",
      grade,
      score: r.score,
      best: saved.best,
      stats: [
        { id: "kills", name: "kit.shooter.stat.kills", value: r.kills, best: saved.isNewBest },
        { id: "shots", name: "kit.shooter.stat.shots", value: r.shots, best: false },
        { id: "dashes", name: "kit.shooter.stat.dashes", value: r.dashes, best: false },
        { id: "pickups", name: "kit.shooter.stat.pickups", value: r.pickups, best: false },
      ],
    });
  }

  const dash = must(world.get(dashEntity, og.Ability));
  const screen = aim.centeredReticle ? null : must(world.resource(og.Camera)).worldToScreen(aim.aimPoint);
  // ShooterRadar.heading expects degrees clockwise from north (north = +Y in 2D, -Z in 3D).
  const headingRad = rigMeta.is2d ? math.atan2(r.aimX, r.aimY) : math.atan2(r.aimX, -r.aimZ);
  const headingDeg = headingRad * (180 / Math.PI);

  const secondaryIndex = (r.weaponIndex + 1) % WEAPON_IDS.length;
  const secondarySpec = getWeapon(world, secondaryIndex).spec;
  const secondaryAmmo = getWeaponAmmo(world, secondaryIndex);
  const swapGlyph = og.input.glyph(world, "kit.weapon")?.text ?? "Q";
  const dashGlyph = og.input.glyph(world, "kit.dash")?.text ?? "E";

  const hitMark = r.hitTicks > 0
    ? (r.hitKind === HIT_KILL ? "kill" : r.hitKind === HIT_NORMAL ? "hit" : "none")
    : "none";

  must(shooterHud(world).update((prev) => {
    let nextHits: FloatingNumber[] = stepDamageNumbers(prev.hits, 1);
    for (const h of newHits) {
      nextHits = pushDamageNumber(nextHits, {
        at: h.at,
        amount: h.amount,
        ...(h.kind !== undefined ? { kind: h.kind } : {}),
      }, { tick: r.ticks, max: 10 });
    }
    const nextDirs = [...stepTimed(prev.damageDirs), ...newDirs].slice(-4);
    const nextPickups = [...newPickups, ...stepTimed(prev.pickups)].slice(0, 3);
    return {
      health,
      healthMax,
      healthGhost: r.healthGhost,
      weaponKey: weapon.nameKey,
      mode: weapon.mode,
      magazine: mag,
      capacity: weapon.magazine,
      reserve: res,
      reloading: r.reloadTicks ? 1 - r.reloadTicks / Math.max(1, weapon.reloadTicks) : -1,
      secondaryKey: secondarySpec.nameKey,
      secondaryAmmo: secondaryAmmo.mag + secondaryAmmo.reserve,
      secondarySwapKey: swapGlyph,
      spread: fireInput ? 0.24 : 0.04,
      aimed: waveStep.aimed,
      hit: hitMark,
      hitAt: r.hitSeq,
      wave: Math.min(3, Math.floor(Math.max(0, r.spawned - 1) / 3) + 1),
      kills: r.kills,
      breaches: r.breaches,
      total: TOTAL_TARGETS,
      clock: `${r.kills}/${TOTAL_TARGETS}`,
      hurtFlash: hurtFlash || prev.hurtFlash,
      damageDirs: nextDirs,
      reticle: {
        x: screen?.x ?? 0,
        y: screen?.y ?? 0,
        visible: aim.centeredReticle || screen !== null,
        centered: aim.centeredReticle,
      },
      radar: {
        centerX: (at.x + 11) / 22,
        centerY: rigMeta.is2d ? (7.5 - at.y) / 15 : (at.z + 9) / 18,
        zoom: 1,
        heading: headingDeg,
        blips: waveStep.blips,
      },
      enemyBars: waveStep.enemyBars,
      pickups: nextPickups,
      dash: {
        left: dash.charges < dash.maxCharges ? Math.max(0, dash.rechargeTicks - dash.rechargedTicks) / 60 : 0,
        total: dash.rechargeTicks / 60,
        charges: dash.charges,
        max: dash.maxCharges,
      },
      abilities: [
        {
          id: "dash",
          name: "kit.shooter.ability.dash",
          glyph: "bolt",
          key: dashGlyph,
          cooldown: dash.charges < dash.maxCharges ? Math.max(0, dash.rechargeTicks - dash.rechargedTicks) / Math.max(1, dash.rechargeTicks) : 0,
          time: dash.charges === 0 ? `${Math.ceil(Math.max(0, dash.rechargeTicks - dash.rechargedTicks) / 60)}` : "",
          count: dash.charges,
          ready: dash.charges > 0,
          disabled: dash.charges === 0,
        },
        {
          id: "swap",
          name: "kit.shooter.ability.switch",
          glyph: "chevronRight",
          key: swapGlyph,
          cooldown: 0,
          time: "",
          count: r.weaponIndex + 1,
          ready: true,
          disabled: false,
        },
      ],
      hits: nextHits,
    };
  }));
  if (r.hitTicks) {
    r.hitTicks--;
    if (!r.hitTicks) r.hitKind = HIT_NONE;
  }
});

export const kit = {
  resources: [Run],
  systems: [...rigCameraSystems, ...og.systems.inventory, ...og.systems.combat, ...og.systems.abilities, Drive],
  start(world: World) {
    registerRigInput(world, [
      { name: "kit.fire", label: "Fire", bindings: [{ control: "mouse.left" }, { control: "Space" }, { control: "pad.rightTrigger" }] },
      { name: "kit.reload", label: "Reload", bindings: [{ control: "KeyR" }, { control: "pad.x" }] },
      { name: "kit.dash", label: "Dash", bindings: [{ control: "KeyE" }, { control: "ShiftLeft" }, { control: "pad.b" }] },
      { name: "kit.weapon", label: "Switch Weapon", bindings: [{ control: "KeyQ" }, { control: "Digit1" }, { control: "pad.y" }] },
    ]);
    loadWeaponTable(world);
    loadEnemyTable(world);
    must(og.table.load(world, "base/kit/tables/pickups", SupplyRow));
    shooterHud(world);
    const r = must(world.resource(Run));
    if (rigMeta.is2d) {
      r.aimX = 0; r.aimY = 1; r.aimZ = 0;
      r.lastAimX = 0; r.lastAimY = 1; r.lastAimZ = 0;
    } else {
      r.aimX = 0; r.aimY = 0; r.aimZ = -1;
      r.lastAimX = 0; r.lastAimY = 0; r.lastAimZ = -1;
    }

    const hero = world.find("kit-player")!;
    attachRigCamera(world, hero, {
      height: 15,
      eyeHeight: rigMeta.isFirstPerson ? 0.55 : 0.7,
      polar: 1.48,
      shoulderX: 0.55,
      shoulderY: 0.12,
      offset: { x: 0, y: 15, z: 12 },
      lookOffset: { x: 0, y: 0.6, z: -2.5 },
    });

    initWeaponSlots(world, hero);
    const firstWeapon = getWeapon(world, 0).spec;
    const fire = must(world.spawn({ name: "kit-fire", parent: hero, bare: true }));
    must(world.insert(fire, og.Ability, { maxCharges: 1, charges: 1, rechargeTicks: firstWeapon.fireTicks }));
    const dash = must(world.spawn({ name: "kit-dash", parent: hero, bare: true }));
    must(world.insert(dash, og.Ability, { action: "kit.dash", maxCharges: 2, charges: 2, rechargeTicks: 120, lockTicks: 12 }));

    setupWaveTargets(world);
  },
  commands: {},
  facts(world: World) {
    const r = must(world.resource(Run));
    const hero = world.find("kit-player");
    const hp = hero !== null ? position(world, hero) : { x: 0, y: 0, z: 0 };
    const insideCover = rigMeta.is2d
      ? (COVERS_2D.some((b) => Math.abs(hp.x - b.x) < b.hw && Math.abs(hp.y - b.y) < b.hh) ? 1 : 0)
      : (([
          { x: -4.0, z: 1.6, hw: 1.3, hd: 0.375 },
          { x: 4.0, z: 1.6, hw: 1.3, hd: 0.375 },
          { x: -3.2, z: -2.8, hw: 1.3, hd: 0.375 },
          { x: 3.2, z: -2.8, hw: 1.3, hd: 0.375 },
        ]).some((b) => Math.abs(hp.x - b.x) < b.hw && Math.abs(hp.z - b.z) < b.hd) ? 1 : 0);
    return {
      kills: r.kills,
      heavyKills: r.heavyKills,
      heaviesSpawned: r.heaviesSpawned,
      score: r.score,
      pickups: r.pickups,
      spawned: r.spawned,
      dashes: r.dashes,
      weaponSwaps: r.weaponSwaps,
      ended: r.ended,
      aimX: r.aimX,
      aimZ: r.aimZ,
      aims: r.aims,
      shots: r.shots,
      wallHits: r.wallHits,
      aiDetections: r.aiDetections,
      aiNavPlans: r.aiNavPlans,
      enemyShots: r.enemyShots,
      insideCover,
      playerX: Math.round(hp.x * 100) / 100,
      playerY: Math.round(hp.y * 100) / 100,
      playerZ: Math.round(hp.z * 100) / 100,
    };
  },
};
