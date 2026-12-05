// The UI gallery: every built-in component (src/ui/components, screens, controls) in every
// fixture it exports, under every style pack, generated from the components themselves, and the
// packs' asset sheets (src/node/gallery-sheets: the icon set at its sizes), which ship nothing.
//
//   bun packages/engine/src/node/gallery.ts [--out DIR] [--work DIR] [--packs a,b] [--only TEXT] [--size WxH] [--at TICKS[,TICKS…]] [--no-art] [--og <og>] [--project ROOT]
//
// `--project ROOT` (og preview style) reviews a game: its styles (`content/styles/<name>.ts`, column
// `base/styles/<name>`) join the packs, and its own components that export `fixtures` (under its
// src/, `game/<path>` pages) join the pages; the gallery project is a copy of the game under the
// gallery's entry (its project.ts as `og inspect project` reads it, without its screens, start scene,
// pack and publishing), so its content cooks as the game cooks it: with its schemas, sources and assets.
//
// It writes one project (<work>/project; --work DIR, default target/ui-gallery: two runs at once
// each need their own), cooks it once and runs it headless once per
// pack: the project mounts one fixture per page on the stage (the coast key art, or the pack backdrop with --no-art) (a screen stretched to the
// stage, as mount() gives a game's screen the surface; a piece of a panel, whose module says
// `export const ground = "panel"`, at its own size on a window's body; a front end's piece, `ground = "veil"`,
// on the pack's side veil; any other component at its own size, centred over the scene). Beside each
// pack's frames, sheet-<component>.png lays every state of a component at 1×, each cut to its own laid-out box), the run switches the pack
// with og.ui.configure and screenshots every page. The frames land in <out>/<pack>/NNNN.png
// (default target/ui-gallery/out) with index.html, one row per fixture and one column per pack. A run
// draws on the GPU og finds; without one, run it on a GPU host. `--only` keeps the fixtures
// whose `<dir>/<file> · <fixture>` contains TEXT (or any of TEXT,TEXT,…). The stage under every page is
// the coast key art in the pack's Backdrop (a game's frame stands in for a picture); `--no-art` leaves
// it and every fixture's art slot empty, so each page stands on its pack's fallback backdrop.
// `--at TICKS` shoots each page that many ticks after it mounts instead of at rest: a transient (a
// damage number, a flourish) in flight. Several (`--at 4,10,22`) shoot it at each and lay the frames
// left to right in strip-NNNN.png, its motion in one picture; the page is judged at the last.

import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { basename, dirname, join, relative, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { inflateSync } from "node:zlib";
import { encodePng } from "./png.ts";
import { readStringTables } from "./project.ts";

declare const Bun: {
  spawn(cmd: string[], o: { cwd: string; stdout: "pipe"; stderr: "pipe"; env: Record<string, string | undefined> }): { exited: Promise<number>; stdout: ReadableStream<Uint8Array>; stderr: ReadableStream<Uint8Array> };
};

const here = dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1"));
const pkg = resolve(here, "../..");
/** The checkout whose templates/ the gallery draws from: OG_REPO when the package runs outside it (a release's previews). */
const repo = process.env.OG_REPO ? resolve(process.env.OG_REPO) : resolve(pkg, "../..");
const ui = join(pkg, "src", "ui");
const sheets = join(here, "gallery-sheets");

/** One fixture of one component: its page in the gallery. */
export interface Page {
  /** The module, as the package exports it: `ui/components/hud/ability-bar.tsx`; an asset sheet's, as the gallery project holds it: `sheets/icons.tsx`. */
  module: string;
  /** Where it sits: `hud/ability-bar`, or `screens/title`. */
  name: string;
  component: string;
  fixture: string;
  /** Where the stage mounts it: a screen stretched to the stage, a piece of a panel (`export const ground = "panel"` in its module) inside a panel's frame, anything else at its own size over the scene. */
  place: "screen" | "panel" | "veil" | "scene";
}

/** Every fixture of every built-in component, in path order. A component without fixtures has no page. */
export function pages(game?: string): Page[] {
  const out: Page[] = [];
  const walk = (dir: string): string[] =>
    readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? (SKIP.has(e.name) ? [] : walk(join(dir, e.name))) : e.name.endsWith(".tsx") ? [join(dir, e.name)] : []));
  for (const area of ["components", "controls", "screens", "sheets", ...(game ? ["game"] : [])]) {
    if (area === "game") {
      // The game's own components: a TSX module under its src/ that exports a component and its fixtures.
      for (const file of walk(join(game!, "src")).sort()) {
        const code = readFileSync(file, "utf8");
        const component = code.match(/^export function ([A-Z]\w*)/m)?.[1];
        const block = code.match(/^export const fixtures[^=]*=\s*\{([\s\S]*?)^\};?/m)?.[1] ?? code.match(/^export const fixtures[^=]*=\s*\{(.*)\};?$/m)?.[1];
        if (!component || block === undefined) continue;
        const rel = relative(join(game!, "src"), file).split(sep).join("/");
        const place = /^export const ground = "panel"/m.test(code) ? "panel" : /^export const ground = "veil"/m.test(code) ? "veil" : "scene";
        for (const fixture of fixtureNames(block)) out.push({ module: `game/${rel}`, name: `game/${rel.replace(/\.tsx$/, "")}`, component, fixture, place });
      }
      continue;
    }
    const root = area === "sheets" ? sheets : join(ui, area);
    for (const file of walk(root).sort()) {
      const code = readFileSync(file, "utf8");
      const component = code.match(/^export function ([A-Z]\w*)/m)?.[1];
      const block = code.match(/^export const fixtures[^=]*=\s*\{([\s\S]*?)^\};/m)?.[1];
      if (!component || block === undefined) continue;
      const rel = area === "sheets" ? `sheets/${relative(sheets, file).split(sep).join("/")}` : relative(ui, file).split(sep).join("/");
      const name = rel.replace(/^components\//, "").replace(/\.tsx$/, "");
      const place = /^export const ground = "panel"/m.test(code) ? "panel" : /^export const ground = "veil"/m.test(code) ? "veil" : area === "screens" || area === "sheets" ? "screen" : "scene";
      for (const fixture of fixtureNames(block)) out.push({ module: area === "sheets" ? rel : `ui/${rel}`, name, component, fixture, place });
    }
  }
  return out;
}

/**
 * The names of a `fixtures` object's own entries, from the text between its braces: the keys at its
 * first level only, so what an entry holds (its props, their objects) names no fixture. Strings in
 * double quotes and templates are skipped; an apostrophe is text (a caption's `Don't`).
 */
export function fixtureNames(block: string): string[] {
  const names: string[] = [];
  let depth = 0, quote = "", entry = true;
  for (let i = 0; i < block.length; i++) {
    const c = block[i]!;
    if (quote) {
      if (c === "\\") i++;
      else if (c === quote) quote = "";
      continue;
    }
    if (c === "/" && block[i + 1] === "/" && (i === 0 || /\s/.test(block[i - 1]!))) {
      const end = block.indexOf("\n", i);
      if (end < 0) break;
      i = end;
      continue;
    }
    if (depth === 0 && entry && !/\s/.test(c)) {
      const m = /^(?:"([^"]+)"|'([^']+)'|([A-Za-z_$][\w$]*))\s*:/.exec(block.slice(i, i + 200));
      entry = false;
      if (m) {
        names.push(m[1] ?? m[2] ?? m[3]!);
        i += m[0].length - 1;
        continue;
      }
    }
    if (c === '"' || c === "`") quote = c;
    else if (c === "{" || c === "[" || c === "(") depth++;
    else if (c === "}" || c === "]" || c === ")") depth--;
    else if (c === "," && depth === 0) entry = true;
  }
  return [...new Set(names)];
}

/** Directories a walk of a game's src/ never enters. */
const SKIP = new Set(["node_modules", ".og", "cooked", "og-out", "dist", ".git", "og-gallery"]);

/** A game's styles, as their pack IDs (`base/styles/<name>`). */
export function gameStyles(game: string): string[] {
  const dir = join(game, "content", "styles");
  return existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".ts")).map((f) => `base/styles/${f.replace(/\.ts$/, "")}`).sort() : [];
}

/** A column's directory name: a game style's ID with its slashes as `_`. */
const key = (pack: string) => pack.replaceAll("/", "_");

/** The default layer and explicit built-in packs. */
export function packs(game?: string): string[] {
  const dir = join(repo, "templates", "styles");
  return ["default", ...readdirSync(dir).filter((d) => existsSync(join(dir, d, "pack.ts"))).sort(), ...(game ? gameStyles(game) : [])];
}

/** Every key the built-in components' string tables hold. */
export function tableKeys(root: string, og?: string): Set<string> {
  return new Set(readStringTables(root, true, og).flatMap(t => Object.keys(t.entries)));
}

/** The string keys a UI dump's drawn text or names show as written: the table's key, not its words. */
export function rawKeys(dump: { elements?: Array<{ text?: string; name?: string }> }, keys: Set<string>): string[] {
  const found = new Set<string>();
  for (const e of dump.elements ?? []) {
    for (const s of [e.text ?? "", e.name ?? ""]) for (const m of s.matchAll(/[a-z][\w-]*(?:\.[\w-]+)+/g)) if (keys.has(m[0])) found.add(m[0]);
  }
  return [...found].sort();
}

/** The words a UI dump's texts break across lines where UAX #14 has no break (`end|start`). */
export function brokenWords(dump: { elements?: Array<{ brokenWords?: string[] }> }): string[] {
  return [...new Set((dump.elements ?? []).flatMap((e) => e.brokenWords ?? []))];
}

/** Where the gallery's own modules stand in its project, clear of a game's src/. */
const HOME = "src/og-gallery";

const PROJECT = `import {defineProject} from '@origingame/engine/author';
export default defineProject({name:'UI gallery',id:'ui-gallery',entry:'${HOME}/main.tsx',create:{form:'2d'},tick:60,seed:1});
`;

/**
 * A game's project as the gallery runs it: what `og inspect project --json` reads of its project.ts,
 * under the gallery's name and entry. Its screens, start scene, pack and publishing are the game's own
 * run; everything its content cooks by (its schemas, its look, its UI seeds) stays.
 */
function gameProject(game: string, og: string): string {
  const run = spawnSync(og, ["inspect", "project", "--project", game, "--json"], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  if (run.status !== 0) throw new Error(`og inspect project --project ${game}: ${run.stderr.trim() || run.error?.message || `exit ${run.status}`}`);
  const read = JSON.parse(run.stdout) as { input: Record<string, unknown> };
  const { screens: _screens, scene: _scene, scenes: _scenes, publish: _publish, server: _server, ui: gameUi, ...input } = read.input;
  const { pack: _pack, ...ui } = (gameUi ?? {}) as Record<string, unknown>;
  const project = { ...input, ...(Object.keys(ui).length ? { ui } : {}), name: "UI gallery", id: "ui-gallery", entry: `${HOME}/main.tsx`, tick: 60, seed: 1 };
  return `import {defineProject} from '@origingame/engine/author';\nexport default defineProject(${JSON.stringify(project)});\n`;
}

/** Each built-in pack's ID by its name: the generated code names them, which is what makes the cook bundle them. */
const packIds = (packNames: string[]) => Object.fromEntries(packNames.filter((p) => p !== "default" && !p.includes("/")).map((p) => [p, `@styles/${p}`]));

/**
 * The art the gallery lays into a fixture (templates/gallery-art, pinned in the template store), by
 * `name · fixture`, then by prop key: each texture prop of that key still 0 takes the next image,
 * in the props' order; once the list runs out the rest keep 0 and show their fallback (an icon).
 * Every other fixture keeps its 0s.
 */
const PORTRAITS = ["portrait-warrior.png", "portrait-cultist.png", "portrait-ranger.png", "portrait-mage.png"];
const CARDS = ["card-ember-strike.png", "card-iron-guard.png"];
export const ART: Record<string, Record<string, string[]>> = {
  "arena/versus · default": { portrait: PORTRAITS },
  "arena/versus · teams": { portrait: PORTRAITS },
  "card/face · default": { art: CARDS },
  "card/hand · default": { art: CARDS },
  "card/hand · overflow": { art: CARDS },
  "screens/title · default": { keyArt: ["banner-coast.png"] },
  "screens/main-menu · default": { keyArt: ["banner-coast.png"] },
  "screens/loading · default": { keyArt: ["banner-coast.png"] },
  "screens/loading · ready": { keyArt: ["banner-coast.png"] },
  "screens/credits · default": { keyArt: ["banner-coast.png"] },
};

/**
 * The gallery's game: page:<n> mounts fixture n on the stage with its caption, pack:<name>
 * dresses everything in that pack (default: the engine's own).
 */
const MAIN = (list: Page[], packNames: string[], noArt: boolean) => `// Generated by packages/engine/src/node/gallery.ts; do not edit.
import { og, type World } from "@origingame/engine";
import { Text, View, createSignal, mount, packClass, untrack, type UiChild } from "@origingame/engine/ui";
import { Backdrop } from "@origingame/engine/ui/controls/backdrop.tsx";
${[...new Set(list.map((p) => p.module))].map((m, i) => `import { ${list.find((p) => p.module === m)!.component} as C${i}, fixtures as F${i} } from "${m.startsWith("sheets/") ? `./${m}` : m.startsWith("game/") ? `../${m.slice(5)}` : `@origingame/engine/${m}`}";`).join("\n")}

type Any = (props: any) => UiChild;
/** The built-in packs by name; naming their IDs here is what makes the cook bundle them. */
const PACKS: Record<string, string> = ${JSON.stringify(packIds(packNames))};
const MODULES: [Any, Record<string, object>][] = [${[...new Set(list.map((p) => p.module))].map((_, i) => `[C${i}, F${i}]`).join(", ")}];
const PAGES: [number, string, string, "screen" | "panel" | "veil" | "scene", Record<string, string[]>][] = ${JSON.stringify(list.map((p) => [[...new Set(list.map((q) => q.module))].indexOf(p.module), p.name, p.fixture, p.place, ART[`${p.name} · ${p.fixture}`] ?? {}]))};

/** \`props\` with each 0 under a key of \`art\` replaced by the next texture of that key's list. */
function withArt(world: World, props: unknown, art: Record<string, string[]>): unknown {
  if (NO_ART) return props;
  const next = Object.fromEntries(Object.entries(art).map(([k, files]) => [k, [...files]]));
  const fill = (v: unknown): unknown => {
    if (Array.isArray(v)) return v.map(fill);
    if (!v || typeof v !== "object") return v;
    return Object.fromEntries(Object.entries(v).map(([k, x]) => {
      const file = x === 0 ? next[k]?.shift() : undefined;
      if (file === undefined) return [k, fill(x)];
      const id = \`base/gallery-art/\${file.replace(/\\.png$/, "")}\`;
      const texture = og.load.texture(world, id);
      if (!texture.ok) throw new Error(\`\${id}: \${texture.reason}\`);
      return [k, texture.value];
    }));
  };
  return fill(props);
}

/** \`--no-art\`: every art slot stays empty, so each screen stands on its pack's fallback backdrop. */
const NO_ART = ${noArt};
// Presentation state: dispose the previous root, including its reactive owner, before mounting
// the next fixture. The renderer retains departing nodes for their exit animations.
const shown = createSignal<(() => void) | null>(null);
const staged = createSignal(false);
function page(world: World, n: number): void {
  untrack(shown)?.();
  shown.set(null);
  // The stage's ground is mounted once, under every page, as a game's scene
  // stays while its screens change: a page leaving plays its exit over it.
  if (!untrack(staged)) {
    staged.set(true);
    mount(world, () => (
      <Backdrop art={NO_ART ? 0 : (() => { const t = og.load.texture(world, "base/gallery-art/banner-coast"); if (!t.ok) throw new Error(t.reason); return t.value; })()} />
    ), {}, { layer: "hud" });
  }
  const [m, name, fixture, place, art] = PAGES[n] ?? PAGES[0]!;
  const [Component, fixtures] = MODULES[m]!;
  // The marker names the page, so the gallery lists the fixture that threw.
  try {
    shown.set(mount(world, () => (
      <View class="absolute inset-0">
        {/* A fixture that points at an element by its name (a tutorial step's target) gets one to point at: the game's button it would light; a fixture named \`…Missing\` gets none (a target not on screen). */}
        {(() => { const target = ({ ...fixtures.default, ...fixtures[fixture] } as { target?: unknown }).target; return typeof target === "string" && target !== "" && !fixture.endsWith("Missing") ? <View name={target} class="absolute left-1/4 top-1/5 size-xxl rounded-full border-2 border-accent bg-accent/15 shadow-glow-sm shadow-accent" /> : null; })()}
        {place === "screen" ? (
          <View class="absolute inset-0 p-6 grid grid-cols-1 grid-rows-1">{Component(withArt(world, { ...fixtures.default, ...fixtures[fixture] }, art))}</View>
        ) : (
          <View class="absolute inset-0 p-6 items-center justify-center">
            {/* A front end's piece (\`export const ground = "veil"\`) stands on the pack's side veil over the art, as a menu screen puts it. */}
            {place === "veil" ? <View class={\`absolute inset-0 \${packClass("Screen", "veil", "side")}\`} /> : null}
            {place === "panel" ? (
              <View class={\`max-w-lg \${packClass("Panel", "window")}\`}>
                {/* The sheet crops to what this body holds, on the panel's face: min-w-6xl only gives a control that fills its row (a bar, a divider) a row to fill. */}
                <View class={\`w-full max-w-full min-w-6xl items-center \${packClass("Panel", "body")}\`}>{Component(withArt(world, { ...fixtures.default, ...fixtures[fixture] }, art))}</View>
              </View>
            ) : Component(withArt(world, { ...fixtures.default, ...fixtures[fixture] }, art))}
          </View>
        )}
        <Text class="absolute start-sm bottom-xs px-2 py-1 rounded-control bg-surface text-fg text-xs font-mono">{\`\${name} · \${fixture}\`}</Text>
      </View>
    ), {}, { layer: "hud" }));
  } catch (e) {
    throw new Error(\`gallery page \${n}: \${e instanceof Error ? e.message : String(e)}\`);
  }
}

function pack(world: World, name: string): void {
  if (name === "default") return void og.ui.configure(world, { style: null });
  const id = PACKS[name] ?? name;
  const style = og.load.style(world, id);
  if (!style.ok) throw new Error(\`\${id}: \${style.reason}\`);
  og.ui.configure(world, { style: style.value });
}

export default og.game({
  tick: 60,
  seed: 1,
  // A camera that sees the origin, where the world kit's fixtures anchor (a nameplate, a loot
  // label, a speech bubble): at the default camera's own place they are behind nothing and on no
  // screen, and only an edge-clamped one draws. Stay inside prompts' six-unit range.
  start: (world) => {
    // A warm headless session reuses this module across worlds: reset per-world mount handles.
    shown.set(null);
    staged.set(false);
    const camera = world.resource(og.Camera);
    if (!camera.ok) throw new Error(\`og.Camera: \${camera.reason}\`);
    camera.value.position = { x: 0, y: 1, z: 4 };
    // The gameplay actions fixtures name (a prompt's interact, a settings row's
    // binding), bound as a game would, so their glyphs draw.
    for (const [name, controls] of [
      ["interact", ["KeyE", "pad.x"]], ["jump", ["Space", "pad.a"]], ["attack", ["KeyJ", "pad.x"]],
      ["fire", ["KeyF", "pad.rightBumper"]], ["dash", ["ShiftLeft", "pad.b"]], ["dodge", ["KeyV", "pad.b"]],
      ["roll", ["KeyC", "pad.b"]], ["skill", ["KeyQ", "pad.leftBumper"]], ["ultimate", ["KeyZ", "pad.y"]],
      ["heal", ["KeyH", "pad.y"]], ["pick", ["KeyG", "pad.x"]], ["cancel", ["Backspace", "pad.b"]],
    ] as const) {
      const r = og.input.defineAction(world, { name, label: name, bindings: controls.map((control) => ({ control })) });
      if (!r.ok) throw new Error(\`og.input.defineAction \${name}: \${r.reason}\`);
    }
  },
  // Pages mount by command only, so one that throws is a listed defect, not a failed start.
  ui: () => {},
  commands: {
    page: (world, args) => page(world, Number(args[0] ?? 0)),
    pack: (world, args) => pack(world, args[0] ?? "default"),
    set_scale: (world, args) => { const n = Number(args[0] ?? 1); if (Number.isFinite(n) && n > 0) og.ui.configure(world, { textScale: n }); },
  },
  commandHelp: {
    page: { usage: "<n>", doc: \`Mounts fixture n of \${PAGES.length} on the stage.\` },
    pack: { usage: "<name>", doc: "The style pack everything is dressed in; default is the engine's own." },
    set_scale: { usage: "<factor>", doc: "The player text scale (e.g. 1.25)." },
  },
});
`;

/** Writes the gallery project for `list` under `dir`. */
export async function generate(dir: string, list: Page[], packNames: string[], noArt = false, game?: string, og = "og"): Promise<void> {
  rmSync(dir, { recursive: true, force: true });
  // The game as it stands, less what it builds (cooked/, dist/, og-out/): its styles cook as
  // `base/styles/<name>`, its components draw in them, and the rest of its content cooks as it does in the game.
  if (game) cpSync(game, dir, { recursive: true, filter: (from) => from === game || !SKIP.has(basename(from)) });
  mkdirSync(join(dir, HOME), { recursive: true });
  const engine = JSON.parse(readFileSync(join(pkg, "package.json"), "utf8")).version;
  writeFileSync(join(dir, "og-project.json"), JSON.stringify({engine}) + "\n");
  writeFileSync(join(dir, "project.ts"), game && existsSync(join(game, "project.ts")) ? gameProject(game, og) : PROJECT);
  writeFileSync(join(dir, HOME, "main.tsx"), MAIN(list, packNames, noArt));
  // The asset sheets, and the names of the engine's icon set they show (toned icons first).
  cpSync(sheets, join(dir, HOME, "sheets"), { recursive: true });
  const set = join(repo, "templates", "styles", "shared", "icons");
  const { icons: pairs } = await import(pathToFileURL(join(set, "game-names.ts")).href);
  const icons: string[] = pairs.map(([name]: readonly [string, string]) => name);
  const toned = icons.filter((n) => readFileSync(join(set, "game", `${n}.svg`), "utf8").includes("var(--color-"));
  writeFileSync(join(dir, HOME, "sheets", "names.ts"), `// Generated by packages/engine/src/node/gallery.ts from templates/styles/shared/icons/game.ts.\nexport const TONED: string[] = ${JSON.stringify(toned)};\nexport const INK: string[] = ${JSON.stringify(icons.filter((n) => !toned.includes(n)))};\n`);
  // The fixtures' art, from the template store (bun scripts/assets.ts ensure templates).
  cpSync(join(repo, "templates", "gallery-art"), join(dir, "assets", "gallery-art"), { recursive: true });
  mkdirSync(join(dir, "content", "gallery-art"), { recursive: true });
  for (const f of readdirSync(join(dir, "assets", "gallery-art")).filter((f) => f.endsWith(".png"))) {
    writeFileSync(join(dir, "content", "gallery-art", f.replace(/\.png$/, ".ts")), `import { file } from '@origingame/engine/author';\nexport default file.import(${JSON.stringify({ kind: "texture", source: `assets/gallery-art/${f}` })});\n`);
  }
}

/** The index page: one row per fixture, one column per pack. */
/** A PNG's pixels: 8-bit RGB or RGBA, not interlaced (what `og run`'s screenshots are), as RGBA. */
export function decodePng(bytes: Uint8Array): { width: number; height: number; rgba: Uint8Array } {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let at = 8, width = 0, height = 0, channels = 4;
  const idat: Uint8Array[] = [];
  while (at < bytes.length) {
    const len = view.getUint32(at), type = String.fromCharCode(...bytes.subarray(at + 4, at + 8));
    const data = bytes.subarray(at + 8, at + 8 + len);
    if (type === "IHDR") {
      width = view.getUint32(at + 8);
      height = view.getUint32(at + 12);
      const [depth, colour, , , interlace] = data.subarray(8, 13);
      if (depth !== 8 || (colour !== 2 && colour !== 6) || interlace !== 0) throw new Error(`PNG: depth ${depth}, colour type ${colour}, interlace ${interlace} unsupported`);
      channels = colour === 6 ? 4 : 3;
    } else if (type === "IDAT") idat.push(data);
    at += 12 + len;
  }
  const packed = new Uint8Array(idat.reduce((n, d) => n + d.length, 0));
  idat.reduce((o, d) => (packed.set(d, o), o + d.length), 0);
  const raw = inflateSync(packed);
  const stride = width * channels, rgba = new Uint8Array(width * height * 4);
  let prev = new Uint8Array(stride), line = new Uint8Array(stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)]!, src = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    for (let i = 0; i < stride; i++) {
      const a = i >= channels ? line[i - channels]! : 0, b = prev[i]!, c = i >= channels ? prev[i - channels]! : 0;
      const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
      const pred = filter === 1 ? a : filter === 2 ? b : filter === 3 ? (a + b) >> 1 : filter === 4 ? (pa <= pb && pa <= pc ? a : pb <= pc ? b : c) : 0;
      line[i] = (src[i]! + pred) & 255;
    }
    for (let x = 0; x < width; x++) {
      const o = (y * width + x) * 4;
      rgba[o] = line[x * channels]!; rgba[o + 1] = line[x * channels + 1]!; rgba[o + 2] = line[x * channels + 2]!;
      rgba[o + 3] = channels === 4 ? line[x * channels + 3]! : 255;
    }
    [prev, line] = [line, prev];
  }
  return { width, height, rgba };
}

/** The roles of a control a player works, which is never a wrapper however wide it lies. */
const CONTROL_ROLES = new Set(["button", "link", "checkbox", "radio", "switch", "slider", "spinbutton", "textbox", "combobox", "tab", "menuitem", "menuitemcheckbox", "menuitemradio", "option", "progressbar", "meter"]);

/**
 * The frame-pixel box a fixture's own elements cover in a UI dump: every element but the ones that
 * span the stage's width or height (the backdrop, a veil, the page's wrappers, a toast viewport) and the page's caption, padded. A
 * control that fills the stage one way and the surface that holds it (a bottom sheet and its rows) are the fixture's own. A
 * piece of a panel counts only what the panel's body holds, so its cut is the piece on the panel's face, unless it opens something
 * past the panel's edge (a menu's list): then the cut is the panel and what hangs off it. A moving backdrop never widens it.
 */
export function fixtureBox(dump: { elements?: Array<{ id?: string; parent?: string; text?: string; role?: string; x?: number; y?: number; width?: number; height?: number }> }, caption: string, size: [number, number], scale: number, panel = false): [number, number, number, number] | undefined {
  const [W, H] = size;
  const els = dump.elements ?? [];
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  // The caption's words and the text element that holds them.
  const label = new Set(els.filter((e) => e.text === caption).flatMap((e) => [e.id, e.parent]));
  const sized = els.filter((e) => (e.width ?? 0) > 0 && (e.height ?? 0) > 0 && !label.has(e.id));
  const [wide, tall] = [(e: { width?: number }) => (e.width ?? 0) >= W * 0.9, (e: { height?: number }) => (e.height ?? 0) >= H * 0.9];
  // A control that fills the stage one way (a bottom sheet's rows, a bar across the screen) is the fixture's own, and so is the
  // surface that holds it (the sheet); what spans the stage only to place smaller pieces (a wrapper, a toast stack) is not.
  const across = new Set(sized.filter((e) => wide(e) !== tall(e) && CONTROL_ROLES.has(e.role ?? "")).map((e) => e.id));
  for (let grew = true; grew; ) {
    grew = false;
    for (const e of sized) {
      if (wide(e) === tall(e) || across.has(e.id) || !sized.some((c) => c.parent === e.id && across.has(c.id))) continue;
      across.add(e.id);
      grew = true;
    }
  }
  const own = sized.filter((e) => (!wide(e) && !tall(e)) || across.has(e.id));
  let kept = own;
  // The panel body's box, inside which a piece's cut stays (a slider's thumb overhangs its track, and the margin would reach the frame's drawn edge).
  let inside: [number, number, number, number] = [0, 0, W, H];
  if (panel) {
    // A piece of a panel: only what the panel's body holds (the frame is the outermost own element, the body its child), so the
    // cut is the piece on the panel's face with an equal margin all round.
    const ids = new Set(own.map((e) => e.id));
    const parent = new Map(els.map((e) => [e.id, e.parent]));
    const frame = own.filter((e) => !ids.has(e.parent)).sort((a, b) => (b.width ?? 0) * (b.height ?? 0) - (a.width ?? 0) * (a.height ?? 0))[0];
    const body = own.find((e) => e.parent === frame?.id)?.id;
    const under = (e: { parent?: string }) => { for (let p = e.parent, d = 0; p !== undefined && d < 64; p = parent.get(p), d++) if (p === body) return true; return false; };
    if (body !== undefined) kept = own.filter(under);
    const b = own.find((e) => e.id === body);
    const inset = 14 / scale;
    if (b) inside = [(b.x ?? 0) + inset, (b.y ?? 0) + inset, (b.x ?? 0) + (b.width ?? 0) - inset, (b.y ?? 0) + (b.height ?? 0) - inset];
    // What the piece opens past the panel's own edge (a menu's list, a select's options, a tooltip) is part of it: the cut is then
    // the whole panel and what hangs off it, not the panel's face alone.
    const [fx0, fy0, fx1, fy1] = frame ? [frame.x ?? 0, frame.y ?? 0, (frame.x ?? 0) + (frame.width ?? 0), (frame.y ?? 0) + (frame.height ?? 0)] : [0, 0, W, H];
    if (frame && kept.some((e) => (e.x ?? 0) < fx0 || (e.y ?? 0) < fy0 || (e.x ?? 0) + (e.width ?? 0) > fx1 || (e.y ?? 0) + (e.height ?? 0) > fy1)) {
      kept = [...kept, frame];
      inside = [0, 0, W, H];
    }
  }
  for (const e of kept) {
    const [x, y, w, h] = [e.x ?? 0, e.y ?? 0, e.width ?? 0, e.height ?? 0];
    x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x + w); y1 = Math.max(y1, y + h);
  }
  if (x1 < x0) return undefined;
  const pad = 12;
  const [ix0, iy0, ix1, iy1] = inside.map((v) => v * scale) as [number, number, number, number];
  const rx0 = Math.max(0, Math.ceil(ix0), Math.floor(x0 * scale) - pad);
  const ry0 = Math.max(0, Math.ceil(iy0), Math.floor(y0 * scale) - pad);
  const rx1 = Math.min(Math.round(W * scale) - 1, Math.floor(ix1), Math.ceil(x1 * scale) + pad);
  const ry1 = Math.min(Math.round(H * scale) - 1, Math.floor(iy1), Math.ceil(y1 * scale) + pad);
  if (rx1 < rx0 || ry1 < ry0) return undefined;
  return [rx0, ry0, rx1, ry1];
}

/**
 * Per component that is not a screen, `sheet-<name>.png` beside its frames: each fixture cut out of
 * its frame by its own box (`fixtureBox`), laid in rows of up to four at 1×, in fixture order, so
 * states are judged side by side at the size a game shows them.
 */
export function stateSheets(list: Page[], dir: string, boxes: Map<number, [number, number, number, number]>): void {
  const byName = new Map<string, number[]>();
  list.forEach((p, n) => p.place !== "screen" && byName.set(p.name, [...(byName.get(p.name) ?? []), n]));
  for (const [name, ns] of byName) {
    const cuts = ns.flatMap((n) => {
      const file = join(dir, `${String(n).padStart(4, "0")}.png`);
      const box = boxes.get(n);
      if (!box || !existsSync(file)) return [];
      const im = decodePng(readFileSync(file));
      const [x0, y0, x1, y1] = box;
      return [{ im, x0, y0, w: x1 - x0 + 1, h: y1 - y0 + 1 }];
    });
    if (!cuts.length) continue;
    const per = Math.min(4, cuts.length), gap = 8;
    const rows: (typeof cuts)[] = [];
    for (let i = 0; i < cuts.length; i += per) rows.push(cuts.slice(i, i + per));
    const sw = Math.max(...rows.map((r) => r.reduce((a, c) => a + c.w, 0) + gap * (r.length + 1)));
    const sh = rows.reduce((a, r) => a + Math.max(...r.map((c) => c.h)), 0) + gap * (rows.length + 1);
    const out = new Uint8Array(sw * sh * 4);
    for (let i = 0; i < sw * sh; i++) out.set([24, 24, 28, 255], i * 4);
    let y = gap;
    for (const r of rows) {
      let x = gap;
      for (const c of r) {
        for (let j = 0; j < c.h; j++) out.set(c.im.rgba.subarray(((c.y0 + j) * c.im.width + c.x0) * 4, ((c.y0 + j) * c.im.width + c.x0 + c.w) * 4), ((y + j) * sw + x) * 4);
        x += c.w + gap;
      }
      y += Math.max(...r.map((c) => c.h)) + gap;
    }
    writeFileSync(join(dir, `sheet-${name.replaceAll("/", "_")}.png`), encodePng({ width: sw, height: sh, rgba: out }));
  }
}

/** WCAG 2's contrast ratio of two sRGB colours (0-255). */
export function contrast(a: readonly number[], b: readonly number[]): number {
  const lum = (c: readonly number[]) => [0.2126, 0.7152, 0.0722].reduce((s, k, i) => {
    const v = c[i]! / 255;
    return s + k * (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  }, 0);
  const [x, y] = [lum(a), lum(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

interface TextElement { id?: string; parent?: string; class?: string; text?: string; disabled?: boolean; ink?: number[]; halo?: number[]; fontSize?: number; textLines?: number[][]; textTransform?: number[]; clip?: number[] }

/**
 * The texts of a UI dump below WCAG AA contrast (4.5:1, 3:1 over 24 px;
 * a disabled control's text is exempt) on the ground the frame shows under
 * their lines. The ground is the pixels of each line's box, padded a fifth of its height all round,
 * least like the ink (the glyphs are the rest: bold figures fill more than half the bare box), so
 * art, a translucent plate over the stage and a halo all count as drawn; the worse fifth
 * of them is what is read. A transformed text (a card fanned in a hand) is read inside each line's
 * quad, its box through `textTransform`, not the upright box round it. Only what its ancestors' overflow
 * leaves on screen is read (`clip`, the screen box a scroller or overflow cuts it to): a line cut away
 * entirely (or attenuated inside an ancestor's `mask-scroll-x`/`mask-scroll-y` edge fade) is not read.
 * A text standing in an outline (`halo`: an outlining text shadow or a
 * text stroke reaching a pixel past its glyphs or more) is read against
 * that outline instead: whatever lies under it, the glyph edge is ink on
 * outline, as a game draws a nameplate or a damage number over the scene.
 * `scale`: frame px per CSS px.
 */
export function lowContrast(dump: { elements?: TextElement[] }, frame: { width: number; height: number; rgba: Uint8Array }, scale: number, caption?: string): string[] {
  const els = dump.elements ?? [];
  const byId = new Map(els.map((e) => [e.id ?? "", e]));
  const disabled = (e: TextElement | undefined): boolean => !!e && (e.disabled === true || (!!e.parent && disabled(byId.get(e.parent))));
  const scrollMask = (e: TextElement | undefined): { x: boolean; y: boolean } => {
    let x = false, y = false;
    for (let cur = e; cur; cur = cur.parent ? byId.get(cur.parent) : undefined) {
      const cls = cur.class ?? "";
      if (/\bmask-scroll-x\b/.test(cls)) x = true;
      if (/\bmask-scroll-y\b/.test(cls)) y = true;
    }
    return { x, y };
  };
  const out: string[] = [];
  for (const e of els) {
    const ink = e.ink, lines = e.textLines;
    if (!ink || !lines?.length || ink[3]! < 0.05 || disabled(e) || (caption !== undefined && e.text === caption)) continue;
    const bar = (e.fontSize ?? 0) > 24 ? 3 : 4.5;
    const halo = e.halo;
    if (halo && halo[3]! >= 0.5 && halo[4]! >= 1) {
      const ring = [0, 1, 2].map((i) => halo[i]! * halo[3]! + (1 - halo[3]!) * 128);
      const drawn = [0, 1, 2].map((i) => ink[i]! * ink[3]! + ring[i]! * (1 - ink[3]!));
      if (contrast(drawn, ring) >= bar) continue;
    }
    const fade = scrollMask(e);
    const ratios: number[] = [];
    let ground = [0, 0, 0];
    // A point on screen (CSS px) back in the lines' own space, and the screen box round a line.
    const [a, b, c, d, tx, ty] = e.textTransform ?? [1, 0, 0, 1, 0, 0];
    const det = a! * d! - b! * c!;
    const local = (x: number, y: number) => [(d! * (x - tx!) - c! * (y - ty!)) / det, (a! * (y - ty!) - b! * (x - tx!)) / det] as const;
    for (const [bx, by, bw, bh] of lines) {
      if (Math.abs(det) < 1e-6) break;
      const pad = bh! * 0.2;
      const [lx, ly, lw, lh] = [bx! - pad, by! - pad, bw! + 2 * pad, bh! + 2 * pad];
      const corners = [[lx!, ly!], [lx! + lw!, ly!], [lx!, ly! + lh!], [lx! + lw!, ly! + lh!]].map(([x, y]) => [a! * x! + c! * y! + tx!, b! * x! + d! * y! + ty!]);
      // The screen box round the line, cut to what its ancestors leave on screen; a line whose
      // glyphs lie wholly outside that cut (or cross a scroll-mask fade edge) is not read at full ink.
      const [cx, cy, cw, ch] = e.clip ?? [0, 0, Infinity, Infinity];
      const glyphs = [[bx!, by!], [bx! + bw!, by!], [bx!, by! + bh!], [bx! + bw!, by! + bh!]].map(([x, y]) => [a! * x! + c! * y! + tx!, b! * x! + d! * y! + ty!]);
      const [gx0, gx1] = [Math.min(...glyphs.map((p) => p[0]!)), Math.max(...glyphs.map((p) => p[0]!))];
      const [gy0, gy1] = [Math.min(...glyphs.map((p) => p[1]!)), Math.max(...glyphs.map((p) => p[1]!))];
      if (gx1 <= cx! || gx0 >= cx! + cw! || gy1 <= cy! || gy0 >= cy! + ch!) continue;
      if (fade.x && cw! < Infinity && gx1 >= cx! + cw! - Math.min(48, cw! * 0.15)) continue;
      if (fade.y && ch! < Infinity && gy1 >= cy! + ch! - Math.min(48, ch! * 0.15)) continue;
      const x0 = Math.max(0, Math.floor(Math.max(cx!, Math.min(...corners.map((p) => p[0]!))) * scale)), y0 = Math.max(0, Math.floor(Math.max(cy!, Math.min(...corners.map((p) => p[1]!))) * scale));
      const x1 = Math.min(frame.width, Math.ceil(Math.min(cx! + cw!, Math.max(...corners.map((p) => p[0]!))) * scale)), y1 = Math.min(frame.height, Math.ceil(Math.min(cy! + ch!, Math.max(...corners.map((p) => p[1]!))) * scale));
      const px: number[][] = [];
      for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) {
        const [u, v] = local((x + 0.5) / scale, (y + 0.5) / scale);
        if (u < lx! || u > lx! + lw! || v < ly! || v > ly! + lh!) continue;
        const o = (y * frame.width + x) * 4;
        px.push([frame.rgba[o]!, frame.rgba[o + 1]!, frame.rgba[o + 2]!]);
      }
      if (px.length < 4) continue;
      const far = (p: number[]) => (p[0]! - ink[0]!) ** 2 + (p[1]! - ink[1]!) ** 2 + (p[2]! - ink[2]!) ** 2;
      px.sort((p, q) => far(q) - far(p));
      for (const g of px.slice(0, Math.ceil(px.length * 0.4))) {
        const drawn = [0, 1, 2].map((i) => ink[i]! * ink[3]! + g[i]! * (1 - ink[3]!));
        ratios.push(contrast(drawn, g));
      }
      ground = px[Math.floor(px.length * 0.2)]!;
    }
    if (!ratios.length) continue;
    ratios.sort((a, b) => a - b);
    const read = ratios[Math.floor(ratios.length * 0.2)]!;
    if (read < bar) {
      const hex = (c: number[]) => "#" + c.slice(0, 3).map((v) => Math.round(v).toString(16).padStart(2, "0")).join("");
      out.push(`"${(e.text ?? "").slice(0, 40)}" ${hex(ink)} on ${hex(ground)} ${read.toFixed(2)}:1 (under ${bar}:1)`);
    }
  }
  return out;
}

function index(list: Page[], packNames: string[], file: (pack: string, n: number) => string): string {
  const esc = (s: string) => s.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
  const rows = list.map((p, n) => `<tr><th>${esc(p.name)}<br><small>${esc(p.fixture)}</small></th>${packNames.map((k) => `<td><a href="${file(k, n)}"><img loading="lazy" src="${file(k, n)}"></a></td>`).join("")}</tr>`);
  return `<!doctype html><meta charset="utf-8"><title>UI gallery</title>
<style>body{font:13px system-ui;background:#111;color:#ddd;margin:0}table{border-collapse:collapse}th{position:sticky;left:0;background:#111;text-align:left;padding:6px;min-width:12em;vertical-align:top}thead th{top:0;z-index:1}td{padding:3px}img{width:400px;display:block}</style>
<table><thead><tr><th>${list.length} fixtures</th>${packNames.map((k) => `<th>${esc(k)}</th>`).join("")}</tr></thead><tbody>
${rows.join("\n")}
</tbody></table>`;
}

function arg(name: string): string | undefined {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}

async function main(): Promise<number> {
  const exe = process.platform === "win32" ? ".exe" : "";
  const og = arg("--og") ?? [join(repo, "target", "debug", `og${exe}`), join(repo, "target", "release", `og${exe}`)].find((p) => existsSync(p)) ?? "og";
  const only = arg("--only");
  const gameArg = arg("--project");
  const game = gameArg ? resolve(gameArg) : undefined;
  const list = pages(game).filter((p) => !only || only.split(",").some((t) => `${p.name} · ${p.fixture}`.includes(t)));
  const all = packs(game);
  const packNames = arg("--packs")?.split(",") ?? all;
  for (const p of packNames) if (!all.includes(p)) throw new Error(`no pack ${p} (${all.join(", ")})`);
  /** One run each: a pack, and the directory and column it is. */
  const columns = packNames.map((pack) => ({ pack, key: key(pack) }));
  const work = resolve(arg("--work") ?? join(repo, "target", "ui-gallery"));
  const project = join(work, "project");
  const out = resolve(arg("--out") ?? join(work, "out"));
  rmSync(join(out, "defects.txt"), { force: true });
  rmSync(join(out, "index.html"), { force: true });
  for (const { key } of columns) rmSync(join(out, key), { recursive: true, force: true });
  await generate(project, list, all, process.argv.includes("--no-art"), game, og);
  const env = { ...process.env, OG_ENGINE_PACKAGE: pkg };
  /** Runs og, its output passed through and kept. */
  const run = async (args: string[], echo = true): Promise<{ ok: boolean; log: string }> => {
    const p = Bun.spawn([og, ...args], { cwd: project, stdout: "pipe", stderr: "pipe", env });
    const keep = async (from: ReadableStream<Uint8Array>, to: { write(s: string): unknown }) => {
      let all = "";
      const d = new TextDecoder();
      for await (const c of from as unknown as AsyncIterable<Uint8Array>) { const t = d.decode(c, { stream: true }); all += t; if (echo) to.write(t); }
      return all;
    };
    const [o, e] = await Promise.all([keep(p.stdout, process.stdout), keep(p.stderr, process.stderr)]);
    return { ok: (await p.exited) === 0, log: o + e };
  };
  const keys = tableKeys(project, og);
  const size = arg("--size") ?? "1280x720";
  const width = Number(size.split("x")[0]);
  const locale = arg("--locale");
  const textScale = arg("--text-scale");
  /** The hard defects, by fixture: a mount that threw, a character no face draws, a filter-budget warning, a raw string key drawn, a word broken across lines, overlaps/warnings from dump_ui, or text under the contrast bar on its drawn ground. */
  const defects: string[] = [];
  // 2, not 1: a cook failure is a broken run, never a lane finding.
  if (!(await run(["cook", "."])).ok) return 2;
  // A pack loads its look and fonts over a few frames; a page settles in 12 ticks. A page whose UI is
  // still `moving` then (an entrance, a transition; never a loop) is shot again at each REST in turn
  // while it still moves: most entrances end inside 0.75 s, and the last wait, 2.5 s, is longer than
  // the longest built-in entrance (the title screen's prompt: a 1.6 s delay, then 0.64 s in), so a
  // frame is judged at rest, never mid-pop.
  // `--at TICKS` shoots every page that many ticks after it mounts and waits for no rest: how a
  // transient (a damage number, a flourish) is looked at in flight.
  // `--at T1,T2,…` shoots it at each of those ticks in one visit and lays the frames left to right in
  // strip-NNNN.png: a transient's motion read in one picture. The page is judged at the last.
  const fixed = arg("--at");
  const ticks = fixed?.split(",").map(Number) ?? [];
  if (fixed !== undefined && !ticks.every((t, i) => Number.isInteger(t) && t > (ticks[i - 1] ?? 0))) {
    console.error(`--at ${fixed}: whole numbers of ticks above 0, rising`);
    return 2;
  }
  const EARLIER = ticks.slice(0, -1);
  const STEP = 15, SETTLE = fixed ? ticks.at(-1)! : 12, LEAD = 30, REST = fixed ? [] : [45, 150];
  const at = (tick: number) => (tick / 60).toFixed(4);
  /** One pack's column: its frames, state sheets and defects; 2 when its run broke. */
  const column = async ({ pack, key }: { pack: string; key: string }): Promise<{ code: number; found: string[] }> => {
    const defects: string[] = [];
    const shots = join(out, key);
    mkdirSync(shots, { recursive: true });
    /** Shoots `pages` (indices into list), each `settle` ticks after it mounts: per page, its frame file, its dump, what threw and the characters no face drew. */
    const shoot = async (pages: number[], settle: number, dir: string, earlier: number[] = []) => {
      mkdirSync(dir, { recursive: true });
      const step = Math.max(STEP, settle + 3);
      const steps = [`${at(1)}:pack:${pack}`];
      if (locale) steps.push(`${at(3)}:locale:${locale}`);
      if (textScale) steps.push(`${at(4)}:set_scale:${textScale}`);
      pages.forEach((n, i) => {
        const t = LEAD + i * step;
        steps.push(`${at(t)}:page:${n}`, ...earlier.map((e) => `${at(t + e)}:screenshot`), `${at(t + settle)}:screenshot`, `${at(t + settle + 1)}:dump_ui`);
      });
      steps.push(`${at(LEAD + pages.length * step + 1)}:quit`);
      const runArgs = ["run", ".", "--headless", "--no-check", "--size", size, "--out", dir];
      if (locale) runArgs.push("--locale", locale);
      runArgs.push("--commands", steps.join(";"));
      const r = await run(runArgs, false);
      if (!r.ok) {
        // The run broke (a crash, a lost session): say where, with og's last lines.
        const last = readdirSync(dir).filter((f) => /^screenshot-\d+\.png$/.test(f)).length;
        console.error(`${key}: og run failed after ${last} of ${pages.length} pages (next: ${list[pages[last] ?? -1]?.name ?? "?"} · ${list[pages[last] ?? -1]?.fixture ?? "?"})\n${r.log.split("\n").filter((l) => !/^tick \d+ (screenshot|dump_ui):/.test(l)).slice(-40).join("\n")}`);
        return undefined;
      }
      // A style that did not load draws every page in the default: the whole column is a defect.
      const unloaded = r.log.match(/pack: Error: ([^\n]*)/)?.[1];
      if (unloaded) defects.push(`${key}: the style did not load, so every page drew the default: ${unloaded}`);
      const threw = new Map<number, string>();
      for (const m of r.log.matchAll(/gallery page (\d+): ([^\n]*)/g)) if (!threw.has(Number(m[1]))) threw.set(Number(m[1]), m[2]!);
      // A character no face draws, as the engine reports it with its tick: the page shown then draws tofu.
      const tofu = new Map<number, string>();
      for (const m of r.log.matchAll(/WARN tick (\d+): a frame drew ([^\n]*?), which font/g)) {
        const n = pages[Math.floor((Number(m[1]) - LEAD) / step)];
        if (n !== undefined && !tofu.has(n)) tofu.set(n, m[2]!);
      }
      // Offscreen filter-budget overflows (16 layers / 1.5 screens): a node drew without its blur, drop-shadow or subtree material.
      const budget = new Map<number, string[]>();
      const seenColumnBudget = new Set<string>();
      for (const m of r.log.matchAll(/(?:WARN tick (\d+): )?([^\n]*?(?:draws without its subtree|\b\d+ layers or [\d.]+ screens\b)[^\n]*)/g)) {
        const msg = m[2]!.trim();
        const tick = m[1] !== undefined ? Number(m[1]) : undefined;
        const idx = tick !== undefined ? Math.floor((tick - LEAD) / step) : -1;
        const n = idx >= 0 ? pages[idx] : undefined;
        if (n !== undefined) {
          const prev = budget.get(n) ?? [];
          if (!prev.includes(msg)) prev.push(msg);
          budget.set(n, prev);
        } else if (!seenColumnBudget.has(msg)) {
          seenColumnBudget.add(msg);
          defects.push(`${key}: filter budget warning: ${msg}`);
        }
      }
      const frames = readdirSync(dir).filter((f) => /^screenshot-\d+\.png$/.test(f)).sort();
      const dumps = readdirSync(dir).filter((f) => /^dump_ui-\d+\.json$/.test(f)).sort();
      const per = earlier.length + 1;
      if (frames.length !== pages.length * per || dumps.length !== pages.length) {
        console.error(`${key}: ${frames.length} frames and ${dumps.length} dumps for ${pages.length} fixtures`);
        return undefined;
      }
      return new Map(pages.map((n, i) => {
        const dump = JSON.parse(readFileSync(join(dir, dumps[i]!), "utf8"));
        rmSync(join(dir, dumps[i]!));
        const before = frames.slice(i * per, i * per + per - 1).map((f) => join(dir, f));
        return [n, { frame: join(dir, frames[i * per + per - 1]!), before, dump, threw: threw.get(n), tofu: tofu.get(n), budget: budget.get(n) }] as const;
      }));
    };
    console.log(`${key}: ${list.length} fixtures`);
    const shot = await shoot(list.map((_, n) => n), SETTLE, shots, EARLIER);
    // 2, not 1: a run that broke is not a lane finding.
    if (!shot) return { code: 2, found: defects };
    let waited = SETTLE;
    for (const [i, rest] of REST.entries()) {
      const moving = [...shot].filter(([, s]) => s.dump.moving === true && !s.threw).map(([n]) => n);
      if (!moving.length) break;
      console.log(`${key}: ${moving.length} fixtures still moving at ${waited} ticks, shot again at ${rest}`);
      const again = await shoot(moving, rest, join(shots, `rest${i}`));
      if (!again) return { code: 2, found: defects };
      for (const [n, s] of again) {
        rmSync(shot.get(n)!.frame);
        shot.set(n, s);
      }
      waited = rest;
    }
    const boxes = new Map<number, [number, number, number, number]>();
    const [sw, sh] = size.split("x").map(Number) as [number, number];
    for (const [n, s] of shot) {
      const where = `${key} ${list[n]!.name} · ${list[n]!.fixture}`;
      if (s.threw) defects.push(`${where}: threw at mount: ${s.threw}`);
      if (s.tofu) defects.push(`${where}: draws no glyph for ${s.tofu}`);
      if (s.budget?.length) {
        for (const msg of s.budget) defects.push(`${where}: filter budget warning: ${msg}`);
      }
      if (!s.threw) {
        const dump = s.dump;
        const raw = rawKeys(dump, keys);
        if (raw.length) defects.push(`${where}: draws raw string keys ${raw.join(", ")}`);
        const broken = brokenWords(dump);
        if (broken.length) defects.push(`${where}: breaks inside a word ${broken.join(", ")}`);
        if (Array.isArray(dump.overlaps) && dump.overlaps.length > 0) {
          defects.push(`${where}: ${dump.overlaps.length} element overlap(s)`);
        }
        if (Array.isArray(dump.warnings) && dump.warnings.length > 0) {
          for (const w of dump.warnings) defects.push(`${where}: warning: ${typeof w === "string" ? w : JSON.stringify(w)}`);
        }
        const frame = decodePng(readFileSync(s.frame));
        const caption = `${list[n]!.name} · ${list[n]!.fixture}`;
        const box = fixtureBox(dump, caption, [sw, sh], frame.width / width, list[n]!.place === "panel");
        if (box) boxes.set(n, box);
        for (const low of lowContrast(dump, frame, frame.width / width, caption)) defects.push(`${where}: reads under the contrast bar: ${low}`);
      }
      if (s.before.length) {
        // The strip: every tick's frame, left to right.
        const row = [...s.before, s.frame].map((f) => decodePng(readFileSync(f)));
        const { width: fw, height: fh } = row[0]!;
        const rgba = new Uint8Array(fw * row.length * fh * 4);
        row.forEach((f, k) => {
          for (let y = 0; y < fh; y++) rgba.set(f.rgba.subarray(y * fw * 4, (y + 1) * fw * 4), (y * fw * row.length + k * fw) * 4);
        });
        writeFileSync(join(shots, `strip-${String(n).padStart(4, "0")}.png`), encodePng({ width: fw * row.length, height: fh, rgba }));
        for (const f of s.before) rmSync(f);
      }
      renameSync(s.frame, join(shots, `${String(n).padStart(4, "0")}.png`));
    }
    for (const i of REST.keys()) rmSync(join(shots, `rest${i}`), { recursive: true, force: true });
    stateSheets(list, shots, boxes);
    return { code: 0, found: defects };
  };
  // Packs run side by side, each its own `og run` on the GPU: `--jobs` at once.
  const jobs = Math.max(1, Number(arg("--jobs") ?? 4));
  const results: { code: number; found: string[] }[] = new Array(columns.length);
  let next = 0;
  await Promise.all(Array.from({ length: Math.min(jobs, columns.length) }, async () => {
    while (next < columns.length) {
      const i = next++;
      results[i] = await column(columns[i]!);
    }
  }));
  if (results.some((r) => r.code === 2)) return 2;
  for (const r of results) defects.push(...r.found);
  writeFileSync(join(out, "index.html"), index(list, columns.map((c) => c.key), (k, n) => `${k}/${String(n).padStart(4, "0")}.png`));
  console.log(`${join(out, "index.html")}: ${list.length} fixtures × ${packNames.length} packs`);
  // How many of each kind, and in which fixtures: what to fix first.
  const kinds = new Map<string, Set<string>>();
  for (const d of defects) {
    const kind = /: (threw at mount|draws no glyph|filter budget warning|draws raw string keys|breaks inside a word|\d+ element overlap|warning|reads under the contrast bar|the style did not load)/.exec(d)?.[1]?.replace(/^\d+ /, "") ?? "other";
    const fixture = /^\S+ ([^:]+):/.exec(d)?.[1] ?? "";
    kinds.set(kind, (kinds.get(kind) ?? new Set()).add(fixture));
  }
  const summary = [...kinds].sort((x, y) => y[1].size - x[1].size).map(([k, f]) => `# ${k}: ${f.size} fixture(s): ${[...f].slice(0, 12).join(", ")}${f.size > 12 ? ", …" : ""}`);
  writeFileSync(join(out, "defects.txt"), [...summary, ...defects].join("\n") + (defects.length ? "\n" : ""));
  if (defects.length) {
    console.error(`${defects.length} defect(s) (${join(out, "defects.txt")}):\n${defects.join("\n")}`);
    return 1;
  }
  return 0;
}

if (import.meta.main) {
  main().then(
    (code) => process.exit(code),
    (err) => {
      console.error(err);
      process.exit(2);
    },
  );
}
