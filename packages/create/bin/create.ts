#!/usr/bin/env bun
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { lookForms } from "./creation.ts";
import { CREATION_CHOICES, FILM_GENRE, FORM_VIEWS, formOf, inferCreationChoices, parseCreationInput, profileOf, readStringTables } from "./knowledge.ts";
import type { CreationChoices, CreationInput, View } from "./knowledge.ts";
import { fontPackFor } from "./languages.ts";
import type { FontPackLanguages } from "./languages.ts";
import { installKit, kitManifest } from "./kits.ts";

export { CREATION_CHOICES, CREATION_FIELDS, creationSchema, defaultView, FILM_GENRE, FORM_VIEWS, formOf, GENRE_VIEWS, inferCreationChoices, parseCreationInput } from "./knowledge.ts";
export type { CreationChoices, CreationInput, Form, Genre, View } from "./knowledge.ts";
export { creationCompat, creationDocument, lookForms, previewSlots } from "./creation.ts";
export type { CreationCompat, CreationDocument, PreviewFile, PreviewSlot } from "./creation.ts";
export { canonicalTag, fontPackFor, isRtl, localeScript } from "./languages.ts";
export type { FontPackLanguages, LocaleScript } from "./languages.ts";
export { PSEUDO_LOCALE, pseudoMessage, pseudoTable } from "./pseudo-locale.ts";
export { ART_KINDS, ART_RESOURCES, artBrief, authoredArt, colourName, MOODS, parsePalette, presetLook, profileOf, readLook, styleArtBriefs } from "./knowledge.ts";
export type { ArtBlocks, ArtBrief, ArtKind, ArtResource, ArtValue, AuthoredArt, BriefLook, BriefOptions, BriefPalette, BriefReference, BriefStyle, ImageParams, ModelParams, Mood, PaletteColour, ReadLookOptions, StyleArtBrief, StyleArtRequests } from "./knowledge.ts";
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
  readonly kit?: string;
  readonly og?: string;
}

export interface Created {
  readonly dir: string;
  readonly name: string;
  readonly id: string;
  readonly choices: CreationChoices;
  readonly files: readonly string[];
  readonly kit?: string;
}

export type Profile = "2d" | "3d";
export interface Style {
  readonly slug: string;
  readonly name: string;
  readonly category: string;
  readonly descriptor: string;
  readonly premise: Readonly<Record<string, string>>;
  readonly look: { readonly presetReady: boolean; readonly support: string; readonly profiles: readonly Profile[]; readonly views: readonly string[]; readonly mood: string; readonly missing: readonly string[] };
  readonly ui: string;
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
  if (!value || !Array.isArray(value.styles) || !Array.isArray(value.ui) || !value.categories
    || typeof value.artBibleTemplate !== "string"
    || Object.keys(value).some(key => !["about", "categories", "ui", "artBibleTemplate", "styles"].includes(key))) {
    throw new Error(`${file}: expected categories, ui, artBibleTemplate and styles, with no unknown fields`);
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
    ["pixel", /\bpixel(?:[- ]art)?\b|\b(?:8|16)[- ]?bit\b|像素/i],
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
    return inferCreationChoices(premise, { ...input, look: "none", ui: input.ui ?? "default" });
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
  return inferCreationChoices(premise, { ...asked, look: slug, ui: parseCreationInput({ ui: input.ui ?? style.ui }).ui! });
}

/** The font packs in `packs`: each directory with an extension.json, and its languages. */
function readPacks(packs: string): ({ dir: string } & FontPackLanguages)[] {
  return readdirSync(packs, { withFileTypes: true })
    .filter((e) => e.isDirectory() && existsSync(join(packs, e.name, "extension.json")))
    .map((e) => ({ dir: join(packs, e.name), ...(JSON.parse(readFileSync(join(packs, e.name, "extension.json"), "utf8")) as FontPackLanguages) }));
}

export function createProject(options: CreateOptions): Created {
  const kitInfo = options.kit === undefined ? undefined : kitManifest(options.kit);
  const inferredGenre = options.choices?.genre === undefined && options.kit !== undefined
    && (CREATION_CHOICES.genre as readonly string[]).includes(options.kit)
    ? { genre: options.kit as (typeof CREATION_CHOICES.genre)[number] }
    : {};
  const inferredKitShape = (() => {
    if (kitInfo === undefined || options.choices?.view !== undefined) return {};
    const prelim = inferCreationChoices(options.premise ?? "", { ...inferredGenre, ...options.choices });
    const form = options.choices?.form ?? (kitInfo.forms.includes(prelim.form) ? prelim.form : kitInfo.forms[0]!);
    const needForm = options.choices?.form === undefined && form !== prelim.form;
    const needView = Boolean(kitInfo.views?.length) && (prelim.view === undefined || !kitInfo.views!.includes(prelim.view));
    const view = needView ? (kitInfo.views!.find(v => formOf(v as View) === form) as View | undefined) : undefined;
    return { ...(needForm ? { form } : {}), ...(view !== undefined ? { view } : {}) };
  })();
  const choices = resolveCreationChoices(options.premise ?? "", {
    ...inferredGenre, ...inferredKitShape, ...options.choices, ...(options.look === undefined ? {} : { look: options.look }),
  }, options.catalogue);
  if (kitInfo !== undefined) {
    if (!kitInfo.forms.includes(choices.form)) {
      throw new Error(`kit ${kitInfo.name} does not support ${choices.form}; choose ${kitInfo.forms.join(", ")}`);
    }
    if (kitInfo.views?.length && options.choices?.view !== undefined && !kitInfo.views.includes(options.choices.view)) {
      throw new Error(`kit ${kitInfo.name} does not support view ${options.choices.view}; choose ${kitInfo.views.join(", ")}`);
    }
  }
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
  // One shell for every genre: only its identity, device defaults and locale tables differ.
  const config = "src/shell-config.ts";
  writeFileSync(join(dir, config), `// Creation choices configure the shell here; changing project.ts alone does not regenerate code.\nexport const shellConfig = ${JSON.stringify({ name, platform: choices.platform, input: choices.input, lang: choices.lang, genre: choices.genre, languageNames: Object.fromEntries(choices.lang.map((l) => [l, new Intl.DisplayNames([l], { type: "language" }).of(l) ?? l])) }, null, 2)};\n`);
  const locales = [...new Set(["en", ...choices.lang])];
  const english = readStringTables(template).find(t => t.id === "base/strings/shell.en");
  if (!english) throw new Error("scaffold has no base/strings/shell.en table");
  const builtinTables = readStringTables(template, true);
  const chinese: Record<string, string> = {
    "shell.pause": "暂停", "shell.general": "通用", "shell.volume": "主音量", "shell.textScale": "文字大小",
    "shell.reducedMotion": "减少动态效果", "shell.language": "语言", "shell.saved": "进度已保存",
    "shell.failed": "未能完成请求，请重试。", "shell.busy": "请稍候…",
    "shell.volume.about": "整个游戏的音量。", "shell.textScale.about": "放大所有菜单和字幕文字。",
    "shell.reducedMotion.about": "缩短过渡并关闭游玩不需要的动态效果。", "shell.language.about": "菜单和文本使用的语言。",
    "shell.quitToMenu": "返回主菜单？", "shell.quitToMenu.about": "上次存档之后的进度将会丢失。", "shell.quitToMenu.confirm": "返回主菜单",
    "shell.cancel": "取消", "shell.tip": "在 content/strings 中修改这条提示。",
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
      "screens/title", "screens/main-menu", "screens/pause", "screens/settings",
      "screens/save-load", "screens/confirm", "screens/loading", "screens/controls", "screens/credits",
      "screens/results", "screens/game-over",
      "screens/flow-screen", "screens/flow-choices", "screens/flow-chart", "screens/flow-chapters", "screens/flow-gallery",
      "components/panels/node-graph",
      "components/hud/touch-controls", "components/hud/stat-bar", "components/hud/ammo-counter",
      "components/hud/crosshair", "components/hud/quest-tracker", "components/hud/combo",
      "components/panels/backpack", "components/panels/conversation",
      "components/world/world", "components/world/minimap-view",
      "components/shooter/shooter", "components/rpg/rpg",
    ]) {
      const en = builtinTables.find(t => t.path === `${table}.en.strings.ts`);
      if (!en) throw new Error(`no built-in ${table} English table`);
      read(en.entries);
      const translated = builtinTables.find(t => t.path === `${table}.${isSimplifiedZh ? "zh-CN" : locale}.strings.ts`);
      if (translated) read(translated.entries);
    }
    if (isSimplifiedZh) for (const [key, value] of Object.entries(chinese)) messages.set(key, value);
    const path = `content/strings/shell.${locale}.ts`;
    writeFileSync(join(dir, path), `import { file } from '@origingame/engine/author';\nexport default file.strings(${JSON.stringify({locale, entries: Object.fromEntries(messages)}, null, 2)});\n`);
    if (locale !== "en") written.push(path);
  }
  writeFileSync(join(dir, "src/shell-locales.ts"), locales.map(l => `import "../content/strings/shell.${l}.ts";`).join("\n") + "\n");
  if (choices.look !== undefined) {
    const look = `content/looks/${id}.ts`;
    mkdirSync(join(dir, "content/looks"), { recursive: true });
    writeFileSync(join(dir, look), `import { file } from "@origingame/engine/author";\nexport default file.look(${JSON.stringify({ extends: [choices.look], ...(choices.variant === undefined ? {} : {variant: choices.variant}) }, null, 2)});\n`);
    written.push(look);
  }
  // The UI is the project's, not the look's: the chosen pack (none for the
  // default) and the look's seed colours, so the pack matches the scene.
  const seeds = choices.look === undefined ? undefined : readCatalogue(options.catalogue).find(s => s.slug === choices.look)?.uiSeeds;
  const ui = { ...(choices.ui === "default" ? {} : { pack: `@themes/${choices.ui}` }), ...(seeds ? { seeds } : {}) };
  const manifest = join(dir, "og-project.json");
  const metadata = JSON.parse(readFileSync(manifest, "utf8"));
  writeFileSync(manifest, `${JSON.stringify({ engine: metadata.engine }, null, 2)}\n`);
  writeFileSync(join(dir, "project.ts"), `import { defineProject${choices.look === undefined ? "" : ", ref"} } from "@origingame/engine/author";\n\nexport default defineProject({
  name: ${JSON.stringify(name)},
  id: ${JSON.stringify(id)},
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  screens: ${JSON.stringify(Object.fromEntries(["title", "menu", "playing", "paused", "settings", "controls", "credits"].map(name => [name, `0:shell_show:${name}`])), null, 2)},
${choices.look === undefined ? "" : `  look: ref(${JSON.stringify(`base/looks/${id}`)}),\n`}${Object.keys(ui).length ? `  ui: ${JSON.stringify(ui, null, 2)},\n` : ""}  publish: { probe: "player", out: "dist" },
  create: ${JSON.stringify(choices, null, 2)},
});\n`);
  const pkg = join(dir, "package.json");
  const data = JSON.parse(readFileSync(pkg, "utf8"));
  data.name = id;
  writeFileSync(pkg, `${JSON.stringify(data, null, 2)}\n`);
  if (options.kit !== undefined) {
    const installed = installKit({ name: options.kit, project: dir, ...(options.force === undefined ? {} : { force: options.force }), ...(options.og === undefined ? {} : { og: options.og }) });
    written.push(...installed.files);
  }
  return { dir, name, id, files: [...new Set(written)], choices, ...(options.kit === undefined ? {} : { kit: options.kit }) };
}

const USAGE = `usage: create [dir] [--name "Name"] [--id slug] [--premise "one line"] [--form 2d|2.5d|3d] [--look slug] [--kit name] [--force]

Writes an Origin Engine project with a connected menu shell (default: ./origin-game).
The create block configures the shell's platform, input and languages.
Without a look, rendering and UI use the engine defaults, with no stylised art contract.
Only --look or explicit style words select stylisation; genres never do. --look none clears it.
The optional look, variant and UI configure presentation. Only an explicit --kit adds gameplay.
  --form      2d, 2.5d or 3d: the world's form, the view one of the form's
  --kit       install a project-owned gameplay kit after the generic shell;
              list names and compatible forms with og api list --kind kit
  --genre --view --look --variant --ui --platform --input --players --lang --music
              creation choices; --lang en,zh accepts comma-separated tags. A look must
              draw the form; a variant must be one of the look's. --mood is refused:
              a look draws in its own mood (write mood "<word>" in the look file)
  --no-prompt accept inferred choices without prompting (it never prompts without a terminal)
  --force     overwrite skeleton files in a nonempty directory
  --json      print the created directory, identity, choices and file list as JSON; never prompt`;

const FIELDS = ["form", "genre", "view", "look", "variant", "ui", "platform", "input", "players", "lang", "music"] as const;

function main(argv: string[]): number {
  let dir: string | undefined, name: string | undefined, id: string | undefined, premise: string | undefined, kit: string | undefined;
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
    else if (a === "--kit") kit = value();
    else if (a === "--force") force = true;
    else if (a === "--no-prompt") ask = false;
    else if (a === "--json") asJson = true;
    else if (a === "--mood") throw new Error('--mood is no longer a creation choice: a look draws in its own mood (its preset\'s or variant\'s); to change it, write mood "<word>" in the game\'s look file');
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
      if (key !== "look" && key !== "lang" && key !== "variant" && CREATION_CHOICES[key].length === 1) {
        choices[key] = CREATION_CHOICES[key][0];
        continue;
      }
      const suggested = now[key];
      const values = key === "look" ? ["none (Realistic, engine default)", ...creationLooks()].join(", ") : key === "variant" ? `${variants.join(", ")} (empty: none)` : key === "lang" ? "comma-separated language tags" : key === "view" ? FORM_VIEWS[now.form].join(", ") : CREATION_CHOICES[key].join(", ");
      for (;;) {
        const answer = globalThis.prompt(`${key}: ${values}`, Array.isArray(suggested) ? suggested.join(",") : String(suggested ?? ""));
        if (answer === null) throw new Error("creation cancelled");
        if ((key === "variant" || key === "look") && answer === "") break;
        try {
          const next = { ...choices, ...parseCreationInput({ [key]: key === "lang" ? answer.split(",") : answer }) };
          resolveCreationChoices(premise, parseCreationInput(next));
          choices = next;
          break;
        } catch (error) { console.error(error instanceof Error ? error.message : String(error)); }
      }
    }
  }
  const made = createProject({ dir: dir ?? id ?? (name ? slug(name) : "origin-game"), ...(name === undefined ? {} : { name }), ...(id === undefined ? {} : { id }), ...(premise === undefined ? {} : { premise }), ...(kit === undefined ? {} : { kit }), choices: parseCreationInput(choices), force });
  if (asJson) { console.log(JSON.stringify({ ok: true, ...made })); return 0; }
  console.log(`Created ${made.name} (${made.id}) in ${relative(process.cwd(), made.dir) || "."}: ${made.files.length} files.\nThe engine pin is in og-project.json; name, look, UI and creation choices are in project.ts. ${made.kit === undefined ? "Build the game with the engine API" : `Edit the project-owned ${made.kit} kit`}, then run og check and og run .`);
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
