// Camera controllers (og.systems.cameras) on the native host: FirstPersonCamera
// look/pitch clamp/syncBodyYaw, OrbitCamera lookAction + spring-arm collision +
// vcam/CameraBrain routing, PanCamera 2D/3D pan & bounds clamping, pause freeze
// on scaledDt == 0 after first-tick priming, and deterministic snapshot/restore.
import { beforeAll, expect, test } from "bun:test";
import { og, defineSystem } from "@origingame/engine";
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
        shoulderOffset: { x: 0.6, y: 0.25 },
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
  const vcamPos = must(engine.world.get(vcam, og.VirtualCamera)).posedPosition;
  // Wall face is at z = 2.3; with radius 0.2, eye must stay <= 2.3 (pulled well short of z = 6).
  expect(orbit.pull).toBeGreaterThan(3.5);
  expect(vcamPos.z).toBeLessThan(2.3);
  // CameraBrain copied the shot's pose to og.Camera, and its entity stays put.
  expect(must(engine.world.get(vcam, og.Transform)).position.z).toBe(0);
  const cam = must(engine.world.resource(og.Camera));
  expect(cam.position.z).toBeCloseTo(vcamPos.z, 3);
  // Moving the eye inward must not turn the player's aim toward the offset shoulder.
  expect(cam.quaternion.x).toBeCloseTo(0, 5);
  expect(cam.quaternion.y).toBeCloseTo(0, 5);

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

test("PanCamera perspective drag scales with camera fov and pitch foreshortening", () => {
  const dragDelta = (fov: number, pitch: number, dx: number, dy: number) => {
    const engine = start(
      og.game({
        systems: [...og.systems.cameras],
        start(world: World) {
          const cam = must(world.resource(og.Camera));
          cam.orthographic = false;
          cam.fov = fov;
          cam.zoom = 1;
          const rig = must(world.spawn({ name: "rig", position: { x: 0, y: 0, z: 0 } }));
          must(world.insert(rig, og.PanCamera, {
            dragButton: "right",
            smoothTime: 0,
            distance: 20,
            pitch,
            yaw: 0,
          }));
        },
      }),
    );
    expect(engine.advance(1).ok).toBeTrue();
    engine.probe.input({ kind: "pointer", action: "down", x: 100, y: 100, button: "right" } as never);
    expect(engine.advance(1).ok).toBeTrue();
    engine.probe.input({ kind: "pointer", action: "move", x: 100 + dx, y: 100 + dy, button: "right" } as never);
    expect(engine.advance(1).ok).toBeTrue();
    const rig = engine.world.find("rig") as Entity;
    const t = must(engine.world.get(rig, og.PanCamera)).target;
    const view = og.ui.viewport(engine.world);
    engine.destroy();
    return { target: t, height: view.height };
  };

  // At pitch = pi/6 (30 deg), sin(pitch) = 0.5 -> vertical drag moves 2x as far on ground as horizontal drag.
  const pitch30 = Math.PI / 6;
  const { target: t30, height } = dragDelta(60, pitch30, 50, 50);
  const expectedPerPx = (2 * 20 * Math.tan((60 * Math.PI) / 360)) / height;
  expect(t30.x).toBeCloseTo(-50 * expectedPerPx, 3);
  expect(t30.z).toBeCloseTo((-50 * expectedPerPx) / Math.sin(pitch30), 3);
  expect(Math.abs(t30.z) / Math.abs(t30.x)).toBeCloseTo(2.0, 3);

  // Narrower FOV (30 deg) produces proportionally smaller world drag per pixel than 60 deg.
  const { target: tNarrow } = dragDelta(30, pitch30, 50, 0);
  const fovRatio = Math.tan((30 * Math.PI) / 360) / Math.tan((60 * Math.PI) / 360);
  expect(Math.abs(tNarrow.x) / Math.abs(t30.x)).toBeCloseTo(fovRatio, 3);
});

test("Follow2D clamps to active CameraZone without snapping during zone scroll transitions", () => {
  const engine = start(
    og.game({
      systems: [...og.systems.cameras],
      start(world: World) {
        const cam = must(world.resource(og.Camera));
        cam.orthographic = true;
        cam.height = 10;
        cam.zoom = 1;
        // Room A: [0, 0]..[40, 20], Room B: [40, 0]..[80, 20] with 0.5s scroll transition.
        const zoneA = must(world.spawn({ name: "zoneA" }));
        must(world.insert(zoneA, og.CameraZone, { min: { x: 0, y: 0 }, max: { x: 40, y: 20 }, scrollTime: 0.5 }));
        const zoneB = must(world.spawn({ name: "zoneB" }));
        must(world.insert(zoneB, og.CameraZone, { min: { x: 40, y: 0 }, max: { x: 80, y: 20 }, scrollTime: 0.5 }));
        // Hero starts near Room A's right edge (x = 38, y = 18).
        const hero = must(world.spawn({ name: "hero", position: { x: 38, y: 18, z: 0 } }));
        must(world.insert(hero, og.Follow2D, { smoothTime: 0 }));
      },
    }),
  );
  // Tick 1 primes Follow2D and activates zoneA; simulation tracks the hero
  // deterministically without aspect-ratio coupling (viewport edge clamping
  // runs read-only in CameraPresentation during frame extraction).
  expect(engine.advance(2).ok).toBeTrue();
  const camA = must(engine.world.resource(og.Camera));
  expect(camA.zoneActive).toBeTrue();
  expect(camA.zoneMin.x).toBeCloseTo(0, 3);
  expect(camA.zoneMin.y).toBeCloseTo(0, 3);
  expect(camA.zoneMax.x).toBeCloseTo(40, 3);
  expect(camA.zoneMax.y).toBeCloseTo(20, 3);
  expect(camA.position.x).toBeCloseTo(38, 3);
  expect(camA.position.y).toBeCloseTo(18, 3);

  // Cross into zoneB (x = 42, y = 10): zoneFromActive starts scrolling smoothly in simulation.
  const hero = engine.world.find("hero") as Entity;
  must(engine.world.set(hero, og.Transform, { position: { x: 42, y: 10, z: 0 } }));
  expect(engine.advance(2).ok).toBeTrue();
  const camMid = must(engine.world.resource(og.Camera));
  expect(camMid.zoneFromActive).toBeTrue();
  expect(camMid.zoneScroll).toBeLessThan(1);
  expect(camMid.zoneMin.x).toBeCloseTo(40, 3);
  expect(camMid.zoneMax.x).toBeCloseTo(80, 3);
  expect(camMid.position.x).toBeCloseTo(42, 2);

  // Once scroll finishes, zoneFromActive clears and simulation stays deterministic.
  expect(engine.advance(40).ok).toBeTrue();
  const camB = must(engine.world.resource(og.Camera));
  expect(camB.zoneFromActive).toBeFalse();
  expect(camB.zoneScroll).toBeCloseTo(1, 4);
  expect(camB.position.x).toBeCloseTo(42, 3);
  engine.destroy();
});

test("FramingCamera advances time deterministically without mutating vcam Transform in simulation", () => {
  const engine = start(
    og.game({
      systems: [...og.systems.cameras],
      start(world: World) {
        const vcam = must(world.spawn({ name: "vcam" }));
        must(world.insert(vcam, og.VirtualCamera, { priority: 10, fov: 50 }));
        const brain = must(world.resource(og.CameraBrain));
        brain.enabled = true;
        brain.blendTime = 0;
        const subject = must(world.spawn({ name: "subject", position: { x: 0, y: 0, z: 0 } }));
        must(world.insert(subject, og.FramingCamera, {
          height: 2,
          centre: { x: 0, y: 1, z: 0 },
          beats: [0, 0.4, 0.5, 0.5, 0, 0],
          vcam,
        }));
      },
    }),
  );
  expect(engine.advance(2).ok).toBeTrue();
  const subject = engine.world.find("subject") as Entity;
  const vcam = engine.world.find("vcam") as Entity;
  const framing = must(engine.world.get(subject, og.FramingCamera));
  const vcamPos = must(engine.world.get(vcam, og.Transform)).position;
  const cam = must(engine.world.resource(og.Camera));
  expect(framing.time).toBeGreaterThan(0);
  // Aspect-dependent FramingCamera eye solving runs read-only in CameraPresentation.
  expect(vcamPos.x).toBeCloseTo(0, 3);
  expect(vcamPos.y).toBeCloseTo(0, 3);
  expect(vcamPos.z).toBeCloseTo(0, 3);
  expect(cam.position.x).toBeCloseTo(vcamPos.x, 3);
  expect(cam.position.y).toBeCloseTo(vcamPos.y, 3);
  expect(cam.position.z).toBeCloseTo(vcamPos.z, 3);
  engine.destroy();
});

test("OrbitCamera and PanCamera pointer drags produce identical world_hash across host viewport heights", () => {
  const runOrbit = (viewportHeight: number) => {
    const engine = start(
      og.game({
        systems: [...og.systems.cameras],
        start(world: World) {
          const hero = must(world.spawn({ name: "hero", position: { x: 0, y: 0, z: 0 } }));
          must(world.insert(hero, og.OrbitCamera, {
            target: { x: 0, y: 1, z: 0 },
            distance: 6,
            azimuth: 0,
            polar: Math.PI / 2,
            rotateSpeed: 1,
          }));
        },
      }),
    );
    og.ui.previewViewport(engine.world, { ...og.ui.viewport(engine.world), width: 1280, height: viewportHeight });
    expect(engine.advance(1).ok).toBeTrue();
    engine.probe.input({ kind: "pointer", action: "down", x: 100, y: 100, button: "left" } as never);
    expect(engine.advance(1).ok).toBeTrue();
    engine.probe.input({ kind: "pointer", action: "move", x: 180, y: 140, button: "left" } as never);
    expect(engine.advance(1).ok).toBeTrue();
    const hash = (engine.probe.snapshot() as { hash: string }).hash;
    const orbit = must(engine.world.get(engine.world.find("hero") as Entity, og.OrbitCamera));
    engine.destroy();
    return { hash, orbit };
  };

  const runPan = (viewportHeight: number) => {
    const engine = start(
      og.game({
        systems: [...og.systems.cameras],
        start(world: World) {
          const cam = must(world.resource(og.Camera));
          cam.orthographic = false;
          cam.fov = 60;
          cam.zoom = 1;
          const rig = must(world.spawn({ name: "rig", position: { x: 0, y: 0, z: 0 } }));
          must(world.insert(rig, og.PanCamera, {
            dragButton: "right",
            smoothTime: 0,
            distance: 20,
            pitch: Math.PI / 6,
            yaw: 0,
          }));
        },
      }),
    );
    og.ui.previewViewport(engine.world, { ...og.ui.viewport(engine.world), width: 1280, height: viewportHeight });
    expect(engine.advance(1).ok).toBeTrue();
    engine.probe.input({ kind: "pointer", action: "down", x: 100, y: 100, button: "right" } as never);
    expect(engine.advance(1).ok).toBeTrue();
    engine.probe.input({ kind: "pointer", action: "move", x: 160, y: 150, button: "right" } as never);
    expect(engine.advance(1).ok).toBeTrue();
    const hash = (engine.probe.snapshot() as { hash: string }).hash;
    const pan = must(engine.world.get(engine.world.find("rig") as Entity, og.PanCamera));
    engine.destroy();
    return { hash, pan };
  };

  const orbit720 = runOrbit(720);
  const orbit1080 = runOrbit(1080);
  expect(orbit1080.orbit.azimuth).toBeCloseTo(orbit720.orbit.azimuth, 6);
  expect(orbit1080.orbit.polar).toBeCloseTo(orbit720.orbit.polar, 6);
  expect(orbit1080.hash).toBe(orbit720.hash);

  const pan720 = runPan(720);
  const pan1080 = runPan(1080);
  expect(pan1080.pan.target.x).toBeCloseTo(pan720.pan.target.x, 6);
  expect(pan1080.pan.target.z).toBeCloseTo(pan720.pan.target.z, 6);
  expect(pan1080.hash).toBe(pan720.hash);
});

test("og.CameraCut names the shot left, the shot taken and the length of the blend, once a change", () => {
  const cuts: { from: Entity; to: Entity; blend: number }[] = [];
  const Watch = defineSystem("WatchCuts", { reads: [og.CameraCut] }, (_q, _t, world) => {
    for (const { from, to, blend } of world.events(og.CameraCut)) cuts.push({ from, to, blend });
  });
  const engine = start(
    og.game({
      systems: [Watch],
      start(world: World) {
        must(world.resource(og.CameraBrain)).blendTime = 0.25;
        // By priority: `wide` first, `close` with a blend of its own, `hard` with none.
        const shot = (name: string, desc: object) => must(world.insert(must(world.spawn({ name })), og.VirtualCamera, desc));
        shot("wide", { priority: 1 });
        shot("close", { priority: 2, enabled: false, blendTime: 0.5 });
        shot("hard", { priority: 3, enabled: false, blendTime: 0 });
      },
    }),
  );
  const w = engine.world;
  const [wide, close, hard] = ["wide", "close", "hard"].map((name) => w.find(name) as Entity) as [Entity, Entity, Entity];
  const none = 0 as Entity;
  const after = (e: Entity, enabled: boolean) => {
    cuts.length = 0;
    must(w.set(e, og.VirtualCamera, { enabled }));
    expect(engine.advance(40).ok).toBeTrue();
    return [...cuts];
  };
  // The first live shot of a world cuts, whatever the brain's blend is.
  expect(engine.advance(40).ok).toBeTrue();
  expect(cuts).toEqual([{ from: none, to: wide, blend: 0 }]);
  expect(after(close, true)).toEqual([{ from: wide, to: close, blend: 0.5 }]);
  expect(after(hard, true)).toEqual([{ from: close, to: hard, blend: 0 }]);
  // One that is not live comes and goes in silence; losing the live one takes the next, by the brain's blend.
  expect(after(close, false)).toEqual([]);
  expect(after(hard, false)).toEqual([{ from: hard, to: wide, blend: 0.25 }]);
  expect(after(wide, false)).toEqual([{ from: wide, to: none, blend: 0 }]);
  engine.destroy();
});

test("Machines that share a world look their own way through a controller's vcam", () => {
  const controllers = {
    OrbitCamera: { lookAction: "look" },
    // (The body it turns by default is the world's.)
    FirstPersonCamera: { lookAction: "look", syncBodyYaw: false },
    PanCamera: { panAction: "look" },
  } as const;
  for (const [name, fields] of Object.entries(controllers)) {
    const game = og.game({
      systems: [...og.systems.cameras],
      start(world: World) {
        must(og.input.defineAction(world, { name: "look", kind: "axis2", bindings: [{ up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" }] }));
        const vcam = must(world.spawn({ name: "vcam" }));
        must(world.insert(vcam, og.VirtualCamera, { priority: 10 }));
        const hero = must(world.spawn({ name: "hero" }));
        // A shared world is not heard from its camera: one of the game's own ears.
        must(world.insert(hero, og.AudioListener));
        must((world.insert as Function)(hero, (og as unknown as Record<string, unknown>)[name], { ...fields, vcam }));
      },
    });
    const [mine, theirs] = [start(game), start(game)];
    theirs.probe.input({ kind: "key", key: "ArrowRight", action: "down" } as never);
    for (const engine of [mine, theirs]) expect(engine.advance(5).ok).toBeTrue();
    const view = (engine: Engine) => {
      const { position, quaternion } = must(engine.world.resource(og.Camera));
      return { position: { ...position }, quaternion: { ...quaternion } };
    };
    expect(view(theirs), name).not.toEqual(view(mine));
    const hash = (engine: Engine) => (engine.probe.snapshot() as { hash: string }).hash;
    expect(hash(theirs), name).toBe(hash(mine));
    mine.destroy();
    theirs.destroy();
  }
});
