import { existsSync, readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { readOgJson } from "./project-output.ts";
import { parsePalette } from "./brief-colour.ts";
import { ART_RESOURCES, MOODS, type ArtBlocks, type ArtValue, type AuthoredArt, type BriefLook, type BriefPalette, type BriefStyle, type Mood } from "./brief-types.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
/** The package root: packages/knowledge, or the engine package's knowledge/. */
const PKG = join(HERE, "..");

/** Built-in look preset slugs synced with `templates/looks/` and `looks/catalogue.json`. */
export const BUILTIN_LOOK_SLUGS = [
  "anime",
  "cartoon",
  "cinematic",
  "ink-comic",
  "low-poly",
  "neon",
  "pixel",
  "realistic-indoor",
  "realistic-outdoor",
  "retro-handheld",
  "watercolor",
] as const;

/**
 * The profile a creation form draws in (project.ts's `create.form`):
 * `2d` is the 2D profile; `2.5d`, `3d` or no form the 3D one.
 */
export function profileOf(form: string | undefined): "2d" | "3d" {
  return form === "2d" ? "2d" : "3d";
}

/** Use the same restricted bootstrap as cook. This script also runs mounted
 * on its own, so only the installed og executable (or OG_BIN) is required. */
export function checkedProject(dir: string) {
  const abs = resolve(dir);
  const raw = process.env.OG_PRELOADED_PROJECT_JSON;
  if (raw) {
    try {
      const parsed = JSON.parse(raw) as {
        root?: string;
        data?: {
          startup: { look?: string; profile: "2d" | "3d" };
          input: { create?: { music?: string; genre?: string } };
        };
      };
      if (parsed.root && resolve(parsed.root) === abs && parsed.data) {
        return parsed.data;
      }
    } catch {
      // Fall through to live `og inspect project` on malformed env.
    }
  }
  const result = spawnSync(process.env.OG_BIN || "og", ["inspect", "project", "--project", abs, "--json"], { encoding: "utf8" });
  return readOgJson<{
    startup: { look?: string; profile: "2d" | "3d" };
    input: { create?: { music?: string; genre?: string } };
  }>(result);
}

/** The first of `candidates` that exists. */
function first(candidates: readonly string[]): string | undefined {
  return candidates.find((c) => existsSync(c));
}

/**
 * The look presets the package carries, flattened by og-cook's look step
 * (its `look::preset_documents`, written by `og api gen`): `<slug>.json`
 * holds the preset as a game's look asking for each of its variants in each
 * mood, `moods.json` each mood under a look that reaches no preset, and
 * `palettes.json` the built-in palettes.
 */
export function presetsDir(): string {
  return join(PKG, "presets");
}

/** The style catalogue the package carries. */
export function catalogueFile(): string {
  const file = join(PKG, "looks", "catalogue.json");
  if (!existsSync(file)) throw new Error(`no style catalogue next to ${PKG}: expected looks/catalogue.json`);
  return file;
}

/** One field's values as written: a quoted string, a number, `true` or `false`, or another word. */
type Written = string | number | boolean;

const LIST_FIELDS = new Set(["spriteSizes", "accents"]);

/** A field's value as the brief reads it from its values as written: a list field or several values a list of numbers (else their words joined), one value itself. */
function valueOf(field: string, values: readonly Written[]): ArtValue {
  const numbers = values.every((v) => typeof v === "number");
  if (LIST_FIELDS.has(field) || values.length !== 1) return numbers ? (values as number[]) : values.map(String).join(" ");
  return values[0]!;
}

/** One look of the presets' JSON (og-cook's `look_json`): its blocks' fields as written. */
interface PresetLookJson {
  readonly mood: Mood | null;
  readonly variant: string | null;
  readonly blocks: Readonly<Record<string, Readonly<Record<string, readonly Written[]>>>>;
}

/** The looks a presets file holds, each with the variant and mood a game's look asked for. */
interface PresetFile {
  readonly looks: readonly { readonly variant: string | null; readonly mood: Mood | null; readonly look: PresetLookJson }[];
}

function readJson<T>(path: string, what: string): T {
  if (!existsSync(path)) throw new Error(`${what}: no ${path}`);
  return JSON.parse(readFileSync(path, "utf8")) as T;
}

type CookedPalettes = Readonly<Record<string, { readonly format: "hex" | "gpl"; readonly text: string }>>;

/** A palette already resolved by cook, or a generated built-in preset palette. */
function readPalette(handle: string, from: BriefPalette["from"], palettes: CookedPalettes | null, presets: string): BriefPalette {
  if (palettes !== null) {
    const palette = palettes[handle];
    if (!palette) throw new Error(`the checked look report has no palette ${handle}; check the look's palette declaration; og dev, run, build and test refresh the report automatically`);
    return { id: handle, from, colours: parsePalette(`palette.${palette.format}`, palette.text) };
  }
  if (handle.startsWith("@palettes/")) {
    const builtIn = readJson<{ palettes: Record<string, string> }>(join(presets, "palettes.json"), "the built-in palettes").palettes;
    const name = handle.slice("@palettes/".length);
    if (builtIn[name] === undefined) throw new Error(`"${handle}" is not one of the engine's built-in palettes (${Object.keys(builtIn).join(", ")})`);
    return { id: handle, from, colours: parsePalette(name, builtIn[name]!) };
  }
  throw new Error(`preset palette ${handle} is not built in`);
}

function readStyle(slug: string | null, variant: string | null, catalogue: string): { style: BriefStyle | null; preview?: string } {
  if (slug === null) return { style: null };
  const value = JSON.parse(readFileSync(catalogue, "utf8"));
  if (!Array.isArray(value?.styles)) throw new Error(`${catalogue}: expected styles: [...]`);
  const styles = value.styles as BriefStyle[];
  const entry = styles.find((s) => s.slug === slug) ?? null;
  if (!entry) return { style: null };
  // A variant's text stands in for the style's: the brief and the critic read the variant.
  const v = variant === null ? undefined : entry.variants?.find((x) => x.name === variant);
  const style: BriefStyle = v
    ? { ...entry, name: v.title, descriptor: v.descriptor, palette: v.palette, assets: v.assets, artBible: v.artBible, look: { ...entry.look, mood: v.mood, authored: v.authored ?? [] } }
    : entry;
  // The preview pictures the preset; a variant's palette and grid differ, so it has none to pass on.
  if (v) return { style };
  const root = dirname(dirname(catalogue));
  const preview = first([join(root, style.preview), join(PKG, style.preview)]);
  return { style, ...(preview ? { preview } : {}) };
}

/** The flattened look as the brief reads it. */
function briefLook(blocks: Map<string, Map<string, ArtValue>>, preset: string | null, variant: string | null, mood: Mood | null, palettes: CookedPalettes | null, presets: string, catalogue: string, profile: "2d" | "3d" | undefined): BriefLook {
  const art: Record<string, Record<string, ArtValue>> = {};
  for (const r of ART_RESOURCES) {
    const fields = blocks.get(r);
    if (fields && fields.size > 0) art[r] = Object.fromEntries(fields);
  }
  const own = blocks.get("ArtPalette")?.get("colors");
  const frame = blocks.get("Stylise")?.get("palette");
  const palette =
    typeof own === "string" && own !== "" ? readPalette(own, "ArtPalette.colors", palettes, presets) : typeof frame === "string" && frame !== "" ? readPalette(frame, "Stylise.palette", palettes, presets) : null;
  const { style, preview } = readStyle(preset, variant, catalogue);
  return { extends: preset, art: art as ArtBlocks, variant, palette, style, mood: mood ?? style?.look.mood ?? null, ...(profile ? { profile } : {}), ...(preview ? { preview } : {}) };
}

export interface ReadLookOptions {
  /** The style catalogue; the package's own when omitted. */
  readonly catalogue?: string;
  /** The flattened presets' directory (`presetsDir`); the package's own when omitted. */
  readonly presets?: string;
  /** For `presetLook`: the mood a game would ask of the preset; unset, its own. */
  readonly mood?: Mood;
  /** For `presetLook`: the variant of the preset a game would ask for; unset, the preset itself. */
  readonly variant?: string;
}

/**
 * Without a look, return the checked project's profile and an empty contract.
 * With a look, read the last successful cook's checked .og/cook/look.json.
 * Platform tooling prepares it after creation; dev/run/build/test refresh it after edits.
 * No content source is parsed or evaluated here. Requires og (or OG_BIN) for
 * restricted project bootstrap; throws on missing/failed/mismatched cook.
 */
export function readLook(projectDir: string, options: ReadLookOptions = {}): BriefLook {
  const dir = resolve(projectDir);
  const { look, profile } = checkedProject(dir).startup;
  if (look === undefined) return { extends: null, art: {}, style: null, palette: null, mood: null, profile };
  const report = readJson<{ id: string; profile: "2d" | "3d"; preset: string | null; look: PresetLookJson; palettes: CookedPalettes; fingerprints: Record<string, string> }>(join(dir, ".og/cook/look.json"), "project content is not cooked yet: run `og cook` once, then this again");
  if (!report.fingerprints || Object.keys(report.fingerprints).length === 0) throw new Error("look report lacks checked inputs; og dev, run, build and test refresh it automatically");
  for (const [file, hash] of Object.entries(report.fingerprints)) {
    let current: string;
    try { current = `sha384-${createHash("sha384").update(readFileSync(join(dir, file))).digest("base64")}`; }
    catch { throw new Error(`${file}: look dependency missing; restore the source before preparing the project`); }
    if (current !== hash) throw new Error(`${file}: look report is stale; og dev, run, build and test refresh it automatically`);
  }
  if (report.id !== look || report.profile !== profile) throw new Error("project differs from its checked look report; og dev, run, build and test refresh it automatically");
  return briefLook(blocksOf(report.look), report.preset, report.look.variant, report.look.mood, report.palettes, options.presets ?? presetsDir(), options.catalogue ?? catalogueFile(), profile);
}

function blocksOf(look: PresetLookJson): Map<string, Map<string, ArtValue>> {
  return new Map(Object.entries(look.blocks).map(([name, fields]) => [name, new Map(Object.entries(fields).map(([k, values]) => [k, valueOf(k, values)]))]));
}

/** The look of a project whose frame is given with the request: the frame shows the world, so nothing cooked is read. */
export function frameLook(projectDir: string): BriefLook {
  return { extends: null, art: {}, style: null, palette: null, mood: null, profile: checkedProject(resolve(projectDir)).startup.profile };
}

/** A preset's look alone (`presetLook("pixel")`), for a game not written yet, in its own mood or the one `options.mood` asks, as the preset or the variant `options.variant` asks; its profile is the style's only one, else unset. */
export function presetLook(slug: string, options: ReadLookOptions = {}): BriefLook {
  const presets = options.presets ?? presetsDir();
  if (!existsSync(join(presets, `${slug}.json`))) throw new Error(`no look preset '${slug}' in ${presets}`);
  if (options.mood !== undefined && !(MOODS as readonly string[]).includes(options.mood)) throw new Error(`mood '${options.mood}': one of ${MOODS.join(", ")}`);
  const file = readJson<PresetFile>(join(presets, `${slug}.json`), `the preset ${slug}`);
  const entry = file.looks.find((l) => l.variant === (options.variant ?? null) && l.mood === (options.mood ?? null));
  if (!entry) throw new Error(`no checked ${slug} preset for variant ${options.variant ?? "none"} and mood ${options.mood ?? "own"}`);
  const look = briefLook(blocksOf(entry.look), slug, entry.look.variant, entry.look.mood, null, presets, options.catalogue ?? catalogueFile(), undefined);
  const profiles = look.style?.look.profiles ?? [];
  return profiles.length === 1 ? { ...look, profile: profiles[0]! } : look;
}

/**
 * The art a `content` style needs made for it (the catalogue's
 * `look.authored`): each kind with what the art must be. Request each one
 * the game needs through `artBrief` with that kind, whose prompt then asks
 * for exactly that art; empty for a style whose look the engine draws whole.
 */
export function authoredArt(look: BriefLook): readonly AuthoredArt[] {
  return look.style?.look.authored ?? [];
}
