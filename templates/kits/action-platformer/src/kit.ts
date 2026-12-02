import {
  og,
  math,
  defineResource,
  defineSystem,
  f32,
  u32,
  CHARACTER_JUMPED,
  CHARACTER_LANDED,
  CHARACTER_WALL_JUMPED,
  CHARACTER_AIR_JUMPED,
  type Entity,
  type World,
} from "@origingame/engine";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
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
import {
  attachRigCamera,
  rigCameraSystems,
  rigMeta,
  rigMoveDirection,
  rigUpdatePointerLock,
} from "./rig/rig.ts";
import { CollectibleRow } from "./schema/items.ts";
import { platformerHud } from "./hud-state.ts";

export { CollectibleRow } from "./schema/items.ts";

const GEM_GOAL = 3;
const RUN_SPEED = 5.0;
const DASH_SPEED = 11.5;
const DASH_TICKS = 10;
const COMBO_WINDOW_TICKS = 120;
const COURSE_Z_LIMIT = 0.35;
const PIT_Y = -6.5;

const SENTINEL_HOME_X = -1.4;
const SENTINEL_Y = -0.6;
const SENTINEL_MIN_X = -2.9;
const SENTINEL_MAX_X = 0.1;

const DRONE_CENTER_X = 18.2;
const DRONE_BASE_Y = 5.5;
const DRONE_SPAN_X = 1.5;
const DRONE_FIRE_CADENCE = 105;
const DRONE_BOLT_SPEED = 7.2;

const SPIKE_NAMES = ["spikes-0", "spikes-1"] as const;
const ENEMY_NAMES = ["sentinel", "drone"] as const;

const NOTICE_KEYS: readonly string[] = [
  "",
  "kit.platformer.notice.checkpoint",
  "kit.platformer.notice.gate",
  "kit.platformer.notice.needGems",
];

const Run = defineResource("PlatformerRun", {
  tick: u32(),
  gems: u32(),
  jumps: u32(),
  wallJumps: u32(),
  dashes: u32(),
  swings: u32(),
  comboHits: u32(),
  comboWindow: u32(),
  totalHits: u32(),
  bestCombo: u32(),
  kills: u32(),
  lastSwing: u32(),
  dashTicks: u32(),
  facingX: f32(1),
  facingZ: f32(0),
  gateLatched: u32(),
  checkpointLit: u32(),
  checkpointX: f32(-6.8),
  checkpointY: f32(-1.3),
  sentinelMoved: u32(),
  droneFireTicks: u32(75),
  droneShots: u32(),
  hazardHits: u32(),
  pitRespawns: u32(),
  noticeKind: u32(),
  noticeTicks: u32(),
  exitWarnCooldown: u32(),
  hitFlashSeq: u32(),
  hitSeq: u32(),
  bestScore: u32(),
  bestReq: u32(),
  bestLoaded: u32(),
  ended: u32(),
});

function setNotice(r: { noticeKind: number; noticeTicks: number }, kind: number, ticks = 120) {
  r.noticeKind = kind;
  r.noticeTicks = ticks;
}

function fireDroneBolt(
  world: World,
  drone: Entity,
  origin: { x: number; y: number; z: number },
  target: { x: number; y: number; z: number },
) {
  const dx = target.x - origin.x;
  const dy = target.y - origin.y;
  const dz = rigMeta.is2d ? 0 : target.z - origin.z;
  const len = math.sqrt(dx * dx + dy * dy + dz * dz) || 1;
  const dir = { x: dx / len, y: dy / len, z: dz / len };
  const spawnAt = {
    x: origin.x + dir.x * 0.65,
    y: origin.y + dir.y * 0.65,
    z: origin.z + dir.z * 0.65,
  };
  let bolt: Entity;
  if (rigMeta.is2d) {
    bolt = must(world.spawn({ position: spawnAt }));
    must(world.insert(bolt, og.Sprite, { width: 0.28, height: 0.22, color: { r: 1, g: 0.44, b: 0.18 } }));
  } else {
    bolt = must(world.instantiate(must(og.load.gltf(world, "base/kit/bolt-model")), {
      position: spawnAt,
      quaternion: og.transform.fromHeading(math.atan2(dir.x, dir.z)),
    }));
  }
  must(world.insert(bolt, og.HitVolume, {
    shape: "sphere",
    radius: 0.22,
    team: 2,
    colliders: 1,
    active: true,
  }));
  must(world.insert(bolt, og.Projectile, {
    damage: 1,
    shooter: drone,
    pierce: 1,
    velocity: {
      x: dir.x * DRONE_BOLT_SPEED,
      y: dir.y * DRONE_BOLT_SPEED,
      z: dir.z * DRONE_BOLT_SPEED,
    },
    lifetimeTicks: 100,
    stopOnCollider: true,
  }));
  playSfx(world, "laser", { pitch: 0.92, gain: 0.85 });
  spawnVfx(world, "hit-spark", spawnAt, { scale: 0.55, tint: { r: 1, g: 0.55, b: 0.18 } });
}

const Play = defineSystem("KitActionPlatformer", {
  state: "session",
  value: "playing",
  after: ["og.combat", "og.interact", "og.inventory", "og.abilities"],
  reads: [
    og.Input,
    og.OrbitCamera,
    og.FirstPersonCamera,
    og.Container,
    og.ItemStack,
    og.CharacterEvent,
    og.PickedUp,
    og.Damaged,
    og.Died,
    og.Attack,
    og.Door,
    og.PathFollower,
    og.AiAgent,
    og.Perception,
    og.AbilityUsed,
  ],
  writes: [
    Run,
    ShellAction,
    og.CharacterController,
    og.PlatformerController,
    og.Transform,
    og.Collider,
    og.Sprite,
    og.PointLight,
    og.Health,
    og.Hurt,
    og.Damaged,
    og.Died,
    og.Ability,
    og.AbilityUsed,
    og.Stat,
    og.HitVolume,
    og.Projectile,
    og.Vfx,
    og.PointerLock,
  ],
}, (_q, _time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  r.tick++;

  // Keep fixed side-3D platformer cursor free for clicking attacks & HUD.
  rigUpdatePointerLock(world, true);

  // Lazy best-score load & poll from platform store (safe & deterministic headless).
  if (!r.bestLoaded) {
    r.bestLoaded = 1;
    r.bestReq = loadBestScore(world, "kit.platformer.best");
  }
  if (r.bestReq > 0) {
    const polled = pollBestScore(world, r.bestReq, r.bestScore);
    if (polled.done) {
      r.bestScore = polled.best;
      r.bestReq = 0;
    }
  }

  const isPlatformer2d = world.has(hero, og.PlatformerController);
  const dashAbility = world.find("kit-player/ability-dash");
  const heroStartPos = position(world, hero);

  let dashStarted = false;
  for (const used of world.events(og.AbilityUsed)) {
    if (used.owner === hero && (dashAbility === null || used.ability === dashAbility)) {
      r.dashTicks = DASH_TICKS;
      r.dashes++;
      dashStarted = true;
      playSfx(world, "dash");
      spawnVfx(world, "burst-ring", heroStartPos, {
        scale: 0.72,
        tint: { r: 0.28, g: 0.88, b: 1 },
      });
      og.assert.reachable("platformer dashed");
    }
  }

  // Keep all 3 platformer views locked cleanly to the X/Y side-scrolling course plane (z = 0)
  // so W/S never walks the player off narrow ledges or misaligns with enemies, gems, and plates.
  const rawMove = readMove(world);
  const rigMove = rigMoveDirection(world, hero);
  const move = rigMeta.view === "isometric-2.5d"
    ? { x: clamp(rawMove.x, -1, 1), y: 0, z: 0 }
    : rigMove;
  const moveZ = 0;

  let facingChanged = false;
  if (isPlatformer2d) {
    if (Math.abs(move.x) > 0.1) {
      const nextX = move.x > 0 ? 1 : -1;
      if (nextX !== r.facingX || r.facingZ !== 0) {
        r.facingX = nextX;
        r.facingZ = 0;
        facingChanged = true;
      }
    }
  } else {
    const horizLen = math.sqrt(move.x * move.x + moveZ * moveZ);
    if (horizLen > 0.1) {
      const nextX = move.x / horizLen;
      const nextZ = moveZ / horizLen;
      if (Math.abs(nextX - r.facingX) > 0.01 || Math.abs(nextZ - r.facingZ) > 0.01) {
        r.facingX = nextX;
        r.facingZ = nextZ;
        facingChanged = true;
      }
    }
  }

  // Orient hero visual & melee blade hitbox along actual facing direction.
  if (isPlatformer2d) {
    const faceSign = r.facingX < 0 ? -1 : 1;
    if (world.has(hero, og.Sprite)) {
      must(world.set(hero, og.Sprite, { flipX: faceSign < 0 }));
    }
    const blade = world.find("kit-player/blade");
    if (blade !== null) {
      must(world.set(blade, og.Transform, { position: { x: faceSign * 0.85, y: 0.05, z: 0 } }));
    }
  } else if (facingChanged) {
    must(world.set(hero, og.Transform, {
      quaternion: og.transform.fromHeading(math.atan2(r.facingX, r.facingZ)),
    }));
  }

  const jumping = actionHeld(world, "kit.jump");
  if (isPlatformer2d) {
    const rawMove = readMove(world);
    const dashing = r.dashTicks > 0;
    const faceSign = r.facingX < 0 ? -1 : 1;
    const patch: {
      run: number;
      jump: boolean;
      down: boolean;
      maxSpeed: number;
      addVelocity?: { x: number; y: number };
    } = {
      run: dashing ? faceSign : move.x,
      jump: jumping,
      down: !dashing && rawMove.y < -0.5,
      maxSpeed: dashing ? DASH_SPEED : RUN_SPEED,
    };
    if (dashStarted) {
      const pc = must(world.get(hero, og.PlatformerController));
      // Air-dash cushions downward velocity while surging forward along facing.
      const liftY = pc.velocity.y < 0 ? -pc.velocity.y * 0.75 : 0;
      patch.addVelocity = { x: faceSign * (DASH_SPEED - RUN_SPEED), y: liftY };
    }
    must(world.set(hero, og.PlatformerController, patch));
  } else {
    const dashing = r.dashTicks > 0;
    const speed = dashing ? DASH_SPEED : RUN_SPEED;
    const vx = dashing ? r.facingX * DASH_SPEED : move.x * speed;
    let vz = dashing ? r.facingZ * DASH_SPEED : moveZ * speed;
    if (rigMeta.view === "third-person-3d") {
      if ((heroStartPos.z <= -COURSE_Z_LIMIT && vz < 0) || (heroStartPos.z >= COURSE_Z_LIMIT && vz > 0)) {
        vz = 0;
      }
    } else {
      vz = 0;
    }
    const cc = must(world.get(hero, og.CharacterController));
    const ccPatch: {
      move: { x: number; y: number; z: number };
      jump: boolean;
      addVelocity?: { x: number; y: number; z: number };
    } = { move: { x: vx, y: 0, z: vz }, jump: jumping };
    let addVy = 0;
    if (dashStarted && cc.velocity.y < 0) {
      addVy += -cc.velocity.y * 0.75;
    } else if (!jumping && !dashing && cc.velocity.y > 0.5) {
      // Match 2D PlatformerController's variable jumpCut when Space is released early.
      addVy -= 0.72;
    }
    if (addVy !== 0) {
      ccPatch.addVelocity = { x: 0, y: addVy, z: 0 };
    }
    must(world.set(hero, og.CharacterController, ccPatch));
  }
  if (r.dashTicks > 0) r.dashTicks--;

  // Jump, wall-jump & landing audio + dust VFX feedback.
  for (const e of world.events(og.CharacterEvent)) {
    if (e.entity !== hero) continue;
    if (e.kind === CHARACTER_WALL_JUMPED) {
      r.jumps++;
      r.wallJumps++;
      playSfx(world, "jump", { pitch: 1.22 });
      spawnVfx(world, "hit-spark", heroStartPos, {
        scale: 0.65,
        tint: { r: 0.35, g: 0.92, b: 1 },
      });
      og.assert.reachable("platformer wall-jumped");
    } else if (e.kind === CHARACTER_JUMPED || e.kind === CHARACTER_AIR_JUMPED) {
      r.jumps++;
      playSfx(world, "jump");
      spawnVfx(world, "hit-spark", { x: heroStartPos.x, y: heroStartPos.y - 0.45, z: heroStartPos.z }, {
        scale: 0.45,
        tint: { r: 0.85, g: 0.92, b: 1 },
      });
      og.assert.reachable("platformer jumped");
    } else if (e.kind === CHARACTER_LANDED && e.speed < -2.2) {
      playSfx(world, "land", { gain: clamp(Math.abs(e.speed) / 11, 0.35, 1) });
      spawnVfx(world, "hit-spark", { x: heroStartPos.x, y: heroStartPos.y - 0.45, z: heroStartPos.z }, {
        scale: 0.42,
        tint: { r: 0.8, g: 0.86, b: 0.94 },
      });
    }
  }

  // Melee attack VFX + semantic slash SFX oriented along actual facing vector.
  const attack = world.get(hero, og.Attack);
  if (attack.ok && attack.value.swing > r.lastSwing) {
    r.lastSwing = attack.value.swing;
    r.swings++;
    const slash2 = world.find("kit-player/slash-2");
    const isFinisher = slash2 !== null && attack.value.swingMove === slash2;
    playSfx(world, "slash", { pitch: isFinisher ? 0.86 : 1.15 });
    spawnVfx(
      world,
      "slash-arc",
      {
        x: heroStartPos.x + r.facingX * 0.85,
        y: heroStartPos.y + 0.12,
        z: heroStartPos.z + r.facingZ * 0.85,
      },
      {
        scale: isFinisher ? 1.28 : 0.95,
        tint: isFinisher ? { r: 1, g: 0.78, b: 0.24 } : { r: 0.32, g: 0.92, b: 1 },
      },
    );
    og.assert.reachable("melee swung");
  }

  // Combat damage, combo tracking, knockback, hit VFX & floating damage numbers.
  const newHits: PushDamageNumberInput[] = [];
  for (const dmg of world.events(og.Damaged)) {
    r.hitSeq++;
    const p = position(world, dmg.target);
    if (dmg.target !== hero) {
      r.comboHits++;
      r.totalHits++;
      if (r.comboHits > r.bestCombo) r.bestCombo = r.comboHits;
      r.comboWindow = COMBO_WINDOW_TICKS;
      og.time.hitStop(world, 3);
      og.camera.shake(world, 0.22);
      playSfx(world, "hit", { combo: r.comboHits });
      spawnVfx(world, "hit-spark", { x: p.x, y: p.y + 0.25, z: p.z }, {
        scale: dmg.amount >= 2 ? 1.2 : 0.9,
        tint: dmg.amount >= 2 ? { r: 1, g: 0.78, b: 0.2 } : { r: 1, g: 0.92, b: 0.65 },
      });
      og.tween.flash(world, { entity: dmg.target, color: { r: 1, g: 1, b: 1 }, amount: 0.9, duration: 0.14 });
      og.assert.reachable("combo hit landed");
    } else {
      r.hitFlashSeq++;
      og.camera.shake(world, 0.32);
      playSfx(world, "hurt");
      og.tween.flash(world, { entity: hero, color: { r: 1, g: 0.28, b: 0.24 }, amount: 0.85, duration: 0.18 });
      if (dmg.source !== 0 && world.alive(dmg.source)) {
        const sp = position(world, dmg.source);
        const knockDir = p.x >= sp.x ? 1 : -1;
        const isSpike = SPIKE_NAMES.some((n) => world.find(n) === dmg.source);
        const knockX = knockDir * (isSpike ? 4.4 : 4.2);
        const knockY = isSpike ? 5.2 : 3.0;
        if (isSpike) {
          r.hazardHits++;
          og.assert.reachable("hazard damaged hero");
        }
        if (isPlatformer2d) {
          must(world.set(hero, og.PlatformerController, { addVelocity: { x: knockX, y: knockY } }));
        } else {
          must(world.set(hero, og.CharacterController, { addVelocity: { x: knockX, y: knockY, z: 0 } }));
        }
      }
    }
    newHits.push({
      id: `hit-${r.hitSeq}`,
      entity: 0,
      at: { x: p.x, y: p.y + 0.9, z: p.z },
      amount: Math.round(dmg.amount),
      kind: dmg.target === hero ? "damage" : dmg.amount >= 2 ? "crit" : "",
    });
  }

  for (const death of world.events(og.Died)) {
    if (death.entity !== hero && world.alive(death.entity)) {
      const dp = position(world, death.entity);
      r.kills++;
      playSfx(world, "kill");
      spawnVfx(world, "burst-ring", dp, { scale: 1.15, tint: { r: 1, g: 0.42, b: 0.22 } });
      spawnVfx(world, "hit-spark", dp, { scale: 1.25, tint: { r: 1, g: 0.72, b: 0.2 } });
      must(world.despawn(death.entity));
      og.assert.reachable("enemy defeated");
    }
  }

  // Cleanly expire combo counter once idle window ends.
  if (r.comboWindow > 0) {
    r.comboWindow--;
    if (r.comboWindow === 0) r.comboHits = 0;
  }

  // Gems from player's og.Container + pickup juice.
  const gemRow = must(og.table.row(world, "base/kit/tables/items", "gem"));
  for (const picked of world.events(og.PickedUp)) {
    if (picked.collector === hero) {
      playSfx(world, "coin", { combo: r.gems + 1 });
      spawnVfx(world, "pickup-burst", { x: heroStartPos.x, y: heroStartPos.y + 0.35, z: heroStartPos.z }, {
        scale: 0.95,
        tint: { r: 1, g: 0.82, b: 0.22 },
      });
      og.assert.reachable("gem collected");
    }
  }
  r.gems = og.inventory.count(world, hero, gemRow);

  // Moving platform advances automatically via og.PathFollower along the scene path.
  const mover = world.find("moving-platform");
  if (mover !== null) {
    const follower = world.get(mover, og.PathFollower);
    if (follower.ok && follower.value.distance > 0.4) {
      og.assert.reachable("moving platform pathed");
    }
  }

  const heroPos = position(world, hero);

  // Archetype 1: Patrolling ground sentinel (file.behaviour + og.AiAgent + og.Perception + og.NavAgent).
  const sentinel = world.find("sentinel");
  if (sentinel !== null) {
    const sp = position(world, sentinel);
    const clampedX = clamp(sp.x, SENTINEL_MIN_X, SENTINEL_MAX_X);
    const clampedZ = rigMeta.is2d ? 0 : clamp(sp.z, -COURSE_Z_LIMIT, COURSE_Z_LIMIT);
    if (clampedX !== sp.x || sp.y !== SENTINEL_Y || clampedZ !== sp.z) {
      must(world.set(sentinel, og.Transform, { position: { x: clampedX, y: SENTINEL_Y, z: clampedZ } }));
    }
    const ai = world.get(sentinel, og.AiAgent);
    if (ai.ok && ai.value.status !== 0 && Math.abs(clampedX - SENTINEL_HOME_X) > 0.2) {
      r.sentinelMoved = 1;
      og.assert.reachable("sentinel ai patrolled");
    }
    const dx = heroPos.x - clampedX, dy = heroPos.y - SENTINEL_Y, dz = heroPos.z - clampedZ;
    if (dx * dx + dy * dy + dz * dz < 0.72) {
      og.combat.damage(world, { target: hero, amount: 1, source: sentinel });
    }
  }

  // Archetype 2: Aerial hover drone patrolling the upper arena & firing telegraphed bolts.
  const drone = world.find("drone");
  if (drone !== null) {
    const nx = DRONE_CENTER_X + math.sin(r.tick * 0.032) * DRONE_SPAN_X;
    const ny = DRONE_BASE_Y + math.sin(r.tick * 0.075) * 0.32;
    const dronePos = { x: nx, y: ny, z: 0 };
    must(world.set(drone, og.Transform, {
      position: dronePos,
      ...(rigMeta.is2d ? {} : { quaternion: og.transform.fromHeading(math.atan2(heroPos.x - nx, 0.2)) }),
    }));
    const dx = heroPos.x - nx;
    const dy = heroPos.y - ny;
    const dz = rigMeta.is2d ? 0 : heroPos.z;
    const distSq = dx * dx + dy * dy + dz * dz;
    if (distSq < 0.68) {
      og.combat.damage(world, { target: hero, amount: 1, source: drone });
    }
    if (distSq < 64) {
      if (r.droneFireTicks > 0) r.droneFireTicks--;
      if (r.droneFireTicks === 14) {
        og.tween.flash(world, { entity: drone, color: { r: 1, g: 0.76, b: 0.2 }, amount: 0.85, duration: 0.22 });
      } else if (r.droneFireTicks === 0) {
        r.droneFireTicks = DRONE_FIRE_CADENCE;
        r.droneShots++;
        fireDroneBolt(world, drone, dronePos, heroPos);
        og.assert.reachable("drone fired bolt");
      }
    }
  }

  // Floor spike hazards deal damage + upward knockback.
  for (const name of SPIKE_NAMES) {
    const spike = world.find(name);
    if (spike === null) continue;
    const sp = position(world, spike);
    if (
      Math.abs(heroPos.x - sp.x) < 0.62 &&
      Math.abs(heroPos.y - (sp.y + 0.35)) < 0.62 &&
      Math.abs(heroPos.z - sp.z) < 1.35
    ) {
      og.combat.damage(world, { target: hero, amount: 1, source: spike });
    }
  }

  // Pressure plate opens the linked og.Door gate smoothly via og.tween.
  const gate = world.find("gate");
  if (gate !== null) {
    const door = world.get(gate, og.Door);
    if (door.ok && door.value.open && !r.gateLatched) {
      r.gateLatched = 1;
      setNotice(r, 2, 120);
      playSfx(world, "beacon", { pitch: 0.9 });
      must(world.set(gate, og.Collider, { enabled: false }));
      const gp = position(world, gate);
      og.tween.to(world, {
        entity: gate,
        field: "position.y",
        to: gp.y + 2.6,
        duration: 0.5,
        ease: "power2.out",
      });
      spawnVfx(world, "burst-ring", gp, { scale: 1.25, tint: { r: 1, g: 0.78, b: 0.24 } });
      og.assert.reachable("gate opened");
    }
  }

  // Visible glowing checkpoint flag/beacon on ledge-2.
  const checkpoint = world.find("checkpoint");
  if (checkpoint !== null && !r.checkpointLit) {
    const cp = position(world, checkpoint);
    const dx = heroPos.x - cp.x;
    const dy = heroPos.y - (cp.y + 0.65);
    if (Math.abs(dx) < 1.25 && Math.abs(dy) < 1.35) {
      r.checkpointLit = 1;
      r.checkpointX = cp.x;
      r.checkpointY = cp.y + 0.95;
      setNotice(r, 1, 120);
      playSfx(world, "beacon");
      spawnVfx(world, "burst-ring", { x: cp.x, y: cp.y + 1.45, z: cp.z }, {
        scale: 1.2,
        tint: { r: 0.24, g: 0.98, b: 0.72 },
      });
      spawnVfx(world, "pickup-burst", { x: cp.x, y: cp.y + 1.7, z: cp.z }, {
        scale: 1.0,
        tint: { r: 0.24, g: 0.98, b: 0.72 },
      });
      const beacon = world.find("checkpoint/beacon");
      if (beacon !== null) {
        og.tween.to(world, {
          entity: beacon,
          field: "scale",
          to: [1, 1, 1],
          duration: 0.34,
          ease: "back.out",
        });
        if (world.has(beacon, og.PointLight)) {
          must(world.set(beacon, og.PointLight, { intensity: 3.4 }));
        }
      }
      const pole = world.find("checkpoint/pole");
      if (pole !== null && world.has(pole, og.Sprite)) {
        must(world.set(pole, og.Sprite, { color: { r: 0.24, g: 0.92, b: 0.72 } }));
      }
      og.assert.reachable("checkpoint activated");
    }
  }

  // Pit fall costs 1 HP and respawns cleanly at checkpoint with zeroed velocity.
  if (heroPos.y < PIT_Y) {
    og.combat.damage(world, { target: hero, amount: 1, bypassInvulnerability: true });
    r.hitFlashSeq++;
    playSfx(world, "hurt");
    const hp = must(world.get(hero, og.Health));
    if (hp.value > 0) {
      r.pitRespawns++;
      r.dashTicks = 0;
      const respawnPos = { x: r.checkpointX, y: r.checkpointY, z: 0 };
      must(world.set(hero, og.Transform, { position: respawnPos }));
      if (isPlatformer2d) {
        const pc = must(world.get(hero, og.PlatformerController));
        must(world.set(hero, og.PlatformerController, {
          run: 0,
          jump: false,
          down: false,
          maxSpeed: RUN_SPEED,
          addVelocity: { x: -pc.velocity.x, y: -pc.velocity.y },
        }));
      } else {
        const cc = must(world.get(hero, og.CharacterController));
        must(world.set(hero, og.CharacterController, {
          move: { x: 0, y: 0, z: 0 },
          jump: false,
          addVelocity: { x: -cc.velocity.x, y: -cc.velocity.y, z: -cc.velocity.z },
        }));
      }
      spawnVfx(world, "burst-ring", respawnPos, { scale: 1.0, tint: { r: 0.28, g: 0.88, b: 1 } });
      og.tween.flash(world, { entity: hero, color: { r: 1, g: 0.4, b: 0.35 }, amount: 0.8, duration: 0.22 });
      og.assert.reachable("checkpoint respawned");
    }
  }

  if (r.noticeTicks > 0) {
    r.noticeTicks--;
    if (r.noticeTicks === 0) r.noticeKind = 0;
  }
  if (r.exitWarnCooldown > 0) r.exitWarnCooldown--;

  const healthComp = must(world.get(hero, og.Health));
  const health = Math.max(0, Math.round(healthComp.value));
  const healthMax = Math.max(1, Math.round(healthComp.max || 5));
  const computeScore = (won: boolean) =>
    r.gems * 150 + r.kills * 150 + r.totalHits * 40 + r.bestCombo * 50 + (won ? health * 100 : 0);

  if (health <= 0) {
    r.ended = 2;
    playSfx(world, "lose");
    const score = computeScore(false);
    const saved = saveBestScore(world, score, r.bestScore, "kit.platformer.best");
    r.bestScore = saved.best;
    finishKitRun(world, {
      won: false,
      title: "kit.platformer.defeat",
      grade: "",
      score,
      best: r.bestScore,
      stats: [
        { id: "gems", name: "kit.platformer.stat.gems", value: r.gems, best: false },
        { id: "jumps", name: "kit.platformer.stat.jumps", value: r.jumps, best: false },
        { id: "hits", name: "kit.platformer.stat.hits", value: r.totalHits, best: false },
      ],
    });
  } else {
    const exit = world.find("exit");
    if (exit !== null) {
      const ep = position(world, exit);
      if (Math.abs(heroPos.x - ep.x) < 1.15 && Math.abs(heroPos.y - ep.y) < 1.35) {
        if (r.gems >= GEM_GOAL) {
          r.ended = 1;
          playSfx(world, "win");
          spawnVfx(world, "pickup-burst", ep, { scale: 1.5, tint: { r: 0.25, g: 0.96, b: 0.64 } });
          og.assert.reachable("platformer cleared");
          const score = computeScore(true);
          const saved = saveBestScore(world, score, r.bestScore, "kit.platformer.best");
          r.bestScore = saved.best;
          const grade = health === healthMax ? "S" : health >= 3 ? "A" : "B";
          finishKitRun(world, {
            won: true,
            title: "kit.platformer.victory",
            grade,
            score,
            best: r.bestScore,
            stats: [
              { id: "gems", name: "kit.platformer.stat.gems", value: r.gems, best: saved.isNewBest },
              { id: "jumps", name: "kit.platformer.stat.jumps", value: r.jumps, best: false },
              { id: "hits", name: "kit.platformer.stat.hits", value: r.totalHits, best: false },
              { id: "kills", name: "kit.platformer.stat.kills", value: r.kills, best: false },
            ],
          });
        } else if (r.exitWarnCooldown === 0) {
          r.exitWarnCooldown = 90;
          setNotice(r, 3, 120);
          playSfx(world, "miss");
        }
      }
    }
  }

  // Build enemy OverheadBars for alive sentinel & drone.
  const enemies: OverheadBar[] = [];
  for (const name of ENEMY_NAMES) {
    const e = world.find(name);
    if (e === null) continue;
    const ehp = world.get(e, og.Health);
    if (!ehp.ok || ehp.value.value <= 0) continue;
    enemies.push({
      id: name,
      entity: e as unknown as number,
      at: formatWorldPoint(position(world, e)),
      value: Math.ceil(ehp.value.value),
      max: Math.max(1, Math.round(ehp.value.max || 1)),
      side: "enemy",
    });
  }

  const dashComp = dashAbility !== null ? world.get(dashAbility, og.Ability) : null;
  const dashTotal = dashComp?.ok ? dashComp.value.rechargeTicks / 60 : 54 / 60;
  const dashLeft = dashComp?.ok && dashComp.value.charges < dashComp.value.maxCharges
    ? Math.max(0, (dashComp.value.rechargeTicks - dashComp.value.rechargedTicks) / 60)
    : 0;

  must(platformerHud(world).update((prev) => {
    let nextHits = stepDamageNumbers(prev.hits, 1);
    for (const h of newHits) {
      nextHits = pushDamageNumber(nextHits, h, { max: 8, tick: r.tick });
    }
    return {
      health,
      healthMax,
      gems: r.gems,
      gemGoal: GEM_GOAL,
      jumps: r.jumps,
      gateOpen: r.gateLatched > 0,
      checkpointLit: r.checkpointLit > 0,
      bestScore: r.bestScore,
      comboCount: r.comboWindow > 0 ? r.comboHits : 0,
      comboRemaining: r.comboWindow > 0 ? r.comboWindow / COMBO_WINDOW_TICKS : -1,
      comboState: r.comboWindow > 0 ? "active" : "idle",
      dashLeft,
      dashTotal,
      dashActive: r.dashTicks > 0,
      noticeKey: NOTICE_KEYS[r.noticeKind] ?? "",
      hitFlash: r.hitFlashSeq > 0 ? `hurt-${r.hitFlashSeq}` : "",
      enemies,
      hits: nextHits,
    };
  }));
});

export const kit = {
  resources: [Run],
  systems: [
    ...rigCameraSystems,
    ...og.systems.abilities,
    ...og.systems.combat,
    ...og.systems.interact,
    ...og.systems.inventory,
    Play,
  ],
  start(world: World) {
    registerRigInput(world, [
      { name: "kit.jump", label: "Jump", bindings: [{ control: "Space" }, { control: "pad.a" }] },
      { name: "kit.attack", label: "Attack", bindings: [{ control: "KeyJ" }, { control: "mouse.left" }, { control: "pad.x" }], bufferTicks: 10 },
      { name: "kit.dash", label: "Dash", bindings: [{ control: "ShiftLeft" }, { control: "KeyK" }, { control: "pad.b" }], bufferTicks: 8 },
    ]);
    must(og.table.load(world, "base/kit/tables/items", CollectibleRow));
    platformerHud(world);

    const mover = world.find("moving-platform");
    if (mover !== null) {
      const track = must(og.path.find(world, "moving-platform"));
      must(world.set(mover, og.PathFollower, { path: track, speed: 1.6, loop: true, playing: true }));
    }

    const hero = world.find("kit-player")!;
    if (!rigMeta.is2d) {
      must(world.set(hero, og.Transform, {
        quaternion: og.transform.fromHeading(math.atan2(1, 0)),
      }));
    }
    attachRigCamera(world, hero, {
      height: 11.5,
      distance: 10.5,
      polar: 1.2,
      azimuth: 0,
      eyeHeight: 0.45,
      shoulderX: 0,
      shoulderY: 0.45,
      offset: { x: 0, y: 8.5, z: 12.5 },
      lookOffset: { x: 2.2, y: 0.35, z: 0 },
    });
    // Keep third-person-3d cleanly side-aligned along the platformer course.
    if (rigMeta.view === "third-person-3d" && world.has(hero, og.OrbitCamera)) {
      must(world.set(hero, og.OrbitCamera, { rotateSpeed: 0 }));
    }
  },
  commands: {},
  facts(world: World) {
    const r = must(world.resource(Run));
    const hero = world.find("kit-player")!;
    const hp = position(world, hero);
    const mover = world.find("moving-platform");
    const follower = mover !== null ? world.get(mover, og.PathFollower) : null;
    const sentinel = world.find("sentinel");
    const ai = sentinel !== null ? world.get(sentinel, og.AiAgent) : null;
    const dash = world.find("kit-player/ability-dash");
    const dashComp = dash !== null ? world.get(dash, og.Ability) : null;
    return {
      gems: r.gems,
      jumps: r.jumps,
      wallJumps: r.wallJumps,
      dashes: r.dashes,
      swings: r.swings,
      comboHits: r.comboHits,
      totalHits: r.totalHits,
      kills: r.kills,
      gateOpen: r.gateLatched,
      checkpointLit: r.checkpointLit,
      hazardHits: r.hazardHits,
      pitRespawns: r.pitRespawns,
      droneShots: r.droneShots,
      ended: r.ended,
      x: hp.x,
      y: hp.y,
      z: hp.z,
      moverDist: follower?.ok ? follower.value.distance : 0,
      sentinelStatus: ai?.ok ? ai.value.status : 0,
      sentinelMoved: r.sentinelMoved,
      platformer2d: world.has(hero, og.PlatformerController) ? 1 : 0,
      dashCharges: dashComp?.ok ? dashComp.value.charges : 0,
    };
  },
};
