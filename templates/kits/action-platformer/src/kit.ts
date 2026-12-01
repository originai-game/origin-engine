import {
  og,
  defineResource,
  defineSystem,
  f32,
  u32,
  CHARACTER_JUMPED,
  CHARACTER_WALL_JUMPED,
  CHARACTER_AIR_JUMPED,
  type World,
} from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";
import { clamp, must, position, sound } from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { actionHeld, actionPressed, readMove, registerRigInput } from "./rig/input.ts";
import { attachRigCamera, rigCameraSystems, rigMeta, rigMoveDirection } from "./rig/rig.ts";
import { CollectibleRow } from "./schema/items.ts";
import { platformerHud } from "./hud-state.ts";

export { CollectibleRow } from "./schema/items.ts";

const GEM_GOAL = 3;
const RUN_SPEED = 5.0;
const DASH_SPEED = 11.5;
const SENTINEL_HOME_X = -1.4;
const SENTINEL_Y = -0.6;
const SENTINEL_MIN_X = -2.9;
const SENTINEL_MAX_X = 0.1;

const Run = defineResource("PlatformerRun", {
  gems: u32(),
  jumps: u32(),
  swings: u32(),
  comboHits: u32(),
  comboWindow: u32(),
  lastSwing: u32(),
  dashTicks: u32(),
  dashCooldown: u32(),
  facing: f32(1),
  gateLatched: u32(),
  checkpointX: f32(-6.8),
  checkpointY: f32(-1.3),
  sentinelMoved: u32(),
  ended: u32(),
  hitSeq: u32(),
});

const Play = defineSystem("KitActionPlatformer", {
  state: "session",
  value: "playing",
  after: ["og.combat", "og.interact", "og.inventory"],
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
  ],
  writes: [
    Run,
    og.CharacterController,
    og.PlatformerController,
    og.Transform,
    og.Collider,
    og.Health,
    og.Hurt,
    og.Damaged,
    og.Died,
  ],
}, (_q, _time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  const isPlatformer2d = world.has(hero, og.PlatformerController);
  let dashStarted = false;
  if (r.dashCooldown) r.dashCooldown--;
  if (actionPressed(world, "kit.dash") && !r.dashCooldown) {
    r.dashTicks = 9;
    r.dashCooldown = 48;
    dashStarted = true;
    sound(world);
    og.assert.reachable("platformer dashed");
  }

  const move = rigMoveDirection(world, hero);
  if (Math.abs(move.x) > 0.1) r.facing = move.x > 0 ? 1 : -1;

  const jumping = actionHeld(world, "kit.jump");
  if (isPlatformer2d) {
    const rawMove = readMove(world);
    const dashing = r.dashTicks > 0;
    const patch: {
      run: number;
      jump: boolean;
      down: boolean;
      maxSpeed: number;
      addVelocity?: { x: number; y: number };
    } = {
      run: dashing ? r.facing : move.x,
      jump: jumping,
      down: !dashing && rawMove.y < -0.5,
      maxSpeed: dashing ? DASH_SPEED : RUN_SPEED,
    };
    if (dashStarted) {
      patch.addVelocity = { x: r.facing * (DASH_SPEED - RUN_SPEED), y: 0 };
    }
    must(world.set(hero, og.PlatformerController, patch));
  } else {
    const speed = r.dashTicks ? DASH_SPEED : RUN_SPEED;
    const vx = r.dashTicks ? r.facing * DASH_SPEED : move.x * speed;
    const vz = rigMeta.view === "third-person-3d" ? move.z * speed : 0;
    must(world.set(hero, og.CharacterController, { move: { x: vx, y: 0, z: vz }, jump: jumping }));
  }
  if (r.dashTicks) r.dashTicks--;

  // Keep melee blade hitbox on the hero's facing side.
  const blade = world.find("kit-player/blade");
  if (blade !== null) {
    must(world.set(blade, og.Transform, { position: { x: r.facing * 0.85, y: 0.05, z: 0 } }));
  }

  for (const e of world.events(og.CharacterEvent)) {
    if (
      e.entity === hero &&
      (e.kind === CHARACTER_JUMPED || e.kind === CHARACTER_WALL_JUMPED || e.kind === CHARACTER_AIR_JUMPED)
    ) {
      r.jumps++;
      sound(world);
      og.assert.reachable("platformer jumped");
    }
  }

  const attack = world.get(hero, og.Attack);
  if (attack.ok && attack.value.swing > r.lastSwing) {
    r.lastSwing = attack.value.swing;
    r.swings++;
    sound(world);
    og.assert.reachable("melee swung");
  }

  const hits: DamageHit[] = [];
  for (const dmg of world.events(og.Damaged)) {
    r.hitSeq++;
    const p = position(world, dmg.target);
    if (dmg.target !== hero) {
      r.comboHits++;
      r.comboWindow = 120;
      og.time.hitStop(world, 3);
      og.camera.shake(world, 0.22);
      og.assert.reachable("combo hit landed");
    } else {
      og.camera.shake(world, 0.32);
      if (dmg.source !== 0 && world.alive(dmg.source)) {
        const sp = position(world, dmg.source);
        const knockDir = p.x >= sp.x ? 1 : -1;
        if (isPlatformer2d) {
          must(world.set(hero, og.PlatformerController, { addVelocity: { x: knockDir * 4.2, y: 2.8 } }));
        } else {
          must(world.set(hero, og.CharacterController, { addVelocity: { x: knockDir * 4.2, y: 2.8, z: 0 } }));
        }
      }
    }
    hits.push({
      id: `hit-${r.hitSeq}`,
      entity: 0,
      at: `${p.x.toFixed(2)} ${(p.y + 0.9).toFixed(2)} ${p.z.toFixed(2)}`,
      amount: Math.round(dmg.amount),
      kind: dmg.amount >= 2 ? "crit" : "",
    });
  }
  for (const death of world.events(og.Died)) {
    if (death.entity !== hero) {
      must(world.despawn(death.entity));
      sound(world);
    }
  }
  if (r.comboWindow) r.comboWindow--;

  // Count gems directly from the player's self-bound og.Container.
  const gemRow = must(og.table.row(world, "base/kit/tables/items", "gem"));
  for (const picked of world.events(og.PickedUp)) {
    if (picked.collector === hero) {
      sound(world);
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

  // Patrolling sentinel driven by file.behaviour + og.AiAgent + og.Perception + og.NavAgent.
  const sentinel = world.find("sentinel");
  const heroPos = position(world, hero);
  if (sentinel !== null) {
    const sp = position(world, sentinel);
    const clampedX = clamp(sp.x, SENTINEL_MIN_X, SENTINEL_MAX_X);
    const clampedZ = rigMeta.is2d ? 0 : clamp(sp.z, -0.8, 0.8);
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

  // Pressure plate opens the linked og.Door gate and latches it open.
  const gate = world.find("gate");
  if (gate !== null) {
    const door = world.get(gate, og.Door);
    if (door.ok && door.value.open && !r.gateLatched) {
      r.gateLatched = 1;
      sound(world);
      must(world.set(gate, og.Collider, { enabled: false }));
      const gp = position(world, gate);
      must(world.set(gate, og.Transform, { position: { x: gp.x, y: gp.y + 2.4, z: gp.z } }));
      og.assert.reachable("gate opened");
    }
  }

  // Mid-course checkpoint on ledge-1.
  if (heroPos.x >= -2.5 && heroPos.y >= -1.2 && r.checkpointX < -2.5) {
    r.checkpointX = -2.2;
    r.checkpointY = -0.3;
  }

  // Falling into the pit costs 1 HP and respawns at the last checkpoint.
  if (heroPos.y < -6.5) {
    og.combat.damage(world, { target: hero, amount: 1, bypassInvulnerability: true });
    const hp = must(world.get(hero, og.Health));
    if (hp.value > 0) {
      must(world.set(hero, og.Transform, { position: { x: r.checkpointX, y: r.checkpointY, z: 0 } }));
    }
  }

  const healthComp = must(world.get(hero, og.Health));
  const health = Math.max(0, Math.round(healthComp.value));
  const healthMax = Math.max(1, Math.round(healthComp.max || 4));

  if (health <= 0) {
    r.ended = 2;
    finishKitRun(world, {
      won: false,
      title: "kit.platformer.defeat",
      grade: "",
      score: r.gems * 100 + r.comboHits * 50,
      best: r.gems * 100 + r.comboHits * 50,
      stats: [
        { id: "gems", name: "kit.platformer.stat.gems", value: r.gems, best: false },
        { id: "jumps", name: "kit.platformer.stat.jumps", value: r.jumps, best: false },
      ],
    });
  } else {
    const exit = world.find("exit");
    if (exit !== null) {
      const ep = position(world, exit);
      if (Math.abs(heroPos.x - ep.x) < 1.1 && Math.abs(heroPos.y - ep.y) < 1.3 && r.gems >= GEM_GOAL) {
        r.ended = 1;
        og.assert.reachable("platformer cleared");
        const grade = health === healthMax ? "S" : health >= 3 ? "A" : "B";
        finishKitRun(world, {
          won: true,
          title: "kit.platformer.victory",
          grade,
          score: r.gems * 100 + r.comboHits * 50,
          best: r.gems * 100 + r.comboHits * 50,
          stats: [
            { id: "gems", name: "kit.platformer.stat.gems", value: r.gems, best: true },
            { id: "jumps", name: "kit.platformer.stat.jumps", value: r.jumps, best: false },
            { id: "hits", name: "kit.platformer.stat.hits", value: r.comboHits, best: false },
          ],
        });
      }
    }
  }

  must(platformerHud(world).update((prev) => ({
    health,
    healthMax,
    gems: r.gems,
    gemGoal: GEM_GOAL,
    jumps: r.jumps,
    gateOpen: r.gateLatched > 0,
    comboCount: r.comboWindow > 0 ? r.comboHits : 0,
    comboRemaining: r.comboWindow > 0 ? r.comboWindow / 120 : -1,
    comboState: r.comboWindow > 0 ? "active" : "idle",
    dashLeft: r.dashCooldown / 60,
    dashTotal: 48 / 60,
    hits: hits.length ? [...prev.hits.slice(-4), ...hits] : prev.hits.slice(-4),
  })));
});

export const kit = {
  resources: [Run],
  systems: [...rigCameraSystems, ...og.systems.combat, ...og.systems.interact, ...og.systems.inventory, Play],
  start(world: World) {
    registerRigInput(world, [
      { name: "kit.jump", label: "Jump", bindings: [{ control: "Space" }, { control: "pad.a" }] },
      { name: "kit.attack", label: "Attack", bindings: [{ control: "KeyJ" }, { control: "mouse.left" }, { control: "pad.x" }], bufferTicks: 10 },
      { name: "kit.dash", label: "Dash", bindings: [{ control: "ShiftLeft" }, { control: "KeyK" }, { control: "pad.b" }] },
    ]);
    must(og.table.load(world, "base/kit/tables/items", CollectibleRow));
    platformerHud(world);

    const mover = world.find("moving-platform");
    if (mover !== null) {
      const track = must(og.path.find(world, "moving-platform"));
      must(world.set(mover, og.PathFollower, { path: track, speed: 1.6, loop: true, playing: true }));
    }

    const hero = world.find("kit-player")!;
    attachRigCamera(world, hero, {
      height: 11,
      distance: 9.5,
      polar: 1.15,
      eyeHeight: 0.35,
      shoulderX: 0,
      shoulderY: 0.4,
      offset: { x: 0, y: 8.5, z: 12 },
      lookOffset: { x: 2.2, y: 0.25, z: 0 },
    });
  },
  commands: {},
  facts(world: World) {
    const r = must(world.resource(Run));
    const hero = world.find("kit-player")!;
    const mover = world.find("moving-platform");
    const follower = mover !== null ? world.get(mover, og.PathFollower) : null;
    const sentinel = world.find("sentinel");
    const ai = sentinel !== null ? world.get(sentinel, og.AiAgent) : null;
    return {
      gems: r.gems,
      jumps: r.jumps,
      swings: r.swings,
      comboHits: r.comboHits,
      gateOpen: r.gateLatched,
      ended: r.ended,
      x: position(world, hero).x,
      moverDist: follower?.ok ? follower.value.distance : 0,
      sentinelStatus: ai?.ok ? ai.value.status : 0,
      sentinelMoved: r.sentinelMoved,
      platformer2d: world.has(hero, og.PlatformerController) ? 1 : 0,
    };
  },
};
