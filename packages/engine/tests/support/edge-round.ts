// The edge game alone on one host (node: the napi addon; publish: the publish wasm), 600
// ticks, for tests/world-edge.test.ts: what its rules did, who was past the edge after
// any tick, and the save at the end, as JSON.
//
//   bun tests/support/edge-round.ts --host node|publish

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { og } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { createEngine, type GameToken } from "../../src/runtime.ts";
import { EdgeTally, edgeGame } from "./edge-game.ts";

if (process.argv[process.argv.indexOf("--host") + 1] === "node") {
  (await import("../../src/node/index.ts")).loadNativeHost();
} else {
  const dir = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "dist", "web-publish");
  const { loadWebHost } = await import("../../src/web/host.ts");
  await loadWebHost(await import(join(dir, "origin-engine.js")), readFileSync(join(dir, "origin-engine_bg.wasm")));
}
function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}
const engine = must(createEngine(edgeGame(true) as unknown as GameToken)), world = engine.world as unknown as World, out: string[] = [];
for (let t = 0; t < 600; t++) {
  must(engine.advance(1));
  for (const [name, radius] of [["shot", 0.5], ["walker", 0.4], ["loop", 0]] as const) {
    const p = must(world.get(world.find(name)!, og.Transform)).position;
    if (!(Math.sqrt(p.x * p.x + p.z * p.z) <= 10 - radius + 1e-3)) out.push(`tick ${t}: ${name} at ${p.x} ${p.z}`);
  }
}
const { orders, held, wrapped, back, gone, sum } = must(world.resource(EdgeTally));
console.log(JSON.stringify({ out, tally: { orders, held, wrapped, back, gone, sum }, save: must(world.snapshot()) }));
process.exit(0);
