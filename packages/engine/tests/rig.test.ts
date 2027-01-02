// Contracts of the mechanisms a game takes from the engine instead of copying:
// - og.rig: each view's camera controller and projection, and where `rig.move` moves a hero
// - og.systems.climb: what it climbs, where its hands are, and what it gives back, also when cut short
// - og.systems.reaction: who flinches, falls and gets up, and what it gives back
// - og.systems.swim: who floats, crawls and dives, on a swell and into other water too, and what it gives back
// - og.nav.gridFromBoxes and og.nav.slideBox
// - og.abilities.statValue, og.abilities.view and og.abilities.statuses
// - useRecord, useResource and useRead: the world as a component reads it for each frame drawn
// - og.platform.submitBest's improvement rule, and that it never replaces a better stored best
import { beforeAll, expect, test } from "bun:test";
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { testTempDir } from "./support/temp.ts";
import { cookProject } from "./support/og-bin.ts";
import { NAV_MOVING, defineResource, defineSystem, f64, og, quat, vec3 } from "@origingame/engine";
import type { Entity, RigView, Vector3, World } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type Engine, type GameToken } from "../src/runtime.ts";
import { localPlatform, memoryPersistence } from "../src/platform-local.ts";
import { createRenderEffect, mount, useRead, useRecord, useResource } from "../src/ui/index.ts";

beforeAll(() => {
  loadNativeHost();
});

test("gait follows horizontal travel in rig units; facing takes the short arc across ±π", () => {
  const v = { x: 3, y: -12, z: 4 };
  expect(og.anim.gaitSpeed(0, v, 0.45)).toBeCloseTo(3.6);
  expect(og.anim.gaitSpeed(3.6, { x: 0, y: 0, z: 0 }, 0.1)).toBeCloseTo(2.8);
  expect(og.anim.gaitSpeed(0, v, 0.1, 10, 2)).toBe(0.5);
  expect(og.anim.gaitSpeed(2, v, 0.1, 20, 2)).toBe(2.5);
  expect(og.anim.gaitSpeed(4, v, 0.1, 20, 2)).toBe(3);
  expect(og.anim.gaitSpeed(4, v, 0, 20, 2)).toBe(4);
  const start = og.transform.fromHeading(Math.PI - 0.2);
  const end = -Math.PI + 0.2;
  const half = og.anim.turn(start, end, 0.1, 10 * Math.LN2);
  expect(Math.abs(og.transform.heading(half))).toBeCloseTo(Math.PI, 5);
  const split = og.anim.turn(half, end, 0.1, 10 * Math.LN2);
  expect(og.transform.heading(split)).toBeCloseTo(og.transform.heading(og.anim.turn(start, end, 0.2, 10 * Math.LN2)), 5);
});

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function start(game: unknown): Engine {
  return must(createEngine(game as GameToken));
}

test("a library pair turns in the lead's frame and uses the lead's legs for spacing", () => {
  const root = testTempDir("pair-");
  const assets = fileURLToPath(new URL("../../../tests/fixtures/motion/assets/", import.meta.url));
  try {
    mkdirSync(join(root, "assets"));
    mkdirSync(join(root, "content"));
    mkdirSync(join(root, "src"));
    writeFileSync(join(root, "src/main.ts"), "export {};");
    writeFileSync(join(root, "og-project.json"), '{"engine":"0.1.1"}');
    writeFileSync(join(root, "project.ts"), `import { defineProject } from "@origingame/engine/author"; export default defineProject({ name: "Pair", id: "pair", entry: "src/main.ts" });`);
    for (const file of ["strider.glb", "stout.glb", "pair.gltf"]) {
      if (file.endsWith(".glb")) copyFileSync(join(assets, "models", file), join(root, "assets", file));
      writeFileSync(join(root, "content", file.split(".")[0] + ".ts"), `import { file } from "@origingame/engine/author"; export default file.import({kind:"model",source:"assets/${file}"});`);
    }
    const bytes = new Uint8Array(readFileSync(join(assets, "anims/humanoid-clips.glb")));
    const end = 20 + new DataView(bytes.buffer).getUint32(12, true);
    const gltf = JSON.parse(new TextDecoder().decode(bytes.subarray(20, end)));
    gltf.buffers[0].uri = "pair.bin";
    writeFileSync(join(root, "assets/pair.bin"), bytes.subarray(end + 8));
    gltf.animations[0].extras = { placement: { startYawDegrees: 30, relativeYawDegrees: 0, offsetXMeters: 0, offsetZMeters: 0 } };
    const placement = { startYawDegrees: -15, relativeYawDegrees: -45, offsetXMeters: 3, offsetZMeters: -2 };
    gltf.animations[1].extras = { placement: { ...placement, offsetXMeters: "bad" } };
    writeFileSync(join(root, "assets/pair.gltf"), JSON.stringify(gltf));
    expect(() => cookProject(root, root)).toThrow(/run.*placement.offsetXMeters/);
    gltf.animations[1].extras = { placement };
    writeFileSync(join(root, "assets/pair.gltf"), JSON.stringify(gltf));
    cookProject(root, root);
    const engine = must(createEngine(og.game({}) as unknown as GameToken, { root }));
    try {
      const w = engine.world;
      const actors = ["strider", "stout"].map((model, i) => {
        const actor = must(w.spawn({ name: model }));
        must(w.insert(actor, og.Skeleton, { asset: must(og.load.animation(w, `base/${model}`)).skeleton }));
        return { actor, id: i ? "base/pair#run" : "base/pair#walk" };
      });
      must(og.anim.playGroup(w, { actors, position: { x: 4, y: 0, z: 7 }, heading: Math.PI / 3 }));
      const partner = must(w.get(actors[1]!.actor, og.Transform));
      // Lead faces +X. Leg lengths: source 0.90, lead 1.14, partner 0.62 metres.
      expect(partner.position.x).toBeCloseTo(4 - 2 * 1.14 / 0.9, 5);
      expect(partner.position.z).toBeCloseTo(7 - 3 * 1.14 / 0.9, 5);
      expect(og.transform.heading(partner.quaternion)).toBeCloseTo(Math.PI / 4, 5);
      must(engine.advance(1));
      for (const { actor } of actors) expect(must(w.get(actor, og.AnimationPlayer)).time).toBeCloseTo(1 / 60, 6);
    } finally { engine.destroy(); }
  } finally { rmSync(root, { recursive: true, force: true }); }
});

/** A project at `root` with a woman and the everyday pack's files. */
function everyday(root: string, files: readonly string[]): void {
  const pack = fileURLToPath(new URL("../../anim-packs/everyday", import.meta.url));
  for (const dir of ["assets/anim/everyday", "content/anim/everyday", "src"]) mkdirSync(join(root, dir), { recursive: true });
  writeFileSync(join(root, "src/main.ts"), "export {};");
  writeFileSync(join(root, "og-project.json"), '{"engine":"0.1.1"}');
  writeFileSync(join(root, "project.ts"), `import { defineProject } from "@origingame/engine/author"; export default defineProject({ name: "Stride", id: "stride", entry: "src/main.ts" });`);
  for (const name of files) {
    copyFileSync(join(pack, `${name}.glb`), join(root, `assets/anim/everyday/${name}.glb`));
    copyFileSync(join(pack, `content/${name}.ts`), join(root, `content/anim/everyday/${name}.ts`));
  }
  writeFileSync(join(root, "content/woman.ts"), `import { file } from "@origingame/engine/author"; export default file.model({ kind: "geometry", desc: { items: [
    { name: "cloth", input: { kind: "material", desc: {} } },
    { name: "woman", input: { kind: "human", desc: { height: 1.6, sex: 1, suit: {}, materials: { suit: "cloth" } } } },
  ] } });`);
  cookProject(root, root);
}

test("og.anim.travel walks, stops and turns a person with still feet and level hips", () => {
  const root = testTempDir("stride-");
  try {
    everyday(root, ["walk", "run"]);
    // From each second on, the speed and the heading asked for.
    const plan = [[0, 0, 0], [0.5, 1.4, 0], [3, 3.6, 0], [5, 0, 0], [7, 1.4, Math.PI / 2],
      // Stops, and thinks better of it while still under way.
      [10, 0, Math.PI / 2], [10.2, 1.4, Math.PI / 2], [11.5, 0, Math.PI / 2]] as const;
    const engine = must(createEngine(og.game({ tick: 60 }) as unknown as GameToken, { root }));
    try {
      const w = engine.world;
      const ground = must(w.spawn({ position: { x: 0, y: -0.25, z: 0 } }));
      must(w.insert(ground, og.Collider, { shape: "box", size: { x: 100, y: 0.5, z: 100 } }));
      const { skeleton } = must(og.load.animation(w, "base/woman"));
      const clip = (id: string) => must(og.anim.libraryClip(w, { id: `base/anim/everyday/${id}`, target: skeleton }));
      const actor = must(w.spawn({ name: "walker" }));
      must(w.insert(actor, og.Skeleton, { asset: skeleton }));
      must(w.insert(actor, og.AnimationGraph, { asset: must(og.anim.graph(w, og.anim.stride({
        still: clip("walk#still"), start: clip("walk#start"), walk: clip("walk#walk"), run: clip("run#run"),
        stop: clip("walk#stop"), turnLeft: clip("walk#turnLeft"), turnRight: clip("walk#turnRight"),
      }))) }));
      const bones = must(og.anim.humanoid(w, { skeleton })).bones;
      const node = (bone: string) => bones.find(b => b.bone === bone)!.nodeIndex;
      const states: string[] = [];
      const slips: number[] = [], sole = bones.find(b => b.bone === "leftFoot")!.restPosition.y;
      let last: { x: number; z: number }[] = [];
      for (let i = 1; i <= 14 * 60; i++) {
        const t = i / 60, [, speed, way] = plan.filter(p => t >= p[0]).at(-1)!;
        const at = must(w.get(actor, og.Transform));
        const { heading, velocity } = must(og.anim.travel(w, actor, {
          heading: og.transform.heading(at.quaternion), velocity: { x: speed * Math.sin(way), y: 0, z: speed * Math.cos(way) }, dt: 1 / 60,
        }));
        const position = { x: at.position.x + velocity.x / 60, y: 0, z: at.position.z + velocity.z / 60 };
        must(w.set(actor, og.Transform, { position, quaternion: og.transform.fromHeading(heading) }));
        must(engine.advance(1));
        const state = must(og.anim.stateName(w, actor))!;
        if (state !== states.at(-1)) states.push(state);
        const hips = must(og.anim.getNodeMatrix(w, actor, node("hips"))).elements;
        expect(hips[13]! / bones[0]!.restPosition.y, `hips at ${t} s`).toBeGreaterThan(0.9);
        // A shoe lands on its heel, 4 cm behind the ankle on the sole, and leaves from its ball.
        const points = ["left", "right"].flatMap(side => [[`${side}Toes`, 0, 0], [`${side}Foot`, -0.8 * sole, -0.04]] as const).map(([bone, up, ahead]) => {
          const e = must(og.anim.getNodeMatrix(w, actor, node(bone))).elements;
          const x = e[12]! + e[4]! * up + e[8]! * ahead, z = e[14]! + e[6]! * up + e[10]! * ahead;
          return { x: position.x + x * Math.cos(heading) + z * Math.sin(heading), z: position.z + z * Math.cos(heading) - x * Math.sin(heading) };
        });
        // In a steady walk one of them carries: the stillest.
        if ((t > 2 && t < 3) || (t > 9 && t < 10)) slips.push(Math.min(...points.map((p, k) => Math.hypot(p.x - last[k]!.x, p.z - last[k]!.z) * 1000)));
        last = points;
      }
      // A step is some 30 ticks, and for two or three of them the weight goes from one shoe to the other.
      slips.sort((a, b) => a - b);
      expect(slips[Math.floor(slips.length * 0.9)]!, "a shoe stands, mm a tick").toBeLessThan(5);
      expect(slips.at(-1)!, "a shoe stands while the weight changes, mm a tick").toBeLessThan(10);
      // Who is asked on before the step that stops has begun walks on without one.
      expect(states.join(" ")).toMatch(/^still start move stop\w+ still turnLeft move (stop\w+ move )?stop\w+ still$/);
      const end = must(w.get(actor, og.Transform));
      expect(og.transform.heading(end.quaternion)).toBeCloseTo(Math.PI / 2, 2);

      // Up six steps and down again: no shoe goes into a step, and one stands on it.
      const [first, tread, rise] = [2, 0.3, 0.16];
      const height = (z: number) => rise * Math.max(0, Math.min(6, Math.floor((z - first) / tread) + 1, Math.ceil((first + 18 * tread - z) / tread)));
      for (let i = 0; i < 18; i++) {
        const z = first + (i + 0.5) * tread, y = height(z);
        const step = must(w.spawn({ position: { x: 20, y: y / 2, z } }));
        must(w.insert(step, og.Collider, { shape: "box", size: { x: 2, y, z: tread } }));
      }
      const rest = (bone: string) => bones.find(b => b.bone === bone)!.restPosition.y;
      must(w.set(actor, og.Transform, { position: { x: 20, y: 0, z: 0 }, quaternion: og.transform.fromHeading(0) }));
      must(engine.advance(60));
      let stood = 0, ticks = 0;
      for (let at = must(w.get(actor, og.Transform)).position; at.z < first + 20 * tread; ticks++) {
        const { velocity } = must(og.anim.travel(w, actor, { heading: 0, velocity: { x: 0, y: 0, z: 1.4 }, dt: 1 / 60 }));
        const z = at.z + velocity.z / 60;
        at = { x: 20, y: at.y + (height(z) - at.y) / 6, z };
        must(w.set(actor, og.Transform, { position: at }));
        must(engine.advance(1));
        const over = ["leftFoot", "leftToes", "rightFoot", "rightToes"].map(bone => {
          const e = must(og.anim.getNodeMatrix(w, actor, node(bone))).elements;
          return at.y + e[13]! - rest(bone) - height(at.z + e[14]!);
        });
        expect(Math.min(...over), `a shoe is out of the steps at ${z} m`).toBeGreaterThan(-0.03);
        stood += Number(over.some(gap => gap < 0.03));
      }
      expect(stood / ticks, "a shoe is on a step").toBeGreaterThan(0.8);

      // Put down from a height, it stands on the ground it comes to at once.
      const hill = must(w.spawn({ position: { x: 40, y: 1.5, z: 0 } }));
      must(w.insert(hill, og.Collider, { shape: "box", size: { x: 4, y: 3, z: 4 } }));
      must(w.set(actor, og.Transform, { position: { x: 40, y: 3, z: 0 } }));
      // It stands: a walker would have a shoe in the air.
      for (let i = 0; i < 90; i++) {
        must(og.anim.travel(w, actor, { heading: 0, velocity: { x: 0, y: 0, z: 0 }, dt: 1 / 60 }));
        must(engine.advance(1));
      }
      must(w.set(actor, og.Transform, { position: { x: 0, y: 0, z: 0 } }));
      must(engine.advance(2));
      for (const bone of ["leftFoot", "rightFoot"])
        expect(must(og.anim.getNodeMatrix(w, actor, node(bone))).elements[13]! - rest(bone), `${bone} is on the ground`).toBeLessThan(0.03);
    } finally { engine.destroy(); }
  } finally { rmSync(root, { recursive: true, force: true }); }
}, 60_000);

test("og.systems.climb takes a player over a wall and onto a ledge and an agent up a ladder, hands on the edge, the same each time", () => {
  const root = testTempDir("climb-");
  try {
    everyday(root, ["walk", "run", "climb"]);
    const play = () => {
      const people: { motor: Entity; actor: Entity; x: number }[] = [];
      const drive = defineSystem("Drive", { reads: [og.Transform, og.NavAgent], writes: [og.CharacterController, og.Climber] }, (_, _t, w) => {
        for (const { motor, x } of people) {
          const agent = w.get(motor, og.NavAgent), { z } = must(w.get(motor, og.Transform)).position;
          const go = agent.ok ? agent.value.status === NAV_MOVING : z < (x === 0 ? 6 : 4.5);
          must(w.set(motor, og.CharacterController, { move: { x: 0, y: 0, z: go ? 1.4 : 0 } }));
          must(w.set(motor, og.Climber, { climb: !agent.ok && z < 4 }));
        }
      });
      const engine = must(createEngine(og.game({ tick: 60, systems: [drive, ...og.systems.climb] }) as unknown as GameToken, { root }));
      try {
        const w = engine.world;
        const box = (x: number, height: number, deep: number) => {
          const e = must(w.spawn({ position: { x, y: height / 2, z: 4 + deep / 2 } }));
          must(w.insert(e, og.Collider, { shape: "box", size: { x: 2, y: height, z: deep } }));
        };
        const ground = must(w.spawn({ position: { x: 0, y: -0.25, z: 0 } }));
        must(w.insert(ground, og.Collider, { shape: "box", size: { x: 100, y: 0.5, z: 100 } }));
        box(0, 1, 0.5);
        box(5, 1.6, 4);
        box(10, 3, 4);
        const ladder = must(w.spawn({ position: { x: 10, y: 0, z: 3.94 }, quaternion: og.transform.fromHeading(Math.PI) }));
        must(w.insert(ladder, og.Ladder, { height: 3 }));
        const floor = (z0: number, z1: number, y: number) => [9, y, z0, 9, y, z1, 11, y, z1, 11, y, z0];
        const { mesh } = must(og.nav.bakeTriangles(w, {
          positions: new Float32Array([...floor(0, 4, 0), ...floor(4, 8, 3)]), indices: new Uint32Array([0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]), agentRadius: 0.3,
        }));
        must(og.nav.setLink(w, mesh, 1, { start: { x: 10, y: 0, z: 3.4 }, end: { x: 10, y: 3, z: 4.5 }, kind: "ladder", game: true }));
        const { skeleton } = must(og.load.animation(w, "base/woman"));
        const clip = (id: string) => must(og.anim.libraryClip(w, { id: `base/anim/everyday/${id}`, target: skeleton }));
        for (const x of [0, 5, 10]) {
          const motor = must(w.spawn({ position: { x, y: 0, z: 1.5 } })), actor = must(w.spawn({ parent: motor }));
          must(w.insert(motor, og.Collider, { shape: "capsule", radius: 0.27, height: 1.04, offset: { x: 0, y: 0.81, z: 0 } }));
          must(w.insert(motor, og.CharacterController, {}));
          must(w.insert(motor, og.Climber, { body: actor }));
          if (x === 10) must(w.insert(motor, og.NavAgent, { nav: mesh, target: { x, y: 3, z: 6 }, seeking: true, drive: false, speed: 1.4, radius: 0.3 }));
          must(w.insert(actor, og.Skeleton, { asset: skeleton }));
          must(w.insert(actor, og.AnimationGraph, { asset: must(og.anim.graph(w, og.anim.stride({
            still: clip("walk#still"), start: clip("walk#start"), walk: clip("walk#walk"), run: clip("run#run"),
            stop: clip("walk#stop"), turnLeft: clip("walk#turnLeft"), turnRight: clip("walk#turnRight"),
          }))) }));
          people.push({ motor, actor, x });
        }
        const bones = must(og.anim.humanoid(w, { skeleton })).bones;
        const wrist = bones.find(b => b.bone === "rightHand")!.nodeIndex;
        const moves: string[][] = [[], [], []], held = [0, 0, 0], path: number[] = [];
        const was: Vector3[] = [];
        for (let i = 0; i < 12 * 60; i++) {
          must(engine.advance(1));
          people.forEach(({ motor, actor }, k) => {
            const { position } = must(w.get(motor, og.Transform)), { move } = must(w.get(motor, og.Climber));
            if (move !== moves[k]!.at(-1)) moves[k]!.push(move);
            path.push(position.x, position.y, position.z);
            const e = must(og.anim.getNodeMatrix(w, actor, wrist)).elements;
            const hand = { x: position.x + e[12]!, y: position.y + e[13]!, z: position.z + e[14]! };
            // A hand that bears on the top's edge: at its height, over the wall, and still.
            const top = [1, 1.6, 3][k]!;
            if (was[k] && hand.y > top && hand.y < top + 0.15 && Math.abs(hand.z - 4.1) < 0.25 && vec3.length(vec3.sub(hand, was[k]!)) < 0.002) held[k]!++;
            was[k] = hand;
          });
        }
        expect(moves).toEqual([["none", "vault", "none"], ["none", "climb", "none"], ["none", "ladder", "climb", "none"]]);
        for (const n of held) expect(n, "ticks the right hand rests on the edge").toBeGreaterThan(9);
        const ends = people.map(({ motor }) => must(w.get(motor, og.Transform)).position);
        expect(ends[0]!.y).toBeCloseTo(0, 1);
        expect(ends[0]!.z).toBeGreaterThan(5.9);
        expect(ends[1]!.y).toBeCloseTo(1.6, 1);
        expect(ends[2]!.y).toBeCloseTo(3, 1);
        expect(ends[2]!.z).toBeGreaterThan(5.8);
        // What the move took from the game it gives back.
        for (const { motor } of people) {
          expect(must(w.get(motor, og.Collider)).mask).not.toBe(0);
          expect(must(w.get(motor, og.CharacterController))).toMatchObject({ gravityScale: 1, footLock: true });
        }
        expect(must(w.get(people[2]!.motor, og.NavAgent)).drive).toBe(false);
        return path;
      } finally { engine.destroy(); }
    };
    expect(play()).toEqual(play());
  } finally { rmSync(root, { recursive: true, force: true }); }
}, 120_000);

test("a climb cut short by a blow, a fall, a death or the loss of its og.Climber gives the body back where it is", () => {
  const root = testTempDir("climb-cut-");
  try {
    everyday(root, ["climb", "fall"]);
    const engine = must(createEngine(og.game({ tick: 60, systems: [...og.systems.combat, ...og.systems.climb, ...og.systems.reaction] }) as unknown as GameToken, { root }));
    try {
      const w = engine.world;
      const ground = must(w.spawn({ position: { x: 0, y: -0.25, z: 0 } }));
      must(w.insert(ground, og.Collider, { shape: "box", size: { x: 100, y: 0.5, z: 100 } }));
      const { skeleton } = must(og.load.animation(w, "base/woman"));
      const cuts = {
        hit: (e: Entity) => must(og.combat.damage(w, { target: e, amount: 1 })),
        killed: (e: Entity) => must(og.combat.damage(w, { target: e, amount: 1000 })),
        removed: (e: Entity) => must(w.remove(e, og.Climber)),
        // Its og.Reaction has it fall limp and get up.
        knocked: (e: Entity) => must(og.combat.damage(w, { target: e, amount: 50 })),
      };
      // Each cut on the way up a wall, over the wall's edge, and on a ladder.
      const people = Object.keys(cuts).flatMap((cut, i) => [0.5, 0.95, 2].map((after, j) => {
        const x = (i * 3 + j) * 4, high = j < 2 ? 1.4 : 3;
        const wall = must(w.spawn({ position: { x, y: high / 2, z: 4 } }));
        must(w.insert(wall, og.Collider, { shape: "box", size: { x: 2, y: high, z: 4 } }));
        if (j === 2) must(w.insert(must(w.spawn({ position: { x, y: 0, z: 1.94 }, quaternion: og.transform.fromHeading(Math.PI) })), og.Ladder, { height: high }));
        const motor = must(w.spawn({ position: { x, y: 0, z: 1.2 } })), actor = must(w.spawn({ parent: motor }));
        must(w.insert(motor, og.Collider, { shape: "capsule", radius: 0.27, height: 1.04, offset: { x: 0, y: 0.81, z: 0 } }));
        must(w.insert(motor, og.CharacterController, {}));
        must(w.insert(motor, og.Health, { value: 100, max: 100 }));
        must(w.insert(motor, og.Hurt, { staggerTicks: 20 }));
        must(w.insert(motor, og.Climber, { body: actor, climb: true, along: 1 }));
        must(w.insert(actor, og.Skeleton, { asset: skeleton }));
        if (cut === "knocked") must(w.insert(motor, og.Reaction, { body: actor }));
        // Over the edge it stays on top, unless it is knocked off; else it falls to the ground.
        return { name: `${cut} ${after} s`, cut: cut as keyof typeof cuts, after, motor, actor, y: j === 1 && cut !== "knocked" ? high : 0 };
      }));
      for (let i = 0; i < 150; i++) {
        for (const p of people) if (i === Math.round(p.after * 60)) {
          expect(must(w.get(p.motor, og.Climber)).move, p.name).not.toBe("none");
          must(w.set(p.motor, og.Climber, { climb: false }));
          cuts[p.cut](p.motor);
        }
        must(engine.advance(1));
      }
      must(engine.advance(300));
      for (const { name, motor, actor, y } of people) {
        expect(must(w.get(motor, og.Transform)).position.y, name).toBeCloseTo(y, 1);
        expect(Math.abs(must(w.get(motor, og.Transform)).position.z - 1.2), `${name}: near the wall`).toBeLessThan(2.5);
        expect(must(w.get(motor, og.Collider)).mask, name).not.toBe(0);
        expect(must(w.get(motor, og.CharacterController)), name).toMatchObject({ gravityScale: 1, footLock: true, grounded: true });
        expect(must(w.get(actor, og.AnimationPlayer)).speed, name).toBe(1);
      }
      for (const chain of must(og.play.entitiesWith(w, "og.IkChain"))) expect(must(w.get(chain, og.IkChain)).weight).toBe(0);
    } finally { engine.destroy(); }
  } finally { rmSync(root, { recursive: true, force: true }); }
}, 120_000);

test("og.systems.reaction flinches, falls and gets up by how hard it is struck, the same each time, and gives the body back", () => {
  const root = testTempDir("reaction-");
  try {
    everyday(root, ["walk", "run", "fall"]);
    const play = () => {
      // Without og.systems.climb: a game that never climbs takes the system too.
      const engine = must(createEngine(og.game({ tick: 60, systems: [...og.systems.combat, ...og.systems.reaction] }) as unknown as GameToken, { root }));
      try {
        const w = engine.world;
        const ground = must(w.spawn({ position: { x: 0, y: -0.25, z: 0 } }));
        must(w.insert(ground, og.Collider, { shape: "box", size: { x: 100, y: 0.5, z: 100 } }));
        const { skeleton } = must(og.load.animation(w, "base/woman"));
        const clip = (id: string) => must(og.anim.libraryClip(w, { id: `base/anim/everyday/${id}`, target: skeleton }));
        const graph = must(og.anim.graph(w, og.anim.stride({
          still: clip("walk#still"), start: clip("walk#start"), walk: clip("walk#walk"), run: clip("run#run"),
          stop: clip("walk#stop"), turnLeft: clip("walk#turnLeft"), turnRight: clip("walk#turnRight"),
        })));
        const people = [5, 50, 50, 500, 50].map((amount, i) => {
          const motor = must(w.spawn({ position: { x: i * 5, y: 0, z: 0 } })), actor = must(w.spawn({ parent: motor }));
          must(w.insert(motor, og.Collider, { shape: "capsule", radius: 0.27, height: 1.04, offset: { x: 0, y: 0.81, z: 0 } }));
          must(w.insert(motor, og.CharacterController, {}));
          must(w.insert(motor, og.Health, { value: 100, max: 100 }));
          must(w.insert(motor, og.Reaction, { body: actor }));
          must(w.insert(actor, og.Skeleton, { asset: skeleton }));
          must(w.insert(actor, og.AnimationGraph, { asset: graph }));
          // The head as it is drawn.
          const head = must(w.spawn({ parent: actor }));
          must(w.insert(head, og.BoneAttachment, { bone: "head" }));
          // The second has the game's own bones.
          if (i === 1) must(w.insert(actor, og.Ragdoll, { weight: 0, mass: 50 }));
          return { motor, actor, head, amount, back: i === 2 ? -1 : 1, states: [] as string[], low: 9, moved: 0 };
        });
        const headOf = (p: { head: Entity }) => { const e = must(og.transform.matrixWorld(w, p.head)).elements; return { x: e[12]!, y: e[13]!, z: e[14]! }; };
        must(engine.advance(30));
        const stood = people.map(headOf), path: number[] = [];
        for (const { motor, amount, back } of people) {
          const { x } = must(w.get(motor, og.Transform)).position;
          must(og.combat.damage(w, { target: motor, amount, point: { x, y: 1.3, z: 0.15 * back }, normal: { x: 0, y: 0, z: back } }));
        }
        for (let i = 0; i < 420; i++) {
          must(engine.advance(1));
          if (i === 60) must(w.remove(people[4]!.motor, og.Reaction));
          people.forEach((p, k) => {
            const r = w.get(p.motor, og.Reaction), at = headOf(p);
            if (r.ok && r.value.state !== p.states.at(-1)) p.states.push(r.value.state);
            p.low = Math.min(p.low, at.y);
            // Away from the blow, which came from +Z or, for the third, from -Z.
            if (i < 15) p.moved = Math.max(p.moved, (stood[k]!.z - at.z) * p.back);
            path.push(at.x, at.y, at.z);
          });
        }
        expect(people.map(p => p.states)).toEqual([["flinch", "none"], ["none", "down", "rise", "none"], ["none", "down", "rise", "none"], ["none", "down"], ["none", "down"]]);
        // Thirty people who only stand there would else cost four milliseconds a tick.
        expect(people.map(p => w.has(p.actor, og.Ragdoll)), "only who lies dead keeps its bones, and who had them from the game").toEqual([false, true, false, true, false]);
        expect(must(w.get(people[1]!.actor, og.Ragdoll))).toMatchObject({ mass: 50, weight: 0 });
        for (const p of people) expect(p.moved, "the head gives way to the blow, far enough to be seen").toBeGreaterThan(0.04);
        expect(people[0]!.low, "who flinches stands").toBeGreaterThan(stood[0]!.y - 0.15);
        for (const p of people.slice(1)) expect(p.low, "who falls lies").toBeLessThan(0.4);
        // Who lives, and who lost its og.Reaction half way, stands as before and is the game's again; who died lies.
        people.forEach((p, k) => {
          const dead = k === 3;
          if (dead) expect(headOf(p).y).toBeLessThan(0.4);
          else expect(headOf(p).y).toBeCloseTo(stood[k]!.y, 1);
          expect(must(w.get(p.motor, og.Collider)).mask === 0).toBe(dead);
          expect(must(w.get(p.motor, og.CharacterController)).gravityScale).toBe(dead ? 0 : 1);
        });
        return path;
      } finally { engine.destroy(); }
    };
    expect(play()).toEqual(play());
  } finally { rmSync(root, { recursive: true, force: true }); }
}, 120_000);

test("og.systems.swim floats a person with the head out where it cannot stand, treads, crawls and dives, gives the body back on land, and lets the dead sink", () => {
  const root = testTempDir("swim-");
  try {
    everyday(root, ["walk", "run", "fall", "swim"]);
    // From each second on, the way asked for along Z and up: in, stay, dive ahead, come up, and back out.
    const plan = [[0, 1, 0], [9, 0, 0], [11, 1, -1], [13, 0, 1], [16, -1, 0]] as const;
    const play = () => {
      let motor: Entity, actor: Entity;
      const drive = defineSystem("Drive", { reads: [], writes: [og.Transform, og.AnimationGraph, og.Skeleton, og.CharacterController] }, (_q: unknown, time: { tick: number; scaledDt: number }, w: World) => {
        const [, z, y] = plan.filter(([from]) => from * 60 <= time.tick).at(-1)!;
        const { heading, velocity } = must(og.anim.travel(w, actor, {
          heading: og.transform.heading(must(w.get(motor, og.Transform)).quaternion), velocity: { x: 0, y: 0, z: z * 1.6 }, dt: time.scaledDt,
        }));
        must(w.set(motor, og.Transform, { quaternion: og.transform.fromHeading(heading) }));
        must(w.set(motor, og.CharacterController, { move: { ...velocity, y: y * 1.4 } }));
      });
      const engine = must(createEngine(og.game({ tick: 60, systems: [...og.systems.combat, drive, ...og.systems.swim, ...og.systems.reaction] }) as unknown as GameToken, { root }));
      try {
        const w = engine.world;
        // The shore, the slope down from it and the floor, 3.2 m under the water.
        for (const [y, z, depth, slope] of [[-0.25, -3, 10, 0], [-1.97, 7.15, 11.2, 0.32], [-3.75, 31, 40, 0]] as const) {
          const ground = must(w.spawn({ position: { x: 0, y, z }, quaternion: quat.fromEuler({ x: slope, y: 0, z: 0 }) }));
          must(w.insert(ground, og.Collider, { shape: "box", size: { x: 20, y: 0.5, z: depth } }));
        }
        const level = -0.3, pool = must(w.spawn({ position: { x: 0, y: level, z: 26 } }));
        must(w.insert(pool, og.Water, { depth: 4 }));
        must(w.insert(pool, og.Lake, { size: { x: 20, y: 48 } }));
        const { skeleton } = must(og.load.animation(w, "base/woman"));
        const clip = (id: string) => must(og.anim.libraryClip(w, { id: `base/anim/everyday/${id}`, target: skeleton }));
        const graph = must(og.anim.graph(w, og.anim.stride({
          still: clip("walk#still"), start: clip("walk#start"), walk: clip("walk#walk"), run: clip("run#run"),
          stop: clip("walk#stop"), turnLeft: clip("walk#turnLeft"), turnRight: clip("walk#turnRight"),
        })));
        const person = (position: Vector3) => {
          const motor = must(w.spawn({ position })), actor = must(w.spawn({ parent: motor }));
          must(w.insert(motor, og.Collider, { shape: "capsule", radius: 0.27, height: 1.04, offset: { x: 0, y: 0.81, z: 0 } }));
          must(w.insert(motor, og.CharacterController, { waterSpeed: 0.7 }));
          must(w.insert(motor, og.Health, { value: 100, max: 100 }));
          must(w.insert(motor, og.Swimmer, { body: actor }));
          must(w.insert(motor, og.Reaction, { body: actor }));
          must(w.insert(actor, og.Skeleton, { asset: skeleton }));
          must(w.insert(actor, og.AnimationGraph, { asset: graph }));
          const [head, hips] = ["head", "hips"].map(bone => {
            const e = must(w.spawn({ parent: actor }));
            must(w.insert(e, og.BoneAttachment, { bone }));
            return e;
          }) as [Entity, Entity];
          return { motor, actor, head, hips };
        };
        const swimmer = person({ x: 0, y: 0, z: 0 }), { head, hips } = swimmer;
        ({ motor, actor } = swimmer);
        // This one only treads water, is struck hard and then dead.
        const other = person({ x: 6, y: level - 1.3, z: 20 }), blow = (amount: number) => must(og.combat.damage(w, { target: other.motor, amount, point: { x: 6, y: level, z: 20.2 }, normal: { x: 0, y: 0, z: 1 } }));
        const high = (e: Entity) => must(og.transform.matrixWorld(w, e)).elements[13]! - level;
        const seen: string[] = [], path: number[] = [];
        for (let i = 1; i <= 30 * 60; i++) {
          must(engine.advance(1));
          const { state, under } = must(w.get(motor, og.Swimmer)), now = under ? `${state} under` : state;
          if (now !== seen.at(-1)) seen.push(now);
          path.push(high(head), high(hips), high(other.head));
          if (i === 5 * 60) blow(60);
          if (i === 6 * 60) {
            expect(must(w.get(other.motor, og.Swimmer)).state, "no blow takes the living under").toBe("tread");
            blow(500);
          }
          if (i > 6 * 60 && i < 6.5 * 60) expect(high(other.head) - path.at(-4)!, "and the dead go down from where they were").toBeLessThan(0.03);
          // Settled by then: crawling level at the surface, and upright with the head out.
          if (i === 8.5 * 60) expect(Math.abs(high(head) - high(hips)), "it crawls level").toBeLessThan(0.3);
          if (i === 10.8 * 60) {
            expect(high(head), "treading water its head is out").toBeGreaterThan(0);
            expect(high(head) - high(hips), "and it is upright").toBeGreaterThan(0.4);
          }
          if (i === 13 * 60) expect(high(head), "it dives").toBeLessThan(-0.7);
        }
        expect(seen).toEqual(["none", "swim", "tread", "swim", "swim under", "tread", "swim", "none"]);
        expect(must(w.get(motor, og.CharacterController))).toMatchObject({ grounded: true, footLock: true });
        expect(must(w.get(actor, og.AnimationPlayer)).weight).toBe(0);
        expect(high(head), "it stands on the shore").toBeGreaterThan(1.5);
        expect(high(other.head), "the dead lie on the floor").toBeLessThan(-2);
        return path;
      } finally { engine.destroy(); }
    };
    expect(play()).toEqual(play());
  } finally { rmSync(root, { recursive: true, force: true }); }
}, 120_000);

/** A world of `water` with the woman in it at each `at`, swimming along x by `way` or treading where it is 0. */
function swimmers(root: string, water: (w: World) => void, starts: { at: Vector3; way: number }[]) {
  everyday(root, ["walk", "run", "swim"]);
  const people: { motor: Entity; actor: Entity; way: number }[] = [];
  const drive = defineSystem("Drive", { reads: [], writes: [og.Transform, og.AnimationGraph, og.Skeleton, og.CharacterController] }, (_q: unknown, time: { scaledDt: number }, w: World) => {
    for (const { motor, actor, way } of people) {
      const { heading, velocity } = must(og.anim.travel(w, actor, {
        heading: og.transform.heading(must(w.get(motor, og.Transform)).quaternion), velocity: { x: way * 1.6, y: 0, z: 0 }, dt: time.scaledDt,
      }));
      must(w.set(motor, og.Transform, { quaternion: og.transform.fromHeading(heading) }));
      must(w.set(motor, og.CharacterController, { move: velocity }));
    }
  });
  const engine = must(createEngine(og.game({ tick: 60, systems: [drive, ...og.systems.swim] }) as unknown as GameToken, { root })), w = engine.world;
  water(w);
  const { skeleton } = must(og.load.animation(w, "base/woman"));
  const clip = (id: string) => must(og.anim.libraryClip(w, { id: `base/anim/everyday/${id}`, target: skeleton }));
  const graph = must(og.anim.graph(w, og.anim.stride({
    still: clip("walk#still"), start: clip("walk#start"), walk: clip("walk#walk"), run: clip("run#run"),
    stop: clip("walk#stop"), turnLeft: clip("walk#turnLeft"), turnRight: clip("walk#turnRight"),
  })));
  for (const { at, way } of starts) {
    const motor = must(w.spawn({ position: at })), actor = must(w.spawn({ parent: motor }));
    must(w.insert(motor, og.Collider, { shape: "capsule", radius: 0.27, height: 1.04, offset: { x: 0, y: 0.81, z: 0 } }));
    must(w.insert(motor, og.CharacterController, { waterSpeed: 0.7 }));
    must(w.insert(motor, og.Swimmer, { body: actor }));
    must(w.insert(actor, og.Skeleton, { asset: skeleton }));
    must(w.insert(actor, og.AnimationGraph, { asset: graph }));
    people.push({ motor, actor, way });
  }
  return { engine, people };
}

test("a swimmer rides a swell with the head at the surface, whichever way it goes", () => {
  const root = testTempDir("swell-");
  try {
    let sea!: Entity;
    const { engine, people } = swimmers(root, w => {
      sea = must(w.spawn({}));
      must(w.insert(sea, og.Water, { depth: 50 }));
      must(w.insert(sea, og.Sea, { wind: { x: 1, y: 0 }, swellHeight: 1.5, swellPeriod: 8, swellDirection: { x: 1, y: 0 } }));
    }, [0, 1, -1].map((way, i) => ({ at: { x: 0, y: -1.3, z: i * 8 }, way })));
    try {
      const w = engine.world, seen = people.map(p => ({ ...p, states: new Set<string>(), depth: [] as number[] })), level: number[] = [];
      for (let i = 0; i < 14 * 60; i++) {
        must(engine.advance(1));
        if (i < 4 * 60) continue;
        for (const p of seen) {
          const { x, y, z } = must(w.get(p.motor, og.Transform)).position, height = must(og.physics.waterHeight(w, sea, x, z)), { state, under } = must(w.get(p.motor, og.Swimmer));
          p.states.add(under ? `${state} under` : state);
          p.depth.push(height - y);
          level.push(height);
        }
      }
      expect(Math.max(...level) - Math.min(...level), "the swell lifts them").toBeGreaterThan(0.8);
      expect(seen.map(p => [...p.states])).toEqual([["tread"], ["swim"], ["swim"]]);
      for (const p of seen) expect(Math.max(...p.depth) - Math.min(...p.depth), `going ${p.way}`).toBeLessThan(0.45);
    } finally { engine.destroy(); }
  } finally { rmSync(root, { recursive: true, force: true }); }
}, 120_000);

test("a swimmer whom a river carries off treads water, and crawls only to go somewhere itself", () => {
  const root = testTempDir("carried-");
  try {
    const { engine, people } = swimmers(root, w => {
      const river = must(w.spawn({}));
      must(w.insert(river, og.Water, { depth: 20 }));
      must(w.insert(river, og.River, { path: must(og.path.create(w, { kind: "linear", points: [{ x: -100, y: 0, z: 0 }, { x: 100, y: 0, z: 0 }] })), width: 40, speed: 5 }));
    }, [0, 1].map((way, i) => ({ at: { x: -60, y: -1.3, z: i * 8 - 4 }, way })));
    try {
      const w = engine.world, states = people.map(() => new Set<string>()), from = people.map(p => must(w.get(p.motor, og.Transform)).position.x);
      for (let i = 0; i < 8 * 60; i++) {
        must(engine.advance(1));
        if (i >= 3 * 60) people.forEach((p, n) => states[n]!.add(must(w.get(p.motor, og.Swimmer)).state));
      }
      people.forEach((p, n) => expect(must(w.get(p.motor, og.Transform)).position.x - from[n]!, "the river takes it").toBeGreaterThan(20));
      expect(states.map(s => [...s])).toEqual([["tread"], ["swim"]]);
    } finally { engine.destroy(); }
  } finally { rmSync(root, { recursive: true, force: true }); }
}, 120_000);

test("a swimmer who crosses into higher or lower water comes to its level, and is not thrown", () => {
  const root = testTempDir("step-");
  try {
    const rise = 0.3;
    const { engine, people } = swimmers(root, w => {
      for (const side of [-1, 1]) {
        const lake = must(w.spawn({ position: { x: side * 20, y: side > 0 ? rise : 0, z: 0 } }));
        must(w.insert(lake, og.Water, { depth: 20 }));
        must(w.insert(lake, og.Lake, { size: { x: 40, y: 40 }, exposure: 0.1 }));
      }
    }, [{ at: { x: -5, y: -1.3, z: -4 }, way: 1 }, { at: { x: 5, y: rise - 1.3, z: 4 }, way: -1 }]);
    try {
      const w = engine.world, at = () => people.map(p => must(w.get(p.motor, og.Transform)).position);
      for (let i = 0; i < 60; i++) must(engine.advance(1));
      const from = at();
      let was = from, fastest = 0;
      for (let i = 0; i < 9 * 60; i++) {
        must(engine.advance(1));
        const now = at();
        now.forEach((p, n) => { fastest = Math.max(fastest, Math.abs(p.y - was[n]!.y) * 60); });
        was = now;
      }
      expect(was.map((p, n) => Math.sign(p.x) !== Math.sign(from[n]!.x)), "both crossed").toEqual([true, true]);
      [rise, -rise].forEach((by, n) => expect(Math.abs(was[n]!.y - from[n]!.y - by), `from ${from[n]!.x}`).toBeLessThan(0.1));
      expect(fastest, "metres a second up or down").toBeLessThan(1.5);
    } finally { engine.destroy(); }
  } finally { rmSync(root, { recursive: true, force: true }); }
}, 120_000);

test("a hand closes on what it holds until its fingers meet it, and `grip: 0` leaves them", () => {
  const root = testTempDir("grip-");
  try {
    for (const dir of ["content", "src"]) mkdirSync(join(root, dir));
    writeFileSync(join(root, "src/main.ts"), "export {};");
    writeFileSync(join(root, "og-project.json"), '{"engine":"0.1.1"}');
    writeFileSync(join(root, "project.ts"), `import { defineProject } from "@origingame/engine/author"; export default defineProject({ name: "Grip", id: "grip", entry: "src/main.ts" });`);
    writeFileSync(join(root, "content/man.ts"), `import { file } from "@origingame/engine/author"; export default file.model({ kind: "geometry", desc: { items: [
      { name: "cloth", input: { kind: "material", desc: {} } },
      { name: "man", input: { kind: "human", desc: { height: 1.8, suit: {}, materials: { suit: "cloth" } } } },
    ] } });`);
    cookProject(root, root);
    const engine = must(createEngine(og.game({ tick: 60 }) as unknown as GameToken, { root }));
    try {
      const w = engine.world;
      const { skeleton } = must(og.load.animation(w, "base/man"));
      const { bones } = must(og.anim.humanoid(w, { skeleton }));
      const bone = (name: string) => bones.find(b => b.bone === `right${name}`)!;
      const hand = bone("Hand"), from = (name: string) => vec3.sub(bone(name).restPosition, hand.restPosition);
      const knuckle = from("MiddleProximal"), across = vec3.normalize(vec3.sub(from("IndexProximal"), from("LittleProximal")));
      const quaternion = og.transform.face({ x: 0, y: 0, z: 0 }, knuckle, across);
      // A rod across the palm: where its axis is in the hand, and who holds it.
      const held = (radius: number | null, grip?: number) => {
        const person = must(w.spawn({}));
        must(w.insert(person, og.Skeleton, { asset: skeleton }));
        const off = vec3.length(knuckle) / 5 + (radius ?? 0);
        const position = vec3.add(vec3.scale(knuckle, 0.86), vec3.scale(hand.palmNormal!, off));
        if (radius !== null) {
          const rod = must(w.spawn({ parent: person, position, quaternion }));
          must(w.insert(rod, og.Mesh, {
            geometry: must(og.render.cylinderGeometry(w, { radiusTop: radius, radiusBottom: radius, height: 0.3, radialSegments: 32 })),
            material: must(og.render.standardMaterial(w, {})),
          }));
          must(w.insert(rod, og.BoneAttachment, grip === undefined ? { bone: "rightHand" } : { bone: "rightHand", grip }));
        }
        return { person, position };
      };
      const thin = held(0.008), thick = held(0.028), left = held(0.016, 0), empty = held(null);
      must(engine.advance(2));
      const matrix = (person: Entity, name: string) => must(og.anim.getNodeMatrix(w, person, bone(name).nodeIndex));
      const axis = vec3.applyQuaternion({ x: 0, y: 1, z: 0 }, quaternion);
      for (const [{ person, position }, radius] of [[thin, 0.008], [thick, 0.028]] as const) {
        for (const finger of ["Index", "Middle", "Ring", "Little"]) {
          const [root, middle, end] = ["Proximal", "Intermediate", "Distal"].map(part => {
            const e = matrix(person, finger + part).elements;
            return vec3.sub({ x: e[12]!, y: e[13]!, z: e[14]! }, hand.restPosition);
          }) as [Vector3, Vector3, Vector3];
          const tip = vec3.add(end, vec3.scale(vec3.sub(end, middle), 0.85));
          let gap = Infinity;
          for (const [a, b, t0] of [[root, middle, 0.55], [middle, end, 0], [end, tip, 0]] as const) {
            for (let t = t0; t <= 1; t += 0.05) {
              const p = vec3.sub(vec3.lerp(a, b, t), position);
              gap = Math.min(gap, vec3.length(vec3.sub(p, vec3.scale(axis, vec3.dot(p, axis)))) - radius);
            }
          }
          // The bone runs in the middle of a finger about 2 cm thick.
          expect(gap, `${finger} is out of a rod of ${radius} m`).toBeGreaterThan(0.005);
          expect(gap, `${finger} meets a rod of ${radius} m`).toBeLessThan(0.018);
        }
      }
      for (const { bone: name } of bones.filter(b => /^right(Thumb|Index|Middle|Ring|Little)/.test(b.bone))) {
        const part = name.slice(5);
        expect(matrix(left.person, part).elements).toEqual(matrix(empty.person, part).elements);
        if (part !== "ThumbMetacarpal") expect(matrix(thin.person, part).elements).not.toEqual(matrix(empty.person, part).elements);
      }
    } finally { engine.destroy(); }
  } finally { rmSync(root, { recursive: true, force: true }); }
}, 60_000);

test("a hand without finger bones gets them where five fingers can be told apart, and is left and reported where not", () => {
  const root = testTempDir("fingers-");
  try {
    for (const dir of ["assets", "content", "src"]) mkdirSync(join(root, dir));
    writeFileSync(join(root, "src/main.ts"), "export {};");
    writeFileSync(join(root, "og-project.json"), '{"engine":"0.1.1"}');
    writeFileSync(join(root, "project.ts"), `import { defineProject } from "@origingame/engine/author"; export default defineProject({ name: "Fingers", id: "fingers", entry: "src/main.ts" });`);
    writeFileSync(join(root, "content/strider.ts"), `import { file } from "@origingame/engine/author"; export default file.import({ kind: "model", source: "assets/strider.gltf" });`);
    // The strider's own hands are blocks. The left one gets a hand of 1 cm cells
    // instead: a palm, four fingers a cell apart and a thumb at its front.
    const bytes = new Uint8Array(readFileSync(fileURLToPath(new URL("../../../tests/fixtures/motion/assets/models/strider.glb", import.meta.url))));
    const end = 20 + new DataView(bytes.buffer).getUint32(12, true);
    const gltf = JSON.parse(new TextDecoder().decode(bytes.subarray(20, end)));
    const FINGERS = { Index: [3, 8], Middle: [1, 9], Ring: [-1, 8], Little: [-3, 7] } as const;
    const cells = new Set<string>();
    const fill = (x: readonly [number, number], y: readonly [number, number], z: readonly [number, number]) => {
      for (let i = x[0]; i < x[1]; i++) for (let j = y[0]; j < y[1]; j++) for (let k = z[0]; k < z[1]; k++) cells.add(`${i},${j},${k}`);
    };
    fill([0, 9], [-1, 1], [-3, 4]);
    for (const [z, long] of Object.values(FINGERS)) fill([9, 9 + long], [-1, 1], [z, z + 1]);
    fill([2, 4], [-1, 1], [4, 6]);
    fill([4, 11], [-1, 1], [5, 6]);
    // Its wrist, and the ways the arm goes on, the palm's back and the front, in the mesh.
    const wrist = { x: 0.6639, y: 1.3861, z: 0 }, d = Math.SQRT1_2 / 100;
    const place = (x: number, y: number, z: number) => [wrist.x + (x + y) * d, wrist.y + (y - x) * d, wrist.z + z / 100];
    const at = new Map<string, number>(), positions: number[] = [], indices: number[] = [];
    const corner = (c: number[]) => {
      const key = c.join();
      if (!at.has(key)) { at.set(key, positions.length / 3); positions.push(...place(c[0]!, c[1]!, c[2]!)); }
      return at.get(key)!;
    };
    for (const cell of cells) {
      const c = cell.split(",").map(Number);
      for (const axis of [0, 1, 2]) for (const side of [0, 1]) {
        const next = [...c]; next[axis]! += side * 2 - 1;
        if (cells.has(next.join())) continue;
        const [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
        const quad = [[0, 0], [1, 0], [1, 1], [0, 1]].map(([a, b]) => { const p = [...c]; p[axis]! += side; p[u]! += a!; p[v]! += b!; return corner(p); });
        if (side === 0) quad.reverse();
        indices.push(quad[0]!, quad[1]!, quad[2]!, quad[0]!, quad[2]!, quad[3]!);
      }
    }
    const count = positions.length / 3, hand = gltf.skins[0].joints.findIndex((n: number) => gltf.nodes[n].name === "mixamorig:LeftHand");
    const parts: [number, Uint8Array][] = [[0, bytes.subarray(end + 8)]];
    let size = bytes.byteLength - end - 8;
    const add = (data: Float32Array | Uint32Array | Uint16Array, type: string, componentType: number, count: number, more = {}) => {
      parts.push([size, new Uint8Array(data.buffer)]);
      gltf.bufferViews.push({ buffer: 0, byteOffset: size, byteLength: data.byteLength });
      size += data.byteLength;
      return gltf.accessors.push({ bufferView: gltf.bufferViews.length - 1, componentType, count, type, ...more }) - 1;
    };
    const bound = (f: (a: number, b: number) => number) => [0, 1, 2].map(k => positions.filter((_, i) => i % 3 === k).map(Math.fround).reduce((a, b) => f(a, b)));
    gltf.meshes[0].primitives.push({
      material: 0,
      indices: add(new Uint32Array(indices), "SCALAR", 5125, indices.length),
      attributes: {
        POSITION: add(new Float32Array(positions), "VEC3", 5126, count, { min: bound(Math.min), max: bound(Math.max) }),
        JOINTS_0: add(new Uint16Array(Array.from({ length: count }, () => [hand, 0, 0, 0]).flat()), "VEC4", 5123, count),
        WEIGHTS_0: add(new Float32Array(Array.from({ length: count }, () => [1, 0, 0, 0]).flat()), "VEC4", 5126, count),
      },
    });
    const bin = new Uint8Array(size);
    for (const [at, part] of parts) bin.set(part, at);
    writeFileSync(join(root, "assets/strider.bin"), bin);
    gltf.buffers = [{ uri: "strider.bin", byteLength: size }];
    writeFileSync(join(root, "assets/strider.gltf"), JSON.stringify(gltf));
    cookProject(root, root, "--report", "report.md");
    const report = readFileSync(join(root, "report.md"), "utf8");
    expect(report).toContain("leftHand had no finger bones: five fingers were found");
    expect(report).toContain("rightHand has no finger bones, and no five fingers can be told apart");

    const engine = must(createEngine(og.game({ tick: 60 }) as unknown as GameToken, { root }));
    try {
      const { skeleton } = must(og.load.animation(engine.world, "base/strider"));
      const { bones } = must(og.anim.humanoid(engine.world, { skeleton }));
      const fingers = bones.filter(b => /Thumb|Index|Middle|Ring|Little/.test(b.bone));
      expect(fingers.map(b => b.bone.slice(0, 4))).toEqual(Array(15).fill("left"));
      const palm = bones.find(b => b.bone === "leftHand")!.restPosition;
      for (const [name, [z, long]] of Object.entries(FINGERS)) {
        const line = ["Proximal", "Intermediate", "Distal"].map(part => vec3.sub(bones.find(b => b.bone === `left${name}${part}`)!.restPosition, palm));
        const out = line.map(p => (p.x - p.y) * Math.SQRT1_2 * 100);
        for (const p of line) expect(Math.abs(p.z * 100 - z - 0.5), `${name} runs down its own cells`).toBeLessThan(0.75);
        expect(Math.abs(out[0]! - 9), `${name} starts where the palm ends`).toBeLessThan(2);
        expect(out[1]!).toBeGreaterThan(out[0]! + 2);
        expect(out[2]!).toBeGreaterThan(out[1]! + 1);
        expect(out[2]!, `${name} ends inside its tip`).toBeLessThan(9 + long);
      }
    } finally { engine.destroy(); }
  } finally { rmSync(root, { recursive: true, force: true }); }
}, 60_000);

function played(view: RigView): Engine {
  return start(og.game({
    systems: [...og.systems.rig],
    start(world: World) {
      const hero = must(world.spawn({ name: "hero" }));
      must(world.insert(hero, og.Collider, { shape: "capsule", radius: 0.3, height: 1.0 }));
      must(og.rig.defineInput(world, view));
      must(og.rig.attach(world, hero, { view }));
    },
  }));
}

const VIEWS: readonly RigView[] = ["side-2d", "top-down-2d", "isometric-2.5d", "third-person-3d", "first-person-3d"];

test("og.rig.attach gives each view its camera controller and projection", () => {
  const controller = { "side-2d": og.Follow2D, "top-down-2d": og.Follow2D, "isometric-2.5d": og.FollowCamera, "third-person-3d": og.OrbitCamera, "first-person-3d": og.FirstPersonCamera };
  for (const view of VIEWS) {
    const engine = played(view);
    const hero = engine.world.find("hero") as Entity;
    for (const token of [og.Follow2D, og.FollowCamera, og.OrbitCamera, og.FirstPersonCamera]) {
      expect(engine.world.has(hero, token)).toBe(token === controller[view]);
    }
    const info = og.rig.info(view);
    expect(must(engine.world.resource(og.Camera)).orthographic).toBe(info.is2d);
    expect(info.pointerLock).toBe(view === "third-person-3d" || view === "first-person-3d");
    expect(engine.advance(2).ok).toBeTrue();
    engine.destroy();
  }
  // Third person measures its distance on the hero's collider: without one, and without a distance, it is refused.
  const bare = start(og.game({ start(world: World) { must(world.spawn({ name: "hero" })); } }));
  const hero = bare.world.find("hero") as Entity;
  expect(og.rig.attach(bare.world, hero, { view: "third-person-3d" }).ok).toBeFalse();
  expect(og.rig.attach(bare.world, hero, { view: "third-person-3d", distance: 6 }).ok).toBeTrue();
  bare.destroy();
});

test("og.rig.move turns rig.move into the view's world direction", () => {
  // W held: nowhere from the side, up the screen from above, away from the camera on the ground.
  const forward = { "side-2d": [0, 0, 0], "top-down-2d": [0, 1, 0], "isometric-2.5d": [0, 0, -1], "third-person-3d": [0, 0, -1], "first-person-3d": [0, 0, -1] };
  for (const view of VIEWS) {
    const engine = played(view);
    const hero = engine.world.find("hero") as Entity;
    engine.probe.input({ kind: "key", key: "KeyW", action: "down" } as never);
    expect(engine.advance(1).ok).toBeTrue();
    const up = og.rig.move(engine.world, hero, view);
    expect([up.x, up.y, up.z].map(v => Math.round(v * 1000) / 1000 + 0)).toEqual(forward[view]);
    // A diagonal is no faster than a straight line.
    engine.probe.input({ kind: "key", key: "KeyD", action: "down" } as never);
    expect(engine.advance(1).ok).toBeTrue();
    const diagonal = og.rig.move(engine.world, hero, view);
    expect(diagonal.x).toBeGreaterThan(0);
    expect(Math.hypot(diagonal.x, diagonal.y, diagonal.z)).toBeLessThanOrEqual(1.0001);
    engine.destroy();
  }
});

test("formation slots minimize total travel, even when the nearest slot strands the next member", () => {
  const p = (x: number, z = 0) => ({ x, y: 0, z });
  const assign = og.nav.formationSlots;
  expect(must(assign([p(4), p(0), p(0, 8)], [p(1), p(0, 8), p(9)]))).toEqual([2, 0, 1]);
  expect(must(assign([p(0), p(0)], [p(-1), p(1)]))).toEqual([0, 1]);
  expect(must(assign([], []))).toEqual([]);
  expect(assign([p(0)], []).ok).toBeFalse();
  expect(assign([p(Infinity)], [p(1)]).ok).toBeFalse();
});

test("og.nav.gridFromBoxes blocks its border and its boxes, and og.nav.slideBox stops at them", () => {
  const engine = start(og.game({ start() {} }));
  const world = engine.world;
  // 20 x 10 m of 1 m cells from the origin, a one-cell wall round it and a pillar across the middle rows.
  const nav = must(og.nav.gridFromBoxes(world, {
    width: 20, height: 10, cellSize: 1, border: 1,
    boxes: [{ center: { x: 10, y: 4 }, halfSize: { x: 1, y: 3.5 } }],
  }));
  const around = must(og.nav.findPath(world, { nav, from: { x: 3.5, y: 0, z: 4.5 }, to: { x: 16.5, y: 0, z: 4.5 } }));
  expect(around.complete).toBeTrue();
  expect(around.length).toBeGreaterThan(13.5);
  expect(must(og.nav.findPath(world, { nav, from: { x: 3.5, y: 0, z: 4.5 }, to: { x: 0.5, y: 0, z: 4.5 } })).complete).toBeFalse();
  expect(must(og.nav.findPath(world, { nav, from: { x: 3.5, y: 0, z: 4.5 }, to: { x: 10.5, y: 0, z: 4.5 } })).complete).toBeFalse();

  const desc = { half: 0.5, min: { x: -8, y: -6 }, max: { x: 8, y: 6 }, boxes: [{ center: { x: 0, y: 0 }, halfSize: { x: 1, y: 1 } }] };
  // Straight at the box: it stops touching it. Past its corner: it slides along. Out of bounds: it stays in.
  expect(og.nav.slideBox({ x: -4, y: 0 }, { x: 0, y: 0 }, { ...desc, maxStep: 0.3 })).toEqual({ x: -1.5, y: 0 });
  const slid = og.nav.slideBox({ x: -1.5, y: 0 }, { x: -1, y: 3 }, { ...desc, maxStep: 0.3 });
  expect(slid.y).toBeCloseTo(3, 5);
  expect(slid.x).toBeLessThanOrEqual(-1);
  expect(og.nav.slideBox({ x: 7, y: 5 }, { x: 12, y: 9 }, desc)).toEqual({ x: 8, y: 6 });
  engine.destroy();
});

test("og.abilities.statValue reads a stat's value, then its base, then the fallback", () => {
  const engine = start(og.game({
    systems: [...og.systems.abilities],
    start(world: World) {
      const stat = must(world.spawn({ name: "power", bare: true }));
      must(world.insert(stat, og.Stat, { base: 7 }));
      const mod = must(world.spawn({ name: "sharpened", bare: true }));
      must(world.insert(mod, og.Modifier, { stat, op: "add", amount: 3 }));
    },
  }));
  const world = engine.world;
  const stat = world.find("power") as Entity;
  expect(og.abilities.statValue(world, stat, 99)).toBe(7);
  expect(engine.advance(1).ok).toBeTrue();
  expect(og.abilities.statValue(world, stat, 99)).toBe(10);
  expect(og.abilities.statValue(world, null, 99)).toBe(99);
  engine.destroy();
});

test("og.abilities.statValue preserves zero and negative computed debuff values instead of falling back to base", () => {
  const engine = start(og.game({
    systems: [...og.systems.abilities],
    start(world: World) {
      const zeroed = must(world.spawn({ name: "speed", bare: true }));
      must(world.insert(zeroed, og.Stat, { base: 10 }));
      const slow = must(world.spawn({ name: "root", bare: true }));
      must(world.insert(slow, og.Modifier, { stat: zeroed, op: "multiply", amount: -1 }));

      const neg = must(world.spawn({ name: "armor", bare: true }));
      must(world.insert(neg, og.Stat, { base: 10 }));
      const shred = must(world.spawn({ name: "shred", bare: true }));
      must(world.insert(shred, og.Modifier, { stat: neg, op: "add", amount: -15 }));
    },
  }));
  const world = engine.world;
  const speed = world.find("speed") as Entity;
  const armor = world.find("armor") as Entity;
  // Before first tick, uncomputed stats still fall back to base.
  expect(og.abilities.statValue(world, speed, 99)).toBe(10);
  expect(og.abilities.statValue(world, armor, 99)).toBe(10);
  expect(engine.advance(1).ok).toBeTrue();
  // After computation, 0 and -5 must be preserved (not replaced by base=10).
  expect(og.abilities.statValue(world, speed, 99)).toBe(0);
  expect(og.abilities.statValue(world, armor, 99)).toBe(-5);
  engine.destroy();
});

test("a component reads records, resources and ability facts at each tick boundary, and an unchanged read is the same value", () => {
  const read = {} as {
    mana: ReturnType<typeof useRecord<typeof og.Stat>>;
    time: ReturnType<typeof useResource<typeof og.Time>>;
    slot: () => ReturnType<typeof og.abilities.view> | undefined;
    statuses: () => ReturnType<typeof og.abilities.statuses> | undefined;
  };
  const engine = start(og.game({
    systems: [...og.systems.abilities],
    start(world: World) {
      const hero = must(world.spawn({ name: "hero" }));
      const mana = must(world.spawn({ name: "mana", bare: true }));
      must(world.insert(mana, og.Stat, { base: 50 }));
      const bolt = must(world.spawn({ name: "bolt", bare: true }));
      must(world.insert(bolt, og.Ability, { maxCharges: 1, charges: 1, rechargeTicks: 120, lockTicks: 30, pool: mana, cost: 20 }));
      const haste = must(world.spawn({ name: "haste", bare: true, parent: hero }));
      must(world.insert(haste, og.Status, { kind: "haste", ticks: 90, stacks: 2, maxStacks: 3 }));
    },
    // GameDesc.ui only reads: the hooks' first reads are among what it may.
    ui(world: World) {
      mount(world, () => {
        read.mana = useRecord(() => world.find("mana"), og.Stat);
        read.time = useResource(og.Time);
        read.slot = useRead((w) => og.abilities.view(w, w.find("bolt") as Entity));
        read.statuses = useRead((w) => og.abilities.statuses(w, w.find("hero") as Entity));
        return null;
      }, {});
    },
  }));
  const world = engine.world;
  expect(engine.advance(2).ok).toBeTrue();
  const rate = read.time()!.rate;
  expect(rate).toBeGreaterThan(0);
  expect(read.mana()).toMatchObject({ base: 50, value: 50 });
  expect(read.slot()).toEqual({ action: "", cooldown: 0, cooldownMax: 0, charges: 1, maxCharges: 1, cost: 20, unaffordable: false, ready: true });
  const [haste] = read.statuses()!;
  expect(read.statuses()!.length).toBe(1);
  expect(haste).toMatchObject({ id: String(world.find("haste")), status: world.find("haste"), kind: "haste", stacks: 2 });
  expect(haste!.remaining).toBeCloseTo(88 / rate, 5);

  // Nothing about the stat or the ability moved: the same values, so nothing that reads them redraws.
  const mana = read.mana(), slot = read.slot();
  expect(engine.advance(1).ok).toBeTrue();
  expect(read.mana()).toBe(mana);
  expect(read.slot()).toBe(slot);
  expect(read.statuses()![0]!.remaining).toBeCloseTo(87 / rate, 5);

  // Used: its cost leaves the pool, and it waits for its recharge, in seconds.
  must(og.abilities.use(world, world.find("bolt") as Entity));
  expect(engine.advance(1).ok).toBeTrue();
  expect(read.mana()!.value).toBe(30);
  expect(read.slot()).toMatchObject({ charges: 0, cooldownMax: 120 / rate, unaffordable: false, ready: false });
  expect(read.slot()!.cooldown).toBeGreaterThan(118 / rate - 1e-6);
  expect(read.slot()!.cooldown).toBeLessThanOrEqual(120 / rate);
  // A second use is refused, and the pool holding less than the cost reads unaffordable.
  must(world.set(world.find("mana") as Entity, og.Stat, { base: 5 }));
  expect(engine.advance(1).ok).toBeTrue();
  expect(read.slot()!.unaffordable).toBeTrue();
  // A dead entity reads undefined, an entity without og.Ability null.
  must(world.despawn(world.find("mana") as Entity));
  expect(engine.advance(1).ok).toBeTrue();
  expect(read.mana()).toBeUndefined();
  expect(og.abilities.view(world, world.find("hero") as Entity)).toBeNull();
  engine.destroy();
});

test("og.platform.submitBest keeps the better score, higher or lower as the game says", async () => {
  const engine = start(og.game({ start() {} }));
  const world = engine.world;
  expect(og.platform.submitBest(world, "score", 120)).toEqual({ best: 120, previous: 0, isNewBest: true });
  expect(og.platform.submitBest(world, "score", 90)).toEqual({ best: 120, previous: 120, isNewBest: false });
  expect(og.platform.submitBest(world, "lap", 61.5, { lowerIsBetter: true })).toEqual({ best: 61.5, previous: 0, isNewBest: true });
  expect(og.platform.submitBest(world, "lap", 70, { lowerIsBetter: true }).isNewBest).toBeFalse();
  expect(og.platform.submitBest(world, "lap", 58.25, { lowerIsBetter: true })).toEqual({ best: 58.25, previous: 61.5, isNewBest: true });

  // A score offered before the stored best arrives never replaces a better stored one.
  engine.attachPlatform(localPlatform(memoryPersistence()));
  const settle = async () => {
    for (let i = 0; i < 3; i++) {
      expect(engine.advance(1).ok).toBeTrue();
      await Promise.resolve();
    }
  };
  const stored = async (key: string) => {
    const req = must(og.platform.storeGet(world, key));
    await settle();
    return (og.platform.result(world, req)?.data as { value?: unknown } | undefined)?.value;
  };
  must(og.platform.storeSet(world, { key: "held", value: 500, revision: 0, create: false }));
  expect(await stored("held")).toBe(500);
  expect(og.platform.submitBest(world, "held", 100)).toEqual({ best: 100, previous: 0, isNewBest: true });
  await settle();
  expect(og.platform.best(world, "held")).toEqual({ best: 500, ready: true });
  expect(await stored("held")).toBe(500);
  expect(og.platform.submitBest(world, "held", 640)).toEqual({ best: 640, previous: 500, isNewBest: true });
  expect(await stored("held")).toBe(640);
  // A score that beats the stored best is written once the stored best arrives.
  must(og.platform.storeSet(world, { key: "late", value: 10, revision: 0, create: false }));
  await settle();
  expect(og.platform.submitBest(world, "late", 30).isNewBest).toBeTrue();
  await settle();
  expect(og.platform.best(world, "late")).toEqual({ best: 30, ready: true });
  expect(await stored("late")).toBe(30);
  engine.destroy();
});

test("a frame of several ticks draws the world its last tick lays out; a play step that looks at the UI finds each tick drawn", () => {
  const drawn: (number | undefined)[] = [];
  const Count = defineResource("Count", { ticks: f64(0) });
  const engine = start(og.game({
    tick: 60,
    seed: 1,
    resources: [Count],
    systems: [defineSystem("Counts", { writes: [Count] }, (_q, _time, world) => { must(world.resource(Count)).ticks++; })],
    ui(world: World) {
      mount(world, () => {
        const count = useResource(Count);
        createRenderEffect(() => { drawn.push(count()?.ticks); });
        return null;
      }, {});
    },
  }));
  const frame = (ticks: number): number => {
    drawn.length = 0;
    const answer = engine.frame((ticks * 1000) / 60 + 0.01);
    expect(answer.ticks).toBe(ticks);
    return answer.tick!;
  };
  frame(1);
  const four = frame(4);
  expect(drawn).toEqual([four - 1]);
  const one = frame(1);
  expect(drawn).toEqual([one - 1, one]);
  expect(engine.probe.commands("wait:1:ui:text:never")).not.toBeNull();
  const watched = frame(4);
  expect(drawn).toEqual([watched - 3, watched - 2, watched - 1, watched]);
  engine.destroy();
});
