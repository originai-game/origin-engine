// Assets a system makes are the world's: numbered by it, the same on every
// peer and in a tick that runs again.
//
// Ways it could fail, and the test that catches each:
// - a handle counts what this process loaded or made before → "a tick that
//   runs again …", and the session
// - the tick makes something else and the old mesh, collider or terrain is
//   still there under its handle → "made otherwise …"
// - an asset a taken-back tick changed is kept as it was changed → "one
//   changed since …"
// - a number passes to another kind and the first stays, or its freeing
//   breaks → "a number passes …"
// - a world restored where its assets were never made draws nothing and says
//   nothing → "a world whose assets …"
// - peers disagree after rollbacks, one frees what the world still names, or
//   the digs of a taken-back tick stay in a terrain → "two peers …"
import { expect, test } from "bun:test";
import { og, defineResource, defineSystem, f64 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { must, start } from "./support/tile-walk.ts";
import { ogBin } from "./support/og-bin.ts";

declare const Bun: any;
const pkg = join(dirname(fileURLToPath(import.meta.url)), "..");

const flat = (y: number) => ({ size: { x: 8, y: 8 }, columns: 5, rows: 5, heights: new Float32Array(25).fill(y) });
/** One instance standing at `x`, as og.procgen.place writes them. */
function standing(x: number): Uint8Array {
  const v = new DataView(new ArrayBuffer(32));
  v.setFloat32(0, x, true);
  v.setInt16(18, 32767, true);
  for (const k of [20, 22, 24]) v.setUint16(k, 0x3c00, true);
  return new Uint8Array(v.buffer);
}

const Held = defineResource("Held", { a: f64(0), b: f64(0) });
type Step = (world: World, held: { a: number; b: number }) => void;

/** A world that runs `steps`, one a tick, then again from before them with `again`. */
function twice(steps: Step[], again: Step[], check: (world: World, held: { a: number; b: number }, first: { a: number; b: number }) => void): [string, string] {
  let script: Step[] = [];
  const Run = defineSystem("Run", { writes: [Held, og.Transform, og.Mesh, og.Collider, og.Terrain] }, (_q, _time, world) => script.shift()?.(world, must(world.resource(Held))));
  const e = start("scripted", og.game({ tick: 60, seed: 1, systems: [Run], resources: [Held] }));
  try {
    const world = e.world as unknown as World, seen = () => { const h = must(world.resource(Held)); return { a: h.a, b: h.b }; };
    must(e.advance(1));
    const save = must(world.snapshot());
    script = [...steps];
    must(e.advance(steps.length));
    const first = seen(), hash = og.net.hash(world);
    // What a process made outside its ticks moves no number.
    must(og.render.boxGeometry(world, { width: 9 }));
    must(og.terrain.create(world, flat(9)));
    must(world.restore(save));
    script = [...again];
    must(e.advance(again.length));
    check(world, seen(), first);
    return [hash, og.net.hash(world)];
  } finally { e.destroy(); }
}

const triangle = (width: number) => ({ positions: new Float32Array([-width, 0, -1, width, 0, -1, 0, 0, 1]), indices: new Uint32Array([0, 2, 1]) });
const box = (width: number): Step => (w, h) => {
  h.a = must(og.render.bufferGeometry(w, { ...triangle(width), dynamic: true, physics: true }));
  const e = must(w.spawn({ name: "box" }));
  must(w.insert(e, og.Mesh, { geometry: h.a as never, material: must(og.render.standardMaterial(w, {})) }));
  must(w.insert(e, og.Collider, { shape: "trimesh", mesh: h.a as never }));
};
const nothing: Step = () => {};
const wide = (w: World, h: number) => must(og.render.geometryInfo(w, h as never)).max.x;
const drawn = (w: World, x: number) => must(og.render.raycast(w, { origin: { x, y: 5, z: -0.9 }, direction: { x: 0, y: -1, z: 0 } })).length;
const solid = (w: World, x: number) => must(og.physics.castRay(w, { origin: { x, y: 5, z: -0.9 } })) !== null;

test("a tick that runs again gives every asset the handle it had", () => {
  const all: Step = (w, h) => {
    box(1)(w, h);
    const target = must(og.render.renderTarget(w, { width: 8, height: 8, depth: true }));
    const made = [must(og.terrain.create(w, flat(2))).data, must(og.terrain.createInstances(w, standing(0))), target.target, target.texture, target.depthTexture, must(og.render.standardMaterial(w, { roughness: 0.3 }))];
    for (const x of made) h.b = (h.b * 31 + (x as number)) % 1e9;
  };
  const [first, again] = twice([all, nothing], [all, nothing], (w, held, before) => {
    expect(held).toEqual(before);
    expect(wide(w, held.a)).toBe(1);
  });
  expect(again).toBe(first);
});

test("made otherwise, an asset takes the place of the one before", () => {
  twice([box(1), nothing], [box(3), nothing], (w, held, before) => {
    expect(held.a).toBe(before.a);
    expect([wide(w, held.a), drawn(w, 2), solid(w, 2)]).toEqual([3, 1, true]);
  });
  const ground = (y: number): Step => (w, h) => { h.a = must(og.terrain.create(w, flat(y))).data; };
  twice([ground(1)], [ground(4)], (w, held, before) => {
    expect(held.a).toBe(before.a);
    expect(must(og.terrain.sample(w, { data: held.a as never, x: 0, z: 0 })).height).toBe(4);
  });
});

test("one changed since is made anew", () => {
  const wider: Step = (w, h) => must(og.render.updateGeometry(w, h.a as never, triangle(6)));
  twice([box(1), wider, nothing], [box(1), nothing, nothing], (w, held) => {
    expect([wide(w, held.a), drawn(w, 2), solid(w, 2)]).toEqual([1, 0, false]);
  });
  const place: Step = (w, h) => {
    h.a = must(og.terrain.createInstances(w, standing(0)));
    must(w.insert(must(w.spawn({})), og.Collider, { shape: "sphere", radius: 0.5, instances: h.a as never }));
  };
  const move: Step = (w, h) => must(og.terrain.updateInstances(w, h.a as never, standing(8)));
  const at = (w: World, x: number) => must(og.physics.castRay(w, { origin: { x, y: 5, z: 0 } })) !== null;
  twice([place, move, nothing], [place, nothing, nothing], w => expect([at(w, 0), at(w, 8)]).toEqual([true, false]));
  const ground: Step = (w, h) => { h.a = must(og.terrain.create(w, flat(2))).data; };
  const dig: Step = (w, h) => { must(og.terrain.edit(w, h.a as never, { center: { x: 0, y: 0, z: 0 }, radius: 3, strength: 1, mode: "lower" })); };
  twice([ground, dig], [ground, nothing], (w, held) => expect(must(og.terrain.sample(w, { data: held.a as never, x: 0, z: 0 })).height).toBe(2));
});

test("a number passes from any kind to any other", () => {
  const makers: ((w: World) => number)[] = [
    w => must(og.render.boxGeometry(w, {})),
    w => must(og.render.standardMaterial(w, {})),
    w => must(og.render.renderTarget(w, { width: 8, height: 8, depth: true })).target,
    w => must(og.terrain.create(w, flat(1))).data,
    w => must(og.terrain.createInstances(w, standing(0))),
  ];
  for (const from of makers) for (const to of makers) {
    twice([(w, h) => { h.a = from(w); }], [(w, h) => { h.a = to(w); h.b = to(w); }], (_w, held, before) => {
      expect(held.a).toBe(before.a);
      expect(held.b).toBeGreaterThan(held.a);
    });
  }
});

test("a world whose assets this process never made says so", () => {
  const Mesh = defineSystem("Mesh", { writes: [og.Transform, og.Mesh] }, (_q, time, world) => {
    if (time.tick !== 1) return;
    must(world.insert(must(world.spawn({})), og.Mesh, { geometry: must(og.render.boxGeometry(world, {})), material: must(og.render.standardMaterial(world, {})) }));
  });
  const game = og.game({ tick: 60, seed: 1, systems: [Mesh] }), said = (e: ReturnType<typeof start>) => e.takeLog().filter(l => JSON.stringify(l).includes("never made"));
  const one = start("scripted", game), other = start("scripted", game);
  try {
    must(one.advance(3));
    const save = must((one.world as unknown as World).snapshot());
    must((one.world as unknown as World).restore(save));
    must((other.world as unknown as World).restore(save));
    must(one.advance(1));
    must(other.advance(1));
    expect([said(one).length, said(other).length]).toEqual([0, 1]);
  } finally { one.destroy(); other.destroy(); }
});

async function session(extra: string[], shaping: string[]) {
  const relay = Bun.spawn([ogBin(), "relay", "--port", "0", ...shaping], { cwd: pkg, stdout: "pipe", stderr: "pipe" });
  try {
    const reader = relay.stdout.getReader();
    let text = "";
    while (!/:(\d+)\//.test(text)) {
      const { value, done } = await reader.read();
      if (done) throw new Error(`og relay exited: ${text}`);
      text += new TextDecoder().decode(value);
    }
    const port = /:(\d+)\//.exec(text)![1]!, ready: { send(message: string): void }[] = [];
    return await Promise.all([0, 1].map(async () => {
      const p = Bun.spawn(["bun", "tests/support/net-peer.ts", "--game", "./made-game.ts", "--host", "node", "--port", port, "--room", "made", "--ticks", "600", ...extra], {
        cwd: pkg, stdout: "pipe", stderr: "pipe",
        ipc(message: unknown, peer: { send(message: string): void }) {
          if (message === "ready" && ready.push(peer) === 2) for (const q of ready) q.send("start");
        },
      });
      const [code, out, err] = await Promise.all([p.exited, new Response(p.stdout).text(), new Response(p.stderr).text()]);
      if (code !== 0) throw new Error(`peer exited ${code}: ${err}${out}`);
      return JSON.parse(out.trim().split("\n").pop()!);
    }));
  } finally { relay.kill(); }
}

test("two peers that roll back over what their ticks made confirm one world", async () => {
  const plain = await session([], []);
  const rolled = await session(["--rollback", "8"], ["--latency", "60", "--jitter", "20", "--loss", "3", "--seed", "7"]);
  for (const peers of [plain, rolled]) {
    expect(peers[0].confirmedHash).not.toBeNull();
    expect(peers[1].confirmedHash).toBe(peers[0].confirmedHash);
    for (const p of peers) {
      expect(p.status.desync).toBeNull();
      expect(p.facts.orders).toBe(50);
      expect(p.facts.dug).toBeGreaterThan(0);
      // Everything the final world made was freed once nothing named it.
      expect(p.facts.freed.box).toBeGreaterThanOrEqual(p.facts.built);
    }
  }
  expect(Math.max(...rolled.map((p: any) => p.status.rollbacks))).toBeGreaterThan(0);
}, 300_000);
