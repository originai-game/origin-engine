import { defineSystem, math, og, type Entity, type World } from "@origingame/engine";
import { BreakCrate, CavernRun, HERO_TUNING, LAYER, PatrolSlime, Runner, RunnerHit, Shard, ShardCollected } from "./state.ts";

function burst(world: World, id: string, x: number, y: number): void {
  const vfx = og.load.vfx(world, id);
  if (!vfx.ok) return;
  const e = world.spawn({ position: { x, y, z: 0 } });
  if (e.ok) world.insert(e.value, og.Vfx, { asset: vfx.value, startTick: world.tick, layered: true, layer: LAYER.vfx, despawn: true });
}

export const CavernShards = defineSystem(
  "CavernShards",
  {
    queries: {
      shards: {
        all: [Shard, og.Transform],
        write: [Shard, og.Transform],
      },
    },
    writes: [ShardCollected],
    access: {
      read: [og.Transform],
      write: [og.Vfx],
      resourcesWrite: [CavernRun],
    },
    state: "session",
    value: "playing",
  },
  (q, time, world) => {
    const hero = world.find("hero");
    const heroT = hero !== null ? world.get(hero, og.Transform) : null;
    const runRes = world.resource(CavernRun);
    if (!heroT?.ok || !runRes.ok) return;

    const hx = heroT.value.position.x;
    const hy = heroT.value.position.y + 1.0;

    const list: Entity[] = [];
    for (const arch of q.archetypes()) {
      for (let i = 0; i < arch.count; i++) list.push(arch.entity(i));
    }

    for (const shardEnt of list) {
      const sRes = world.get(shardEnt, Shard);
      const tRes = world.get(shardEnt, og.Transform);
      if (!sRes.ok || !tRes.ok || sRes.value.collected) continue;

      const bobY = sRes.value.homeY + math.sin(time.elapsed * 3.5 + sRes.value.phase) * 0.16;
      const sx = tRes.value.position.x;
      world.set(shardEnt, og.Transform, { position: { x: sx, y: bobY, z: 0 } });

      if (math.sqrt((hx - sx) ** 2 + (hy - bobY) ** 2) <= 1.35) {
        world.set(shardEnt, Shard, { ...sRes.value, collected: true });
        runRes.value.shards += 1;
        burst(world, "base/fx/pickup", sx, bobY);
        world.emit(ShardCollected, { shard: shardEnt, total: runRes.value.shards });
        world.despawn(shardEnt);
      }
    }
  },
);

export const CavernFoes = defineSystem(
  "CavernFoes",
  {
    queries: {
      slimes: {
        all: [PatrolSlime, og.Transform, og.Sprite],
        write: [PatrolSlime, og.Transform, og.Sprite],
      },
    },
    writes: [RunnerHit],
    access: {
      read: [og.Transform],
      write: [Runner, og.PlatformerController, og.Vfx, BreakCrate],
      resourcesWrite: [CavernRun, og.Camera],
    },
    after: ["RunnerControl"],
    state: "session",
    value: "playing",
  },
  (q, time, world) => {
    const dt = time.scaledDt;
    const hero = world.find("hero");
    if (hero === null) return;
    const heroT = world.get(hero, og.Transform);
    const runnerRes = world.get(hero, Runner);
    const runRes = world.resource(CavernRun);
    if (!heroT.ok || !runnerRes.ok || !runRes.ok) return;

    const runner = { ...runnerRes.value };
    const hpPos = heroT.value.position;
    let runnerDirty = false;

    // 1. Check slash hits against destructible cavern crates.
    if (runner.slashActive || runner.dashTicks > 0) {
      for (let i = 0; i < 4; i++) {
        const crate = world.find(`crate-${i}`);
        if (crate === null) continue;
        const cRes = world.get(crate, BreakCrate);
        const ctRes = world.get(crate, og.Transform);
        if (!cRes.ok || !ctRes.ok || cRes.value.broken) continue;
        const dx = ctRes.value.position.x - hpPos.x;
        const dy = Math.abs(ctRes.value.position.y - hpPos.y);
        if (dx * runner.facing > -0.3 && Math.abs(dx) <= HERO_TUNING.attackReach && dy <= 1.8) {
          world.set(crate, BreakCrate, { hp: 0, broken: true });
          runRes.value.cratesBroken += 1;
          burst(world, "base/fx/poof", ctRes.value.position.x, ctRes.value.position.y + 0.6);
          world.despawn(crate);
        }
      }
    }

    // 2. Step patrolling slimes, handle slash hits, and apply knockback via velocityOp = "add".
    const slimes: Entity[] = [];
    for (const arch of q.archetypes()) {
      for (let i = 0; i < arch.count; i++) slimes.push(arch.entity(i));
    }

    for (const slimeEnt of slimes) {
      const sRes = world.get(slimeEnt, PatrolSlime);
      const tRes = world.get(slimeEnt, og.Transform);
      if (!sRes.ok || !tRes.ok || sRes.value.dead) continue;

      const slime = { ...sRes.value };
      let sx = tRes.value.position.x;
      const sy = tRes.value.position.y;

      if (slime.hurtTicks > 0) {
        slime.hurtTicks -= 1;
      } else {
        sx += slime.dir * 2.1 * dt;
        if (sx >= slime.homeX + slime.range) slime.dir = -1;
        else if (sx <= slime.homeX - slime.range) slime.dir = 1;
        world.set(slimeEnt, og.Transform, { position: { x: sx, y: sy, z: 0 } });
        world.set(slimeEnt, og.Sprite, { flipX: slime.dir < 0 });
      }

      // Hero slash hits slime.
      const dx = sx - hpPos.x;
      const dy = Math.abs(sy - hpPos.y);
      if (runner.slashActive && slime.hurtTicks === 0 && dx * runner.facing > -0.2 && Math.abs(dx) <= HERO_TUNING.attackReach && dy <= 1.6) {
        slime.hp = Math.max(0, slime.hp - 1);
        slime.hurtTicks = 14;
        burst(world, "base/fx/hit", sx, sy + 0.7);
        if (slime.hp === 0) {
          slime.dead = true;
          runRes.value.foesDefeated += 1;
          world.set(slimeEnt, PatrolSlime, slime);
          world.despawn(slimeEnt);
          continue;
        }
      }

      // Contact hazard hurts hero with velocityOp = "add" knockback (not while dashing or invulnerable).
      if (runner.invulnTicks === 0 && runner.dashTicks === 0 && Math.abs(dx) < 0.95 && dy < 1.15) {
        runner.hp = Math.max(1, runner.hp - 1);
        runner.invulnTicks = HERO_TUNING.invulnTicks;
        runnerDirty = true;
        const away = hpPos.x < sx ? -1 : 1;
        world.set(hero, og.PlatformerController, {
          velocityOp: "add",
          velocityArg: { x: away * 8.0, y: 6.5 },
        });
        og.camera.shake(world, 0.32);
        burst(world, "base/fx/hit", hpPos.x, hpPos.y + 0.9);
        world.emit(RunnerHit, { damage: 1, remainingHp: runner.hp });
      }

      world.set(slimeEnt, PatrolSlime, slime);
    }

    if (runnerDirty) world.set(hero, Runner, runner);
  },
);
