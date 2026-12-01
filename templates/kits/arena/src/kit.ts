import { og, math, defineEvent, defineResource, defineSystem, f32, str, u32, type Entity, type World } from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";
import { must, clamp, position, sound } from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { registerRigInput } from "./rig/input.ts";
import { attachRigCamera, rigCameraSystems, rigMeta, rigMoveDirection } from "./rig/rig.ts";
import { ArenaPickupRow } from "./schema/pickups.ts";
import {
  advanceRivals,
  countActiveRivals,
  getWaveSpec,
  loadWaveTable,
  PILLARS_2D,
  Rival,
  setupRivals,
  spawnWave,
  TOTAL_RIVALS,
  TOTAL_WAVES,
} from "./waves.ts";
import { arenaHud, type ArenaStatusBuff } from "./hud-state.ts";

export { WaveRow } from "./schema/waves.ts";
export { ArenaPickupRow } from "./schema/pickups.ts";

const MOVE_SPEED = 5.4;
const DASH_MULT = 2.4;
const SHOCKWAVE_RADIUS = 4.2;
const COMBO_WINDOW_TICKS = 150;

const ArenaUiEvent = defineEvent("ArenaUiEvent", { action: str(32), value: str(32) });

export function sendArenaUi(world: World, action: string, value = "") {
  must(og.input.intent(world, ArenaUiEvent, { action, value }));
}

const Run = defineResource("ArenaRun", {
  wave: u32(1),
  wavesCleared: u32(),
  waveDelay: u32(),
  kills: u32(),
  score: u32(),
  comboHits: u32(),
  bestCombo: u32(),
  comboWindow: u32(),
  swings: u32(),
  lastSwing: u32(),
  dashes: u32(),
  dashTicks: u32(),
  shockwaves: u32(),
  pickups: u32(),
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
  ended: u32(),
  hitSeq: u32(),
  faceX: f32(0),
  faceY: f32(1),
  faceZ: f32(-1),
});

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

function clamp2dAroundPillars(x: number, y: number): { x: number; y: number } {
  let nx = clamp(x, -9.2, 9.2);
  let ny = clamp(y, -7.2, 7.2);
  for (const p of PILLARS_2D) {
    const dx = nx - p.x;
    const dy = ny - p.y;
    const minX = p.hw + 0.15;
    const minY = p.hh + 0.15;
    if (Math.abs(dx) < minX && Math.abs(dy) < minY) {
      if (minX - Math.abs(dx) < minY - Math.abs(dy)) {
        nx = p.x + (dx >= 0 ? minX : -minX);
      } else {
        ny = p.y + (dy >= 0 ? minY : -minY);
      }
    }
  }
  return { x: nx, y: ny };
}

const Play = defineSystem("KitArena", {
  state: "session",
  value: "playing",
  after: ["og.inventory", "og.combat", "og.abilities"],
  reads: [
    og.Input,
    og.OrbitCamera,
    og.FirstPersonCamera,
    ArenaUiEvent,
    og.Perception,
    og.NavAgent,
    og.PickedUp,
    og.Damaged,
    og.Died,
    og.AbilityUsed,
    og.StatusTicked,
    og.Attack,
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
    og.Health,
    og.Hurt,
    og.Damaged,
    og.Died,
    og.AttackMove,
    og.Stat,
    og.Modifier,
    og.Status,
  ],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  const statAttack = world.find("kit-player/stat-attack");
  const dashAbility = world.find("kit-player/ability-dash");
  const shockwaveAbility = world.find("kit-player/ability-shockwave");
  const slash1 = world.find("kit-player/slash-1");
  const slash2 = world.find("kit-player/slash-2");
  const hits: DamageHit[] = [];

  for (const uiEvent of world.events(ArenaUiEvent)) {
    if (uiEvent.action === "cast-ability") {
      const target = uiEvent.value === "dash" ? dashAbility : uiEvent.value === "shockwave" ? shockwaveAbility : null;
      if (target !== null && og.abilities.ready(world, target)) {
        must(og.abilities.use(world, target));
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

  // Handle parent-owned og.AbilityUsed events (Dash & Shockwave).
  const atBeforeMove = position(world, hero);
  for (const used of world.events(og.AbilityUsed)) {
    if (used.owner !== hero) continue;
    if (used.ability === dashAbility) {
      r.dashTicks = 10;
      r.dashes++;
      sound(world);
      og.assert.reachable("arena dash used");
    } else if (used.ability === shockwaveAbility) {
      r.shockwaves++;
      sound(world);
      og.camera.shake(world, 0.32);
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
        }
      }
    }
  }

  // Movement via active spatial rig + facing orientation for melee blade hitbox.
  const move = rigMoveDirection(world, hero);
  const dashing = r.dashTicks > 0;
  if (r.dashTicks > 0) r.dashTicks--;

  if (rigMeta.is2d) {
    let mx = move.x;
    let my = move.y;
    if (Math.abs(mx) + Math.abs(my) > 0.1) {
      const len = math.sqrt(mx * mx + my * my) || 1;
      r.faceX = mx / len;
      r.faceY = my / len;
      const blade = world.find("kit-player/blade");
      if (blade !== null) {
        must(world.set(blade, og.Transform, { position: { x: r.faceX * 1.05, y: r.faceY * 1.05, z: 0 } }));
      }
    } else if (dashing) {
      mx = r.faceX;
      my = r.faceY;
    }
    const speed = dashing ? MOVE_SPEED * DASH_MULT : MOVE_SPEED;
    const p = position(world, hero);
    const clamped = clamp2dAroundPillars(p.x + mx * speed * time.scaledDt, p.y + my * speed * time.scaledDt);
    must(world.set(hero, og.Transform, { position: { x: clamped.x, y: clamped.y, z: 0 } }));
  } else {
    let mx = move.x;
    let mz = move.z;
    if (Math.abs(mx) + Math.abs(mz) > 0.1) {
      const len = math.sqrt(mx * mx + mz * mz) || 1;
      r.faceX = mx / len;
      r.faceZ = mz / len;
      must(world.set(hero, og.Transform, {
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, math.atan2(-r.faceX, -r.faceZ)),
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

  // Track prefab 2-hit melee combo swings from og.Attack.
  const attack = world.get(hero, og.Attack);
  if (attack.ok && attack.value.swing > r.lastSwing) {
    r.lastSwing = attack.value.swing;
    r.swings++;
    sound(world);
    og.assert.reachable("arena melee swung");
  }

  // Handle mid-arena pickups collected via og.Pickup + TableRow ref.
  for (const picked of world.events(og.PickedUp)) {
    if (picked.collector !== hero) continue;
    const rowInfo = og.table.get(world, picked.item, ArenaPickupRow);
    if (!rowInfo.ok) continue;
    must(og.inventory.remove(world, hero, picked.item, picked.count));
    r.pickups++;
    sound(world);
    og.assert.reachable("arena pickup collected");

    const p = position(world, hero);
    if (rowInfo.value.kind === "heal") {
      if (rowInfo.value.healAmount > 0) {
        og.combat.heal(world, { target: hero, amount: rowInfo.value.healAmount });
        r.hitSeq++;
        hits.push({
          id: `heal-${r.hitSeq}`,
          entity: 0,
          at: `${p.x.toFixed(2)} ${(p.y + (rigMeta.is2d ? 0.65 : 1.1)).toFixed(2)} ${p.z.toFixed(2)}`,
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

  // Periodic status ticks from og.Status (Heal regen & Fury surge).
  for (const tick of world.events(og.StatusTicked)) {
    if (tick.target !== hero) continue;
    r.statusTicks++;
    og.assert.reachable("arena status ticked");
    if (tick.kind === "regen") {
      const hpNow = must(world.get(hero, og.Health));
      if (hpNow.value < hpNow.max) {
        og.combat.heal(world, { target: hero, amount: 1 });
        r.hitSeq++;
        const p = position(world, hero);
        hits.push({
          id: `regen-${r.hitSeq}`,
          entity: 0,
          at: `${p.x.toFixed(2)} ${(p.y + (rigMeta.is2d ? 0.65 : 1.1)).toFixed(2)} ${p.z.toFixed(2)}`,
          amount: 1,
          kind: "heal",
        });
      }
    }
  }
  if (r.regenTicksLeft > 0) r.regenTicksLeft--;
  if (r.furyTicksLeft > 0) r.furyTicksLeft--;

  // Combat feedback, combo tracking, and rival deaths.
  for (const dmg of world.events(og.Damaged)) {
    r.hitSeq++;
    const p = position(world, dmg.target);
    if (dmg.target === hero) {
      og.camera.shake(world, 0.3);
      r.comboHits = 0;
      r.comboWindow = 0;
    } else if (world.has(dmg.target, Rival)) {
      r.comboHits++;
      if (r.comboHits > r.bestCombo) r.bestCombo = r.comboHits;
      r.comboWindow = COMBO_WINDOW_TICKS;
      r.score += Math.round(dmg.amount) * 25;
      og.time.hitStop(world, 2);
      og.camera.shake(world, 0.18);
    }
    hits.push({
      id: `dmg-${r.hitSeq}`,
      entity: 0,
      at: `${p.x.toFixed(2)} ${(p.y + (rigMeta.is2d ? 0.65 : 1.35)).toFixed(2)} ${p.z.toFixed(2)}`,
      amount: Math.round(dmg.amount),
      kind: dmg.amount >= 3 ? "crit" : "",
    });
  }

  for (const death of world.events(og.Died)) {
    if (!world.has(death.entity, Rival)) continue;
    r.kills++;
    r.score += 100 + r.comboHits * 15;
    must(world.despawn(death.entity));
    sound(world);
    og.time.hitStop(world, 3);
    og.assert.reachable("arena foe defeated");
  }
  if (r.comboWindow > 0) {
    r.comboWindow--;
    if (r.comboWindow === 0) r.comboHits = 0;
  }

  // Advance AI rivals (perception, nav pursuit, melee telegraph & strike).
  const rivalStep = advanceRivals(world, hero, dashing);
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

  // Wave progression & victory/defeat routing.
  const activeLeft = countActiveRivals(world);
  if (r.waveDelay > 0 && r.ended === 0) {
    r.waveDelay--;
    if (r.waveDelay === 0) {
      spawnWave(world, r.wave - 1);
    }
  } else if (activeLeft === 0 && r.ended === 0) {
    const clearedSpec = getWaveSpec(world, r.wave - 1);
    r.score += clearedSpec.scoreBonus;
    r.wavesCleared++;
    og.assert.reachable("arena wave cleared");
    if (r.wave < TOTAL_WAVES) {
      r.wave++;
      r.waveDelay = 18;
    } else {
      r.ended = 1;
      og.assert.reachable("arena cleared");
      const hpNow = must(world.get(hero, og.Health));
      const grade = hpNow.value >= hpNow.max ? "S" : hpNow.value >= 4 ? "A" : "B";
      finishKitRun(world, {
        won: true,
        title: "kit.arena.victory",
        grade,
        score: r.score,
        best: r.score,
        stats: [
          { id: "kills", name: "kit.arena.stat.kills", value: r.kills, best: true },
          { id: "waves", name: "kit.arena.stat.waves", value: r.wavesCleared, best: false },
          { id: "combo", name: "kit.arena.stat.combo", value: r.bestCombo, best: false },
          { id: "shockwaves", name: "kit.arena.stat.shockwaves", value: r.shockwaves, best: false },
        ],
      });
    }
  }

  const hpComp = must(world.get(hero, og.Health));
  const health = Math.max(0, Math.round(hpComp.value));
  const healthMax = Math.max(1, Math.round(hpComp.max || 6));

  if (health <= 0 && r.ended === 0) {
    r.ended = 2;
    finishKitRun(world, {
      won: false,
      title: "kit.arena.defeat",
      grade: "",
      score: r.score,
      best: r.score,
      stats: [
        { id: "kills", name: "kit.arena.stat.kills", value: r.kills, best: false },
        { id: "waves", name: "kit.arena.stat.waves", value: r.wavesCleared, best: false },
      ],
    });
  }

  // Publish HUD snapshot.
  const dashComp = dashAbility !== null ? world.get(dashAbility, og.Ability) : null;
  const shockComp = shockwaveAbility !== null ? world.get(shockwaveAbility, og.Ability) : null;
  const dashUi = abilityCooldownSec(dashComp?.ok ? dashComp.value : null);
  const shockUi = abilityCooldownSec(shockComp?.ok ? shockComp.value : null);
  const currentWaveSpec = getWaveSpec(world, Math.min(TOTAL_WAVES - 1, r.wave - 1));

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

  must(arenaHud(world).update((prev) => ({
    health,
    healthMax,
    wave: r.wave,
    waves: TOTAL_WAVES,
    waveNameKey: currentWaveSpec.nameKey,
    left: countActiveRivals(world),
    kills: r.kills,
    totalFoes: TOTAL_RIVALS,
    score: r.score,
    comboCount: r.comboWindow > 0 ? r.comboHits : 0,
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
    hits: hits.length ? [...prev.hits.slice(-4), ...hits] : prev.hits.slice(-4),
  })));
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
    arenaHud(world);

    const hero = world.find("kit-player")!;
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
      swings: r.swings,
      dashes: r.dashes,
      dashCharges: dash?.ok ? dash.value.charges : 0,
      shockwaves: r.shockwaves,
      shockwaveCharges: shock?.ok ? shock.value.charges : 0,
      pickups: r.pickups,
      statusTicks: r.statusTicks,
      attack: r.attack,
      aiDetections: r.aiDetections,
      aiNavPlans: r.aiNavPlans,
      telegraphs: r.telegraphs,
      rivalAttacks: r.rivalAttacks,
      health: Math.round(must(world.get(hero, og.Health)).value),
      ended: r.ended,
    };
  },
};
