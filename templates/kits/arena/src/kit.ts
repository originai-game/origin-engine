import { og, math, defineEvent, defineResource, defineSystem, f32, str, u32, type Entity, type World } from "@origingame/engine";
import {
  loadBestScore,
  must,
  playSfx,
  pollBestScore,
  position,
  pushDamageNumber,
  saveBestScore,
  spawnVfx,
  stepDamageNumbers,
  type FloatingNumber,
} from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { readLook, registerRigInput } from "./rig/input.ts";
import { attachRigCamera, rigCameraSystems, rigMeta, rigMoveDirection, rigUpdatePointerLock } from "./rig/rig.ts";
import { ArenaPickupRow } from "./schema/pickups.ts";
import {
  advanceRivals,
  applyRivalKnockback,
  countActiveRivals,
  getWaveSpec,
  loadWaveTable,
  resolve2dMove,
  Rival,
  setupRivals,
  spawnWave,
  spawnWavePickups,
  TOTAL_RIVALS,
  TOTAL_WAVES,
} from "./waves.ts";
import {
  arenaHud,
  INITIAL_ARENA_HUD,
  type ArenaBannerEntry,
  type ArenaStatusBuff,
} from "./hud-state.ts";

export { WaveRow } from "./schema/waves.ts";
export { ArenaPickupRow } from "./schema/pickups.ts";

const MOVE_SPEED = 5.6;
const DASH_MULT = 2.45;
const DASH_IFRAME_TICKS = 14;
const SHOCKWAVE_RADIUS = 4.5;
const COMBO_WINDOW_TICKS = 180;
const BEST_SCORE_KEY = "kit.arena.best";
const NO_ENTITY = 0 as unknown as Entity;

const ArenaUiEvent = defineEvent("ArenaUiEvent", { action: str(32), value: str(32) });

export function sendArenaUi(world: World, action: string, value = "") {
  must(og.input.intent(world, ArenaUiEvent, { action, value }));
}

export function comboMultiplier(comboHits: number): number {
  if (comboHits >= 6) return 3;
  if (comboHits >= 3) return 2;
  return 1;
}

const Run = defineResource("ArenaRun", {
  ticks: u32(),
  wave: u32(1),
  wavesCleared: u32(),
  waveDelay: u32(),
  kills: u32(),
  score: u32(),
  comboHits: u32(),
  bestCombo: u32(),
  comboWindow: u32(),
  comboBonusScore: u32(),
  swings: u32(),
  lastSwing: u32(),
  dashes: u32(),
  dashTicks: u32(),
  shockwaves: u32(),
  pickups: u32(),
  wavePickups: u32(),
  statusTicks: u32(),
  regenTicksLeft: u32(),
  regenDuration: u32(180),
  furyTicksLeft: u32(),
  furyDuration: u32(420),
  attack: u32(2),
  aiDetections: u32(),
  aiNavPlans: u32(),
  telegraphs: u32(),
  rivalAttacks: u32(),
  boltsFired: u32(),
  boltWallHits: u32(),
  chargerStuns: u32(),
  stunBonuses: u32(),
  knockbacks: u32(),
  ended: u32(),
  hitSeq: u32(),
  bannerSeq: u32(),
  faceX: f32(0),
  faceY: f32(1),
  faceZ: f32(-1),
  bladeAngle: f32(0),
});

interface BestScoreCache {
  readonly best: number;
  readonly req: number;
  readonly loaded: boolean;
}

function bestScoreStore(world: World) {
  const scope = og.ui.scope(world, "arena-best");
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

function statValue(world: World, statEntity: Entity | null, fallback: number): number {
  if (statEntity === null) return fallback;
  const s = world.get(statEntity, og.Stat);
  if (!s.ok) return fallback;
  return s.value.value > 0 ? s.value.value : s.value.base;
}

function abilityCooldownSec(
  a: { charges: number; maxCharges: number; rechargeTicks: number; rechargedTicks: number; lockTicks: number; lockLeftTicks: number } | null,
) {
  if (!a) return { left: 0, total: 1, charges: 0, max: 0, ready: false };
  const rechargeLeft = a.charges < a.maxCharges ? Math.max(0, a.rechargeTicks - a.rechargedTicks) : 0;
  let left = 0;
  let total = Math.max(1, a.rechargeTicks) / 60;
  if (a.charges === 0 && a.rechargeTicks > 0) {
    left = rechargeLeft / 60;
  } else if (a.lockLeftTicks > 0 && a.lockTicks > 0) {
    left = a.lockLeftTicks / 60;
    total = a.lockTicks / 60;
  }
  return {
    left,
    total,
    charges: a.charges,
    max: a.maxCharges,
    ready: a.charges > 0 && a.lockLeftTicks === 0,
  };
}

function sync2dBladeFacing(world: World, faceX: number, faceY: number): number {
  const angle = math.atan2(-faceX, faceY);
  const blade = world.find("kit-player/blade");
  if (blade !== null) {
    must(world.set(blade, og.Transform, {
      position: { x: faceX * 1.05, y: faceY * 1.05, z: 0 },
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, angle),
    }));
  }
  const crest = world.find("kit-player/crest");
  if (crest !== null) {
    must(world.set(crest, og.Transform, {
      position: { x: faceX * 0.2, y: faceY * 0.2, z: 0.1 },
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, angle),
    }));
  }
  return angle;
}

function waveBannerSubtitle(wave: number): string {
  if (wave === 1) return "kit.arena.banner.wave1";
  if (wave === 2) return "kit.arena.banner.wave2";
  return "kit.arena.banner.wave3";
}

function stepBanners(list: readonly ArenaBannerEntry[]): ArenaBannerEntry[] {
  const out: ArenaBannerEntry[] = [];
  for (const item of list) {
    const ttl = item.ttl - 1;
    if (ttl > 0) out.push({ ...item, ttl });
  }
  return out;
}

const Play = defineSystem("KitArena", {
  state: "session",
  value: "playing",
  after: ["og.inventory", "og.combat", "og.abilities"],
  reads: [
    og.Input,
    og.Camera,
    og.OrbitCamera,
    og.FirstPersonCamera,
    ArenaUiEvent,
    og.Perception,
    og.NavAgent,
    og.PickedUp,
    og.HitEvent,
    og.Damaged,
    og.Died,
    og.AbilityUsed,
    og.StatusTicked,
  ],
  writes: [
    Run,
    Rival,
    ShellAction,
    og.AiAgent,
    og.NavAgent,
    og.Ability,
    og.AbilityUsed,
    og.Transform,
    og.CharacterController,
    og.Container,
    og.ItemStack,
    og.Parent,
    og.Pickup,
    og.Collider,
    og.Health,
    og.Hurt,
    og.Damaged,
    og.Died,
    og.Attack,
    og.AttackMove,
    og.HitVolume,
    og.Projectile,
    og.Sprite,
    og.Stat,
    og.Modifier,
    og.Status,
    og.Vfx,
    og.PointerLock,
  ],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  r.ticks++;
  const bestScore = syncBestScore(world);
  rigUpdatePointerLock(world);

  const statAttack = world.find("kit-player/stat-attack");
  const dashAbility = world.find("kit-player/ability-dash");
  const shockwaveAbility = world.find("kit-player/ability-shockwave");
  const slash1 = world.find("kit-player/slash-1");
  const slash2 = world.find("kit-player/slash-2");
  const newHits: { id: string; at: { x: number; y: number; z: number }; amount: number; kind?: string }[] = [];
  const newBanners: ArenaBannerEntry[] = [];

  // Opening wave callout banner on the first playing tick.
  if (r.ticks === 1) {
    r.bannerSeq++;
    newBanners.push({
      id: `banner-${r.bannerSeq}`,
      glyph: "sword",
      kickerKey: "kit.arena.banner.kicker",
      kickerWave: 1,
      titleKey: getWaveSpec(world, 0).nameKey,
      subtitleKey: waveBannerSubtitle(1),
      tone: "accent",
      ttl: 115,
    });
  }

  // Handle AbilityBar clicks (Slash, Dash, Shockwave) + arena_cast probe command.
  for (const uiEvent of world.events(ArenaUiEvent)) {
    if (uiEvent.action === "cast-ability") {
      if (uiEvent.value === "slash") {
        const atk = world.get(hero, og.Attack);
        if (atk.ok) {
          if (atk.value.move === 0 && slash1 !== null) {
            must(world.set(hero, og.Attack, { next: slash1 }));
          } else if (atk.value.move === slash1 && slash2 !== null && atk.value.tick >= 4) {
            must(world.set(hero, og.Attack, { next: slash2 }));
          }
        }
      } else {
        const target = uiEvent.value === "dash" ? dashAbility : uiEvent.value === "shockwave" ? shockwaveAbility : null;
        if (target !== null && og.abilities.ready(world, target)) {
          must(og.abilities.use(world, target));
        }
      }
    }
  }

  // Sync engine-computed og.Stat (base + active Fury og.Modifier) into melee combo moves.
  const attackVal = Math.max(1, Math.round(statValue(world, statAttack, 2)));
  r.attack = attackVal;
  if (slash1 !== null) {
    const m1 = world.get(slash1, og.AttackMove);
    if (m1.ok && m1.value.damage !== attackVal) {
      must(world.set(slash1, og.AttackMove, { damage: attackVal }));
    }
  }
  if (slash2 !== null) {
    const m2 = world.get(slash2, og.AttackMove);
    if (m2.ok && m2.value.damage !== attackVal + 1) {
      must(world.set(slash2, og.AttackMove, { damage: attackVal + 1 }));
    }
  }

  // Detect archer bolts stopping on arena pillars or walls via HitVolume.colliders.
  for (const hit of world.events(og.HitEvent)) {
    if (hit.hurt === 0 && hit.target !== hero && !world.has(hit.target, og.Health)) {
      r.boltWallHits++;
      spawnVfx(world, "hit-spark", hit.point, {
        scale: 0.55,
        tint: { r: 1.0, g: 0.72, b: 0.28 },
      });
      og.assert.reachable("arena bolt stopped on pillar");
    }
  }

  // Handle parent-owned og.AbilityUsed events (Dash & Shockwave).
  const atBeforeMove = position(world, hero);
  for (const used of world.events(og.AbilityUsed)) {
    if (used.owner !== hero) continue;
    if (used.ability === dashAbility) {
      r.dashTicks = 10;
      r.dashes++;
      // Grant true engine og.Hurt invulnerability frames and cancel melee recovery.
      const hurt = world.get(hero, og.Hurt);
      if (hurt.ok) {
        must(world.set(hero, og.Hurt, {
          invulnerableUntil: Math.max(hurt.value.invulnerableUntil, time.tick + DASH_IFRAME_TICKS),
        }));
      }
      const atk = world.get(hero, og.Attack);
      if (atk.ok && atk.value.cancelable && atk.value.move !== NO_ENTITY) {
        must(world.set(hero, og.Attack, { move: NO_ENTITY }));
      }
      playSfx(world, "dash", { pitch: 1.08 });
      spawnVfx(world, "hit-spark", atBeforeMove, {
        scale: 0.65,
        tint: { r: 0.45, g: 0.85, b: 1.0 },
      });
      og.assert.reachable("arena dash used");
    } else if (used.ability === shockwaveAbility) {
      r.shockwaves++;
      playSfx(world, "shield", { pitch: 0.88, gain: 1.1 });
      const ringPos = rigMeta.is2d
        ? { x: atBeforeMove.x, y: atBeforeMove.y, z: 0 }
        : { x: atBeforeMove.x, y: 0.28, z: atBeforeMove.z };
      spawnVfx(world, "burst-ring", ringPos, {
        scale: 2.35,
        tint: { r: 1.0, g: 0.58, b: 0.18 },
      });
      og.camera.shake(world, 0.34);
      og.time.hitStop(world, 3);
      og.assert.reachable("arena shockwave used");
      const shockDamage = attackVal + 1;
      for (let i = 0; i < TOTAL_RIVALS; i++) {
        const rivalEntity = world.find(`rival-${i}`);
        if (rivalEntity === null) continue;
        const rivalComp = world.get(rivalEntity, Rival);
        if (!rivalComp.ok || rivalComp.value.active === 0) continue;
        const rp = position(world, rivalEntity);
        const dx = rp.x - atBeforeMove.x;
        const d2 = rigMeta.is2d ? rp.y - atBeforeMove.y : rp.z - atBeforeMove.z;
        if (math.sqrt(dx * dx + d2 * d2) <= SHOCKWAVE_RADIUS) {
          og.combat.damage(world, { target: rivalEntity, amount: shockDamage, source: hero });
          if (applyRivalKnockback(world, rivalEntity, atBeforeMove, 11.5)) {
            r.knockbacks++;
          }
        }
      }
    }
  }

  // Movement via active spatial rig + facing orientation (with 2D/2.5D aim stick / arrow support).
  const move = rigMoveDirection(world, hero);
  const dashing = r.dashTicks > 0;
  if (r.dashTicks > 0) r.dashTicks--;

  if (rigMeta.is2d) {
    let mx = move.x;
    let my = move.y;
    const look = readLook(world);
    const lookLen = math.sqrt(look.x * look.x + look.y * look.y);
    if (lookLen > 0.15) {
      r.faceX = look.x / lookLen;
      r.faceY = look.y / lookLen;
      r.bladeAngle = sync2dBladeFacing(world, r.faceX, r.faceY);
    } else if (Math.abs(mx) + Math.abs(my) > 0.1) {
      const len = math.sqrt(mx * mx + my * my) || 1;
      r.faceX = mx / len;
      r.faceY = my / len;
      r.bladeAngle = sync2dBladeFacing(world, r.faceX, r.faceY);
    } else if (dashing) {
      mx = r.faceX;
      my = r.faceY;
    }
    const speed = dashing ? MOVE_SPEED * DASH_MULT : MOVE_SPEED;
    const p = position(world, hero);
    const resolved = resolve2dMove(
      p.x,
      p.y,
      p.x + mx * speed * time.scaledDt,
      p.y + my * speed * time.scaledDt,
      0.4,
    );
    must(world.set(hero, og.Transform, { position: { x: resolved.x, y: resolved.y, z: 0 } }));
  } else {
    let mx = move.x;
    let mz = move.z;
    const look = rigMeta.view === "isometric-2.5d" ? readLook(world) : { x: 0, y: 0 };
    const lookLen = math.sqrt(look.x * look.x + look.y * look.y);
    if (lookLen > 0.15) {
      r.faceX = look.x / lookLen;
      r.faceZ = -look.y / lookLen;
      r.bladeAngle = math.atan2(-r.faceX, -r.faceZ);
      must(world.set(hero, og.Transform, {
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, r.bladeAngle),
      }));
    } else if (Math.abs(mx) + Math.abs(mz) > 0.1) {
      const len = math.sqrt(mx * mx + mz * mz) || 1;
      r.faceX = mx / len;
      r.faceZ = mz / len;
      r.bladeAngle = math.atan2(-r.faceX, -r.faceZ);
      must(world.set(hero, og.Transform, {
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, r.bladeAngle),
      }));
    } else if (dashing) {
      mx = r.faceX;
      mz = r.faceZ;
    }
    const speed = dashing ? MOVE_SPEED * DASH_MULT : MOVE_SPEED;
    must(world.set(hero, og.CharacterController, {
      move: { x: mx * speed, y: 0, z: mz * speed },
      jump: false,
    }));
  }

  // Track prefab 2-hit melee combo swings from og.Attack and emit slash-arc VFX + slash SFX.
  const attack = world.get(hero, og.Attack);
  if (attack.ok && attack.value.swing > r.lastSwing) {
    r.lastSwing = attack.value.swing;
    r.swings++;
    const isSecondHit = attack.value.move === slash2;
    const furyActive = r.furyTicksLeft > 0;
    playSfx(world, "slash", { pitch: isSecondHit ? 1.2 : 0.96, combo: Math.min(4, r.comboHits) });
    const hp = position(world, hero);
    const arcPos = rigMeta.is2d
      ? { x: hp.x + r.faceX * 0.95, y: hp.y + r.faceY * 0.95, z: 0.2 }
      : { x: hp.x + r.faceX * 1.0, y: hp.y + 0.15, z: hp.z + r.faceZ * 1.0 };
    const arcQuat = rigMeta.is2d
      ? og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, r.bladeAngle)
      : og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, math.atan2(-r.faceX, -r.faceZ));
    spawnVfx(world, "slash-arc", arcPos, {
      scale: isSecondHit ? 1.38 : 1.05,
      quaternion: arcQuat,
      tint: furyActive
        ? { r: 1.0, g: 0.48, b: 0.14 }
        : isSecondHit
          ? { r: 1.0, g: 0.84, b: 0.34 }
          : { r: 0.72, g: 0.92, b: 1.0 },
    });
    og.assert.reachable("arena melee swung");
  }

  // Handle mid-arena pickups collected via og.Pickup + TableRow ref.
  for (const picked of world.events(og.PickedUp)) {
    if (picked.collector !== hero) continue;
    const rowInfo = og.table.get(world, picked.item, ArenaPickupRow);
    if (!rowInfo.ok) continue;
    must(og.inventory.remove(world, hero, picked.item, picked.count));
    r.pickups++;
    playSfx(world, "pickup", { pitch: rowInfo.value.kind === "fury" ? 1.12 : 0.96 });
    og.assert.reachable("arena pickup collected");

    const p = position(world, hero);
    const burstPos = rigMeta.is2d ? p : { x: p.x, y: p.y + 0.2, z: p.z };
    spawnVfx(world, "pickup-burst", burstPos, {
      scale: 1.1,
      tint: rowInfo.value.kind === "fury"
        ? { r: 1.0, g: 0.52, b: 0.14 }
        : { r: 0.25, g: 0.95, b: 0.52 },
    });

    if (rowInfo.value.kind === "heal") {
      if (rowInfo.value.healAmount > 0) {
        og.combat.heal(world, { target: hero, amount: rowInfo.value.healAmount });
        r.hitSeq++;
        newHits.push({
          id: `heal-${r.hitSeq}`,
          at: { x: p.x, y: p.y + (rigMeta.is2d ? 0.65 : 1.1), z: p.z },
          amount: rowInfo.value.healAmount,
          kind: "heal",
        });
      }
      const regenStatus = must(world.spawn({ parent: hero, bare: true }));
      must(world.insert(regenStatus, og.Status, {
        kind: "regen",
        stacking: "refresh",
        ticks: rowInfo.value.durationTicks,
        stacks: 1,
        maxStacks: 1,
        periodTicks: rowInfo.value.periodTicks,
      }));
      r.regenTicksLeft = rowInfo.value.durationTicks;
      r.regenDuration = rowInfo.value.durationTicks;
    } else if (rowInfo.value.kind === "fury") {
      const furyStatus = must(world.spawn({ parent: hero, bare: true }));
      must(world.insert(furyStatus, og.Status, {
        kind: "fury",
        stacking: "refresh",
        ticks: rowInfo.value.durationTicks,
        stacks: 1,
        maxStacks: 1,
        periodTicks: rowInfo.value.periodTicks,
      }));
      if (statAttack !== null && rowInfo.value.attackBonus > 0) {
        const mod = must(world.spawn({ parent: furyStatus, bare: true }));
        must(world.insert(mod, og.Modifier, {
          stat: statAttack,
          op: "add",
          amount: rowInfo.value.attackBonus,
        }));
      }
      r.furyTicksLeft = rowInfo.value.durationTicks;
      r.furyDuration = rowInfo.value.durationTicks;
    }
  }

  // Periodic status ticks from og.Status (Heal regen, Fury surge, and Charger pillar stun).
  for (const tick of world.events(og.StatusTicked)) {
    r.statusTicks++;
    og.assert.reachable("arena status ticked");
    if (tick.target === hero && tick.kind === "regen") {
      const hpNow = must(world.get(hero, og.Health));
      if (hpNow.value < hpNow.max) {
        og.combat.heal(world, { target: hero, amount: 1 });
        r.hitSeq++;
        const p = position(world, hero);
        newHits.push({
          id: `regen-${r.hitSeq}`,
          at: { x: p.x, y: p.y + (rigMeta.is2d ? 0.65 : 1.1), z: p.z },
          amount: 1,
          kind: "heal",
        });
      }
    } else if (tick.kind === "stun" && world.has(tick.target, Rival)) {
      const rp = position(world, tick.target);
      spawnVfx(world, "hit-spark", rigMeta.is2d ? rp : { x: rp.x, y: 1.85, z: rp.z }, {
        scale: 0.45,
        tint: { r: 0.36, g: 0.88, b: 1.0 },
      });
    }
  }
  if (r.regenTicksLeft > 0) r.regenTicksLeft--;
  if (r.furyTicksLeft > 0) r.furyTicksLeft--;

  // Combat feedback, REAL combo score multiplier, knockback, stun bonus damage, and rival deaths.
  const heroPosNow = position(world, hero);
  for (const dmg of world.events(og.Damaged)) {
    r.hitSeq++;
    const p = position(world, dmg.target);
    const sparkPos = rigMeta.is2d ? p : { x: p.x, y: p.y + 1.0, z: p.z };
    let isCrit = dmg.amount >= 3;

    if (dmg.target === hero) {
      playSfx(world, "hurt");
      spawnVfx(world, "hit-spark", sparkPos, { scale: 0.9, tint: { r: 1.0, g: 0.22, b: 0.22 } });
      og.camera.shake(world, 0.32);
      r.comboHits = 0;
      r.comboWindow = 0;
    } else if (world.has(dmg.target, Rival)) {
      const rivalComp = world.get(dmg.target, Rival);
      const isStunned = rivalComp.ok && rivalComp.value.stunTicks > 0;
      const isBonusFollowup = dmg.source === 0;

      if (!isBonusFollowup) {
        r.comboHits++;
        if (r.comboHits > r.bestCombo) r.bestCombo = r.comboHits;
        r.comboWindow = COMBO_WINDOW_TICKS;
      }
      const mult = comboMultiplier(r.comboHits);
      const baseDmgScore = Math.round(dmg.amount) * 25;
      r.score += baseDmgScore * mult;
      if (mult > 1) r.comboBonusScore += baseDmgScore * (mult - 1);

      if (!isBonusFollowup) {
        playSfx(world, "hit", { combo: r.comboHits, pitch: isStunned ? 1.18 : 1.0 });
        spawnVfx(world, "hit-spark", sparkPos, {
          scale: isCrit || isStunned ? 1.05 : 0.78,
          tint: isStunned ? { r: 0.38, g: 0.9, b: 1.0 } : { r: 1.0, g: 0.82, b: 0.34 },
        });
        if (applyRivalKnockback(world, dmg.target, heroPosNow, dmg.amount >= 3 ? 9.5 : 7.0)) {
          r.knockbacks++;
        }
        og.time.hitStop(world, isStunned ? 3 : 2);
        og.camera.shake(world, isStunned ? 0.24 : 0.16);

        // Stunned Armored Charger takes +2 bonus counter-damage!
        if (isStunned && dmg.source === hero && dmg.health > 0) {
          r.stunBonuses++;
          isCrit = true;
          og.combat.damage(world, {
            target: dmg.target,
            amount: 2,
            bypassInvulnerability: true,
          });
        }
      } else {
        isCrit = true;
      }
    }

    newHits.push({
      id: `dmg-${r.hitSeq}`,
      at: { x: p.x, y: p.y + (rigMeta.is2d ? 0.65 : 1.35), z: p.z },
      amount: Math.round(dmg.amount),
      ...(isCrit ? { kind: "crit" } : {}),
    });
  }

  for (const death of world.events(og.Died)) {
    if (!world.has(death.entity, Rival)) continue;
    const dp = position(world, death.entity);
    const mult = comboMultiplier(r.comboHits);
    const baseKillScore = 100 + r.comboHits * 15;
    r.kills++;
    r.score += baseKillScore * mult;
    if (mult > 1) r.comboBonusScore += baseKillScore * (mult - 1);
    must(world.despawn(death.entity));
    playSfx(world, "kill", { combo: r.comboHits });
    spawnVfx(world, "burst-ring", rigMeta.is2d ? dp : { x: dp.x, y: 0.5, z: dp.z }, {
      scale: 0.95,
      tint: { r: 1.0, g: 0.42, b: 0.18 },
    });
    og.time.hitStop(world, 3);
    og.assert.reachable("arena foe defeated");
  }
  if (r.comboWindow > 0) {
    r.comboWindow--;
    if (r.comboWindow === 0) r.comboHits = 0;
  }

  // Advance AI rivals (Skirmisher, Ranged Archer, Armored Charger).
  const rivalStep = advanceRivals(world, hero, dashing, time.scaledDt);
  if (rivalStep.detections > 0) {
    r.aiDetections += rivalStep.detections;
    og.assert.reachable("arena rival perceived");
  }
  if (rivalStep.navPlans > r.aiNavPlans) {
    r.aiNavPlans = rivalStep.navPlans;
  }
  if (rivalStep.telegraphs > 0) {
    r.telegraphs += rivalStep.telegraphs;
    og.assert.reachable("arena rival telegraphed");
  }
  if (rivalStep.attacks > 0) {
    r.rivalAttacks += rivalStep.attacks;
  }
  if (rivalStep.boltsFired > 0) {
    r.boltsFired += rivalStep.boltsFired;
  }
  if (rivalStep.chargerStuns > 0) {
    r.chargerStuns += rivalStep.chargerStuns;
    r.bannerSeq++;
    newBanners.push({
      id: `banner-${r.bannerSeq}`,
      glyph: "shield",
      kickerKey: "kit.arena.banner.stun.kicker",
      titleKey: "kit.arena.banner.stun.title",
      subtitleKey: "kit.arena.banner.stun.sub",
      tone: "legendary",
      ttl: 110,
    });
  }

  // Wave progression, between-wave supply spawns, & victory/defeat routing.
  const activeLeft = countActiveRivals(world);
  if (r.waveDelay > 0 && r.ended === 0) {
    r.waveDelay--;
    if (r.waveDelay === 0) {
      const nextSpec = spawnWave(world, r.wave - 1);
      const supplies = spawnWavePickups(world, r.wave);
      r.wavePickups += supplies;
      r.bannerSeq++;
      newBanners.push({
        id: `banner-${r.bannerSeq}`,
        glyph: "sword",
        kickerKey: "kit.arena.banner.kicker",
        kickerWave: r.wave,
        titleKey: nextSpec.nameKey,
        subtitleKey: waveBannerSubtitle(r.wave),
        tone: r.wave === TOTAL_WAVES ? "danger" : "accent",
        ttl: 120,
      });
      if (supplies > 0) {
        og.assert.reachable("arena wave supplies spawned");
      }
    }
  } else if (activeLeft === 0 && r.ended === 0) {
    const clearedSpec = getWaveSpec(world, r.wave - 1);
    r.score += clearedSpec.scoreBonus;
    r.wavesCleared++;
    og.assert.reachable("arena wave cleared");
    if (r.wave < TOTAL_WAVES) {
      r.wave++;
      r.waveDelay = 30;
    } else {
      r.ended = 1;
      playSfx(world, "win");
      const saved = recordBestScore(world, r.score);
      og.assert.reachable("arena cleared");
      const hpNow = must(world.get(hero, og.Health));
      const grade = hpNow.value >= hpNow.max ? "S" : hpNow.value >= 4 ? "A" : "B";
      finishKitRun(world, {
        won: true,
        title: "kit.arena.victory",
        grade,
        score: r.score,
        best: saved.best,
        stats: [
          { id: "kills", name: "kit.arena.stat.kills", value: r.kills, best: true },
          { id: "waves", name: "kit.arena.stat.waves", value: r.wavesCleared, best: false },
          { id: "combo", name: "kit.arena.stat.combo", value: r.bestCombo, best: false },
          { id: "stuns", name: "kit.arena.stat.stuns", value: r.chargerStuns, best: false },
        ],
      });
    }
  }

  const hpComp = must(world.get(hero, og.Health));
  const health = Math.max(0, Math.round(hpComp.value));
  const healthMax = Math.max(1, Math.round(hpComp.max || 6));

  if (health <= 0 && r.ended === 0) {
    r.ended = 2;
    playSfx(world, "lose");
    const saved = recordBestScore(world, r.score);
    finishKitRun(world, {
      won: false,
      title: "kit.arena.defeat",
      grade: "",
      score: r.score,
      best: saved.best,
      stats: [
        { id: "kills", name: "kit.arena.stat.kills", value: r.kills, best: false },
        { id: "waves", name: "kit.arena.stat.waves", value: r.wavesCleared, best: false },
        { id: "combo", name: "kit.arena.stat.combo", value: r.bestCombo, best: false },
      ],
    });
  }

  // Publish HUD snapshot.
  const dashComp = dashAbility !== null ? world.get(dashAbility, og.Ability) : null;
  const shockComp = shockwaveAbility !== null ? world.get(shockwaveAbility, og.Ability) : null;
  const dashUi = abilityCooldownSec(dashComp?.ok ? dashComp.value : null);
  const shockUi = abilityCooldownSec(shockComp?.ok ? shockComp.value : null);
  const currentWaveSpec = getWaveSpec(world, Math.min(TOTAL_WAVES - 1, r.wave - 1));
  const activeComboCount = r.comboWindow > 0 ? r.comboHits : 0;

  const buffs: ArenaStatusBuff[] = [];
  if (r.furyTicksLeft > 0) {
    buffs.push({
      id: "fury",
      icon: "fire",
      nameKey: "kit.arena.status.fury",
      remaining: r.furyTicksLeft / 60,
      duration: Math.max(1, r.furyDuration) / 60,
      expiring: r.furyTicksLeft <= 120,
    });
  }
  if (r.regenTicksLeft > 0) {
    buffs.push({
      id: "regen",
      icon: "heart",
      nameKey: "kit.arena.status.regen",
      remaining: r.regenTicksLeft / 60,
      duration: Math.max(1, r.regenDuration) / 60,
      expiring: r.regenTicksLeft <= 90,
    });
  }

  must(arenaHud(world).update((prev) => {
    let timedHits: FloatingNumber[] = stepDamageNumbers(prev.hits);
    for (const h of newHits) {
      timedHits = pushDamageNumber(timedHits, h, { max: 12, tick: r.ticks });
    }
    const banners = [...stepBanners(prev.banners), ...newBanners].slice(-2);
    return {
      health,
      healthMax,
      wave: r.wave,
      waves: TOTAL_WAVES,
      waveNameKey: currentWaveSpec.nameKey,
      left: countActiveRivals(world),
      kills: r.kills,
      totalFoes: TOTAL_RIVALS,
      score: r.score,
      bestScore: Math.max(bestScore, r.score),
      comboCount: activeComboCount,
      comboMultiplier: comboMultiplier(activeComboCount),
      comboRemaining: r.comboWindow > 0 ? r.comboWindow / COMBO_WINDOW_TICKS : -1,
      comboState: r.comboWindow > 0 ? "active" : "idle",
      abilities: [
        {
          id: "slash",
          icon: "sword",
          nameKey: "kit.arena.ability.slash",
          action: "kit.attack",
          hotkey: og.input.glyph(world, "kit.attack")?.text ?? "J",
          cooldown: 0,
          cooldownMax: 0,
          active: attack.ok && attack.value.phase !== "idle",
          count: 0,
        },
        {
          id: "dash",
          icon: "bolt",
          nameKey: "kit.arena.ability.dash",
          action: "kit.dash",
          hotkey: og.input.glyph(world, "kit.dash")?.text ?? "E",
          cooldown: dashUi.left,
          cooldownMax: dashUi.total,
          active: dashing,
          count: dashUi.charges,
        },
        {
          id: "shockwave",
          icon: "fire",
          nameKey: "kit.arena.ability.shockwave",
          action: "kit.shockwave",
          hotkey: og.input.glyph(world, "kit.shockwave")?.text ?? "Q",
          cooldown: shockUi.left,
          cooldownMax: shockUi.total,
          active: false,
          count: shockUi.charges,
        },
      ],
      buffs,
      dashTouch: {
        left: dashUi.left,
        total: dashUi.total,
        charges: dashUi.charges,
        max: dashUi.max,
        disabled: !dashUi.ready,
      },
      shockwaveTouch: {
        left: shockUi.left,
        total: shockUi.total,
        charges: shockUi.charges,
        max: shockUi.max,
        disabled: !shockUi.ready,
      },
      enemyBars: rivalStep.enemyBars,
      banners,
      hits: timedHits,
    };
  }));
});

export const kit = {
  resources: [Run],
  systems: [...rigCameraSystems, ...og.systems.inventory, ...og.systems.combat, ...og.systems.abilities, Play],
  start(world: World) {
    registerRigInput(world, [
      { name: "kit.attack", label: "Slash", bindings: [{ control: "KeyJ" }, { control: "Space" }, { control: "mouse.left" }, { control: "pad.x" }], bufferTicks: 10 },
      { name: "kit.dash", label: "Dash", bindings: [{ control: "ShiftLeft" }, { control: "KeyE" }, { control: "pad.b" }], bufferTicks: 8 },
      { name: "kit.shockwave", label: "Shockwave", bindings: [{ control: "KeyQ" }, { control: "mouse.right" }, { control: "pad.y" }], bufferTicks: 8 },
    ]);
    loadWaveTable(world);
    must(og.table.load(world, "base/kit/tables/pickups", ArenaPickupRow));
    arenaHud(world).set(INITIAL_ARENA_HUD);

    const hero = world.find("kit-player")!;
    if (rigMeta.is2d) {
      sync2dBladeFacing(world, 0, 1);
    }
    attachRigCamera(world, hero, {
      height: 15,
      distance: 8.2,
      polar: 1.18,
      shoulderX: 0,
      shoulderY: 0.3,
      offset: { x: 0, y: 14.5, z: 12.0 },
      lookOffset: { x: 0, y: 0.5, z: -0.6 },
    });

    setupRivals(world);
    spawnWave(world, 0);
  },
  commands: {
    arena_cast: (world: World, args: readonly string[]) => sendArenaUi(world, "cast-ability", args[0] ?? ""),
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    const hero = world.find("kit-player")!;
    const dashEntity = world.find("kit-player/ability-dash");
    const shockEntity = world.find("kit-player/ability-shockwave");
    const dash = dashEntity !== null ? world.get(dashEntity, og.Ability) : null;
    const shock = shockEntity !== null ? world.get(shockEntity, og.Ability) : null;
    return {
      wave: r.wave,
      wavesCleared: r.wavesCleared,
      kills: r.kills,
      score: r.score,
      comboHits: r.comboHits,
      bestCombo: r.bestCombo,
      comboMultiplier: comboMultiplier(r.comboWindow > 0 ? r.comboHits : 0),
      comboBonusScore: r.comboBonusScore,
      swings: r.swings,
      dashes: r.dashes,
      dashCharges: dash?.ok ? dash.value.charges : 0,
      shockwaves: r.shockwaves,
      shockwaveCharges: shock?.ok ? shock.value.charges : 0,
      pickups: r.pickups,
      wavePickups: r.wavePickups,
      statusTicks: r.statusTicks,
      attack: r.attack,
      aiDetections: r.aiDetections,
      aiNavPlans: r.aiNavPlans,
      telegraphs: r.telegraphs,
      rivalAttacks: r.rivalAttacks,
      boltsFired: r.boltsFired,
      boltWallHits: r.boltWallHits,
      chargerStuns: r.chargerStuns,
      stunBonuses: r.stunBonuses,
      knockbacks: r.knockbacks,
      bladeAngle: Math.round(r.bladeAngle * 100) / 100,
      health: Math.round(must(world.get(hero, og.Health)).value),
      ended: r.ended,
    };
  },
};
