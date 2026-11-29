// Ordinary project identity. The launcher and node tools share this reader;
// no TS execution, generated projection, hashes or source-format detection.
import { readFileSync } from "node:fs";
import { join } from "node:path";

export const METADATA = "og-project.json";
export type ProjectErrorCode = "project_metadata_invalid" | "no_pin";
export class ProjectMetadataError extends Error {
  readonly retryable = false;
  readonly code: ProjectErrorCode;
  constructor(code: ProjectErrorCode, message: string) { super(message); this.code = code; }
}
export interface ProjectMetadata {
  readonly engine: string;
  readonly name: string;
  readonly look?: string | { readonly $ogRef: string };
  /** The UI's pack and seed colours, independent of the look; absent, the default pack. */
  readonly ui?: {
    readonly pack?: string | { readonly $ogRef: string };
    readonly seeds?: Readonly<Record<string, string>>;
  };
}
/** og-bundle's UI_SEEDS: the seeds `ui.seeds` may name. */
const UI_SEEDS = ["primary", "accent", "neutral", "danger", "warn", "success", "info", "team"];
const invalid = (message: string): never => { throw new ProjectMetadataError("project_metadata_invalid", `og-project.json: ${message}`); };

export function parseProjectMetadata(text: string): ProjectMetadata {
  let value: unknown;
  try { value = JSON.parse(text); } catch (e) { return invalid((e as Error).message); }
  if (typeof value !== "object" || value === null || Array.isArray(value)) return invalid("expected an object");
  const v = value as Record<string, unknown>;
  if (typeof v.engine !== "string" || !/^\d+\.\d+\.\d+$/.test(v.engine)) {
    throw new ProjectMetadataError("no_pin", "og-project.json: engine must name a concrete engine version");
  }
  if (Object.keys(v).some((key) => !["engine", "name", "look", "ui"].includes(key))) invalid("unknown project field");
  if (typeof v.name !== "string" || !v.name) invalid("name must not be empty");
  if (Object.hasOwn(v, "look")) {
    const look = v.look;
    if (typeof look === "string") {
      if (!look) invalid("look must not be empty");
    } else if (typeof look !== "object" || look === null || Array.isArray(look)
      || Object.keys(look).length !== 1 || !("$ogRef" in look)
      || typeof look.$ogRef !== "string" || !look.$ogRef) invalid("look must be a preset string or {$ogRef: content ID}");
  }
  if (Object.hasOwn(v, "ui")) {
    const ui = v.ui;
    if (typeof ui !== "object" || ui === null || Array.isArray(ui)) return invalid("ui must be an object {pack?, seeds?}");
    const u = ui as Record<string, unknown>;
    if (Object.keys(u).some((key) => !["pack", "seeds"].includes(key))) invalid("unknown ui field");
    // As og-cook's Metadata::parse: a ui without a pack and with no seeds (absent or {}) says nothing.
    const noSeeds = !Object.hasOwn(u, "seeds") || (typeof u.seeds === "object" && u.seeds !== null && !Array.isArray(u.seeds) && Object.keys(u.seeds).length === 0);
    if (!Object.hasOwn(u, "pack") && noSeeds) invalid("ui names neither a pack nor seeds: leave it out for the default pack");
    if (Object.hasOwn(u, "pack")) {
      const pack = u.pack;
      if (typeof pack === "string") {
        if (!/^@(themes|styles)\/[a-z0-9]+(-[a-z0-9]+)*$/.test(pack)) invalid(`ui.pack '${pack}': expected @themes/<slug>, @styles/<slug> or a {$ogRef} to a pack`);
      } else if (typeof pack !== "object" || pack === null || Array.isArray(pack)
        || Object.keys(pack).length !== 1 || !("$ogRef" in pack)
        || typeof pack.$ogRef !== "string" || !pack.$ogRef) invalid("ui.pack must be @themes/<slug>, @styles/<slug> or {$ogRef: content ID}");
    }
    if (Object.hasOwn(u, "seeds")) {
      const seeds = u.seeds;
      if (typeof seeds !== "object" || seeds === null || Array.isArray(seeds)) return invalid("ui.seeds must be an object of #rrggbb colours");
      for (const [name, hex] of Object.entries(seeds)) {
        if (!UI_SEEDS.includes(name)) invalid(`ui.seeds.${name}: not a seed; one of ${UI_SEEDS.join(", ")}`);
        if (typeof hex !== "string" || !/^#[0-9a-fA-F]{6}$/.test(hex)) invalid(`ui.seeds.${name}: expected #rrggbb`);
      }
    }
  }
  return v as unknown as ProjectMetadata;
}

export function readProjectMetadata(root: string): ProjectMetadata {
  try { return parseProjectMetadata(readFileSync(join(root, METADATA), "utf8")); }
  catch (e) {
    if (e instanceof ProjectMetadataError) throw e;
    return invalid((e as Error).message);
  }
}
