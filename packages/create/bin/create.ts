#!/usr/bin/env bun
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { lookForms } from "./creation.ts";
import { CREATION_CHOICES, FILM_GENRE, FORM_VIEWS, formOf, genrePointers, inferCreationChoices, parseCreationInput, profileOf, readStringTables, UI_STYLES } from "./knowledge.ts";
import type { CreationChoices, CreationInput, GenrePointers, View } from "./knowledge.ts";
import { fontPackFor } from "./languages.ts";
import type { FontPackLanguages } from "./languages.ts";

export { CREATION_CHOICES, CREATION_FIELDS, creationSchema, defaultView, FILM_GENRE, FORM_VIEWS, formOf, GENRE_GUIDES, GENRE_VIEWS, genrePointers, inferCreationChoices, parseCreationInput, UI_STYLE_LABELS, UI_STYLES } from "./knowledge.ts";
export type { CreationChoices, CreationInput, Form, Genre, GenreGuide, GenreNeed, GenrePointerNeed, GenrePointers, UiStyle, View } from "./knowledge.ts";
export { creationCompat, creationDocument, lookForms, previewSlots } from "./creation.ts";
export type { CreationCompat, CreationDocument, PreviewFile, PreviewSlot } from "./creation.ts";
export { canonicalTag, fontPackFor, isRtl, localeScript } from "./languages.ts";
export type { FontPackLanguages, LocaleScript } from "./languages.ts";
export { PSEUDO_LOCALE, pseudoMessage, pseudoTable } from "./pseudo-locale.ts";
export { ART_KINDS, ART_RESOURCES, artBrief, authoredArt, colourName, MOODS, parsePalette, presetLook, profileOf, readLook } from "./knowledge.ts";
export type { ArtBlocks, ArtBrief, ArtKind, ArtResource, ArtValue, AuthoredArt, BriefLook, BriefOptions, BriefPalette, BriefReference, BriefStyle, ImageParams, ModelParams, Mood, PaletteColour, ReadLookOptions } from "./knowledge.ts";
export { audioBrief, MUSIC_STYLES, readAudioChoices, SFX_PRESETS } from "./knowledge.ts";
export type { AudioBrief, AudioBriefInput, AudioFormat, MusicCueBrief, MusicRole, MusicStyle, SfxBrief, SfxPreset, SfxPresetBrief } from "./knowledge.ts";
export { RIG_TEMPLATES, rigParts } from "./knowledge.ts";
export type { RigJoint, RigPart, RigTemplate } from "./knowledge.ts";

export const SKIPPED = new Set(["cooked", "dist", "node_modules", "og-out", ".og"]);
export const RENAMED: ReadonlyMap<string, string> = new Map([["gitattributes", ".gitattributes"], ["gitignore", ".gitignore"]]);

export interface CreateOptions {
  readonly dir: string;
  readonly name?: string;
  readonly id?: string;
  readonly force?: boolean;
  readonly choices?: CreationInput;
  readonly look?: string;
  readonly premise?: string;
  readonly catalogue?: string;
}

export interface Created {
  readonly dir: string;
  readonly projectDir: string;
  readonly name: string;
  readonly id: string;
  readonly choices: CreationChoices;
  readonly genrePointers: GenrePointers;
  readonly files: readonly string[];
}

export type Profile = "2d" | "3d";
export interface Style {
  readonly slug: string;
  readonly name: string;
  readonly category: string;
  readonly descriptor: string;
  readonly premise: Readonly<Record<string, string>>;
  readonly look: { readonly presetReady: boolean; readonly support: string; readonly profiles: readonly Profile[]; readonly views: readonly string[]; readonly mood: string; readonly missing: readonly string[] };
  /** The default shipped UI Style Kit slug paired with this look (`@styles/<uiStyle>`). */
  readonly uiStyle?: string;
  /** The paired UI surface tone (`dark` or `light`). */
  readonly uiTone?: "dark" | "light";
  /** The seed colours a game created in this style gives its UI (project.ts's `ui.seeds`). */
  readonly uiSeeds?: Readonly<Record<string, string>>;
  readonly preview?: string;
  readonly variants?: readonly { readonly name: string; readonly title: string; readonly descriptor: string; readonly mood: string }[];
}

/** The font packs: templates/fonts in a checkout, the engine package's fonts/ beside create/ once packed. */
export function fontPacksDir(): string {
  const here = dirname(fileURLToPath(import.meta.url));
  for (const candidate of [join(here, "..", "..", "..", "templates", "fonts"), join(here, "..", "..", "engine", "fonts")]) {
    if (existsSync(candidate)) return candidate;
  }
  throw new Error(`no font packs next to ${here}; expected templates/fonts or ../engine/fonts (reinstall the engine distribution)`);
}

/**
 * In an engine checkout, the files `templates/og-assets.json` pins under
 * `area` (such as `fonts/latin`) that are not installed: they live in the
 * asset store until `bun scripts/assets.ts ensure templates` fetches them. A
 * packed distribution (`../engine/fonts`) has no manifest and misses nothing.
 */
export function missingPins(packs: string, area: string): string[] {
  const manifest = join(packs, "..", "og-assets.json");
  if (!existsSync(manifest)) return [];
  const files = (JSON.parse(readFileSync(manifest, "utf8")) as { files?: { path: string }[] }).files ?? [];
  return files.map((f) => f.path).filter((p) => p.startsWith(`${area}/`) && !existsSync(join(packs, "..", p)));
}

export function catalogueFile(): string {
  const here = dirname(fileURLToPath(import.meta.url));
  for (const candidate of [join(here, "..", "..", "knowledge", "looks", "catalogue.json"), join(here, "..", "..", "engine", "knowledge", "looks", "catalogue.json")]) {
    if (existsSync(candidate)) return candidate;
  }
  throw new Error(`no style catalogue next to ${here}; expected ../knowledge/looks/catalogue.json or ../engine/knowledge/looks/catalogue.json (reinstall the engine distribution)`);
}

export function readCatalogue(file = catalogueFile()): Style[] {
  const value = JSON.parse(readFileSync(file, "utf8"));
  if (!value || !Array.isArray(value.styles)) {
    throw new Error(`${file}: expected a styles array`);
  }
  return value.styles as Style[];
}

/** The looks a new game may pick: the catalogue's styles with a preset. */
export function creationLooks(styles: readonly Style[] = readCatalogue()): string[] {
  return styles.filter(s => s.look.presetReady).map(s => s.slug);
}

const STOP = new Set(["the", "and", "for", "with", "about", "into", "from", "that", "this", "game", "games", "player", "players", "where", "who", "your", "you", "its", "set", "lot", "very", "like", "one", "two", "all", "any", "out", "their", "them", "has", "have", "are", "was", "but", "not", "own"]);
const SPELLING: Readonly<Record<string, string>> = { cozy: "cosy", color: "colour", colors: "colours", gray: "grey", scifi: "sci", "sci-fi": "sci", watercolour: "watercolor", "8-bit": "8bit", "16-bit": "16bit", "1-bit": "1bit" };

export function words(text: string): string[] {
  const spelt = (w: string) => SPELLING[w] ?? w;
  return (text.toLowerCase().match(/[a-z0-9]+(?:-[a-z0-9]+)*/g) ?? [])
    .flatMap((w) => (SPELLING[w] ? [SPELLING[w]!] : w.includes("-") ? [w, ...w.split("-").map(spelt)] : [spelt(w)]))
    .map((w) => (w.length > 4 && w.endsWith("s") && !w.endsWith("ss") ? w.slice(0, -1) : w))
    .filter((w) => w.length >= 3 && !STOP.has(w));
}

/** Only an explicitly named visual style suggests a preset; genre never chooses art direction. */
export function pickStyle(premise: string, styles: readonly Style[], profile: Profile = "3d", view?: string): { style: Style; score: number } | null {
  const names: readonly [string, RegExp][] = [
    ["retro-handheld", /\bretro[- ]handheld\b|\bhandheld\b|\bgameboy\b|\bgb[- ]?style\b|复古掌机|掌机像素/i],
    ["pixel", /\bpixel(?:[- ]art)?\b|\b(?:8|16)[- ]?bit\b|像素/i],
    ["ink-comic", /\bink[- ]comic\b|\bgraphic[- ]novel\b|\bhalftone\b|墨线漫画|美漫|网点漫画/i],
    ["watercolor", /\bwatercolou?r\b|\bpainterly\b|水彩|手绘水彩/i],
    ["cinematic", /\bcinematic\b|\banamorphic\b|电影感|影视级/i],
    ["realistic-indoor", /\brealistic[- ]indoor\b|\bphotorealistic[- ]interior\b|写实室内/i],
    ["realistic-outdoor", /\brealistic[- ]outdoor\b|\bphotorealistic[- ]outdoor\b|写实户外/i],
    ["anime", /\banime\b|二次元|动漫/i],
    ["cartoon", /\bcartoon\b|\bcel[- ]shad(?:ing|ed)\b|\boutlines?\b|\bcomic\b|卡通|漫画|墨线|赛璐璐/i],
    ["low-poly", /\blow[- ]poly\b|\bfaceted\b|\btoy\b|低多边形|低模|切面|玩具/i],
    ["neon", /\bneon\b|\bvector\b|霓虹|矢量/i],
  ];
  for (const [slug, pattern] of names) {
    if (!pattern.test(premise)) continue;
    const style = styles.find(s => s.slug === slug && s.look.presetReady && s.look.profiles.includes(profile) && (view === undefined || s.look.views.includes(view)));
    if (style) return { style, score: 1 };
  }
  return null;
}

export function slug(name: string): string {
  return name.normalize("NFKD").replace(/[̀-ͯ]/g, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
}

export function templateDir(): string {
  return join(dirname(fileURLToPath(import.meta.url)), "../template");
}

/**
 * The skeleton's files, relative to template/: the `template/` entries of
 * the package manifest's `files`, which is also what a release packs. A file
 * left in template/ of a checkout (a run's output, a stray asset) is not in
 * the manifest, so it is never part of a new project.
 */
export function skeletonFiles(): string[] {
  const manifest = join(templateDir(), "../package.json");
  const files = (JSON.parse(readFileSync(manifest, "utf8")) as { files?: string[] }).files ?? [];
  const skeleton = files.filter((f) => f.startsWith("template/")).map((f) => f.slice("template/".length)).sort();
  if (!skeleton.length) throw new Error(`${manifest} lists no template/ file in "files"`);
  return skeleton;
}

/**
 * Resolve the agent's choices without writing any project files. The look
 * must draw the form (a 2D look for a 2D game, catalogue `views`), and the
 * variant must be one of the look's.
 */
export function resolveCreationChoices(premise: string, input: CreationInput = {}, catalogue?: string): CreationChoices {
  const styles = readCatalogue(catalogue);
  let asked = inferCreationChoices(premise, input);
  // A look chosen without a form or view gives the form, when the inferred one is not one it draws.
  const chosen = input.look === undefined
    ? (pickStyle(premise, styles, profileOf(asked.form), asked.view)
      ?? (input.form === undefined && input.view === undefined
        ? (pickStyle(premise, styles, profileOf(asked.form)) ?? pickStyle(premise, styles, "2d"))
        : null))?.style
    : styles.find(s => s.slug === input.look);
  if (chosen && input.form === undefined && input.view === undefined) {
    if (asked.view !== undefined && !chosen.look.views.includes(asked.view)) {
      const preferred = (chosen.look.views.find(v => formOf(v as View) === asked.form) ?? chosen.look.views[0]) as View;
      asked = inferCreationChoices(premise, { ...input, form: formOf(preferred), view: preferred });
    } else if (asked.view === undefined && !lookForms(chosen).includes(asked.form)) {
      const preferred = lookForms(chosen)[0];
      if (preferred !== undefined) asked = inferCreationChoices(premise, { ...input, form: preferred });
    }
  }
  const view = asked.view;
  const slug = input.look ?? chosen?.slug;
  if (slug === undefined || slug === "none") {
    if (input.variant !== undefined) throw new Error("a variant requires a look");
    return inferCreationChoices(premise, { ...input, look: "none" });
  }
  const style = styles.find(s => s.slug === slug && s.look.presetReady);
  if (!style) throw new Error(`no look preset '${slug}'; pick one of ${creationLooks(styles).join(", ")}`);
  if (view !== undefined && !style.look.views.includes(view)) {
    const fits = creationLooks(styles).filter(l => styles.find(s => s.slug === l)!.look.views.includes(view));
    throw new Error(`look ${slug} does not draw ${asked.form} (${view}); it draws ${style.look.views.join(", ")}. For ${view} pick one of ${fits.join(", ")}`);
  }
  if (view === undefined && !lookForms(style).includes(asked.form)) {
    const forms = lookForms(style);
    const fits = creationLooks(styles).filter(l => lookForms(styles.find(s => s.slug === l)!).includes(asked.form));
    throw new Error(`look ${slug} does not draw ${asked.form}; it draws ${forms.join(", ")}. For ${asked.form} pick one of ${fits.join(", ")}`);
  }
  const variants = (style.variants ?? []).map(v => v.name);
  if (input.variant !== undefined && !variants.includes(input.variant)) throw new Error(`look ${slug} has no variant '${input.variant}'; ${variants.length ? `pick one of ${variants.join(", ")}` : "it has none"}`);
  return inferCreationChoices(premise, { ...asked, look: slug });
}

/** The font packs in `packs`: each directory with an extension.json, and its languages. */
function readPacks(packs: string): ({ dir: string } & FontPackLanguages)[] {
  return readdirSync(packs, { withFileTypes: true })
    .filter((e) => e.isDirectory() && existsSync(join(packs, e.name, "extension.json")))
    .map((e) => ({ dir: join(packs, e.name), ...(JSON.parse(readFileSync(join(packs, e.name, "extension.json"), "utf8")) as FontPackLanguages) }));
}

export function createProject(options: CreateOptions): Created {
  const choices = resolveCreationChoices(options.premise ?? "", {
    ...options.choices, ...(options.look === undefined ? {} : { look: options.look }),
  }, options.catalogue);
  const dir = resolve(options.dir);
  const id = options.id ?? slug(options.name ?? basename(dir));
  if (!/^[a-z0-9]+(-[a-z0-9]+)*$/.test(id)) throw new Error(`'${id}' is not a game id: use lowercase letters, digits and single hyphens`);
  const name = options.name ?? id.split("-").map(w => w[0]!.toUpperCase() + w.slice(1)).join(" ");
  if (existsSync(dir)) {
    if (!statSync(dir).isDirectory()) throw new Error(`${dir} is a file; pick another directory`);
    if (readdirSync(dir).length > 0 && !options.force) throw new Error(`${dir} is not empty; pick an empty directory, or pass --force`);
  }
  // Before anything is written: a pack copied without its pinned font makes a game that does not cook.
  const packs = fontPacksDir();
  for (const name of new Set(choices.lang.map((l) => fontPackFor(l, readPacks(packs))).filter((n) => n !== undefined))) {
    const missing = missingPins(packs, `fonts/${name}`);
    if (missing.length) throw new Error(`${missing.length} pinned file(s) of the checkout's templates/fonts/${name} are not installed (${missing[0]}); run bun scripts/assets.ts ensure templates`);
  }
  const template = templateDir();
  const written: string[] = [];
  function copy(from: string, to: string) {
    mkdirSync(to, { recursive: true });
    for (const item of readdirSync(from, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
      if (SKIPPED.has(item.name) || item.isSymbolicLink()) continue;
      const source = join(from, item.name), target = join(to, RENAMED.get(item.name) ?? item.name);
      if (item.isDirectory()) copy(source, target);
      else {
        cpSync(source, target);
        written.push(relative(dir, target));
      }
    }
  }
  for (const file of skeletonFiles()) {
    const target = join(dir, RENAMED.get(file) ?? file);
    mkdirSync(dirname(target), { recursive: true });
    cpSync(join(template, file), target);
    written.push(relative(dir, target));
  }
  // The font packs its languages are written in, as `og add font` installs
  // them (assets/fonts/<pack>/); og.i18n puts them in the fallback chain.
  const available = readPacks(packs);
  for (const name of new Set(choices.lang.map((l) => fontPackFor(l, available)).filter((n) => n !== undefined))) {
    const pack = available.find((p) => p.name === name)!.dir;
    copy(join(pack, "content"), join(dir, "content"));
    copy(join(pack, "assets"), join(dir, "assets"));
    for (const item of readdirSync(pack, { withFileTypes: true })) {
      if (!item.isFile() || item.isSymbolicLink()) continue;
      const target = join(dir, "assets", "fonts", name, item.name);
      cpSync(join(pack, item.name), target);
      written.push(relative(dir, target));
    }
  }
  const config = "src/game-config.ts";
  writeFileSync(join(dir, config), `// Creation choices configure the project here; changing project.ts alone does not regenerate code.\nexport const gameConfig = ${JSON.stringify({ name, platform: choices.platform, input: choices.input, lang: choices.lang, genre: choices.genre, languageNames: Object.fromEntries(choices.lang.map((l) => [l, new Intl.DisplayNames([l], { type: "language" }).of(l) ?? l])) }, null, 2)};\n`);
  const locales = [...new Set(["en", ...choices.lang])];
  const english = readStringTables(template).find(t => t.id === "base/strings/game.en");
  if (!english) throw new Error("scaffold has no base/strings/game.en table");
  const builtinTables = readStringTables(template, true);
  const chinese: Record<string, string> = {
    "game.start": "开始游戏", "game.paused": "已暂停", "game.resume": "继续游玩",
    "game.settings": "设置", "game.back": "返回", "game.quit": "返回标题",
    "game.general": "通用", "game.volume": "主音量", "game.volume.about": "整个游戏的音量。",
    "game.music": "音乐音量", "game.music.about": "音乐的音量。",
    "game.effects": "音效音量", "game.effects.about": "音效和菜单提示音的音量。",
    "game.textScale": "文字大小", "game.textScale.about": "放大所有菜单和字幕文字。",
    "game.reducedMotion": "减少动态效果", "game.reducedMotion.about": "缩短过渡并关闭游玩不需要的动态效果。",
    "game.language": "语言", "game.language.about": "菜单和文本使用的语言。",
  };
  for (const locale of locales) {
    // Seed every requested locale with the available built-in translation, otherwise English.
    // These are ordinary authored tables: the author fills translations not shipped by the engine.
    const messages = new Map<string, string>();
    const read = (entries: Readonly<Record<string, string>>) => {
      for (const [key,value] of Object.entries(entries)) messages.set(key, value);
    };
    read(english.entries);
    const isSimplifiedZh = /^zh(?:$|[-_])/i.test(locale) && !/(?:^|[-_])(hant|tw|hk|mo)(?:$|[-_])/i.test(locale);
    for (const table of [
      "components/system/settings", "components/system/save-load", "components/system/loading",
      "components/system/controls", "components/system/credits",
      "components/flow/flow-screen", "components/flow/flow-choices", "components/flow/flow-chart",
      "components/flow/flow-chapters", "components/flow/flow-gallery",
      "components/panels/node-graph",
      "components/hud/touch-controls", "components/hud/stat-bar", "components/hud/ammo-counter",
      "components/hud/crosshair", "components/hud/quest-tracker", "components/hud/combo",
      "components/panels/inventory-panel", "components/panels/inventory-parts", "components/panels/conversation",
      "components/world/world", "components/world/minimap-view",
      "components/base/notification", "controls/dialog", "controls/field",
    ]) {
      const en = builtinTables.find(t => t.path === `${table}.en.strings.ts`);
      if (!en) throw new Error(`no built-in ${table} English table`);
      read(en.entries);
      const translated = builtinTables.find(t => t.path === `${table}.${isSimplifiedZh ? "zh-CN" : locale}.strings.ts`);
      if (translated) read(translated.entries);
    }
    if (isSimplifiedZh) for (const [key, value] of Object.entries(chinese)) messages.set(key, value);
    const path = `content/strings/game.${locale}.ts`;
    writeFileSync(join(dir, path), `import { file } from '@origingame/engine/author';\nexport default file.strings(${JSON.stringify({locale, entries: Object.fromEntries(messages)}, null, 2)});\n`);
    if (locale !== "en") written.push(path);
  }
  writeFileSync(join(dir, "src/locales.ts"), locales.map(l => `import "../content/strings/game.${l}.ts";`).join("\n") + "\n");
  if (choices.look !== undefined) {
    const look = `content/looks/${id}.ts`;
    mkdirSync(join(dir, "content/looks"), { recursive: true });
    writeFileSync(join(dir, look), `import { file } from "@origingame/engine/author";\nexport default file.look(${JSON.stringify({ extends: [choices.look], ...(choices.variant === undefined ? {} : {variant: choices.variant}) }, null, 2)});\n`);
    written.push(look);
  }
  // The UI is the project's, not the look's at runtime: og create pairs a look
  // with its default Style Kit (`@styles/<uiStyle>`) and seed colours, unless
  // overridden via `--ui <slug>` (or `--ui default` for the neutral pack).
  const lookStyle = choices.look === undefined ? undefined : readCatalogue(options.catalogue).find(s => s.slug === choices.look);
  const seeds = lookStyle?.uiSeeds;
  const explicitUi = options.choices?.ui;
  const uiStyle = explicitUi === "default" ? undefined : (choices.ui ?? lookStyle?.uiStyle);
  const uiEntries: string[] = [];
  if (uiStyle !== undefined && uiStyle !== "default") uiEntries.push(`    pack: ref(${JSON.stringify(`@styles/${uiStyle}`)}),`);
  if (seeds) uiEntries.push(`    seeds: ${JSON.stringify(seeds)},`);
  const uiBlock = uiEntries.length ? `  ui: {\n${uiEntries.join("\n")}\n  },\n` : "";
  const needsRef = choices.look !== undefined || (uiStyle !== undefined && uiStyle !== "default");
  const manifest = join(dir, "og-project.json");
  const metadata = JSON.parse(readFileSync(manifest, "utf8"));
  writeFileSync(manifest, `${JSON.stringify({ engine: metadata.engine }, null, 2)}\n`);
  writeFileSync(join(dir, "project.ts"), `import { defineProject${needsRef ? ", ref" : ""} } from "@origingame/engine/author";\n\nexport default defineProject({
  name: ${JSON.stringify(name)},
  id: ${JSON.stringify(id)},
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  screens: ${JSON.stringify(Object.fromEntries(["title", "playing", "paused", "settings"].map(name => [name, `0:show:${name}`])), null, 2)},
${choices.look === undefined ? "" : `  look: ref(${JSON.stringify(`base/looks/${id}`)}),\n`}${uiBlock}  publish: { probe: "player", out: "dist", gate: "none" },
  create: ${JSON.stringify(choices, null, 2)},
});\n`);
  const pkg = join(dir, "package.json");
  const data = JSON.parse(readFileSync(pkg, "utf8"));
  data.name = id;
  writeFileSync(pkg, `${JSON.stringify(data, null, 2)}\n`);
  return { dir, projectDir: dir, name, id, files: [...new Set(written)], choices, genrePointers: genrePointers(choices.genre) };
}

/** Resolves the target directory from CLI arguments identically for both `og create` and `packages/launcher`. */
export function resolveTargetDir(argv: readonly string[]): string {
  let dir: string | undefined, name: string | undefined, id: string | undefined;
  const valueFlags = new Set(["--name", "--id", "--premise", "--look", "--variant", "--ui", "--lang", "--engine", ...Object.keys(CREATION_CHOICES).map((k) => `--${k}`)]);
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i]!;
    if (valueFlags.has(a)) {
      const v = argv[++i];
      if (a === "--name") name = v;
      else if (a === "--id") id = v;
    } else if (!a.startsWith("-") && dir === undefined) {
      dir = a;
    }
  }
  return resolve(dir ?? id ?? (name ? slug(name) : "origin-game"));
}

const USAGE = `usage: create [dir] [--name "Name"] [--id slug] [--premise "one line"] [--form 2d|2.5d|3d] [--look slug] [--ui slug] [--force]

Writes an Origin Engine project (default: ./origin-game).
The create block configures the project's platform, input and languages.
Without a look, rendering uses the engine defaults, with no stylised art contract.
Only --look or explicit style words select stylisation; genres never do. --look none clears it.
With a look, project.ts pairs its default UI Style Kit (@styles/<slug>) and seed colours; pass
--ui <slug> to choose another kit (or --ui default for the neutral pack), or write your own
file.theme recipe (og api show file:theme). The project has no gameplay:
og api show <genre> --kind genre lists what a genre's games usually need.
  --form      2d, 2.5d or 3d: the world's form, the view one of the form's
  --genre --view --look --variant --ui --platform --input --players --lang --music
              creation choices; --lang en,zh accepts comma-separated tags. A look must
              draw the form; a variant must be one of the look's. --ui accepts default
              or a shipped Style Kit (${UI_STYLES.join(", ")}). --mood is refused:
              a look draws in its own mood (write mood "<word>" in the look file)
  --no-prompt accept inferred choices without prompting (it never prompts without a terminal)
  --force     overwrite skeleton files in a nonempty directory
  --json      print the created directory, identity, choices and file list as JSON; never prompt`;

const FIELDS = ["form", "genre", "view", "look", "variant", "ui", "platform", "input", "players", "lang", "music"] as const;

function main(argv: string[]): number {
  let dir: string | undefined, name: string | undefined, id: string | undefined, premise: string | undefined;
  let force = false, ask = true, asJson = false;
  let choices: Record<string, unknown> = {};
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i]!;
    const value = () => {
      const v = argv[++i];
      if (v === undefined) throw new Error(`${a} needs a value. ${USAGE}`);
      return v;
    };
    if (a === "--name") name = value();
    else if (a === "--id") id = value();
    else if (a === "--premise") premise = value();
    else if (a === "--engine") void value();
    else if (a === "--force") force = true;
    else if (a === "--no-prompt") ask = false;
    else if (a === "--json") asJson = true;
    else if (a === "--mood") throw new Error('--mood is no longer a creation choice: a look draws in its own mood (its preset\'s or variant\'s); to change it, write mood "<word>" in the game\'s look file');
    else if (a === "--ui") choices.ui = value();
    else if (a === "--look" || a === "--variant" || a === "--lang" || Object.keys(CREATION_CHOICES).some(key => a === `--${key}`)) choices[a.slice(2)] = a === "--lang" ? value().split(",") : value();
    else if (a === "-h" || a === "--help") { console.log(USAGE); return 0; }
    else if (a.startsWith("-")) throw new Error(`unknown option ${a}. ${USAGE}`);
    else if (dir === undefined) dir = a;
    else throw new Error(`one directory only, got '${dir}' and '${a}'`);
  }
  if (ask && !asJson && process.stdin.isTTY && process.stdout.isTTY && typeof globalThis.prompt === "function") {
    premise ??= globalThis.prompt("What is the game, in one line (genre, mood, setting)?") ?? "";
    for (const key of FIELDS) {
      if (choices[key] !== undefined) continue;
      const now = resolveCreationChoices(premise, parseCreationInput(choices));
      if (key === "view" && now.genre === FILM_GENRE) continue;
      const styles = readCatalogue();
      const variants = (styles.find(s => s.slug === now.look)?.variants ?? []).map(v => v.name);
      if (key === "variant" && !variants.length) continue;
      if (key !== "look" && key !== "lang" && key !== "variant" && key !== "ui" && CREATION_CHOICES[key].length === 1) {
        choices[key] = CREATION_CHOICES[key][0];
        continue;
      }
      const suggested = now[key];
      const values = key === "look" ? ["none (Realistic, engine default)", ...creationLooks()].join(", ") : key === "variant" ? `${variants.join(", ")} (empty: none)` : key === "ui" ? ["default", ...UI_STYLES].join(", ") : key === "lang" ? "comma-separated language tags" : key === "view" ? FORM_VIEWS[now.form].join(", ") : CREATION_CHOICES[key].join(", ");
      for (;;) {
        const answer = globalThis.prompt(`${key}: ${values}`, Array.isArray(suggested) ? suggested.join(",") : String(suggested ?? ""));
        if (answer === null) throw new Error("creation cancelled");
        if ((key === "variant" || key === "look" || key === "ui") && answer === "") break;
        try {
          const next = { ...choices, ...parseCreationInput({ [key]: key === "lang" ? answer.split(",") : answer }) };
          resolveCreationChoices(premise, parseCreationInput(next));
          choices = next;
          break;
        } catch (error) { console.error(error instanceof Error ? error.message : String(error)); }
      }
    }
  }
  const made = createProject({ dir: dir ?? id ?? (name ? slug(name) : "origin-game"), ...(name === undefined ? {} : { name }), ...(id === undefined ? {} : { id }), ...(premise === undefined ? {} : { premise }), choices: parseCreationInput(choices), force });
  if (asJson) { console.log(JSON.stringify({ ok: true, ...made })); return 0; }
  console.log(`Created ${made.name} (${made.id}) in ${relative(process.cwd(), made.dir) || "."}: ${made.files.length} files.\nThe engine pin is in og-project.json; name, look, UI colours and creation choices are in project.ts. Build the game with the engine API (og api show ${made.choices.genre} --kind genre lists what its genre usually needs), then run og check and og run .`);
  return 0;
}

if (import.meta.main) {
  try { process.exit(main(process.argv.slice(2))); }
  catch (e) {
    const error = e instanceof Error ? e.message : String(e);
    if (process.argv.includes("--json")) console.log(JSON.stringify({ ok: false, error }));
    else console.error(`create: ${error}`);
    process.exit(1);
  }
}
