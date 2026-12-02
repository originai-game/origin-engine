import {
  og,
  math,
  defineEvent,
  defineResource,
  defineSystem,
  f32,
  str,
  u32,
  CHARACTER_JUMPED,
  CHARACTER_AIR_JUMPED,
  CHARACTER_LANDED,
  type Entity,
  type World,
} from "@origingame/engine";
import {
  clamp,
  formatWorldPoint,
  loadBestScore,
  must,
  playSfx,
  pollBestScore,
  position,
  pushDamageNumber,
  saveBestScore,
  spawnVfx,
  stepDamageNumbers,
  type PushDamageNumberInput,
} from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { actionHeld, readMove, registerRigInput } from "./rig/input.ts";
import { attachRigCamera, rigCameraSystems, rigMeta, rigSetAimLead } from "./rig/rig.ts";
import { RunnerItemRow } from "./schema/items.ts";
import { INITIAL_HUD, runnerHud } from "./hud-state.ts";
import {
  ChunkMember,
  CoinTag,
  FINISH_DISTANCE,
  Hazard,
  LANE_WIDTH,
  TrackDeck,
  find2dRecoveryX,
  liveChunkMembers,
  maintainCourseChunks,
  preloadChunkPrefabs,
} from "./chunks.ts";

export { RunnerItemRow } from "./schema/items.ts";

const BEST_SCORE_KEY = "kit.runner.best";
const BASE_SPEED = 7.0;
const MAX_SPEED = 13.5;
const BOOST_MULT = 1.5;
const BOOST_TICKS = 48;
const SLIDE_TICKS = 34;
const SHIELD_DURATION = 360;
const MAGNET_DURATION = 420;
const MAGNET_RADIUS = 6.2;
const COMBO_WINDOW_TICKS = 180;
const PARALLAX_TILE_W = 40;

const STAND_CAPSULE_H = 0.56;
const SLIDE_CAPSULE_H = 0.04;
const RADIUS_2D = 0.28;
const RADIUS_3D = 0.3;

const RunnerUiEvent = defineEvent("RunnerUiEvent", {
  action: str(32),
  value: str(32),
});

export function sendRunnerUi(world: World, action: string, value = ""): void {
  world.emit(RunnerUiEvent, { action, value });
}

const Run = defineResource("RunnerRun", {
  tick: u32(),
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
  coinStreak: u32(),
  pickups: u32(),
  score: u32(),
  nearMisses: u32(),
  comboCount: u32(),
  comboWindow: u32(),
  shieldsGained: u32(),
  shieldsBroken: u32(),
  magnetsGained: u32(),
  magnetPulls: u32(),
  damageTaken: u32(),
  hitFlashSeq: u32(),
  hitSeq: u32(),
  nextChunk: u32(),
  lastPattern: u32(99),
  chunksSpawned: u32(),
  chunksRecycled: u32(),
  finishSpawned: u32(),
  minEntityId: u32(),
  nextEntityId: u32(),
  bestScore: u32(),
  bestReq: u32(),
  bestLoaded: u32(),
  ended: u32(),
});

function resolveHazardEntity(world: World, sensor: Entity): Entity | null {
  if (!world.alive(sensor)) return null;
  if (world.has(sensor, Hazard)) return sensor;
  const p = world.get(sensor, og.Parent);
  if (p.ok && world.alive(p.value.entity) && world.has(p.value.entity, Hazard)) {
    return p.value.entity;
  }
  return null;
}

function findStatus(world: World, hero: Entity, kind: string): { entity: Entity; ticks: number } | null {
  const entities = world.resource(og.AbilityEntities);
  if (entities.ok) {
    for (const s of entities.value.statuses) {
      if (!world.alive(s)) continue;
      const p = world.get(s, og.Parent);
      const st = world.get(s, og.Status);
      if (p.ok && p.value.entity === hero && st.ok && st.value.kind === kind) {
        return { entity: s, ticks: st.value.ticks };
      }
    }
  }
  const named = world.find(`kit-${kind}-status`);
  if (named !== null && world.alive(named)) {
    const st = world.get(named, og.Status);
    if (st.ok && st.value.kind === kind) {
      return { entity: named, ticks: st.value.ticks };
    }
  }
  return null;
}

function grantStatus(world: World, hero: Entity, kind: "shield" | "magnet", ticks: number): void {
  const existing = findStatus(world, hero, kind);
  if (existing !== null) {
    must(world.set(existing.entity, og.Status, { ticks }));
    return;
  }
  const st = must(world.spawn({ parent: hero, bare: true }));
  must(world.insert(st, og.Status, {
    kind,
    stacking: "refresh",
    ticks,
    stacks: 1,
    maxStacks: 1,
    strength: 1,
  }));
}

function pitchRollQuat(pitch: number, roll: number) {
  const cx = math.cos(pitch * 0.5);
  const sx = math.sin(pitch * 0.5);
  const cz = math.cos(roll * 0.5);
  const sz = math.sin(roll * 0.5);
  return { x: sx * cz, y: sx * sz, z: cx * sz, w: cx * cz };
}

function update2dParallax(world: World): void {
  const camX = must(world.resource(og.Camera)).position.x;
  const sky = world.find("kit-backdrop/sky-layer");
  if (sky !== null) {
    must(world.set(sky, og.Transform, { position: { x: camX, y: 1.5, z: -9 } }));
  }

  const layers: ReadonlyArray<readonly [string, string, number, number]> = [
    ["kit-backdrop/far-hills-0", "kit-backdrop/far-hills-1", 0.16, -7],
    ["kit-backdrop/mid-skyline-0", "kit-backdrop/mid-skyline-1", 0.36, -5],
    ["kit-backdrop/near-pillars-0", "kit-backdrop/near-pillars-1", 0.64, -2.5],
  ];
  for (const [n0, n1, factor, z] of layers) {
    const e0 = world.find(n0);
    const e1 = world.find(n1);
    const phase = ((camX * factor) % PARALLAX_TILE_W + PARALLAX_TILE_W) % PARALLAX_TILE_W;
    const x0 = camX - phase;
    if (e0 !== null) must(world.set(e0, og.Transform, { position: { x: x0, y: 0, z } }));
    if (e1 !== null) must(world.set(e1, og.Transform, { position: { x: x0 + PARALLAX_TILE_W, y: 0, z } }));
  }
}

function applyHazardImpact(
  world: World,
  hero: Entity,
  source: Entity | null,
  tick: number,
  bypassInvuln: boolean,
  r: {
    shieldsBroken: number;
    damageTaken: number;
    hitSeq: number;
    hitFlashSeq: number;
    comboCount: number;
    comboWindow: number;
    coinStreak: number;
  },
  newHits: PushDamageNumberInput[],
): boolean {
  const hurt = must(world.get(hero, og.Hurt));
  if (!bypassInvuln && tick < hurt.invulnerableUntil) return false;

  const p = position(world, hero);
  const above = { x: p.x, y: p.y + 0.95, z: p.z };
  const shield = findStatus(world, hero, "shield");
  if (shield !== null) {
    must(world.despawn(shield.entity));
    must(world.set(hero, og.Hurt, { invulnerableUntil: tick + 30 }));
    r.shieldsBroken++;
    r.hitSeq++;
    og.camera.shake(world, 0.24);
    playSfx(world, "shield", { pitch: 0.9 });
    spawnVfx(world, "burst-ring", p, { tint: { r: 0.2, g: 0.92, b: 0.68 }, scale: 1.3 });
    newHits.push({
      id: `shield-${r.hitSeq}`,
      at: formatWorldPoint(above),
      amount: 1,
      kind: "shield",
    });
    og.assert.reachable("shield absorbed hit");
    return true;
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
    r.hitFlashSeq++;
    r.comboCount = 0;
    r.comboWindow = 0;
    r.coinStreak = 0;
    og.camera.shake(world, 0.34);
    og.time.hitStop(world, 2);
    playSfx(world, "hurt");
    spawnVfx(world, "hit-spark", p, { tint: { r: 1.0, g: 0.32, b: 0.22 }, scale: 1.15 });
    newHits.push({
      id: `hit-${r.hitSeq}`,
      at: formatWorldPoint(above),
      amount: 1,
    });
    og.assert.reachable("runner took damage");
    return true;
  }
  return false;
}

const ChunkStream = defineSystem("KitRunnerChunks", {
  state: "session",
  value: "playing",
  before: ["og.pickups"],
  reads: [og.PlatformerController, og.Transform],
  writes: [
    Run,
    Hazard,
    ChunkMember,
    TrackDeck,
    CoinTag,
    og.Rng,
    og.Transform,
    og.Collider,
    og.Sprite,
    og.Pickup,
    og.ItemStack,
  ],
}, (_q, _time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;
  const is2d = world.has(hero, og.PlatformerController);
  const heroPos = position(world, hero);
  const rawDist = is2d ? Math.max(0, heroPos.x) : Math.max(0, -heroPos.z);
  r.distance = Math.max(r.distance, rawDist);
  maintainCourseChunks(world, is2d, r.distance, r);
});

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
    og.InventoryEntities,
    og.CharacterEvent,
    og.SensorEntered,
    og.PickedUp,
    og.Damaged,
    og.Died,
    og.AbilityEntities,
    ChunkMember,
    TrackDeck,
    CoinTag,
    RunnerUiEvent,
  ],
  writes: [
    Run,
    Hazard,
    og.Camera,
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
    og.AbilityUsed,
    og.Status,
    og.Follow2D,
    og.FollowCamera,
    og.Vfx,
    ShellAction,
  ],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  r.tick++;
  const dt = time.scaledDt;
  const is2d = world.has(hero, og.PlatformerController);
  const boostEntity = world.find("kit-player/ability-boost");
  const newHits: PushDamageNumberInput[] = [];

  // Async platform store load for persisted best score.
  if (!r.bestLoaded) {
    if (r.bestReq === 0) {
      r.bestReq = loadBestScore(world, BEST_SCORE_KEY);
      if (r.bestReq === 0) r.bestLoaded = 1;
    } else {
      const polled = pollBestScore(world, r.bestReq, r.bestScore);
      if (polled.done) {
        r.bestScore = polled.best;
        r.bestLoaded = 1;
      }
    }
  }

  // Handle AbilityBar click/tap events cleanly via og.abilities.use.
  for (const uiEv of world.events(RunnerUiEvent)) {
    if (uiEv.action === "cast-ability" && uiEv.value === "boost") {
      if (boostEntity !== null && og.abilities.ready(world, boostEntity)) {
        must(og.abilities.use(world, boostEntity));
      }
    }
  }

  // Handle sprint boost og.Ability activation (keyboard, gamepad, touch, or AbilityBar click).
  for (const used of world.events(og.AbilityUsed)) {
    if (used.owner === hero && used.ability === boostEntity) {
      r.boostTicks = BOOST_TICKS;
      r.boosts++;
      const hurt = must(world.get(hero, og.Hurt));
      must(world.set(hero, og.Hurt, {
        invulnerableUntil: Math.max(hurt.invulnerableUntil, time.tick + BOOST_TICKS),
      }));
      og.camera.shake(world, 0.16);
      playSfx(world, "dash", { pitch: 1.1 });
      spawnVfx(world, "burst-ring", position(world, hero), {
        tint: { r: 0.16, g: 0.86, b: 1.0 },
        scale: 1.35,
      });
      og.assert.reachable("runner boosted");
    }
  }

  // Tick combo window decay.
  if (r.comboWindow > 0) {
    r.comboWindow--;
    if (r.comboWindow === 0) {
      r.comboCount = 0;
      r.coinStreak = 0;
    }
  }

  // Handle data-driven pickups collected via og.Pickup + og.Collector into og.Container.
  const coinRow = must(og.table.row(world, "base/kit/tables/items", "coin"));
  const energyRow = must(og.table.row(world, "base/kit/tables/items", "energy"));
  const shieldRow = must(og.table.row(world, "base/kit/tables/items", "shield"));
  const magnetRow = must(og.table.row(world, "base/kit/tables/items", "magnet"));

  for (const picked of world.events(og.PickedUp)) {
    if (picked.collector !== hero) continue;
    const info = must(og.table.get(world, picked.item, RunnerItemRow));
    const p = position(world, hero);
    r.pickups += picked.count;

    if (picked.item === coinRow) {
      r.coins += picked.count;
      r.coinStreak += picked.count;
      const mult = r.comboCount >= 3 ? 2 : 1;
      r.score += info.score * picked.count * mult;
      playSfx(world, "coin", { combo: r.coinStreak });
      spawnVfx(world, "pickup-burst", p, { tint: { r: 1.0, g: 0.82, b: 0.2 }, scale: 0.85 });
      og.assert.reachable("coin collected");
    } else if (picked.item === energyRow) {
      r.score += info.score * picked.count;
      if (boostEntity !== null) {
        const ab = must(world.get(boostEntity, og.Ability));
        if (ab.charges < ab.maxCharges) {
          must(world.set(boostEntity, og.Ability, { charges: Math.min(ab.maxCharges, ab.charges + 1) }));
        } else if (r.boostTicks > 0) {
          r.boostTicks += Math.round(info.boostRefill / 2);
        }
      }
      playSfx(world, "pickup", { pitch: 1.15 });
      spawnVfx(world, "pickup-burst", p, { tint: { r: 0.14, g: 0.88, b: 1.0 }, scale: 1.0 });
      og.assert.reachable("energy collected");
    } else if (picked.item === shieldRow) {
      r.score += info.score * picked.count;
      grantStatus(world, hero, "shield", info.shieldTicks || SHIELD_DURATION);
      r.shieldsGained++;
      playSfx(world, "shield", { pitch: 1.15 });
      spawnVfx(world, "pickup-burst", p, { tint: { r: 0.18, g: 0.88, b: 0.56 }, scale: 1.1 });
      og.assert.reachable("shield collected");
    } else if (picked.item === magnetRow) {
      r.score += info.score * picked.count;
      grantStatus(world, hero, "magnet", info.magnetTicks || MAGNET_DURATION);
      r.magnetsGained++;
      playSfx(world, "pickup", { pitch: 1.32 });
      spawnVfx(world, "burst-ring", p, { tint: { r: 0.88, g: 0.30, b: 0.82 }, scale: 1.15 });
      og.assert.reachable("magnet collected");
    }
  }

  // Read directional & action inputs.
  const rawMove = readMove(world);
  const wantsJump = actionHeld(world, "kit.jump") || rawMove.y > 0.55;
  const wantsSlide = !wantsJump && (actionHeld(world, "kit.slide") || rawMove.y < -0.55);

  // Slide / duck posture using og.physics.resizeCharacter (with clean jump air-cancel!).
  if (wantsJump && r.slideTicks > 0) {
    r.slideTicks = 0;
  } else if (wantsSlide) {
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
        const vis = world.find("kit-player/visual");
        if (vis !== null) {
          must(world.set(vis, og.Transform, {
            position: { x: 0, y: -0.26, z: 0 },
            scale: { x: 1.18, y: 0.52, z: 1 },
          }));
        }
      }
      playSfx(world, "dash", { pitch: 0.78, gain: 0.72 });
      og.assert.reachable("runner slid");
    }
  } else if (r.slideTicks === 0 && r.sliding) {
    const resized = og.physics.resizeCharacter(world, hero, STAND_CAPSULE_H, radius);
    if (resized.ok && resized.value) {
      r.sliding = 0;
      if (is2d) {
        const vis = world.find("kit-player/visual");
        if (vis !== null) {
          must(world.set(vis, og.Transform, {
            position: { x: 0, y: 0, z: 0 },
            scale: { x: 1, y: 1, z: 1 },
          }));
        }
      }
    }
  }

  // Escalate cruise speed smoothly with distance covered (chunks streamed/recycled in ChunkStream).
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
    rigSetAimLead(world, hero, r.boostTicks > 0 ? 3.5 : 2.6, 0.25, 0);
    update2dParallax(world);
  } else {
    // 3-lane edge-triggered switching via kit.move.x (A/D, Left/Right, stick, D-pad).
    if (rawMove.x < -0.45 && r.laneLatch !== 0) {
      if (r.laneIndex > 0) {
        r.laneIndex--;
        r.laneSwitches++;
        playSfx(world, "dash", { pitch: 1.45, gain: 0.52 });
        og.assert.reachable("runner switched lane");
      }
      r.laneLatch = 0;
    } else if (rawMove.x > 0.45 && r.laneLatch !== 2) {
      if (r.laneIndex < 2) {
        r.laneIndex++;
        r.laneSwitches++;
        playSfx(world, "dash", { pitch: 1.52, gain: 0.52 });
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

    // Subtle 3D athletic lean + lane-switch banking tilt + slide pitch.
    const pitch = r.sliding ? -0.68 : r.boostTicks > 0 ? 0.16 : 0.05;
    const roll = clamp(-dx * 0.22, -0.34, 0.34) * (r.sliding ? 0.4 : 1);
    must(world.set(hero, og.Transform, { quaternion: pitchRollQuat(pitch, roll) }));

    // Crisp boost FOV punch on perspective 3D / 2.5D cameras.
    const cam = must(world.resource(og.Camera));
    const baseFov = rigMeta.view === "isometric-2.5d" ? 38 : 56;
    const wantFov = r.boostTicks > 0 ? baseFov + (rigMeta.view === "isometric-2.5d" ? 5 : 10) : baseFov;
    cam.fov = cam.fov + (wantFov - cam.fov) * clamp(dt * 9, 0, 1);
  }

  // Active Coin Magnet status: smoothly pull nearby live coins toward the runner.
  const members = liveChunkMembers(world, r);
  const magnet = findStatus(world, hero, "magnet");
  if (magnet !== null && dt > 0) {
    const pullSpeed = targetSpeed + 14;
    const pullStep = pullSpeed * dt;
    const radiusSq = MAGNET_RADIUS * MAGNET_RADIUS;
    const coinsToPull: Array<{ e: Entity; pos: { x: number; y: number; z: number } }> = [];
    const inv = world.resource(og.InventoryEntities);
    if (inv.ok) {
      for (const pe of inv.value.pickups) {
        if (!world.alive(pe)) continue;
        const parentRes = world.get(pe, og.Parent);
        const target = parentRes.ok && world.alive(parentRes.value.entity) && world.has(parentRes.value.entity, CoinTag)
          ? parentRes.value.entity
          : world.has(pe, CoinTag)
            ? pe
            : null;
        if (target === null) continue;
        const tfRes = world.get(target, og.Transform);
        if (!tfRes.ok) continue;
        const tf = tfRes.value;
        const dx = heroPos.x - tf.position.x;
        const dy = (heroPos.y + 0.15) - tf.position.y;
        const dz = heroPos.z - tf.position.z;
        const dSq = dx * dx + dy * dy + dz * dz;
        if (dSq > 0.01 && dSq <= radiusSq) {
          const dist = math.sqrt(dSq);
          const step = Math.min(dist, pullStep);
          coinsToPull.push({
            e: target,
            pos: {
              x: tf.position.x + (dx / dist) * step,
              y: tf.position.y + (dy / dist) * step,
              z: tf.position.z + (dz / dist) * step,
            },
          });
        }
      }
    }
    for (const c of coinsToPull) {
      must(world.set(c.e, og.Transform, { position: c.pos }));
      r.magnetPulls++;
      og.assert.reachable("magnet pulled coin");
    }
  }

  // Track jump, double-jump, and landing events from controller physics.
  for (const e of world.events(og.CharacterEvent)) {
    if (e.entity !== hero) continue;
    if (e.kind === CHARACTER_JUMPED || e.kind === CHARACTER_AIR_JUMPED) {
      r.jumps++;
      if (e.kind === CHARACTER_AIR_JUMPED) {
        r.airJumps++;
        playSfx(world, "jump", { pitch: 1.24 });
        spawnVfx(world, "burst-ring", heroPos, { tint: { r: 0.72, g: 0.90, b: 1.0 }, scale: 0.65 });
        og.assert.reachable("runner air jumped");
      } else {
        playSfx(world, "jump");
      }
      og.assert.reachable("runner jumped");
    } else if (e.kind === CHARACTER_LANDED) {
      playSfx(world, "land", { gain: 0.75 });
      spawnVfx(world, "hit-spark", { x: heroPos.x, y: heroPos.y - 0.35, z: heroPos.z }, {
        tint: { r: 0.88, g: 0.92, b: 0.98 },
        scale: 0.55,
      });
    }
  }

  // Handle hazard sensor collisions (prefab colliders live on the child of the ChunkMember root).
  let impactedThisTick = false;
  for (const ev of world.events(og.SensorEntered)) {
    if (ev.other !== hero) continue;
    const hazardRoot = resolveHazardEntity(world, ev.sensor);
    if (hazardRoot === null) continue;
    if (applyHazardImpact(world, hero, hazardRoot, time.tick, false, r, newHits)) {
      impactedThisTick = true;
    }
  }

  // Handle 2D pit falls: damage (or shield absorb) and place runner safely on the next upcoming deck.
  if (is2d && heroPos.y < -3.6) {
    if (applyHazardImpact(world, hero, null, time.tick, true, r, newHits)) {
      impactedThisTick = true;
    }
    const hpAfterFall = must(world.get(hero, og.Health));
    if (hpAfterFall.value > 0) {
      const recoveryX = find2dRecoveryX(world, r, heroPos.x);
      must(world.set(hero, og.Transform, { position: { x: recoveryX, y: 0.9, z: 0 } }));
      must(world.set(hero, og.PlatformerController, { addVelocity: { x: 0, y: 0 } }));
    }
  }

  // Near-miss bonus: cleanly clearing a hazard closely awards combo + bonus points + chime!
  if (!impactedThisTick) {
    const hurtComp = must(world.get(hero, og.Hurt));
    const recentlyHurt = r.boostTicks === 0 && time.tick < hurtComp.invulnerableUntil;
    if (!recentlyHurt) {
      const toMark: Entity[] = [];
      for (const he of members) {
        if (!world.has(he, Hazard)) continue;
        const hazRes = world.get(he, Hazard);
        const htfRes = world.get(he, og.Transform);
        if (!hazRes.ok || !htfRes.ok) continue;
        const haz = hazRes.value;
        if (haz.nearMissed !== 0) continue;
        const hp = htfRes.value.position;
        if (is2d) {
          const passed = heroPos.x - hp.x;
          if (passed > 0.45 && passed < 2.2) {
            const clearedHurdle = haz.kind === 1 && heroPos.y > 0.72;
            const clearedBeam = haz.kind === 2 && (r.sliding > 0 || heroPos.y < 0.75);
            if (clearedHurdle || clearedBeam) toMark.push(he);
          }
        } else {
          const passed = -heroPos.z - -hp.z;
          if (passed > 0.5 && passed < 2.4) {
            const dx = Math.abs(heroPos.x - hp.x);
            const clearedHurdle =
              haz.kind === 1 && ((dx < 1.35 && heroPos.y > 0.7) || (dx >= 1.35 && dx < 2.95));
            const clearedBeam = haz.kind === 2 && (r.sliding > 0 || heroPos.y < 0.75);
            const clearedBarrier = haz.kind === 3 && dx > 0.9 && dx < 2.95;
            if (clearedHurdle || clearedBeam || clearedBarrier) toMark.push(he);
          }
        }
      }
      for (const he of toMark) {
        const haz = must(world.get(he, Hazard));
        must(world.set(he, Hazard, { kind: haz.kind, nearMissed: 1 }));
        r.nearMisses++;
        r.comboCount++;
        r.comboWindow = COMBO_WINDOW_TICKS;
        r.hitSeq++;
        const mult = r.comboCount >= 3 ? 2 : 1;
        const bonus = 50 * mult;
        r.score += bonus;
        playSfx(world, "accent", { combo: r.comboCount, gain: 0.85 });
        spawnVfx(world, "burst-ring", heroPos, {
          tint: { r: 1.0, g: 0.84, b: 0.24 },
          scale: 0.9,
        });
        newHits.push({
          id: `nm-${r.hitSeq}`,
          at: formatWorldPoint({ x: heroPos.x, y: heroPos.y + 1.15, z: heroPos.z }),
          amount: bonus,
          kind: "heal",
          color: "#fbbf24",
        });
        og.assert.reachable("runner near miss");
      }
    }
  }

  const healthComp = must(world.get(hero, og.Health));
  const health = Math.max(0, Math.round(healthComp.value));
  const healthMax = Math.max(1, Math.round(healthComp.max || 3));
  const totalScore = r.score + Math.floor(r.distance) * 10;

  // Check victory / game-over outcomes and persist high score.
  if (health <= 0) {
    r.ended = 2;
    const saved = saveBestScore(world, totalScore, r.bestScore, BEST_SCORE_KEY);
    r.bestScore = saved.best;
    playSfx(world, "lose");
    og.assert.reachable("runner defeated");
    finishKitRun(world, {
      won: false,
      title: "kit.runner.defeat",
      grade: "",
      score: totalScore,
      best: saved.best,
      stats: [
        { id: "distance", name: "kit.runner.stat.distance", value: Math.floor(r.distance), best: false },
        { id: "coins", name: "kit.runner.stat.coins", value: r.coins, best: false },
        { id: "nearMisses", name: "kit.runner.stat.nearMisses", value: r.nearMisses, best: false },
        { id: "boosts", name: "kit.runner.stat.boosts", value: r.boosts, best: false },
      ],
    });
  } else if (r.distance >= FINISH_DISTANCE) {
    r.ended = 1;
    const saved = saveBestScore(world, totalScore, r.bestScore, BEST_SCORE_KEY);
    r.bestScore = saved.best;
    playSfx(world, "win");
    spawnVfx(world, "burst-ring", heroPos, {
      tint: { r: 0.22, g: 0.94, b: 0.62 },
      scale: 1.8,
    });
    og.assert.reachable("runner finished");
    const grade = health === healthMax && r.coins >= 8 ? "S" : health >= 2 ? "A" : "B";
    finishKitRun(world, {
      won: true,
      title: "kit.runner.victory",
      grade,
      score: totalScore,
      best: saved.best,
      stats: [
        { id: "score", name: "kit.runner.stat.score", value: totalScore, best: saved.isNewBest },
        { id: "distance", name: "kit.runner.stat.distance", value: FINISH_DISTANCE, best: false },
        { id: "coins", name: "kit.runner.stat.coins", value: r.coins, best: false },
        { id: "nearMisses", name: "kit.runner.stat.nearMisses", value: r.nearMisses, best: false },
        { id: "boosts", name: "kit.runner.stat.boosts", value: r.boosts, best: false },
      ],
    });
  }

  // Update HUD store (with timed floating number decay).
  const boostComp = boostEntity !== null ? world.get(boostEntity, og.Ability) : null;
  const boost = boostComp?.ok ? boostComp.value : null;
  const boostLeft = boost && boost.charges < boost.maxCharges
    ? Math.max(0, boost.rechargeTicks - boost.rechargedTicks) / 60
    : 0;
  const boostTotal = boost ? boost.rechargeTicks / 60 : 3;
  const shield = findStatus(world, hero, "shield");

  must(runnerHud(world).update((prev) => {
    let nextHits = stepDamageNumbers(prev.hits, 1);
    for (const h of newHits) {
      nextHits = pushDamageNumber(nextHits, h, { max: 8, tick: r.tick });
    }
    return {
      health,
      healthMax,
      distance: Math.min(FINISH_DISTANCE, Math.floor(r.distance)),
      finishDistance: FINISH_DISTANCE,
      progress: clamp(r.distance / FINISH_DISTANCE, 0, 1),
      speed: r.speed.toFixed(1),
      score: totalScore,
      bestScore: r.bestScore,
      coins: r.coins,
      boosting: r.boostTicks > 0,
      boostLeft,
      boostTotal,
      boostKey: og.input.glyph(world, "kit.boost")?.text ?? "E",
      shieldRemaining: shield ? clamp(shield.ticks / SHIELD_DURATION, 0, 1) : -1,
      shieldLabel: shield ? `${Math.ceil(shield.ticks / 60)}s` : "",
      magnetRemaining: magnet ? clamp(magnet.ticks / MAGNET_DURATION, 0, 1) : -1,
      magnetLabel: magnet ? `${Math.ceil(magnet.ticks / 60)}s` : "",
      comboCount: r.comboWindow > 0 ? r.comboCount : 0,
      comboRemaining: r.comboWindow > 0 ? r.comboWindow / COMBO_WINDOW_TICKS : -1,
      comboState: r.comboWindow > 0 ? "active" : "idle",
      hitFlash: r.hitFlashSeq > 0 ? `hurt-${r.hitFlashSeq}` : "",
      hits: nextHits,
    };
  }));
});

export const kit = {
  resources: [Run],
  systems: [ChunkStream, ...rigCameraSystems, ...og.systems.abilities, ...og.systems.combat, ...og.systems.inventory, Play],
  start(world: World) {
    registerRigInput(world, [
      { name: "kit.jump", label: "Jump", bindings: [{ control: "Space" }, { control: "pad.a" }], bufferTicks: 8 },
      { name: "kit.slide", label: "Slide", bindings: [{ control: "KeyC" }, { control: "ControlLeft" }, { control: "pad.b" }] },
      { name: "kit.boost", label: "Sprint Boost", bindings: [{ control: "ShiftLeft" }, { control: "KeyE" }, { control: "pad.x" }], bufferTicks: 8 },
    ]);
    // Override kit.move across ALL views so Arrow keys switch lanes / jump / slide cleanly
    // instead of spinning an OrbitCamera in 3D or doing nothing in 2.5D.
    must(og.input.defineAction(world, {
      name: "kit.move",
      label: "Move",
      kind: "axis2",
      bindings: [
        { up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" },
        { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" },
        { control: "pad.leftXY" },
        { control: "pad.dpad" },
      ],
    }));

    must(og.table.load(world, "base/kit/tables/items", RunnerItemRow));
    must(runnerHud(world).set(INITIAL_HUD));

    const hero = world.find("kit-player")!;
    const is2d = world.has(hero, og.PlatformerController);
    preloadChunkPrefabs(world, is2d);

    // Pre-stream opening chunks before the shell's reset snapshot captures initial world state.
    const r = must(world.resource(Run));
    maintainCourseChunks(world, is2d, 0, r);

    if (rigMeta.view === "third-person-3d") {
      // Crisp locked chase FollowCamera (no OrbitCamera mouse-orbit fighting!).
      const camera = must(world.resource(og.Camera));
      camera.orthographic = false;
      camera.fov = 56;
      must(world.insert(hero, og.FollowCamera, {
        offset: { x: 0, y: 3.8, z: 6.4 },
        lookOffset: { x: 0, y: 0.85, z: -7.5 },
        followRotation: false,
        smoothTime: 0.08,
        collide: false,
      }));
    } else {
      attachRigCamera(world, hero, {
        height: 9.5,
        lookAhead: 2.6,
        fov: 38,
        offset: { x: 7.5, y: 10.5, z: 10.5 },
        lookOffset: { x: 0, y: 0.6, z: -4.5 },
      });
    }
  },
  commands: {},
  facts(world: World) {
    const r = must(world.resource(Run));
    const hero = world.find("kit-player")!;
    const hp = world.get(hero, og.Health);
    const boostEntity = world.find("kit-player/ability-boost");
    const boost = boostEntity !== null ? world.get(boostEntity, og.Ability) : null;
    const shield = findStatus(world, hero, "shield");
    const magnet = findStatus(world, hero, "magnet");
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
      nearMisses: r.nearMisses,
      comboCount: r.comboCount,
      shieldsGained: r.shieldsGained,
      shieldsBroken: r.shieldsBroken,
      shieldActive: shield !== null ? 1 : 0,
      magnetsGained: r.magnetsGained,
      magnetPulls: r.magnetPulls,
      magnetActive: magnet !== null ? 1 : 0,
      chunksSpawned: r.chunksSpawned,
      chunksRecycled: r.chunksRecycled,
      damageTaken: r.damageTaken,
      health: hp.ok ? Math.round(hp.value.value) : 0,
      ended: r.ended,
      hasOrbitCamera: world.has(hero, og.OrbitCamera) ? 1 : 0,
      hasFollowCamera: world.has(hero, og.FollowCamera) ? 1 : 0,
      platformer2d: world.has(hero, og.PlatformerController) ? 1 : 0,
    };
  },
};
