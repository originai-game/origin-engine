import {
  og,
  defineComponent,
  defineResource,
  defineSystem,
  f32,
  u32,
  CHARACTER_JUMPED,
  CHARACTER_AIR_JUMPED,
  type Entity,
  type World,
} from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";
import { clamp, must, position, sound } from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { actionHeld, readMove, registerRigInput } from "./rig/input.ts";
import { attachRigCamera, rigCameraSystems, rigMeta, rigSetAimLead } from "./rig/rig.ts";
import { RunnerItemRow } from "./schema/items.ts";
import { INITIAL_HUD, runnerHud } from "./hud-state.ts";

export { RunnerItemRow } from "./schema/items.ts";

const FINISH_DISTANCE = 68;
const BASE_SPEED = 6.5;
const MAX_SPEED = 11.0;
const BOOST_MULT = 1.55;
const BOOST_TICKS = 45;
const SLIDE_TICKS = 34;
const LANE_WIDTH = 2.4;
const SHIELD_DURATION = 360;

const STAND_CAPSULE_H = 0.56;
const SLIDE_CAPSULE_H = 0.04;
const RADIUS_2D = 0.28;
const RADIUS_3D = 0.3;

const Hazard = defineComponent("RunnerHazard", {
  kind: u32(), // 1 = hurdle, 2 = beam, 3 = barrier
});

const Run = defineResource("RunnerRun", {
  distance: f32(),
  speed: f32(BASE_SPEED),
  laneIndex: u32(1), // 0 = left, 1 = center, 2 = right
  laneLatch: u32(1), // 0 = left held, 1 = neutral, 2 = right held
  laneSwitches: u32(),
  jumps: u32(),
  airJumps: u32(),
  slides: u32(),
  sliding: u32(),
  slideTicks: u32(),
  boostTicks: u32(),
  boosts: u32(),
  coins: u32(),
  pickups: u32(),
  score: u32(),
  shieldsGained: u32(),
  shieldsBroken: u32(),
  damageTaken: u32(),
  ended: u32(),
  hitSeq: u32(),
});

function findShieldStatus(world: World, hero: Entity): { entity: Entity; ticks: number } | null {
  const entities = world.resource(og.AbilityEntities);
  if (entities.ok) {
    for (const s of entities.value.statuses) {
      if (!world.alive(s)) continue;
      const p = world.get(s, og.Parent);
      const st = world.get(s, og.Status);
      if (p.ok && p.value.entity === hero && st.ok && st.value.kind === "shield") {
        return { entity: s, ticks: st.value.ticks };
      }
    }
  }
  const named = world.find("kit-shield-status");
  if (named !== null && world.alive(named)) {
    const st = world.get(named, og.Status);
    if (st.ok && st.value.kind === "shield") {
      return { entity: named, ticks: st.value.ticks };
    }
  }
  return null;
}

function applyHazardImpact(
  world: World,
  hero: Entity,
  source: Entity | null,
  tick: number,
  bypassInvuln: boolean,
  r: { shieldsBroken: number; damageTaken: number; hitSeq: number },
  hits: DamageHit[],
) {
  const hurt = must(world.get(hero, og.Hurt));
  if (!bypassInvuln && tick < hurt.invulnerableUntil) return;

  const p = position(world, hero);
  const shield = findShieldStatus(world, hero);
  if (shield !== null) {
    must(world.despawn(shield.entity));
    must(world.set(hero, og.Hurt, { invulnerableUntil: tick + 30 }));
    r.shieldsBroken++;
    r.hitSeq++;
    og.camera.shake(world, 0.24);
    sound(world);
    hits.push({
      id: `shield-${r.hitSeq}`,
      entity: 0,
      at: `${p.x.toFixed(2)} ${(p.y + 0.95).toFixed(2)} ${p.z.toFixed(2)}`,
      amount: 0,
      kind: "heal",
    });
    og.assert.reachable("shield absorbed hit");
    return;
  }

  const dealt = og.combat.damage(world, {
    target: hero,
    amount: 1,
    ...(source !== null ? { source } : {}),
    point: p,
    bypassInvulnerability: bypassInvuln,
  });
  if (dealt.ok && dealt.value) {
    r.damageTaken++;
    r.hitSeq++;
    og.camera.shake(world, 0.34);
    og.time.hitStop(world, 2);
    sound(world);
    hits.push({
      id: `hit-${r.hitSeq}`,
      entity: 0,
      at: `${p.x.toFixed(2)} ${(p.y + 0.95).toFixed(2)} ${p.z.toFixed(2)}`,
      amount: 1,
      kind: "crit",
    });
    og.assert.reachable("runner took damage");
  }
}

const Play = defineSystem("KitRunner", {
  state: "session",
  value: "playing",
  after: ["og.combat", "og.inventory", "og.abilities"],
  reads: [
    og.Input,
    og.OrbitCamera,
    og.FirstPersonCamera,
    og.Container,
    og.ItemStack,
    og.CharacterEvent,
    og.SensorEntered,
    og.PickedUp,
    og.Damaged,
    og.Died,
    og.AbilityUsed,
    og.AbilityEntities,
    Hazard,
  ],
  writes: [
    Run,
    og.PlatformerController,
    og.CharacterController,
    og.Transform,
    og.Collider,
    og.Sprite,
    og.Parent,
    og.Health,
    og.Hurt,
    og.Damaged,
    og.Died,
    og.Ability,
    og.Status,
    og.Follow2D,
    ShellAction,
  ],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  const is2d = world.has(hero, og.PlatformerController);
  const boostEntity = world.find("kit-player/ability-boost");

  // Handle sprint boost og.Ability activation.
  for (const used of world.events(og.AbilityUsed)) {
    if (used.owner === hero && used.ability === boostEntity) {
      r.boostTicks = BOOST_TICKS;
      r.boosts++;
      const hurt = must(world.get(hero, og.Hurt));
      must(world.set(hero, og.Hurt, {
        invulnerableUntil: Math.max(hurt.invulnerableUntil, time.tick + BOOST_TICKS),
      }));
      og.camera.shake(world, 0.16);
      sound(world);
      og.assert.reachable("runner boosted");
    }
  }

  // Handle data-driven pickups collected via og.Pickup + og.Collector into og.Container.
  const coinRow = must(og.table.row(world, "base/kit/tables/items", "coin"));
  const energyRow = must(og.table.row(world, "base/kit/tables/items", "energy"));
  const shieldRow = must(og.table.row(world, "base/kit/tables/items", "shield"));
  const hits: DamageHit[] = [];

  for (const picked of world.events(og.PickedUp)) {
    if (picked.collector !== hero) continue;
    const info = must(og.table.get(world, picked.item, RunnerItemRow));
    r.pickups += picked.count;
    r.score += info.score * picked.count;
    sound(world);

    if (picked.item === coinRow) {
      r.coins += picked.count;
      og.assert.reachable("coin collected");
    } else if (picked.item === energyRow) {
      if (boostEntity !== null) {
        const ab = must(world.get(boostEntity, og.Ability));
        if (ab.charges < ab.maxCharges) {
          must(world.set(boostEntity, og.Ability, { charges: Math.min(ab.maxCharges, ab.charges + 1) }));
        } else if (r.boostTicks > 0) {
          r.boostTicks += Math.round(info.boostRefill / 2);
        }
      }
      og.assert.reachable("energy collected");
    } else if (picked.item === shieldRow) {
      const st = must(world.spawn({ name: "kit-shield-status", parent: hero, bare: true }));
      must(world.insert(st, og.Status, {
        kind: "shield",
        stacking: "refresh",
        ticks: info.shieldTicks || SHIELD_DURATION,
        stacks: 1,
        maxStacks: 1,
        strength: 1,
      }));
      r.shieldsGained++;
      og.assert.reachable("shield collected");
    }
  }

  // Read directional & action inputs.
  const rawMove = readMove(world);
  const wantsJump = actionHeld(world, "kit.jump") || rawMove.y > 0.55;
  const wantsSlide = actionHeld(world, "kit.slide") || rawMove.y < -0.55;

  // Slide / duck posture using og.physics.resizeCharacter.
  if (wantsSlide) {
    r.slideTicks = SLIDE_TICKS;
  } else if (r.slideTicks > 0) {
    r.slideTicks--;
  }

  const radius = is2d ? RADIUS_2D : RADIUS_3D;
  if (r.slideTicks > 0 && !r.sliding) {
    const resized = og.physics.resizeCharacter(world, hero, SLIDE_CAPSULE_H, radius);
    if (resized.ok && resized.value) {
      r.sliding = 1;
      r.slides++;
      if (is2d) {
        must(world.set(hero, og.Sprite, { height: 0.6, anchor: { x: 0.5, y: 0.933 } }));
      } else {
        must(world.set(hero, og.Transform, {
          quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -0.68),
        }));
      }
      sound(world);
      og.assert.reachable("runner slid");
    }
  } else if (r.slideTicks === 0 && r.sliding) {
    const resized = og.physics.resizeCharacter(world, hero, STAND_CAPSULE_H, radius);
    if (resized.ok && resized.value) {
      r.sliding = 0;
      if (is2d) {
        must(world.set(hero, og.Sprite, { height: 1.12, anchor: { x: 0.5, y: 0.5 } }));
      } else {
        must(world.set(hero, og.Transform, { quaternion: { x: 0, y: 0, z: 0, w: 1 } }));
      }
    }
  }

  // Escalate cruise speed smoothly with distance covered.
  const heroPos = position(world, hero);
  const rawDist = is2d ? Math.max(0, heroPos.x) : Math.max(0, -heroPos.z);
  r.distance = Math.max(r.distance, rawDist);
  const progress = clamp(r.distance / FINISH_DISTANCE, 0, 1);
  const cruiseSpeed = BASE_SPEED + (MAX_SPEED - BASE_SPEED) * progress;
  const targetSpeed = r.boostTicks > 0 ? cruiseSpeed * BOOST_MULT : cruiseSpeed;
  r.speed = targetSpeed;
  if (r.boostTicks > 0) r.boostTicks--;

  if (is2d) {
    must(world.set(hero, og.PlatformerController, {
      run: 1,
      jump: wantsJump,
      down: false,
      maxSpeed: targetSpeed,
    }));
    rigSetAimLead(world, hero, 2.8, 0.25, 0);
  } else {
    // 3-lane edge-triggered switching via kit.move.x (A/D, Left/Right, stick, D-pad).
    if (rawMove.x < -0.45 && r.laneLatch !== 0) {
      if (r.laneIndex > 0) {
        r.laneIndex--;
        r.laneSwitches++;
        sound(world);
        og.assert.reachable("runner switched lane");
      }
      r.laneLatch = 0;
    } else if (rawMove.x > 0.45 && r.laneLatch !== 2) {
      if (r.laneIndex < 2) {
        r.laneIndex++;
        r.laneSwitches++;
        sound(world);
        og.assert.reachable("runner switched lane");
      }
      r.laneLatch = 2;
    } else if (Math.abs(rawMove.x) <= 0.35) {
      r.laneLatch = 1;
    }

    const targetX = (r.laneIndex - 1) * LANE_WIDTH;
    const dx = targetX - heroPos.x;
    const vx = Math.abs(dx) < 0.04 ? 0 : clamp(dx * 16, -12, 12);
    must(world.set(hero, og.CharacterController, {
      move: { x: vx, y: 0, z: -targetSpeed },
      jump: wantsJump,
    }));
  }

  // Track jump and double-jump events from controller physics.
  for (const e of world.events(og.CharacterEvent)) {
    if (e.entity !== hero) continue;
    if (e.kind === CHARACTER_JUMPED || e.kind === CHARACTER_AIR_JUMPED) {
      r.jumps++;
      if (e.kind === CHARACTER_AIR_JUMPED) {
        r.airJumps++;
        og.assert.reachable("runner air jumped");
      }
      sound(world);
      og.assert.reachable("runner jumped");
    }
  }

  // Handle hazard sensor collisions.
  for (const ev of world.events(og.SensorEntered)) {
    if (ev.other !== hero || !world.alive(ev.sensor) || !world.has(ev.sensor, Hazard)) continue;
    applyHazardImpact(world, hero, ev.sensor, time.tick, false, r, hits);
  }

  // Handle 2D pit falls: damage (or shield absorb) and place runner safely on the next deck.
  if (is2d && heroPos.y < -3.6) {
    applyHazardImpact(world, hero, null, time.tick, true, r, hits);
    const hpAfterFall = must(world.get(hero, og.Health));
    if (hpAfterFall.value > 0) {
      const recoveryX = heroPos.x < 38 ? 29.8 : 51.8;
      must(world.set(hero, og.Transform, { position: { x: recoveryX, y: 0.9, z: 0 } }));
      must(world.set(hero, og.PlatformerController, { addVelocity: { x: 0, y: 0 } }));
    }
  }

  const healthComp = must(world.get(hero, og.Health));
  const health = Math.max(0, Math.round(healthComp.value));
  const healthMax = Math.max(1, Math.round(healthComp.max || 3));
  const totalScore = r.score + Math.floor(r.distance) * 10;

  // Check victory / game-over outcomes.
  if (health <= 0) {
    r.ended = 2;
    og.assert.reachable("runner defeated");
    finishKitRun(world, {
      won: false,
      title: "kit.runner.defeat",
      grade: "",
      score: totalScore,
      best: totalScore,
      stats: [
        { id: "distance", name: "kit.runner.stat.distance", value: Math.floor(r.distance), best: false },
        { id: "coins", name: "kit.runner.stat.coins", value: r.coins, best: false },
        { id: "boosts", name: "kit.runner.stat.boosts", value: r.boosts, best: false },
      ],
    });
  } else if (r.distance >= FINISH_DISTANCE) {
    r.ended = 1;
    og.assert.reachable("runner finished");
    const grade = health === healthMax && r.coins >= 5 ? "S" : health >= 2 ? "A" : "B";
    finishKitRun(world, {
      won: true,
      title: "kit.runner.victory",
      grade,
      score: totalScore,
      best: totalScore,
      stats: [
        { id: "score", name: "kit.runner.stat.score", value: totalScore, best: true },
        { id: "distance", name: "kit.runner.stat.distance", value: FINISH_DISTANCE, best: false },
        { id: "coins", name: "kit.runner.stat.coins", value: r.coins, best: false },
        { id: "boosts", name: "kit.runner.stat.boosts", value: r.boosts, best: false },
      ],
    });
  }

  // Update HUD store.
  const boostComp = boostEntity !== null ? world.get(boostEntity, og.Ability) : null;
  const boost = boostComp?.ok ? boostComp.value : null;
  const boostLeft = boost && boost.charges < boost.maxCharges
    ? Math.max(0, boost.rechargeTicks - boost.rechargedTicks) / 60
    : 0;
  const boostTotal = boost ? boost.rechargeTicks / 60 : 3;
  const shield = findShieldStatus(world, hero);

  must(runnerHud(world).update((prev) => ({
    health,
    healthMax,
    distance: Math.min(FINISH_DISTANCE, Math.floor(r.distance)),
    finishDistance: FINISH_DISTANCE,
    progress: clamp(r.distance / FINISH_DISTANCE, 0, 1),
    speed: r.speed.toFixed(1),
    score: totalScore,
    coins: r.coins,
    boosting: r.boostTicks > 0,
    boostLeft,
    boostTotal,
    boostKey: og.input.glyph(world, "kit.boost")?.text ?? "E",
    shieldRemaining: shield ? clamp(shield.ticks / SHIELD_DURATION, 0, 1) : -1,
    shieldLabel: shield ? `${Math.ceil(shield.ticks / 60)}s` : "",
    hits: hits.length ? [...prev.hits.slice(-4), ...hits] : prev.hits.slice(-4),
  })));
});

export const kit = {
  resources: [Run],
  systems: [...rigCameraSystems, ...og.systems.abilities, ...og.systems.combat, ...og.systems.inventory, Play],
  start(world: World) {
    registerRigInput(world, [
      { name: "kit.jump", label: "Jump", bindings: [{ control: "Space" }, { control: "pad.a" }], bufferTicks: 8 },
      { name: "kit.slide", label: "Slide", bindings: [{ control: "KeyC" }, { control: "ControlLeft" }, { control: "pad.b" }] },
      { name: "kit.boost", label: "Sprint Boost", bindings: [{ control: "ShiftLeft" }, { control: "KeyE" }, { control: "pad.x" }], bufferTicks: 8 },
    ]);
    must(og.table.load(world, "base/kit/tables/items", RunnerItemRow));
    must(runnerHud(world).set(INITIAL_HUD));

    // Tag all authored hazard entities so SensorEntered identifies hazards cleanly.
    for (const [prefix, kind, count] of [
      ["hazard-hurdle-", 1, 8],
      ["hazard-beam-", 2, 4],
      ["hazard-barrier-", 3, 8],
    ] as const) {
      for (let i = 0; i < count; i++) {
        const e = world.find(`${prefix}${i}`);
        if (e !== null) must(world.insert(e, Hazard, { kind }));
      }
    }

    const hero = world.find("kit-player")!;
    attachRigCamera(world, hero, {
      height: 9.5,
      lookAhead: 2.6,
      fov: rigMeta.view === "isometric-2.5d" ? 38 : 54,
      distance: 7.4,
      azimuth: 0,
      polar: 1.18,
      eyeHeight: 1.15,
      shoulderX: 0,
      shoulderY: 0.65,
      offset: { x: 7.5, y: 10.5, z: 10.5 },
      lookOffset: { x: 0, y: 0.6, z: -4.5 },
    });
  },
  commands: {},
  facts(world: World) {
    const r = must(world.resource(Run));
    const hero = world.find("kit-player")!;
    const hp = world.get(hero, og.Health);
    const boostEntity = world.find("kit-player/ability-boost");
    const boost = boostEntity !== null ? world.get(boostEntity, og.Ability) : null;
    const shield = findShieldStatus(world, hero);
    return {
      distance: r.distance,
      speed: r.speed,
      laneIndex: r.laneIndex,
      laneSwitches: r.laneSwitches,
      jumps: r.jumps,
      airJumps: r.airJumps,
      slides: r.slides,
      boosts: r.boosts,
      boostCharges: boost?.ok ? boost.value.charges : 0,
      coins: r.coins,
      pickups: r.pickups,
      score: r.score,
      shieldsGained: r.shieldsGained,
      shieldsBroken: r.shieldsBroken,
      shieldActive: shield !== null ? 1 : 0,
      damageTaken: r.damageTaken,
      health: hp.ok ? Math.round(hp.value.value) : 0,
      ended: r.ended,
      platformer2d: world.has(hero, og.PlatformerController) ? 1 : 0,
    };
  },
};
