// Draws each look's preview: the look's preset scene,
// cooked and run by the engine, so a preview never shows more than a game in
// that look draws. preview.json says which scene and art each look or
// variant takes; a scene is copied to target/look-previews/<name>/, its
// look set to extend the preset (and the variant), cooked and run headless
// for one frame at 1.5 s. The 2D scene is staged by 2d/stage.ts.
//
//   bun templates/looks/preview/render.ts [--out DIR] [--size WxH] [--webp] [--previews DIR] [--engine DIR] [--og FILE]
//                                         [--gpu] [--record FILE] [--slots FILE | name ...]
//
// A name is a look slug or <slug>:<variant>; none draws every look of the
// catalogue. Writes DIR/<name>.png (default target/look-previews/frames),
// 960x540 unless --size or the look's entry names a size; with --webp the
// catalogue's previews/<slug>.webp (a variant's previews/<slug>.<variant>.webp) too (960x540, by ImageMagick), into
// --previews (default packages/knowledge/previews). Run the og and addon of the commit under test (OG_NATIVE_ADDON,
// OG_ENGINE_PACKAGE): a preset is include_str! into og-cook. --engine is the
// engine package the scenes import and whose knowledge/looks/catalogue.json
// names the looks (default packages/engine, with packages/knowledge's
// catalogue). --gpu refuses any frame not drawn by a hardware adapter
// (OG_RENDERER=hardware, og run --require-checked, and the run's tier
// neither `none` nor a `-cpu` one); --record writes the run as JSON: the
// tier, the sha256 of og and the addon, the engine package's version, the
// checkout's commit and whether templates/looks/ is dirty there, and each
// preview's sha256 and size by its path under --previews (what scripts/release.sh
// previews records). --slots FILE draws the creation document's preview slots
// instead of names (create-game's previewSlots(), as JSON): a look or variant
// slot as above, each to --previews/<slot path>.
import { createHash } from "node:crypto";
import { cpSync, existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { stage2d } from "./2d/stage.ts";
import type { Scene2d } from "./2d/stage.ts";

/** Records `path` and every ancestor inside `root` so `pruneStale` keeps them. */
function keepPath(root: string, path: string, keep?: Set<string>): void {
  if (!keep) return;
  let cur = resolve(path);
  const base = resolve(root);
  while (cur.length >= base.length) {
    keep.add(cur);
    if (cur === base) break;
    cur = resolve(cur, "..");
  }
}

/** Writes `text` to `file` only when missing or different, preserving mtimes for incremental cook. */
function writeIfChanged(file: string, text: string, root?: string, keep?: Set<string>): void {
  mkdirSync(join(file, ".."), { recursive: true });
  if (root) keepPath(root, file, keep);
  if (existsSync(file) && readFileSync(file, "utf8") === text) return;
  writeFileSync(file, text);
}

/** Overlays `src` into `dst` without touching unchanged bytes or deleting sibling files. */
function overlayDir(src: string, dst: string, root: string, filter?: (from: string) => boolean, keep?: Set<string>): void {
  mkdirSync(dst, { recursive: true });
  keepPath(root, dst, keep);
  for (const entry of readdirSync(src, { withFileTypes: true })) {
    const from = join(src, entry.name);
    if (filter && !filter(from)) continue;
    const to = join(dst, entry.name);
    if (entry.isDirectory()) {
      overlayDir(from, to, root, filter, keep);
    } else if (entry.isFile()) {
      keepPath(root, to, keep);
      const bytes = readFileSync(from);
      if (existsSync(to) && statSync(to).isFile() && readFileSync(to).equals(bytes)) continue;
      writeFileSync(to, bytes);
    }
  }
}

/** Removes staged files under `dir` not in `keep`, preserving incremental cook caches and node_modules. */
function pruneStale(dir: string, root: string, keep: Set<string>): void {
  if (!existsSync(dir)) return;
  const isRoot = resolve(dir) === resolve(root);
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (isRoot && (entry.name === "cooked" || entry.name === ".og" || entry.name === "node_modules")) continue;
    const path = resolve(dir, entry.name);
    if (!keep.has(path)) {
      rmSync(path, { recursive: true, force: true });
    } else if (entry.isDirectory()) {
      pruneStale(path, root, keep);
    }
  }
}

const repo = resolve(import.meta.dir, "../../..");
const looks = join(repo, "templates/looks");
const args = process.argv.slice(2);
const flag = (k: string, d: string) => {
  const i = args.indexOf(k);
  if (i < 0) return d;
  const v = args[i + 1]!;
  args.splice(i, 2);
  return v;
};
const out = resolve(flag("--out", join(repo, "target/look-previews/frames")));
const size = flag("--size", "");
const og = resolve(flag("--og", join(repo, "target/debug/og")));
// --previews is the directory a slot's `previews/...` path lands in.
const previews = resolve(flag("--previews", join(repo, "packages/knowledge/previews")));
const engine = resolve(flag("--engine", join(repo, "packages/engine")));
const record = flag("--record", "");
const webp = args.includes("--webp");
const gpu = args.includes("--gpu");
const slotsFile = flag("--slots", "");
const view = flag("--view", "");
const screens = args.includes("--screens");
const stageOnly = args.includes("--stage-only");
const jobs = Math.max(1, Number(flag("--jobs", process.env.OG_LOOK_JOBS ?? "2")) || 2);
const names = args.filter((a) => !a.startsWith("--"));
/** One preview to draw: create-game's PreviewSlot (bin/creation.ts). */
interface Slot {
  path: string;
  kind: "default" | "look" | "variant";
  look?: string;
  variant?: string;
}

interface Scene extends Scene2d {
  scene: "2d" | "3d";
  models?: string;
  sprites?: Record<string, { file: string; height: number }>;
  /** The frame's size when --size names none: a pixel look's whole multiple of its grid. */
  size?: string;
}
const table = JSON.parse(readFileSync(join(import.meta.dir, "preview.json"), "utf8")) as Record<string, Scene>;
const packed = join(engine, "knowledge/looks/catalogue.json");
const catalogue = JSON.parse(readFileSync(existsSync(packed) ? packed : join(repo, "packages/knowledge/looks/catalogue.json"), "utf8")) as { styles: { slug: string }[] };
const slots: Slot[] = slotsFile
  ? (JSON.parse(readFileSync(slotsFile, "utf8")) as Slot[])
  : (names.length ? names : catalogue.styles.map((s) => s.slug)).map((n) => {
      const [look, variant] = n.split(":") as [string, string | undefined];
      return look === "realistic-default"
        ? { path: "previews/realistic-default.webp", kind: "default" }
        : { path: `previews/${variant ? `${look}.${variant}` : look}.webp`, kind: variant ? "variant" : "look", look, variant };
    });

/** An image's width and height, from its PNG or JPEG header. */
function size2(file: string): [number, number] {
  const b = readFileSync(file);
  if (b.readUInt32BE(0) === 0x89504e47) return [b.readUInt32BE(16), b.readUInt32BE(20)];
  for (let i = 2; i < b.length; ) {
    const marker = b[i + 1]!;
    if (marker >= 0xc0 && marker <= 0xc3) return [b.readUInt16BE(i + 7), b.readUInt16BE(i + 5)];
    i += 2 + b.readUInt16BE(i + 2);
  }
  throw new Error(`${file}: no size in its header`);
}
const aspect = (file: string) => {
  const [w, h] = size2(file);
  return w / h;
};

mkdirSync(out, { recursive: true });
if (webp) mkdirSync(previews, { recursive: true });
// ImageMagick 7's `magick`, else 6's `convert` (the GPU host has only 6), with the same arguments.
const magick = spawnSync("magick", ["-version"]).status === 0 ? "magick" : "convert";
let failed = 0;
const tiers = new Set<string>();
/** The catalogue's 960x540 webp of a frame (with --webp; true without). */
function toWebp(frame: string, preview: string): boolean {
  if (!webp) return true;
  mkdirSync(join(preview, ".."), { recursive: true });
  const m = spawnSync(magick, [frame, "-resize", "960x540^", "-gravity", "center", "-extent", "960x540", "-quality", "82", "-define", "webp:method=6", preview], { encoding: "utf8" });
  if (m.status !== 0) {
    console.log(`${preview}: magick failed: ${m.error?.message ?? m.stderr.trim()}`);
    return false;
  }
  console.log(`  ${preview}`);
  return true;
}
const env = gpu ? { ...process.env, OG_RENDERER: "hardware" } : process.env;

async function renderSlot(slot: Slot): Promise<void> {
  const slug = slot.look ?? "";
  const variant = slot.variant;
  const name = slot.kind === "default" ? "realistic-default" : variant ? `${slug}:${variant}` : slug;
  const preview = join(previews, slot.path.replace(/^previews\//, ""));
  const scene: Scene = table[`${name}@${view}`] ?? table[name] ?? table[slug] ?? { scene: "3d" };
  const captureName = `${name.replace(":", "@")}${view ? `@${view}` : ""}`;
  const dir = join(repo, "target/look-previews", captureName);
  // Preserve incremental `cooked/` and `.og/` caches across runs while keeping
  // source files strictly synced to the current template & preview.json.
  const keep = new Set<string>();
  overlayDir(join(import.meta.dir, scene.scene), dir, dir, (from) => !/\/2d\/(tools|stage\.ts)/.test(from), keep);
  const engineLink = join(dir, "node_modules/@origingame/engine");
  mkdirSync(join(dir, "node_modules/@origingame"), { recursive: true });
  try {
    lstatSync(engineLink);
    rmSync(engineLink, { recursive: true, force: true });
  } catch {
    // Not yet linked.
  }
  symlinkSync(engine, engineLink);
  if (slot.kind === "default") {
    const project = join(dir, "project.ts");
    writeIfChanged(project, readFileSync(project, "utf8").replace(/  "look": \{\n    "\$ogRef": "base\/looks\/main"\n  \},\n/, ""), dir, keep);
    const entry = join(dir, "src/main.ts");
    writeIfChanged(entry, readFileSync(entry, "utf8")
      .replace('  look: "base/looks/main",\n', "")
      .replace('    must(world.resource(og.RenderSettings)).sky = true;\n', ""), dir, keep);
  } else {
    writeIfChanged(join(dir, "content/looks/main.ts"), `import {file} from '@origingame/engine/author';\nexport default file.look(${JSON.stringify({name: `Preview: ${name}`, extends: [slug], ...(variant ? {variant} : {})})});\n`, dir, keep);
  }
  if (scene.models) {
    overlayDir(join(looks, scene.models), join(dir, "content/models"), dir, (from) => !statSync(from).isFile() || from.endsWith(".ts"), keep);
    overlayDir(join(looks, scene.models), join(dir, "assets/models"), dir, (from) => !statSync(from).isFile() || !from.endsWith(".ts"), keep);
  }
  if (scene.scene === "3d") {
    const sprites: Record<string, { path: string; width: number; height: number }> = {};
    if (scene.art) overlayDir(join(looks, scene.art), join(dir, "assets/art"), dir, undefined, keep);
    for (const [beat, s] of Object.entries(scene.sprites ?? {})) {
      const stem = s.file.replace(/\.[^.]+$/, "");
      const entry = join(dir, `content/art/${stem}.ts`);
      writeIfChanged(entry, `import {file} from '@origingame/engine/author';export default file.import(${JSON.stringify({kind: "texture", source: `assets/art/${s.file}`, usage: "pixel", conform: {kind: "sprite"}})});\n`, dir, keep);
      sprites[beat] = { path: `base/art/${stem}`, width: s.height * aspect(join(looks, scene.art!, s.file)), height: s.height };
    }
    const ground = existsSync(join(dir, "content/models/field.ts")) ? "base/models/field" : "base/models/ground";
    writeIfChanged(join(dir, "src/sprites.ts"), `// Written by templates/looks/preview/render.ts from preview.json.\nexport const GROUND = ${JSON.stringify(ground)};\nexport const SPRITES: Record<string, { path: string; width: number; height: number }> = ${JSON.stringify(sprites)};\n`, dir, keep);
  } else {
    stage2d(dir, name, scene, looks, repo);
  }
  if (screens || view) {
    const entry = join(dir, "src/main.ts");
    let source = readFileSync(entry, "utf8");
    if (view && scene.scene === "3d") {
      const eye = view === "first-person-3d" ? { x: -0.5, y: 1.6, z: 1.1 }
        : view === "isometric-2.5d" ? { x: 9, y: 10, z: 11 } : { x: 3.4, y: 4.6, z: 9.2 };
      source = source.replace("const eye = { x: 3.4, y: 4.6, z: 9.2 };", `const eye = ${JSON.stringify(eye)};`);
      if (view === "first-person-3d") source = source.replace('    model(world, "hero", -0.5, 0.9, 0.35);', "");
      if (view === "isometric-2.5d") source = source.replace("    cam.fov = 40;", "    cam.orthographic = true; cam.height = 13;");
    }
    if (screens) {
      const config = join(dir, "tsconfig.json");
      const tsconfig = JSON.parse(readFileSync(config, "utf8"));
      if (!tsconfig.include.includes("src/**/*.tsx")) tsconfig.include.push("src/**/*.tsx");
      tsconfig.compilerOptions.jsx = "preserve";
      writeIfChanged(config, JSON.stringify(tsconfig, null, 2) + "\n", dir, keep);
      writeIfChanged(join(dir, "src/screens.tsx"), readFileSync(join(import.meta.dir, "screens.tsx"), "utf8"), dir, keep);
      source = `import { reviewUi, screen } from './screens.tsx';\n${source}`
        .replace("  start(world) {", "  ui: reviewUi,\n  commands: { screen },\n  start(world) {")
        .replace("  systems: [Hud],\n", "")
        .replace("    hud(world);\n", "");
    }
    writeIfChanged(entry, source, dir, keep);
  }
  if (scene.scene === "3d") pruneStale(dir, dir, keep);
  if (stageOnly) { console.log(`staged ${dir}`); return; }
  const file = `${captureName}.png`;
  rmSync(join(out, file), { force: true });
  const commands = screens
    ? `screen:title;wait:1.5;screenshot:${captureName}.title.png;wait:0.1;screen:play;wait:0.9;screenshot:${captureName}.play.png;wait:0.1;screen:results;wait:1.4;screenshot:${captureName}.results.png;wait:0.1;quit`
    : `wait:1.5;screenshot:${file};wait:0.1;quit`;
  const proc = Bun.spawn(
    [og, "run", dir, "--headless", "--size", size || scene.size || "960x540", "--out", out, "--commands", commands, ...(gpu ? ["--json", "--require-checked"] : [])],
    { env, stdout: "pipe", stderr: "pipe", timeout: 300_000 },
  );
  const [status, stdout, stderr] = await Promise.all([
    proc.exited,
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text(),
  ]);
  if (screens && existsSync(join(out, `${captureName}.play.png`))) cpSync(join(out, `${captureName}.play.png`), join(out, file));
  if (status !== 0 || !existsSync(join(out, file)) || (screens && ["title", "play", "results"].some(s => !existsSync(join(out, `${captureName}.${s}.png`))))) {
    failed++;
    console.log(`${name}: run failed (${status}): ${(stderr || stdout).trim().split("\n").slice(-4).join(" | ")}`);
    return;
  }
  if (gpu) {
    const summary = stdout.split("\n").reverse().find((l) => l.startsWith("{"));
    const tier = (summary && (JSON.parse(summary) as { tier?: string }).tier) || "none";
    if (tier === "none" || tier.endsWith("-cpu")) {
      failed++;
      console.log(`${name}: drawn on ${tier}, not a hardware adapter (--gpu)`);
      return;
    }
    tiers.add(tier);
  }
  // The --json summary line names its own `warnings` list: only prose lines are warnings.
  const warnings = (stdout + stderr).split("\n").filter((l) => /warning/.test(l) && !l.startsWith("{"));
  console.log(`${name}: ${join(out, file)}${warnings.length ? `\n  ${warnings.join("\n  ")}` : ""}`);
  if (webp && !toWebp(join(out, file), preview)) failed++;
}

let nextSlot = 0;
await Promise.all(
  Array.from({ length: Math.min(jobs, Math.max(1, slots.length)) }, async () => {
    while (nextSlot < slots.length) {
      const slot = slots[nextSlot++]!;
      await renderSlot(slot);
    }
  }),
);
if (record && !failed) {
  const sha256 = (f: string) => createHash("sha256").update(readFileSync(f)).digest("hex");
  const git = (...a: string[]) => execFileSync("git", a, { cwd: repo, encoding: "utf8" }).trim();
  const addon = process.env.OG_NATIVE_ADDON;
  const paths = webp ? slots.map((s) => s.path) : [];
  const run = {
    engine: (JSON.parse(readFileSync(join(engine, "package.json"), "utf8")) as { version: string }).version,
    revision: git("rev-parse", "HEAD"),
    dirty: git("status", "--porcelain", "--", "templates/looks") !== "",
    tier: [...tiers].sort().join(",") || null,
    og: sha256(og),
    addon: addon ? sha256(addon) : null,
    previews: Object.fromEntries(paths.map((p) => [p, { sha256: sha256(join(previews, p.replace(/^previews\//, ""))), size: statSync(join(previews, p.replace(/^previews\//, ""))).size }])),
  };
  writeFileSync(record, `${JSON.stringify(run, null, 2)}\n`);
  console.log(`record: ${record}`);
}
process.exit(failed ? 1 : 0);
