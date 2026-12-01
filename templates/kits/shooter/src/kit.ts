import { og, math, defineResource, defineSystem, f32, u32, type World } from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";
import { must, clamp, position, sound } from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { actionHeld, actionPressed, registerRigInput } from "./rig/input.ts";
import { attachRigCamera, rigAimDirection, rigCameraSystems, rigMeta, rigMoveDirection, rigSetAimLead, rigUpdatePointerLock } from "./rig/rig.ts";
import { fireWeapon, getWeapon, loadWeaponTable, WEAPON_IDS } from "./gameplay/weapons.ts";
import { advanceWaveTargets, Enemy, setupWaveTargets, spawnWaveTarget, TOTAL_TARGETS } from "./gameplay/waves.ts";
import { shooterHud } from "./hud-state.ts";

export { WeaponRow } from "./schema/weapons.ts";

const MOVE_SPEED = 6.2;
const DASH_MULT = 2.6;

const Run = defineResource("ShooterRun", {
  kills: u32(),
  breaches: u32(),
  spawned: u32(),
  dashTicks: u32(),
  dashes: u32(),
  weaponIndex: u32(),
  weaponSwaps: u32(),
  mag0: u32(24),
  res0: u32(96),
  mag1: u32(8),
  res1: u32(32),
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
  hitSeq: u32(),
});

function getAmmo(r: { weaponIndex: number; mag0: number; res0: number; mag1: number; res1: number }) {
  return r.weaponIndex === 0
    ? { mag: r.mag0, res: r.res0 }
    : { mag: r.mag1, res: r.res1 };
}

function setAmmo(r: { weaponIndex: number; mag0: number; res0: number; mag1: number; res1: number }, mag: number, res: number) {
  if (r.weaponIndex === 0) { r.mag0 = mag; r.res0 = res; }
  else { r.mag1 = mag; r.res1 = res; }
}

const Drive = defineSystem("KitShooter", {
  state: "session",
  value: "playing",
  after: ["og.combat", "og.abilities"],
  reads: [og.Input, og.Camera, og.OrbitCamera, og.FirstPersonCamera, og.Perception, og.HitEvent, og.Damaged, og.Died, og.AbilityUsed],
  writes: [Run, Enemy, og.AiAgent, og.NavAgent, og.Ability, og.AbilityUsed, og.Transform, og.CharacterController, og.Health, og.Hurt, og.Damaged, og.Died, og.HurtVolume, og.HitVolume, og.Projectile, og.Sprite, og.PointerLock, og.Follow2D, og.FollowCamera],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  rigUpdatePointerLock(world);

  for (const hit of world.events(og.HitEvent)) {
    if (hit.hurt === 0 && hit.target !== hero && !world.has(hit.target, og.Health)) {
      r.wallHits++;
      og.assert.reachable("shot stopped on collider");
    }
  }

  const hits: DamageHit[] = [];
  for (const dmg of world.events(og.Damaged)) {
    if (dmg.target === hero) {
      og.camera.shake(world, 0.35);
      continue;
    }
    if (!world.has(dmg.target, Enemy)) continue;
    r.hitTicks = 10;
    r.hitSeq++;
    const p = position(world, dmg.target);
    hits.push({
      id: `hit-${r.hitSeq}`,
      entity: 0,
      at: `${p.x.toFixed(2)} ${(p.y + (rigMeta.is2d ? 0.6 : 1.5)).toFixed(2)} ${p.z.toFixed(2)}`,
      amount: Math.round(dmg.amount),
      kind: dmg.amount >= 2 ? "crit" : "",
    });
  }

  for (const death of world.events(og.Died)) {
    if (!world.has(death.entity, Enemy)) continue;
    r.kills++;
    r.hitTicks = 14;
    must(world.despawn(death.entity));
    sound(world);
    og.time.hitStop(world, 3);
    og.assert.reachable("a target was shot");
  }

  const dashEntity = world.find("kit-dash")!;
  for (const event of world.events(og.AbilityUsed)) {
    if (event.ability === dashEntity) {
      r.dashTicks = 10;
      r.dashes++;
      og.assert.reachable("dash used");
    }
  }

  const move = rigMoveDirection(world, hero);
  const speed = r.dashTicks ? MOVE_SPEED * DASH_MULT : MOVE_SPEED;
  if (r.dashTicks) r.dashTicks--;

  if (rigMeta.is2d) {
    const p = position(world, hero);
    const nx = clamp(p.x + move.x * speed * time.scaledDt, -9.8, 9.8);
    const ny = clamp(p.y + move.y * speed * time.scaledDt, -6.2, 5.5);
    must(world.set(hero, og.Transform, { position: { x: nx, y: ny, z: 0 } }));
  } else {
    must(world.set(hero, og.CharacterController, { move: { x: move.x * speed, y: 0, z: move.z * speed }, jump: false }));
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

  const fireEntity = world.find("kit-fire")!;
  if (actionPressed(world, "kit.weapon")) {
    r.weaponIndex = (r.weaponIndex + 1) % WEAPON_IDS.length;
    r.weaponSwaps++;
    r.reloadTicks = 0;
    const nextSpec = getWeapon(world, r.weaponIndex).spec;
    must(world.set(fireEntity, og.Ability, { rechargeTicks: nextSpec.fireTicks }));
    og.assert.reachable("weapon switched");
  }

  const { spec: weapon } = getWeapon(world, r.weaponIndex);
  let { mag, res } = getAmmo(r);
  if (r.reloadTicks) {
    r.reloadTicks--;
    if (!r.reloadTicks) {
      const rounds = Math.min(weapon.magazine - mag, res);
      mag += rounds;
      res -= rounds;
      setAmmo(r, mag, res);
    }
  } else if ((actionPressed(world, "kit.reload") || !mag) && mag < weapon.magazine && res > 0) {
    r.reloadTicks = weapon.reloadTicks;
  }

  const firing = actionHeld(world, "kit.fire");
  if (firing && mag > 0 && !r.reloadTicks && og.abilities.ready(world, fireEntity)) {
    must(og.abilities.use(world, fireEntity));
    mag--;
    r.shots++;
    setAmmo(r, mag, res);
    const shotResult = fireWeapon(world, hero, muzzleOrigin, aim.dir, r.weaponIndex);
    if (shotResult.hitPoint && shotResult.damage > 0) {
      r.hitTicks = 10;
      r.hitSeq++;
      hits.push({
        id: `hit-${r.hitSeq}`,
        entity: 0,
        at: `${shotResult.hitPoint.x.toFixed(2)} ${(shotResult.hitPoint.y + 0.5).toFixed(2)} ${shotResult.hitPoint.z.toFixed(2)}`,
        amount: Math.round(shotResult.damage),
        kind: "crit",
      });
    }
  }

  r.spawnIn -= time.scaledDt;
  if (r.spawnIn <= 0 && r.spawned < TOTAL_TARGETS) {
    spawnWaveTarget(world, r.spawned);
    r.spawned++;
    r.spawnIn = r.spawned % 3 === 0 ? 2.4 : 0.9;
  }

  const waveStep = advanceWaveTargets(world, hero, r.spawned, aim.dir);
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

  if (health <= 0) {
    r.ended = 2;
    finishKitRun(world, {
      won: false,
      title: "kit.shooter.defeat",
      grade: "",
      score: r.kills * 100,
      best: r.kills * 100,
      stats: [
        { id: "kills", name: "kit.shooter.stat.kills", value: r.kills, best: false },
        { id: "shots", name: "kit.shooter.stat.shots", value: r.shots, best: false },
      ],
    });
  } else if (r.kills + r.breaches >= TOTAL_TARGETS) {
    r.ended = 1;
    og.assert.reachable("shooter cleared");
    const grade = r.breaches === 0 ? "S" : r.breaches <= 1 ? "A" : "B";
    finishKitRun(world, {
      won: true,
      title: "kit.shooter.victory",
      grade,
      score: r.kills * 100,
      best: r.kills * 100,
      stats: [
        { id: "kills", name: "kit.shooter.stat.kills", value: r.kills, best: true },
        { id: "shots", name: "kit.shooter.stat.shots", value: r.shots, best: false },
        { id: "dashes", name: "kit.shooter.stat.dashes", value: r.dashes, best: false },
      ],
    });
  }

  const dash = must(world.get(dashEntity, og.Ability));
  const screen = aim.centeredReticle ? null : must(world.resource(og.Camera)).worldToScreen(aim.aimPoint);
  const heading = rigMeta.is2d ? math.atan2(r.aimX, r.aimY) : math.atan2(r.aimX, -r.aimZ);
  must(shooterHud(world).update((prev) => ({
    health,
    healthMax,
    weaponKey: weapon.nameKey,
    mode: weapon.mode,
    magazine: mag,
    capacity: weapon.magazine,
    reserve: res,
    reloading: r.reloadTicks ? 1 - r.reloadTicks / Math.max(1, weapon.reloadTicks) : -1,
    spread: firing ? 0.24 : 0.04,
    aimed: waveStep.aimed,
    hit: r.hitTicks ? "kill" : "none",
    hitAt: r.kills,
    wave: Math.min(3, Math.floor(Math.max(0, r.spawned - 1) / 3) + 1),
    kills: r.kills,
    total: TOTAL_TARGETS,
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
      heading,
      blips: waveStep.blips,
    },
    dash: {
      left: dash.charges < dash.maxCharges ? Math.max(0, dash.rechargeTicks - dash.rechargedTicks) / 60 : 0,
      total: dash.rechargeTicks / 60,
      charges: dash.charges,
      max: dash.maxCharges,
    },
    abilities: [
      {
        id: "dash",
        name: "Dash",
        glyph: "bolt",
        key: og.input.glyph(world, "kit.dash")?.text ?? "E",
        cooldown: dash.charges < dash.maxCharges ? Math.max(0, dash.rechargeTicks - dash.rechargedTicks) / Math.max(1, dash.rechargeTicks) : 0,
        time: dash.charges === 0 ? `${Math.ceil(Math.max(0, dash.rechargeTicks - dash.rechargedTicks) / 60)}` : "",
        count: dash.charges,
        ready: dash.charges > 0,
        disabled: dash.charges === 0,
      },
      {
        id: "swap",
        name: "Swap",
        glyph: "chevronRight",
        key: og.input.glyph(world, "kit.weapon")?.text ?? "Q",
        cooldown: 0,
        time: "",
        count: r.weaponIndex + 1,
        ready: true,
        disabled: false,
      },
    ],
    hits: hits.length ? [...prev.hits.slice(-4), ...hits] : prev.hits.slice(-4),
  })));
  if (r.hitTicks) r.hitTicks--;
});

export const kit = {
  resources: [Run],
  systems: [...rigCameraSystems, ...og.systems.abilities, ...og.systems.combat, Drive],
  start(world: World) {
    registerRigInput(world, [
      { name: "kit.fire", label: "Fire", bindings: [{ control: "mouse.left" }, { control: "Space" }, { control: "pad.rightTrigger" }] },
      { name: "kit.reload", label: "Reload", bindings: [{ control: "KeyR" }, { control: "pad.x" }] },
      { name: "kit.dash", label: "Dash", bindings: [{ control: "KeyE" }, { control: "ShiftLeft" }, { control: "pad.b" }] },
      { name: "kit.weapon", label: "Switch Weapon", bindings: [{ control: "KeyQ" }, { control: "Digit1" }, { control: "pad.y" }] },
    ]);
    loadWeaponTable(world);
    shooterHud(world);
    const r = must(world.resource(Run));
    if (rigMeta.is2d) { r.aimX = 0; r.aimY = 1; r.aimZ = 0; r.lastAimX = 0; r.lastAimY = 1; r.lastAimZ = 0; }
    else { r.aimX = 0; r.aimY = 0; r.aimZ = -1; r.lastAimX = 0; r.lastAimY = 0; r.lastAimZ = -1; }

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
    return {
      kills: r.kills,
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
    };
  },
};
