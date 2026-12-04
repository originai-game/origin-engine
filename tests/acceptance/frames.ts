// The release acceptance games' gameplay frames for the GPU review that
// `scripts/release.sh promote --frames` attests (docs/release.md §3): on a
// machine with a hardware GPU, the 2D platformer (tests/acceptance/platformer)
// and the 3D showcase/the-last-light (sky, clouds, terrain and models: the
// scene NVIDIA's depth bug flattened) drawn by the release's own og, natively
// (Vulkan on Linux) and through the shipped web Worker on Dawn (WebGPU).
//
//   bun tests/acceptance/frames.ts --from dist/release/<v> --version <v> [--pubkey <key>] [--out <dir>]
//   OG_ENGINE_PACKAGE=packages/engine bun tests/acceptance/frames.ts --og packages/engine/native/og.linux-x64 --out <dir>
//
// Writes into --out (default dist/release/<v>/acceptance-frames/), with
// frames.json naming the engine, the adapter `og doctor` reports and each file:
//   platformer-vulkan-1.png, platformer-vulkan-3.png   og run --size 1280x720, 1 s and 3 s in
//   last-light-vulkan.png                              og run --size 1280x720, 8 s in
//   platformer-webgpu.png, last-light-webgpu.png       og test --host web --capture, 180 and 480 ticks in
// The platformer's glow must draw in front of the backdrop, the tiles and the
// runner; the tiles fill their cells; the 3D scene shows terrain, models, sky
// and clouds, not a flat sky colour. Judged by eye.
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { copyGame, engineFromArgs, log, platformer, REPO, run } from "./og.ts";

const args = process.argv.slice(2);
const engine = engineFromArgs(args, "acceptance-frames");
const outArg = args.includes("--out") ? args[args.indexOf("--out") + 1] : undefined;
const out = resolve(outArg ?? join(engine.from ?? join(REPO, "dist", "release", engine.version), "acceptance-frames"));
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

const doctor = run(engine, [...engine.og, "doctor"], engine.work, { allowFail: true }).stdout;
const adapter = /^(ok|none)\s+renderer\s+(.*)$/m.exec(doctor);
if (adapter?.[1] !== "ok") {
  process.stderr.write(`acceptance frames: no hardware renderer (og doctor: ${adapter?.[0] ?? "no renderer line"}); run on a GPU host\n`);
  rmSync(engine.work, { recursive: true, force: true });
  process.exit(1);
}

run(engine, ["bun", join(REPO, "scripts", "assets.ts"), "ensure", join(REPO, "showcase", "the-last-light")], REPO);
const games = [
  { name: "platformer", dir: platformer(engine), shots: [1, 3], ticks: 180 },
  { name: "last-light", dir: copyGame(engine, join(REPO, "showcase", "the-last-light")), shots: [8], ticks: 480 },
];
const files: string[] = [];
for (const g of games) {
  const shots = g.shots.map((s) => `${s}:screenshot:${g.name}-vulkan${g.shots.length > 1 ? `-${s}` : ""}.png`);
  run(engine, [...engine.og, "run", ".", "--size", "1280x720", "--commands", [...shots, `${Math.max(...g.shots) + 0.2}:quit`].join(";"), "--out", out], g.dir);
  // The Dawn capture loads the webgpu package from the game (src/node/web-test.ts); og relinks the engine after.
  run(engine, ["bun", "add", "--dev", "webgpu@0.6.2"], g.dir);
  run(engine, [...engine.og, "test", ".", "--host", "web", "--capture", join(out, `${g.name}-webgpu.png`), "--size", "1280x720", "--ticks", String(g.ticks)], g.dir);
  files.push(...g.shots.map((s) => `${g.name}-vulkan${g.shots.length > 1 ? `-${s}` : ""}.png`), `${g.name}-webgpu.png`);
}
const missing = files.filter((f) => !existsSync(join(out, f)));
writeFileSync(join(out, "frames.json"), `${JSON.stringify({ engine: engine.version, source: engine.release ? "archives" : engine.og.join(" "), renderer: adapter[2]!.trim(), files }, null, 2)}\n`);
if (missing.length) {
  process.stderr.write(`acceptance frames: not written: ${missing.join(", ")}\n`);
  process.exit(1);
}
rmSync(engine.work, { recursive: true, force: true });
log(`${files.length} frames in ${out}: review them, publish the folder, then scripts/release.sh promote ${engine.version} --frames <its https URL>`);
