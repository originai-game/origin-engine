// Run with the checkout's native og + addon on an NVIDIA Vulkan host.
// `bun scripts/quality-review/prepare.ts` supplies pinned showcase content.
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";

const out = resolve(process.argv[2] ?? "og-out/quality-review");
await mkdir(out, { recursive: true });
const og = process.env.OG_BIN ?? "og";
const rows = ["route\tsize\tsamples\tmean_ms\tmedian_ms\tp95_ms"];
async function run(name: string, scene: string, tier: string, setup: string[] = [], size = "1280x720") {
  const trace = `${out}/${name}.json`;
  const args = [og, "run", "scripts/quality-review", "--headless", "--size", size,
    "--setup", `scene:${scene}`, "--setup", `tier:${tier}`];
  // A dark room needs authored reflection capture of its local geometry.
  if (scene === "interior" || scene === "night") args.push("--setup", "probe");
  for (const command of setup) args.push("--setup", command);
  args.push("--commands", "3:screenshot;3.2:quit", "--out", `${out}/${name}`, "--trace", trace, "--no-check");
  const r = Bun.spawnSync(args, { stdout: "pipe", stderr: "pipe" });
  await writeFile(`${out}/${name}.log`, Buffer.concat([r.stdout, r.stderr]));
  if (r.exitCode) throw new Error(`${name}: exit ${r.exitCode}`);
  const data = JSON.parse(await readFile(trace, "utf8"));
  const samples = data.traceEvents.filter((e: { name: string; args?: { frame?: number } }) =>
    e.name.startsWith("gpu frame ") && e.args?.frame !== undefined && e.args.frame >= 60 && e.args.frame < 180)
    .map((e: { dur: number }) => e.dur / 1000).sort((a: number, b: number) => a - b) as number[];
  if (samples.length !== 120) throw new Error(`${name}: expected 120 warmed GPU samples, got ${samples.length}`);
  rows.push([name, size, samples.length, samples.reduce((a, b) => a + b, 0) / samples.length,
    samples[60], samples[Math.ceil(samples.length * 0.95) - 1]].join("\t"));
  await writeFile(`${out}/timings.tsv`, rows.join("\n") + "\n");
  console.log(rows.at(-1));
}

for (const scene of ["daylight", "interior", "night", "materials"]) {
  for (const tier of ["high", "medium", "low"]) await run(`${scene}-${tier}`, scene, tier);
}
for (const tier of ["high", "medium", "low"]) await run(`content-${tier}`, "daylight", tier, ["content"], "1920x1080");
for (const [scene, features] of [
  ["daylight", ["baseline", "ssr", "ao", "hard", "soft"]],
  ["interior", ["baseline", "ssgi", "probes", "contact", "no-bloom", "no-ssr"]],
  ["night", ["contact"]],
] as const) {
  for (const feature of features) await run(`isolate-${scene}-${feature}`, scene, "high", [`feature:${feature}`]);
}
for (const tier of ["high", "medium", "low"]) await run(`fog-daylight-${tier}`, "daylight", tier, ["feature:fog"]);
for (const scene of ["interior", "night"]) await run(`fog-${scene}-high`, scene, "high", ["feature:fog"]);
await run("fog-plain-high", "daylight", "high", ["feature:plain-fog"]);
await run("sky-disc-high", "daylight", "high", ["sky"]);
await run("glass-distant-high", "materials", "high", ["glass:3"]);
for (const tier of ["high", "medium", "low"]) {
  await run(`depth-clear-${tier}`, "daylight", tier, ["content", "depth", "fixed:1"], "1920x1080");
  await run(`depth-fog-${tier}`, "daylight", tier, ["content", "depth", "fog", "fixed:1"], "1920x1080");
}
for (const fog of [false, true]) for (const fixed of [false, true]) {
  const commands = [...(fog ? ["fog"] : []), ...(fixed ? ["fixed:1"] : [])];
  await run(`night-${fog ? "fog" : "clear"}-${fixed ? "fixed" : "auto"}`, "night", "high", commands);
}
for (const scene of ["daylight", "interior"]) {
  const args = [og, "render", "scripts/quality-review", "--commands",
    `0:scene:${scene};0:tier:high;${scene === "interior" ? "0:probe;" : ""}3:motion`,
    "--from", "3", "--to", "8", "--fps", "30", "--size", "1280x720", "--out", `${out}/${scene}-motion.mp4`, "--no-check"];
  const r = Bun.spawnSync(args, { stdout: "pipe", stderr: "pipe" });
  await writeFile(`${out}/${scene}-motion.log`, Buffer.concat([r.stdout, r.stderr]));
  if (r.exitCode) throw new Error(`${scene} motion: exit ${r.exitCode}`);
}
