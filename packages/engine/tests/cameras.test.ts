// Camera controllers (og.systems.cameras) on the native host: FirstPersonCamera
// look/pitch clamp/syncBodyYaw, OrbitCamera lookAction + spring-arm collision +
// vcam/CameraBrain routing, PanCamera 2D/3D pan & bounds clamping, pause freeze
// on scaledDt == 0 after first-tick priming, and deterministic snapshot/restore.
import { beforeAll, expect, test } from "bun:test";
import { og } from "@origingame/engine";
import type { Entity, World } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type Engine, type GameToken } from "../src/runtime.ts";

beforeAll(() => {
  loadNativeHost();
});

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function start(game: unknown): Engine {
  return must(createEngine(game as GameToken));
}

test("FirstPersonCamera turns with lookAction, clamps pitch, syncs body yaw and freezes when paused", () => {
  const game = og.game({
    systems: [...og.systems.cameras],
    start(world: World) {
      must(
        og.input.defineAction(world, {
          name: "look",
          kind: "axis2",
          bindings: [{ control: "mouse.xy" }, { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" }],
        }),
      );
      const hero = must(world.spawn({ name: "hero", position: { x: 2, y: 0, z: 3 } }));
      must(world.insert(hero, og.FirstPersonCamera, {
        eyeOffset: { x: 0, y: 1.6, z: 0 },
        lookAction: "look",
        minPitch: -1.0,
        maxPitch: 1.0,
        sensitivity: 0.2,
        syncBodyYaw: true,
      }));
    },
  });
  const engine = start(game);
  // First tick with timeScale 0 still snaps camera to initial eye pose.
  must(og.time.setScale(engine.world, 0));
  expect(engine.advance(1).ok).toBeTrue();
  const cam0 = must(engine.world.resource(og.Camera));
  expect(cam0.position.x).toBeCloseTo(2, 4);
  expect(cam0.position.y).toBeCloseTo(1.6, 4);
  expect(cam0.position.z).toBeCloseTo(3, 4);

  // While paused (scaledDt == 0), look input does not move yaw or pitch.
  engine.probe.input({ kind: "key", key: "ArrowRight", action: "down" } as never);
  expect(engine.advance(2).ok).toBeTrue();
  const hero = engine.world.find("hero") as Entity;
  expect(must(engine.world.get(hero, og.FirstPersonCamera)).yaw).toBeCloseTo(0, 5);
  expect(must(engine.world.get(hero, og.FirstPersonCamera)).pitch).toBeCloseTo(0, 5);

  // Unpause: look right turns yaw and syncs body yaw; pitch clamps to maxPitch.
  must(og.time.setScale(engine.world, 1));
  expect(engine.advance(3).ok).toBeTrue();
  const fp1 = must(engine.world.get(hero, og.FirstPersonCamera));
  expect(fp1.yaw).not.toBe(0);
  const bodyRot = must(engine.world.get(hero, og.Transform)).quaternion;
  expect(Math.abs(bodyRot.y)).toBeGreaterThan(0.1);
  must(engine.world.set(hero, og.FirstPersonCamera, { pitch: 5.0 }));
  expect(engine.advance(1).ok).toBeTrue();
  expect(must(engine.world.get(hero, og.FirstPersonCamera)).pitch).toBeCloseTo(1.0, 4);
  engine.destroy();
});

test("OrbitCamera pulls clear of walls with spring-arm collision and routes through vcam", () => {
  const game = og.game({
    systems: [...og.systems.cameras],
    start(world: World) {
      // Solid wall directly behind the hero at z = 2.5 (camera wants z = 6).
      const wall = must(world.spawn({ name: "wall", position: { x: 0, y: 1.5, z: 2.5 } }));
      must(world.insert(wall, og.Collider, { shape: "box", size: { x: 10, y: 4, z: 0.4 } }));
      const vcam = must(world.spawn({ name: "vcam" }));
      must(world.insert(vcam, og.VirtualCamera, { priority: 10, fov: 60 }));
      const brain = must(world.resource(og.CameraBrain));
      brain.enabled = true;
      brain.blendTime = 0;
      const hero = must(world.spawn({ name: "hero", position: { x: 0, y: 0, z: 0 } }));
      must(world.insert(hero, og.Collider, { shape: "capsule", radius: 0.3, height: 1.0 }));
      must(world.insert(hero, og.OrbitCamera, {
        target: { x: 0, y: 1.4, z: 0 },
        distance: 6,
        azimuth: 0,
        polar: Math.PI / 2,
        collide: true,
        radius: 0.2,
        recoverTime: 0.2,
        vcam,
      }));
    },
  });
  const engine = start(game);
  expect(engine.advance(3).ok).toBeTrue();
  const hero = engine.world.find("hero") as Entity;
  const vcam = engine.world.find("vcam") as Entity;
  const orbit = must(engine.world.get(hero, og.OrbitCamera));
  const vcamPos = must(engine.world.get(vcam, og.Transform)).position;
  // Wall face is at z = 2.3; with radius 0.2, eye must stay <= 2.3 (pulled well short of z = 6).
  expect(orbit.pull).toBeGreaterThan(3.5);
  expect(vcamPos.z).toBeLessThan(2.3);
  // CameraBrain copied vcam's Transform to og.Camera.
  const cam = must(engine.world.resource(og.Camera));
  expect(cam.position.z).toBeCloseTo(vcamPos.z, 3);

  // Removing wall allows spring arm to ease back out towards distance 6.
  must(engine.world.despawn(engine.world.find("wall") as Entity));
  expect(engine.advance(30).ok).toBeTrue();
  expect(must(engine.world.get(hero, og.OrbitCamera)).pull).toBeLessThan(0.5);
  expect(must(engine.world.resource(og.Camera)).position.z).toBeGreaterThan(5.0);
  engine.destroy();
});

test("PanCamera pans, clamps to bounds and replays identically after restore", () => {
  const engine = start(
    og.game({
      systems: [...og.systems.cameras],
      start(world: World) {
        must(
          og.input.defineAction(world, {
            name: "pan",
            kind: "axis2",
            bindings: [{ up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" }],
          }),
        );
        const rig = must(world.spawn({ name: "rig", position: { x: 0, y: 0, z: 0 } }));
        must(world.insert(rig, og.PanCamera, {
          panAction: "pan",
          panSpeed: 20,
          smoothTime: 0.05,
          distance: 15,
          pitch: 1.0,
          clamp: true,
          boundsMin: { x: -5, y: -5 },
          boundsMax: { x: 5, y: 5 },
        }));
      },
    }),
  );

  engine.probe.input({ kind: "key", key: "KeyD", action: "down" } as never);
  expect(engine.advance(30).ok).toBeTrue();
  const snap = must(engine.world.snapshot());
  const rig = engine.world.find("rig") as Entity;
  expect(must(engine.world.get(rig, og.PanCamera)).target.x).toBeCloseTo(5, 4);
  expect(engine.advance(20).ok).toBeTrue();
  const hashA = (engine.probe.snapshot() as { hash: string }).hash;

  must(engine.world.restore(snap));
  engine.probe.input({ kind: "key", key: "KeyD", action: "down" } as never);
  expect(engine.advance(20).ok).toBeTrue();
  const hashRestored = (engine.probe.snapshot() as { hash: string }).hash;
  expect(hashRestored).toBe(hashA);
  engine.destroy();
});
