// The script steps that play a game: `go:<where>` with the actions GameDesc.go names, and
// `play:<name>`, the game's own (GameDesc.play).
//
// Ways it could fail, and the test that catches each:
// - it walks into what stands in the way, or moves the walker without its actions → "a walker goes …"
// - the same script plays differently a second time → the same
// - it holds an action before the game listens and the game never hears it → "a game's own way …"
// - it stands still for ever, or does not say what is in the way → "one that cannot …"
import { expect, test } from "bun:test";
import { og, defineResource, defineSystem, f32 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { must, start } from "./support/tile-walk.ts";

/** Metres it walks a second: a script holds whatever it is. */
const Pace = defineResource("Pace", { speed: f32(4) });

const Walk = defineSystem("Walk", { reads: [og.Input, Pace], writes: [og.CharacterController] }, (_q, _time, world) => {
  const { x, y } = og.input.actionVector(world, "walk"), speed = must(world.resource(Pace)).speed;
  // The camera looks along -z: away from it is -z.
  must(world.set(world.find("hero")!, og.CharacterController, { move: { x: x * speed, y: 0, z: -y * speed } }));
});

const room = (closed: boolean) => og.game({
  tick: 60,
  resources: [Pace],
  systems: [Walk],
  go: { entity: "hero", move: "walk" },
  play: {
    /** Away from the camera until it is past `z`. */
    past: (world, _ticks, [z]) => {
      const { position } = must(world.get(world.find("hero")!, og.Transform));
      return position.z < Number(z) ? { done: true } : { actions: { walk: { x: 0, y: 1 } } };
    },
    give_up: () => ({ failed: "the tide is out" }),
  },
  start: (world: World) => {
    must(og.input.defineAction(world, { name: "walk", kind: "axis2", bindings: [{ up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" }, { control: "pad.leftXY" }] }));
    Object.assign(must(world.resource(og.Camera)), { position: { x: 0, y: 10, z: 20 }, quaternion: { x: 0, y: 0, z: 0, w: 1 } });
    const box = (name: string, position: { x: number; y: number; z: number }, size: { x: number; y: number; z: number }) => {
      const e = must(world.spawn({ name, position }));
      must(world.insert(e, og.RigidBody, { kind: "fixed" }));
      must(world.insert(e, og.Collider, { shape: "box", size }));
    };
    box("floor", { x: 0, y: -0.5, z: 0 }, { x: 40, y: 1, z: 40 });
    // Across the straight way, with a way round its right end unless the room is closed.
    box("wall", { x: closed ? 0 : -8, y: 1, z: 0 }, { x: closed ? 40 : 24, y: 2, z: 0.4 });
    must(world.spawn({ name: "flag", position: { x: -2, y: 0, z: -8 } }));
    const hero = must(world.spawn({ name: "hero", position: { x: -2, y: 1, z: 8 } }));
    must(world.insert(hero, og.Collider, { shape: "capsule", radius: 0.3, height: 1.2 }));
    must(world.insert(hero, og.CharacterController, {}));
  },
});

/** Plays `script` out: the hero's way, what failed and the world at the end. */
function played(closed: boolean, script: string) {
  const e = start("scripted", room(closed));
  try {
    const world = e.world as unknown as World;
    if (!e.probe.commands(script)) throw new Error(JSON.stringify(e.takeLog()));
    const way: { x: number; z: number }[] = [];
    let left = 1;
    for (let t = 0; t < 3600 && left > 0; t++) {
      left = e.frame(1000 / 60).pending ?? 0;
      const { x, z } = must(world.get(world.find("hero")!, og.Transform)).position;
      way.push({ x, z });
    }
    expect(left).toBe(0);
    const { results } = e.probe.expectations() as unknown as { results: { expect: string; status: string; reason: string }[] };
    return { way, results, hash: e.hash() };
  } finally { e.destroy(); }
}

test("a walker goes round what stands in its way, the same way each time and at any pace", () => {
  const first = played(false, "go:flag");
  const end = first.way.at(-1)!;
  expect(Math.hypot(end.x + 2, end.z + 8)).toBeLessThan(0.4);
  // Round the wall's end at x = 4, never through it.
  expect(first.way.find((p) => p.z < 0)!.x).toBeGreaterThan(4);
  const step = Math.max(...first.way.slice(1).map((p, i) => Math.hypot(p.x - first.way[i]!.x, p.z - first.way[i]!.z)));
  expect(step).toBeLessThan(4 / 60 + 1e-3);
  expect(played(false, "go:flag").hash).toBe(first.hash);

  const fast = played(false, "set:Pace.speed=9;go:flag");
  const at = fast.way.at(-1)!;
  expect(Math.hypot(at.x + 2, at.z + 8)).toBeLessThan(0.4);
  expect(fast.way.length).toBeLessThan(first.way.length * 0.7);
});

test("one that cannot get there fails with where it stopped and why", () => {
  expect(played(true, "go:flag").results[0]!.reason).toContain("no way on foot from (-2.0, 8.0)");
  // Stopped on the way: what it goes by was there when it set out.
  const stopped = played(false, "set:Pace.speed=0;go:flag").results[0]!;
  expect(stopped.reason).toContain("'hero' got no nearer to flag for 8 s: it is at (-2.0,");
  expect(stopped.reason).toContain("it held walk");
});

test("a game's own way to play holds its actions until it is done or gives up", () => {
  const done = played(false, "teleport:hero:8,1,8;play:past:-3");
  expect(done.results).toEqual([]);
  expect(done.way.at(-1)!.z).toBeLessThan(-3);
  expect(played(false, "play:give_up").results[0]!.reason).toBe("the tide is out");
  expect(played(false, "play:dance").results[0]!.reason).toContain("GameDesc.play has no 'dance'; it has give_up, past");
});
