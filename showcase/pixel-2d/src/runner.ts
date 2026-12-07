import { CHARACTER_LANDED, defineSystem, og, type Entity, type World } from "@origingame/engine";
import { CavernRun, HERO_TUNING, LAYER, Runner } from "./state.ts";

function spawnPixelVfx(world: World, id: string, x: number, y: number, flipX = false): void {
  const asset = og.load.vfx(world, id);
  if (!asset.ok) return;
  const e = world.spawn({
    position: { x, y, z: 0 },
    scale: { x: flipX ? -1 : 1, y: 1, z: 1 },
  });
  if (e.ok) {
    world.insert(e.value, og.Vfx, { asset: asset.value, startTick: world.tick, layered: true, layer: LAYER.vfx, despawn: true });
  }
}

export const RunnerControl = defineSystem(
  "RunnerControl",
  {
    queries: {
      runners: {
        all: [Runner, og.Transform, og.PlatformerController, og.Sprite, og.AnimationGraph],
        write: [Runner, og.Transform, og.PlatformerController, og.Sprite, og.AnimationGraph],
      },
    },
    reads: [og.CharacterEvent, og.FlipbookEvent],
    access: {
      write: [og.Vfx],
      resources: [CavernRun],
    },
    state: "session",
    value: "playing",
  },
  (q, time, world) => {
    const dt = time.scaledDt;
    let hero: Entity = 0 as Entity;
    for (const arch of q.archetypes()) {
      if (arch.count > 0) {
        hero = arch.entity(0);
        break;
      }
    }
    if (hero === 0) return;

    const rRes = world.get(hero, Runner);
    const tRes = world.get(hero, og.Transform);
    const pcRes = world.get(hero, og.PlatformerController);
    if (!rRes.ok || !tRes.ok || !pcRes.ok) return;

    const runner = { ...rRes.value };
    const pc = pcRes.value;
    const pos = tRes.value.position;

    if (runner.dashCooldown > 0) runner.dashCooldown -= 1;
    if (runner.invulnTicks > 0) runner.invulnTicks -= 1;
    if (runner.attackTicks > 0) runner.attackTicks -= 1;
    runner.landTimer = Math.max(0, runner.landTimer - dt);
    runner.slashActive = false;

    for (const ev of world.events(og.CharacterEvent)) {
      if (ev.entity === hero && ev.kind === CHARACTER_LANDED && ev.speed < -8) {
        runner.landTimer = 0.14;
        spawnPixelVfx(world, "base/fx/dust", pos.x, pos.y);
      }
    }

    for (const ev of world.events(og.FlipbookEvent)) {
      if (ev.entity === hero && ev.name === "hit") {
        runner.slashActive = true;
      }
    }

    const runAxis = og.input.actionValue(world, "move");
    const jumpHeld = og.input.isActionDown(world, "jump");
    const downHeld = og.input.isActionDown(world, "down");
    const dashPressed = og.input.consume(world, "dash");
    const attackPressed = og.input.consume(world, "attack");

    if (Math.abs(runAxis) > 0.15 && runner.dashTicks === 0 && runner.attackTicks === 0) {
      runner.facing = runAxis > 0 ? 1 : -1;
    }

    // Dash using PlatformerController.velocityOp = "set" (zero velocity negation hack).
    let triggeredDash = false;
    if (dashPressed && runner.dashTicks === 0 && runner.dashCooldown === 0) {
      runner.dashTicks = HERO_TUNING.dashTicks;
      runner.dashCooldown = HERO_TUNING.dashCooldownTicks;
      triggeredDash = true;
      spawnPixelVfx(world, "base/fx/poof", pos.x, pos.y + 0.8, runner.facing < 0);
    }

    let triggeredAttack = false;
    if (attackPressed && runner.attackTicks === 0) {
      runner.attackTicks = HERO_TUNING.attackTicks;
      runner.slashActive = true;
      triggeredAttack = true;
      spawnPixelVfx(world, "base/fx/slash", pos.x + runner.facing * 0.9, pos.y + 1.0, runner.facing < 0);
    }

    if (runner.dashTicks > 0) {
      runner.dashTicks -= 1;
      world.set(hero, og.PlatformerController, {
        run: runner.facing,
        jump: false,
        down: false,
        velocityOp: "set",
        velocityArg: { x: runner.facing * HERO_TUNING.dashSpeed, y: 0 },
      });
    } else if (triggeredDash) {
      world.set(hero, og.PlatformerController, {
        run: runner.facing,
        jump: false,
        down: false,
        velocityOp: "set",
        velocityArg: { x: runner.facing * HERO_TUNING.dashSpeed, y: 0 },
      });
    } else {
      const planted = runner.attackTicks > 0 && pc.grounded;
      world.set(hero, og.PlatformerController, {
        run: planted ? 0 : runAxis,
        jump: jumpHeld,
        down: downHeld,
      });
    }

    // Respawn cleanly at checkpoint on pit fall using velocityOp = "set" (zero negation hack).
    if (pos.y < -3) {
      const run = world.resource(CavernRun);
      const cx = run.ok ? run.value.checkpointX : 6;
      world.set(hero, og.Transform, { position: { x: cx, y: 5.5, z: 0 } });
      world.set(hero, og.PlatformerController, { velocityOp: "set", velocityArg: { x: 0, y: 0 } });
      runner.invulnTicks = HERO_TUNING.invulnTicks;
      spawnPixelVfx(world, "base/fx/poof", cx, 5.5);
    }

    // Drive sprite state graph via named parameters (zero numbered p0..p4 slots).
    const speed = Math.abs(pc.velocity.x);
    og.anim.setParams(world, hero, {
      speed,
      grounded: pc.grounded ? 1 : 0,
      vy: pc.velocity.y,
      attack: triggeredAttack ? 1 : 0,
      land: runner.landTimer > 0 ? 1 : 0,
    });

    const blink = runner.invulnTicks > 0 && Math.floor(runner.invulnTicks / 4) % 2 === 0;
    world.set(hero, og.Sprite, { flipX: runner.facing < 0, opacity: blink ? 0.4 : 1 });
    world.set(hero, Runner, runner);
  },
);
