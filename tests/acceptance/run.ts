// The release acceptance games (docs/release.md §3): what games do with a
// release, beyond the install test's skeletons. `scripts/release.sh verify`
// runs it from the archives after the install test; every step runs, then
// any failure fails verify. No GPU: frames are tests/acceptance/frames.ts's.
//
//   bun tests/acceptance/run.ts --from dist/release/<v> --version <v> [--pubkey <key>] [--only <step,...>] [--keep]
//   OG_ENGINE_PACKAGE=packages/engine bun tests/acceptance/run.ts --og packages/engine/native/og.linux-x64
//
// Steps (--only takes their names):
//   platformer  tests/acceptance/platformer: og check and og cook; its tile set
//               (a chroma-keyed flipbook's #sheet, map unit 8, pixel look)
//               conforms to the look's ArtPixels.unit texels a metre at the
//               map's unit, 16 x 8 = 128 texels a tile; a headless og run
//               casts og.physics.castRay at the edges of floor, step and
//               pillar cells, each hitting the cell's full face; its og.Vfx
//               is layered at sprite layer 20, in front of the backdrop and tiles
//   budgets     og build --publish of new en games (a pixel and a candy recipe; candy's
//               theme declares CJK fallbacks) and a zh game: each boot
//               download under BOOT_BUDGET; the en games ship no CJK face
//               beyond the look's own text face, the zh game ships its
//               NotoSansSC face
//   vfx         og add vfx of every pack, each into a new game: the release
//               manifest's downloadable packs (from the channel) or, with
//               --og, packages/vfx-packs/, and every bundled pack of kind vfx;
//               then og check and og cook of that game
//   showcase    og check and og cook of every showcase/ project (its pinned
//               assets ensured first), pinned to the engine
import { existsSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { copyGame, engineFromArgs, log, platformer, REPO, run, type Engine } from "./og.ts";

const args = process.argv.slice(2);
const only = args.includes("--only") ? args[args.indexOf("--only") + 1]!.split(",") : null;

/** The single-threaded page's boot download, brotli -q 11 (og build --json's downloads.boot.single.compressed). */
const BOOT_BUDGET = 10_000_000;
/** A CJK face in a build: a theme's @styles/cjk/ fallback or a game's CJK font pack. */
const CJK_FACE = /^cooked\/(@styles\/cjk\/|.*(SC|TC|JP|KR|zhHans|zhHant|CJK)[-.[]).*\.face\.ogb$/;

function platformerStep(e: Engine): void {
  const game = platformer(e);
  run(e, [...e.og, "check", "."], game);
  run(e, [...e.og, "cook", "."], game);
  const problems: string[] = [];

  // The conformed tile size: the cooked tile set's OGTS chunk (og-tilemap's
  // tileset record: version, the texture id's length and bytes, then the tile
  // width and height as u32).
  const set = readFileSync(join(game, "cooked", "base", "tiles", "terrain-set.ogb"));
  const at = set.indexOf("OGTS");
  if (at < 0) problems.push("cooked/base/tiles/terrain-set.ogb has no OGTS record");
  else {
    const idLen = set.readUInt32LE(at + 8);
    const [tw, th] = [set.readUInt32LE(at + 12 + idLen), set.readUInt32LE(at + 16 + idLen)];
    if (tw !== 128 || th !== 128) problems.push(`the conformed tiles are ${tw} x ${th} texels; 16 texels a metre over an 8 m tile is 128 x 128`);
    else log("   tiles conformed to 128 x 128 texels (16 a metre at map unit 8)");
  }

  // Each cell is 8 world units; the map's top-left corner is the origin, rows
  // going down: the floor's top at y -32, the step (column 8) and the pillar's
  // two cells (column 14) on it (content/tiles/level.ts).
  const rays: Array<[string, string, "x" | "y", number]> = [
    ["floor, a cell's right edge", "31.9,10,0,-1", "y", -32],
    ["floor, a cell's left edge", "40.1,10,0,-1", "y", -32],
    ["step, its right edge", "71.9,10,0,-1", "y", -24],
    ["step's face, near its top", "40,-24.1,1,0", "x", 64],
    ["step's face, near the floor", "40,-31.9,1,0", "x", 64],
    ["pillar's face, near its top", "80,-16.1,1,0", "x", 112],
    ["pillar's face, near the floor", "80,-31.9,1,0", "x", 112],
    ["pillar's top, right edge", "119.9,10,0,-1", "y", -16],
  ];
  const t = (s: number) => s.toFixed(2);
  const commands = rays.flatMap(([, ray], i) => [`${t(0.5 + i * 0.05)}:ray:${ray}`, `${t(0.52 + i * 0.05)}:get:Ray:ray-${i}.json`]);
  commands.push(`${t(0.5 + rays.length * 0.05)}:get:glow.og.Vfx:glow.json`, `${t(0.55 + rays.length * 0.05)}:quit`);
  const out = join(game, "og-out", "probe");
  run(e, [...e.og, "run", ".", "--headless", "--no-check", "--commands", commands.join(";"), "--out", out], game, { env: { OG_RENDERER: "none" } });
  rays.forEach(([name, ray, axis, want], i) => {
    const got = (JSON.parse(readFileSync(join(out, `ray-${i}.json`), "utf8")) as { value: { hit: number; x: number; y: number } }).value;
    if (got.hit !== 1 || Math.abs(got[axis] - want) > 0.05) problems.push(`castRay ${ray} (${name}): ${got.hit ? `hit at ${axis} ${got[axis]}` : "no hit"}, expected ${axis} ${want}`);
  });
  if (!problems.some((p) => p.startsWith("castRay"))) log(`   ${rays.length} rays hit full cells`);
  const glow = (JSON.parse(readFileSync(join(out, "glow.json"), "utf8")) as { value: { layered?: boolean; layer?: number } }).value;
  if (glow.layered !== true || glow.layer !== 20) problems.push(`og.Vfx of glow is not layered at layer 20: ${JSON.stringify({ layered: glow.layered, layer: glow.layer })}`);
  if (problems.length) throw new Error(problems.join("\n  "));
}

function budgetsStep(e: Engine): void {
  const problems: string[] = [];
  // Two recipes a game might write. The pixel type sets its text in Fusion Pixel, a face of @styles/cjk/ that also carries Latin: its own face, not a CJK fallback.
  const pixel = '{"about":"Retro pixel.","color":{"source":"#257a2e","accent":"#ffd23d","neutral":"#6b3415","variant":"fidelity","tone":"light"},"material":"pixel","shape":"pixel","type":"pixel","motion":"stepped","effects":"pixel-burst","sound":"chiptune","icons":"pixel","frame":"flat","selection":"cursor","pattern":"scanlines","heading":"outline","layout":"compact"}';
  const candy = '{"about":"Glossy toy plastic.","color":{"source":"#e0185f","accent":"#ffd23a","neutral":"#5b3fb0","variant":"vibrant","tone":"light"},"material":"plastic","shape":"round","type":"bubble","motion":"bouncy","ornament":"none","effects":"sheen","sound":"cute","icons":"sticker","density":"touch","frame":"lipped","selection":"sticker","pattern":"stripes","heading":"drop","layout":"centered"}';
  const cases = [["en-pixel", "en", pixel, /FusionPixel12-/], ["en-candy", "en", candy, null], ["zh", "zh", candy, null]] as const;
  for (const [name, lang, recipe, textFace] of cases) {
    run(e, [...e.og, "create", name, "--name", name, ...(e.release ? ["--engine", e.version] : []), "--lang", lang, "--no-prompt"], e.work);
    const game = join(e.work, name);
    run(e, [...e.og, "add", "style", "ui", "--value", recipe, "--activate"], game);
    const built = run(e, [...e.og, "build", ".", "--publish", "--json"], game).stdout.trim().split("\n").at(-1)!;
    const b = JSON.parse(built) as { files: Array<{ path: string; bytes: number }>; fontPreloads?: Array<{ path: string }>; downloads: { boot: { single: { compressed: number } } } };
    const boot = b.downloads.boot.single.compressed;
    const isCjk = (path: string) => CJK_FACE.test(path) && !textFace?.test(path);
    const cjk = b.files.filter((f) => isCjk(f.path));
    log(`   ${name}: boot ${boot} B (brotli-11), CJK faces ${cjk.map((f) => `${f.path} ${f.bytes} B`).join(", ") || "none"}`);
    if (boot > BOOT_BUDGET) problems.push(`${name}: the boot download is ${boot} B, over ${BOOT_BUDGET}`);
    if (lang === "en" && cjk.length) problems.push(`${name}: an en-only game ships CJK faces: ${cjk.map((f) => f.path).join(", ")}`);
    if (lang === "zh" && !cjk.some((f) => /NotoSansSC/.test(f.path))) problems.push(`${name}: a zh game ships no NotoSansSC face`);
    const preloaded = (b.fontPreloads ?? []).filter((f) => isCjk(f.path));
    if (lang === "en" && preloaded.length) problems.push(`${name}: an en-only game preloads CJK faces: ${preloaded.map((f) => f.path).join(", ")}`);
  }
  if (problems.length) throw new Error(problems.join("\n  "));
}

function vfxStep(e: Engine): void {
  const packs: string[] = [];
  const bundled = join(e.enginePkg, "extensions");
  for (const name of readdirSync(bundled).sort()) {
    const m = join(bundled, name, "extension.json");
    if (existsSync(m) && (JSON.parse(readFileSync(m, "utf8")) as { kind?: string }).kind === "vfx") packs.push(name);
  }
  if (e.release) {
    // The downloadable packs the release lists; og add vfx fetches each from the channel and verifies it.
    const manifest = JSON.parse(readFileSync(join(e.from!, "manifest.json"), "utf8")) as { vfx?: Record<string, unknown> };
    packs.push(...Object.keys(manifest.vfx ?? {}).sort());
  } else {
    const dir = join(REPO, "packages", "vfx-packs");
    for (const name of readdirSync(dir).sort()) if (existsSync(join(dir, name, "extension.json"))) packs.push(join(dir, name));
  }
  // A game of its own per pack: og add cooks the whole game, so packs added one after another grow slower each time.
  const failed: string[] = [];
  for (const pack of packs) {
    const name = `vfx-${pack.split(/[\\/]/).at(-1)}`;
    try {
      run(e, [...e.og, "create", name, "--name", name, ...(e.release ? ["--engine", e.version] : []), "--no-prompt"], e.work);
      const game = join(e.work, name);
      run(e, [...e.og, "add", "vfx", pack, "--project", "."], game);
      run(e, [...e.og, "check", "."], game);
      run(e, [...e.og, "cook", "."], game);
      rmSync(game, { recursive: true, force: true });
    } catch (err) {
      failed.push(`${pack}: ${(err as Error).message.split("\n").slice(0, 6).join(" | ")}`);
    }
  }
  log(`   ${packs.length - failed.length} of ${packs.length} packs added, checked and cooked`);
  if (failed.length) throw new Error(failed.join("\n  "));
}

function showcaseStep(e: Engine): void {
  run(e, ["bun", join(REPO, "scripts", "assets.ts"), "ensure", join(REPO, "showcase")], REPO);
  const failed: string[] = [];
  for (const name of readdirSync(join(REPO, "showcase")).sort()) {
    if (!existsSync(join(REPO, "showcase", name, "og-project.json"))) continue;
    const game = copyGame(e, join(REPO, "showcase", name), `showcase-${name}`);
    try {
      run(e, [...e.og, "check", "."], game);
      run(e, [...e.og, "cook", "."], game);
    } catch (err) {
      failed.push(`showcase/${name}: ${(err as Error).message}`);
    }
  }
  if (failed.length) throw new Error(failed.join("\n  "));
}

const steps: Array<[string, (e: Engine) => void]> = [["platformer", platformerStep], ["budgets", budgetsStep], ["vfx", vfxStep], ["showcase", showcaseStep]];
let engine: Engine;
try {
  engine = engineFromArgs(args, "acceptance");
} catch (err) {
  process.stderr.write(`acceptance: ${(err as Error).message}\n`);
  process.exit(2);
}
log(`engine ${engine.version} (${engine.release ? `release archives ${engine.from}` : `og ${engine.og.join(" ")}`}), work ${engine.work}`);
const failures: string[] = [];
for (const [name, step] of steps) {
  if (only && !only.includes(name)) continue;
  log(`-- ${name}`);
  try {
    step(engine);
    log(`   ${name}: pass`);
  } catch (err) {
    failures.push(`${name}: ${(err as Error).message}`);
    log(`   ${name}: FAIL`);
  }
}
if (failures.length) {
  process.stderr.write(`acceptance FAILED (work directory kept: ${engine.work}):\n${failures.map((f) => `  ${f}`).join("\n")}\n`);
  process.exit(1);
}
if (!args.includes("--keep")) rmSync(engine.work, { recursive: true, force: true });
log("acceptance PASSED");
