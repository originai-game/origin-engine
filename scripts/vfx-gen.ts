// Generated effect packs: every style (scripts/vfx-gen/styles.ts) gets every
// effect (scripts/vfx-gen/effects.ts: each element in each form) as a drawn
// flipbook cut from a generated video, inside a composed effect that adds the
// engine's light, shake and impact round it.
//
//   bun scripts/vfx-gen.ts list
//   bun scripts/vfx-gen.ts plan <style|all> [--only <effect,...>] [--takes N] [--work <dir>]
//   bun scripts/vfx-gen.ts measure <style> [--only <effect,...>] [--work <dir>]
//   bun scripts/vfx-gen.ts build <style> [--only <effect,...>] [--take <effect>=<n>,...] [--work <dir>] [--out <dir>]
//
// The work dir (default target/vfx-gen) holds one folder a style:
//
//   <work>/<pack>/jobs.json                 what to generate, written by `plan`
//   <work>/<pack>/<effect>/take-<n>.mp4     the generated video, saved there by whoever runs the job
//   <work>/<pack>/<effect>/take-<n>.json    what `measure` found in it
//   <work>/<pack>/<effect>/take-<n>.png     twenty of its frames, to look at
//   <work>/<pack>.spec.json                 `vfx-pack.ts manifest`'s spec, written by `build`
//
// 1. `plan` writes jobs.json: per take its prompt, model, length, size, the
//    path its video is saved at and a stable operation id (generating a job
//    again under the same id resumes it; it is not charged twice). It never
//    generates: a job is run by handing its prompt, model, seconds, size and
//    operation_id to the video generator and saving the result at `video`.
//    Jobs whose video exists are marked done; any number of runners may
//    take the others in any order.
// 2. `measure` reads each video and writes facts, never a verdict: when the
//    effect is on screen, the box it stays in, the edges it touches, how far
//    off centre it sits, how even the background is, how much of the clip
//    stands still, and for a loop how well its best stretch closes. Whoever
//    picks a take looks at take-<n>.png and these.
// 3. `build` cuts the picked take of each effect (take 1 unless `--take`
//    says) into a sheet and writes the pack: sheets/<effect>.png,
//    content/sheets/<effect>.ts (its file.flipbook), content/<effect>.ts
//    (its file.vfx) and extension.json; then, as for every pack,
//    `bun scripts/vfx-pack.ts manifest <pack> --spec <work>/<pack>.spec.json`
//    and `preview` fill assets.json and preview/, and
//    `bun scripts/assets.ts pin` pins the sheets.
//
// A one-shot effect keeps the frames where the drawing changes, spread
// evenly over that change, so a long hold costs no frames. A loop keeps the
// stretch of the clip whose last frame is nearest its first, plays it at the
// speed it was drawn, and fades its last quarter into what led up to its
// first frame. Each frame is
// cropped to one square round everything the effect ever covers, scaled into
// nine tenths of its cell and faded at the rim, so no frame bleeds into its
// neighbour. A black background is keyed by brightness; a coloured one (the element's
// chroma, for the styles that keep dark lines) by each
// pixel's distance from the colour the frame's rim has in that frame, with
// what the background mixed into an edge taken back out.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { encodePngBest } from "../packages/engine/src/node/png.ts";
import { CHROMA, ELEMENTS, FORMS, type Element, type Form } from "./vfx-gen/effects.ts";
import { background, STYLES, type Style } from "./vfx-gen/styles.ts";

const ROOT = resolve(import.meta.dir, "..");
const SECONDS = 5;
const SIZE: [number, number] = [1344, 768];
/** The analysis frame: the video scaled down by 8. */
const LOW: [number, number] = [SIZE[0] / 8, SIZE[1] / 8];

function fail(message: string): never {
  console.error(message);
  process.exit(1);
}

interface Effect { name: string; element: Element; form: Form }
const EFFECTS: Effect[] = ELEMENTS.flatMap((element) => FORMS.map((form) => ({ name: `${element.id}-${form.id}`, element, form })));

interface Job {
  pack: string; effect: string; take: number;
  generator_tag?: string; seconds: number; size: string;
  operation_id: string; prompt: string; video: string; done: boolean;
}

function prompt(style: Style, e: Effect): string {
  return [
    style.look,
    `One single effect in the exact centre of the frame on ${background(style.key === "black" ? "black" : CHROMA[e.element.chroma].says)}.`,
    e.form.action.replace("{matter}", e.element.matter),
    style.render,
    "Locked static camera: no camera motion, no zoom, no cuts. No ground, no horizon, no characters, no hands, no weapons, no text, no border, no vignette.",
    "The effect fills only the middle half of the frame's height and never reaches the frame's edges; the background stays the same flat colour everywhere, from the first frame to the last.",
  ].filter(Boolean).join(" ");
}

// ── arguments ────────────────────────────────────────────────────────────────
const argv = process.argv.slice(2);
const flag = (name: string): string | undefined => {
  const i = argv.indexOf(name);
  return i < 0 ? undefined : argv[i + 1];
};
const work = resolve(flag("--work") ?? join(ROOT, "target", "vfx-gen"));
const only = flag("--only")?.split(",");
const styleOf = (name: string | undefined): Style => STYLES.find((s) => s.pack === name) ?? fail(`no style '${name}': ${STYLES.map((s) => s.pack).join(", ")}`);
const effectsOf = (): Effect[] => {
  for (const o of only ?? []) if (!EFFECTS.some((e) => e.name === o)) fail(`no effect '${o}' (bun scripts/vfx-gen.ts list)`);
  return only ? EFFECTS.filter((e) => only.includes(e.name)) : EFFECTS;
};
const takePath = (pack: string, effect: string, take: number, ext: string) => join(work, pack, effect, `take-${take}.${ext}`);

// ── video ────────────────────────────────────────────────────────────────────
/** Every frame of `video` through `filter`, as packed RGB of `w` by `h`. */
function frames(video: string, filter: string, w: number, h: number): Uint8Array[] {
  const r = spawnSync("ffmpeg", ["-v", "error", "-i", video, "-vf", filter, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], { maxBuffer: 1 << 30 });
  if (r.status !== 0) fail(`${video}: ffmpeg: ${r.stderr}`);
  const size = w * h * 3, out: Uint8Array[] = [];
  for (let at = 0; at + size <= r.stdout.length; at += size) out.push(r.stdout.subarray(at, at + size));
  return out;
}

/** The colour a frame's background really is: the median of its outermost ring, each channel 0 to 1. */
function backdrop(f: Uint8Array, w: number, h: number): [number, number, number] {
  const ring: number[][] = [[], [], []];
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x += y === 0 || y === h - 1 ? 1 : w - 1) for (let c = 0; c < 3; c++) ring[c]!.push(f[(y * w + x) * 3 + c]!);
  return ring.map((v) => v.sort((p, q) => p - q)[v.length >> 1]! / 255) as [number, number, number];
}

/** How far a colour stands from the frame's background, 0 the background and 1 the effect, and the
 *  background as it is under that pixel: `bg` lit a little more or less (a generated backdrop is flat
 *  in hue, not in brightness: lighter in the middle, darker at the corners). */
function keyed(r: number, g: number, b: number, bg: [number, number, number]): [number, [number, number, number]] {
  const lit = Math.min(1.5, Math.max(0.6, (r * bg[0] + g * bg[1] + b * bg[2]) / (bg[0] ** 2 + bg[1] ** 2 + bg[2] ** 2 + 1e-6)));
  const under: [number, number, number] = [Math.min(1, bg[0] * lit), Math.min(1, bg[1] * lit), Math.min(1, bg[2] * lit)];
  const d = Math.sqrt((r - under[0]) ** 2 + (g - under[1]) ** 2 + (b - under[2]) ** 2);
  const apart = Math.min(1, Math.max(0, (d - 0.07) / 0.3));
  // Nothing darker than the background in any channel: the background with light over it, as thin as that light.
  const c = [r, g, b];
  if (c.some((v, i) => v < bg[i]! - 0.03)) return [apart, under];
  const light = Math.max(...c.map((v, i) => (v - bg[i]!) / (1.001 - bg[i]!)));
  return [Math.min(apart, Math.max(0, light - 0.05) / 0.95), under];
}

/** How much of the effect each pixel of each frame shows, 0 to 1. */
function presence(key: [number, number, number] | "black", rgb: Uint8Array[]): { cover: Float32Array[]; background: number } {
  const n = rgb[0]!.length / 3;
  if (key !== "black") {
    let off = 0;
    const cover = rgb.map((f) => {
      const bg = backdrop(f, LOW[0], LOW[1]);
      off += Math.sqrt((key[0] - bg[0]) ** 2 + (key[1] - bg[1]) ** 2 + (key[2] - bg[2]) ** 2);
      const c = new Float32Array(n);
      for (let i = 0; i < n; i++) c[i] = keyed(f[i * 3]! / 255, f[i * 3 + 1]! / 255, f[i * 3 + 2]! / 255, bg)[0];
      return c;
    });
    return { cover, background: off / rgb.length };
  }
  // On black: what never goes dark is haze of the background, not the effect.
  const floor = new Float32Array(n).fill(1);
  const lum = rgb.map((f) => {
    const l = new Float32Array(n);
    for (let i = 0; i < n; i++) {
      l[i] = Math.max(f[i * 3]!, f[i * 3 + 1]!, f[i * 3 + 2]!) / 255;
      if (l[i]! < floor[i]!) floor[i] = l[i]!;
    }
    return l;
  });
  for (const l of lum) for (let i = 0; i < n; i++) l[i] = Math.max(0, l[i]! - floor[i]! - 0.03);
  return { cover: lum, background: [...floor].sort()[n >> 1]! };
}

interface Facts {
  frames: number; fps: number;
  /** First and last frame the effect is on screen, and the seconds between. */
  window: [number, number]; seconds: number;
  /** The frames kept, in play order. */
  kept: number[];
  /** The square cropped out of the video, in its pixels: x, y, side. */
  crop: [number, number, number];
  /** The edges of the video the effect reaches. */
  touches: string[];
  /** Its box's height as a share of the frame's, and how far its centre is from the frame's (shares of the frame's height). */
  extent: number; offCentre: [number, number];
  /** On black, how bright the background is; on a chroma, how far its colour is from the one asked for. 0 exact. */
  background: number;
  /** The share of the window's frames that barely differ from the one before. */
  still: number;
  /** A loop: how far its last kept frame is from its first, 0 the same. */
  seam?: number;
}

function measure(style: Style, e: Effect, video: string): Facts {
  const probe = spawnSync("ffprobe", ["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=r_frame_rate", "-of", "csv=p=0", video]);
  const [num, den] = probe.stdout.toString().trim().split("/").map(Number);
  const fps = num! / (den || 1);
  const low = frames(video, `scale=${LOW[0]}:${LOW[1]}:flags=area`, LOW[0], LOW[1]);
  if (low.length < 8) fail(`${video}: ${low.length} frames`);
  const { cover, background } = presence(style.key === "black" ? "black" : [...CHROMA[e.element.chroma].rgb], low);
  const n = LOW[0] * LOW[1];
  const energy = cover.map((c) => c.reduce((a, b) => a + b, 0));
  const peak = Math.max(...energy);
  const on = energy.map((v, i) => (v > peak * 0.01 ? i : -1)).filter((i) => i >= 0);
  let [a, b] = [on[0] ?? 0, on[on.length - 1] ?? low.length - 1];
  const differ = (i: number, j: number) => {
    let d = 0;
    for (let k = 0; k < n * 3; k++) d += Math.abs(low[i]![k]! - low[j]![k]!);
    return d / (n * 3 * 255);
  };
  let seam: number | undefined;
  if (e.form.loop) {
    // The stretch, at least two fifths of the clip, whose ends are nearest each other.
    const least = Math.floor(low.length * 0.4);
    seam = Infinity;
    for (let i = a; i + least <= b; i++) for (let j = i + least; j <= b; j++) {
      const d = differ(i, j);
      if (d < seam) [seam, a, b] = [d, i, j - 1];
    }
  }
  // The box everything in the window stays in.
  let [x0, y0, x1, y1] = [LOW[0], LOW[1], -1, -1];
  for (let f = a; f <= b; f++) for (let i = 0; i < n; i++) if (cover[f]![i]! > 0.06) {
    const x = i % LOW[0], y = (i / LOW[0]) | 0;
    if (x < x0) x0 = x;
    if (x > x1) x1 = x;
    if (y < y0) y0 = y;
    if (y > y1) y1 = y;
  }
  if (x1 < 0) fail(`${video}: nothing but background`);
  const touches = [y0 === 0 && "top", y1 === LOW[1] - 1 && "bottom", x0 === 0 && "left", x1 === LOW[0] - 1 && "right"].filter(Boolean) as string[];
  const scale = SIZE[1] / LOW[1];
  const side = Math.min(SIZE[1], Math.ceil(Math.max(x1 - x0 + 1, y1 - y0 + 1) * scale * 1.06 / 2) * 2);
  const centre = [((x0 + x1 + 1) / 2) * scale, ((y0 + y1 + 1) / 2) * scale];
  const cx = Math.min(Math.max(centre[0]!, side / 2), SIZE[0] - side / 2), cy = Math.min(Math.max(centre[1]!, side / 2), SIZE[1] - side / 2);
  // What changes between frames: a one-shot keeps frames evenly over it.
  const change = [0];
  for (let f = a + 1; f <= b; f++) change.push(differ(f - 1, f));
  const still = change.filter((c) => c < 0.0015).length / change.length;
  const want = e.form.loop ? Math.min(style.frames, Math.floor(Math.sqrt(b - a + 1)) ** 2) : style.frames;
  const kept: number[] = [];
  if (e.form.loop) for (let k = 0; k < want; k++) kept.push(a + Math.floor((k * (b - a + 1)) / want));
  else {
    const total = change.reduce((s, c) => s + c + 1e-4, 0);
    let f = 0, run = 0;
    for (let k = 0; k < want; k++) {
      const goal = (k / (want - 1)) * total;
      while (f < change.length - 1 && run + change[f + 1]! + 1e-4 <= goal) run += change[++f]! + 1e-4;
      kept.push(a + f);
    }
  }
  return {
    frames: low.length, fps, window: [a, b], seconds: (b - a + 1) / fps, kept,
    crop: [Math.round(cx - side / 2), Math.round(cy - side / 2), side], touches,
    extent: ((y1 - y0 + 1) * scale) / SIZE[1],
    offCentre: [(centre[0]! - SIZE[0] / 2) / SIZE[1], (centre[1]! - SIZE[1] / 2) / SIZE[1]].map((v) => Math.round(v * 1000) / 1000) as [number, number],
    background: Math.round(background * 1000) / 1000, still: Math.round(still * 100) / 100,
    ...(seam === undefined ? {} : { seam: Math.round(seam * 10000) / 10000 }),
  };
}

/** The sheet of `facts.kept`: each frame keyed, scaled into its cell and faded at the rim. */
function sheet(style: Style, video: string, facts: Facts): { width: number; height: number; rgba: Uint8Array; side: number } {
  const side = Math.ceil(Math.sqrt(facts.kept.length));
  const cell = style.cell, inner = Math.floor((cell * 0.9) / 2) * 2, pad = (cell - inner) / 2;
  const [x, y, s] = facts.crop;
  const all = frames(video, `crop=${s}:${s}:${x}:${y},scale=${inner}:${inner}:flags=${style.filter === "nearest" ? "area" : "lanczos"}`, inner, inner);
  const width = side * cell, rgba = new Uint8Array(width * width * 4);
  let floor: Float32Array | undefined;
  if (style.key === "black") {
    floor = new Float32Array(inner * inner).fill(1);
    for (const f of all) for (let i = 0; i < floor.length; i++) floor[i] = Math.min(floor[i]!, Math.max(f[i * 3]!, f[i * 3 + 1]!, f[i * 3 + 2]!) / 255);
  }
  const step = (v: number) => (style.levels ? Math.round(v * (style.levels - 1)) / (style.levels - 1) : v);
  facts.kept.forEach((frame, k) => {
    let f = all[Math.min(frame, all.length - 1)]!;
    // A loop's last quarter fades into the frames that led up to its first, so its end meets its start.
    const span = facts.window[1] - facts.window[0] + 1, back = frame - span;
    const fade = facts.seam === undefined ? 0 : (k + 1 - facts.kept.length * 0.75) / (facts.kept.length * 0.25);
    if (fade > 0 && back >= 0) {
      const from = f, to = all[back]!;
      f = new Uint8Array(from.length);
      for (let i = 0; i < f.length; i++) f[i] = from[i]! + (to[i]! - from[i]!) * fade;
    }
    const bg = floor ? undefined : backdrop(f, inner, inner);
    const ox = (k % side) * cell + pad, oy = Math.floor(k / side) * cell + pad;
    for (let py = 0; py < inner; py++) for (let px = 0; px < inner; px++) {
      const i = py * inner + px;
      let r = f[i * 3]! / 255, g = f[i * 3 + 1]! / 255, b = f[i * 3 + 2]! / 255, alpha: number;
      if (floor) {
        // Brightness is the alpha; the colour is what is left once it is divided out.
        const m = Math.max(r, g, b), lit = Math.max(0, m - floor[i]! - 0.04);
        alpha = Math.min(1, lit / 0.8) ** 0.8;
        const gain = m > 1e-3 ? Math.min(1, Math.max(0.35, m / 0.85) ** 0.5) / m : 0;
        [r, g, b] = [r * gain, g * gain, b * gain];
      } else {
        const [apart, under] = keyed(r, g, b, bg!);
        alpha = apart;
        // An edge is the effect mixed with the background: what the background added goes.
        if (alpha > 0 && alpha < 1) [r, g, b] = [r, g, b].map((v, c) => Math.min(1, Math.max(0, (v - (1 - alpha) * under[c]!) / alpha))) as [number, number, number];
      }
      // The rim of the cell fades, so nothing is cut off hard.
      const rim = Math.min(px, py, inner - 1 - px, inner - 1 - py) / (inner * 0.05);
      alpha *= Math.min(1, rim);
      if (style.hardAlpha) alpha = alpha >= 0.5 ? 1 : 0;
      const o = ((oy + py) * width + ox + px) * 4;
      rgba[o] = Math.round(step(Math.min(1, r)) * 255);
      rgba[o + 1] = Math.round(step(Math.min(1, g)) * 255);
      rgba[o + 2] = Math.round(step(Math.min(1, b)) * 255);
      rgba[o + 3] = Math.round(alpha * 255);
    }
  });
  return { width, height: width, rgba, side };
}

// ── the pack ─────────────────────────────────────────────────────────────────
const write = (path: string, text: string | Uint8Array) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};
const json = (v: unknown) => JSON.stringify(v, null, 2);
const title = (e: Effect) => `${e.element.id[0]!.toUpperCase()}${e.element.id.slice(1)} ${e.form.title}`;

function declarations(style: Style, e: Effect, pack: string, facts: Facts, side: number): void {
  const id = `base/vfx/${style.pack}`;
  // A loop lasts as long as the stretch it was cut from; a one-shot lasts what its form says.
  const count = facts.kept.length, f = e.form.loop ? { ...e.form, seconds: Math.round(facts.seconds * 100) / 100 } : e.form;
  write(join(pack, "content", "sheets", `${e.name}-sheet.ts`),
    `import { file } from '@origingame/engine/author';\n\nexport default file.import(${json({ kind: "texture", source: `assets/vfx/${style.pack}/sheets/${e.name}.png` })});\n`);
  write(join(pack, "content", "sheets", `${e.name}.ts`),
    `import { file, ref } from '@origingame/engine/author';\n\n// ${title(e)}: ${count} drawn frames, ${side} by ${side}.\nexport default file.flipbook({\n  "texture": ref("${id}/sheets/${e.name}-sheet"),\n  "grid": ${JSON.stringify({ size: [style.cell, style.cell], columns: side, rows: side })},\n  "filter": "${style.filter}",\n  "clips": [\n    { "name": "play", "frames": ${JSON.stringify(Array.from({ length: count }, (_, i) => String(i)))}, "fps": ${Math.round((count / f.seconds) * 1000) / 1000}, "mode": "${f.loop ? "loop" : "once"}" }\n  ]\n});\n`);
  const still = { offset: [0, 0, 0], rotate: [0, 0, 0], velocity: [0, 0, 0], acceleration: [0, 0, 0] };
  const at = f.impact < 0 ? 0 : Math.round(f.impact * f.seconds * 1000) / 1000;
  const elements: string[] = [
    `{ "at": 0, "life": ${f.seconds}, ${json(still).slice(1, -1).replace(/\s+/g, " ").trim()}, "node": { "kind": "flipbook", "asset": ref("${id}/sheets/${e.name}"), "size": ${f.size}, "blend": "${style.blend}" } }`,
  ];
  // The light it throws on what stands round it, falling to nothing: the drawing itself keeps its own colours.
  const peak = Math.max(...e.element.light);
  if (f.light > 0) elements.push(`{ "at": ${at}, "life": 0.25, ${json(still).slice(1, -1).replace(/\s+/g, " ").trim()}, "node": { "kind": "light", "color": ${JSON.stringify(e.element.light.map((c) => Math.round((c / peak) * 100) / 100))}, "intensity": { "kind": "curve", "keys": [[0, ${f.light}], [1, 0]] }, "distance": ${Math.round(f.size * 250) / 100} } }`);
  if (f.shake > 0) elements.push(`{ "at": ${at}, "life": 0.05, ${json(still).slice(1, -1).replace(/\s+/g, " ").trim()}, "node": { "kind": "shake", "trauma": ${f.shake} } }`);
  write(join(pack, "content", `${e.name}.ts`),
    `import { file, ref } from '@origingame/engine/author';\n\n// ${title(e)}: the drawn ${f.id} of ${e.element.id}${f.light > 0 || f.shake > 0 ? `, with the engine's ${[f.light > 0 && "light", f.shake > 0 && "shake"].filter(Boolean).join(" and ")} where it lands` : ""}.\nexport default file.vfx({\n  "duration": ${f.seconds},\n  "looping": ${f.loop},\n  "events": ${f.impact < 0 ? "[]" : JSON.stringify([{ name: "impact", time: at }])},\n  "params": [],\n  "elements": [\n    ${elements.join(",\n    ")}\n  ]\n});\n`);
}

// ── commands ─────────────────────────────────────────────────────────────────
const command = argv[0];
if (command === "list") {
  console.log(`styles (${STYLES.length}):`);
  for (const s of STYLES) console.log(`  ${s.pack} — ${s.description} (${s.key} key, ${s.frames} frames of ${s.cell} px)`);
  console.log(`effects (${EFFECTS.length}): ${ELEMENTS.map((e) => e.id).join(", ")} × ${FORMS.map((f) => f.id).join(", ")}`);
  for (const f of FORMS) console.log(`  <element>-${f.id} — ${f.category}, ${f.loop ? "loops" : "plays once"} over ${f.seconds} s, ${f.size} m`);
} else if (command === "plan") {
  const takes = Number(flag("--takes") ?? 1);
  const generatorTag = flag("--generator");
  for (const style of argv[1] === "all" ? STYLES : [styleOf(argv[1])]) {
    const jobs: Job[] = effectsOf().flatMap((e) => Array.from({ length: takes }, (_, t) => {
      const video = takePath(style.pack, e.name, t + 1, "mp4");
      return {
        pack: style.pack, effect: e.name, take: t + 1,
        ...(generatorTag ? { generator_tag: generatorTag } : {}),
        seconds: SECONDS, size: `${SIZE[0]}x${SIZE[1]}`,
        operation_id: `vfxgen-${style.pack}-${e.name}-t${t + 1}`, prompt: prompt(style, e), video, done: existsSync(video),
      };
    }));
    write(join(work, style.pack, "jobs.json"), json(jobs) + "\n");
    console.log(`${join(work, style.pack, "jobs.json")}: ${jobs.length} jobs, ${jobs.filter((j) => j.done).length} done`);
  }
} else if (command === "measure" || command === "build") {
  const style = styleOf(argv[1]);
  const picked = new Map((flag("--take") ?? "").split(",").filter(Boolean).map((p) => p.split("=") as [string, string]));
  const pack = join(resolve(flag("--out") ?? join(ROOT, "packages", "vfx-packs")), style.pack);
  const spec: Record<string, unknown> = {};
  let built = 0;
  for (const e of effectsOf()) {
    if (command === "measure") {
      for (let take = 1; existsSync(takePath(style.pack, e.name, take, "mp4")); take++) {
        const video = takePath(style.pack, e.name, take, "mp4");
        const facts = measure(style, e, video);
        write(takePath(style.pack, e.name, take, "json"), json(facts) + "\n");
        spawnSync("ffmpeg", ["-v", "error", "-y", "-i", video, "-vf", "fps=4,scale=336:-1,tile=5x4", "-frames:v", "1", takePath(style.pack, e.name, take, "png")]);
        console.log(`${e.name} take ${take}: on screen ${facts.seconds.toFixed(2)} s, height ${(facts.extent * 100).toFixed(0)}% of the frame, off centre ${facts.offCentre.join(", ")}, touches ${facts.touches.join(" ") || "no edge"}, background ${facts.background}, still ${Math.round(facts.still * 100)}%${facts.seam === undefined ? "" : `, seam ${facts.seam}`}`);
      }
      continue;
    }
    const take = Number(picked.get(e.name) ?? 1), video = takePath(style.pack, e.name, take, "mp4");
    if (!existsSync(video)) continue;
    const facts = measure(style, e, video), cut = sheet(style, video, facts);
    write(join(pack, "sheets", `${e.name}.png`), encodePngBest(cut));
    declarations(style, e, pack, facts, cut.side);
    built++;
    console.log(`${e.name}: take ${take}, ${facts.kept.length} frames`);
  }
  if (command === "build") {
    if (!built) fail(`${style.pack}: no video under ${join(work, style.pack)} (bun scripts/vfx-gen.ts plan ${style.pack})`);
    // The spec lists every effect the pack holds, whichever this run built.
    for (const e of EFFECTS) if (existsSync(join(pack, "content", `${e.name}.ts`))) spec[`content/${e.name}.ts`] = { title: title(e), category: e.form.category, element: e.element.tag, keywords: [e.element.id, e.form.id, ...style.keywords] };
    const extension = join(pack, "extension.json");
    const was = existsSync(extension) ? JSON.parse(readFileSync(extension, "utf8")) : {};
    write(extension, json({ ...was, kind: "vfx", name: style.pack, version: was.version ?? "1.0.0", description: style.description }) + "\n");
    const provenance = { licence: "MIT", source: { url: "https://github.com/originai-game/origin-engine", file: "scripts/vfx-gen.ts" }, credit: "Origin Engine" };
    write(join(work, `${style.pack}.spec.json`), json({
      minEngine: "0.1.0", style: style.tag, dim: "3d", keywords: style.keywords,
      files: [
        { glob: "sheets/*.png", ...provenance, derived: "Frames of a video generated from the platform-agnostic AssetBrief prompt scripts/vfx-gen.ts writes for the effect, keyed and packed by that script; no other source." },
        { glob: "*", ...provenance, derived: "Written by scripts/vfx-gen.ts from its tables of styles and effects." },
      ],
      effects: spec,
    }) + "\n");
    console.log(`${pack}: ${built} effects; next: bun scripts/vfx-pack.ts manifest ${pack} --spec ${join(work, `${style.pack}.spec.json`)}`);
  }
} else {
  fail("usage: bun scripts/vfx-gen.ts list | plan <style|all> [--only <effect,...>] [--takes N] | measure <style> [--only ...] | build <style> [--only ...] [--take <effect>=<n>,...] [--out <dir>]   (all: [--work <dir>])");
}
