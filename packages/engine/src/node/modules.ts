// Async modular WASM capability discovery and file-backed loader for non-browser
// hosts (`og build` probe, `og explore`, cross-host tests). Zero synchronous XHR
// and zero Binaryen `wasm-split` placeholder tables.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { decodeBundleManifest, MANIFEST_FILE } from "../bundle-manifest.ts";
import {
  instantiateCapability,
  isCapabilityName,
  type CapabilityHost,
  type CapabilityName,
} from "../web/capabilities.ts";

/**
 * File-backed async {@link CapabilityHost} reading `og-cap-<name>.wasm` from
 * `<dir>/capabilities/` (and `<dir>/../av1/og-cap-av1.wasm` for AV1).
 */
export function fileCapabilityHost(dir: string, required: readonly CapabilityName[] = []): CapabilityHost {
  const listing = join(dir, "capabilities", "capabilities.json");
  const listed = existsSync(listing)
    ? (JSON.parse(readFileSync(listing, "utf8")) as Record<string, { file: string }>)
    : {};
  return {
    required,
    async load(name: CapabilityName) {
      const entry = listed[name];
      const candidates = [
        ...(entry ? [join(dir, "capabilities", entry.file), join(dir, entry.file)] : []),
        join(dir, "capabilities", `og-cap-${name}.wasm`),
        ...(name === "av1" ? [join(dir, "..", "av1", "og-cap-av1.wasm")] : []),
      ];
      const file = candidates.find((p) => existsSync(p));
      if (!file) {
        throw new Error(`capability '${name}' wasm not found under ${join(dir, "capabilities")}`);
      }
      const bytes = new Uint8Array(readFileSync(file));
      return instantiateCapability(name, bytes);
    },
  };
}

/** Maps a legacy or domain module tag onto one of the 6 canonical WASM capabilities. */
export function toCapabilityName(tag: string): CapabilityName | null {
  if (isCapabilityName(tag)) return tag;
  switch (tag) {
    case "destruction3d":
      return "physics3d";
    case "ai":
      return "nav";
    case "shape":
    case "worldgen":
    case "world3d":
      return "procgen";
    case "video":
      return "av1";
    default:
      return null;
  }
}

interface Bindings {
  splits: Readonly<Record<string, readonly string[]>>;
  components: { name: string; split?: readonly string[] }[];
  resources: { name: string; split?: readonly string[] }[];
  events: { name: string; split?: readonly string[] }[];
}
const SOURCES = /\.(ts|tsx|mts|js|mjs|svelte|html)$/;
const SKIP = new Set(["node_modules", "cooked", "dist", "og-out", ".og", ".git"]);

/**
 * The engine modules opening a cooked bundle needs: its binary manifest's
 * top-level `modules` list (the boot scene's, og-cook's pipeline/needs.rs);
 * none when empty.
 */
export function cookedModules(cooked: string): string[] {
  const report = join(cooked, "../.og/cook/delivery.json");
  const delivery: Array<{ directory: string; boot: boolean }> = existsSync(report) ? JSON.parse(readFileSync(report, "utf8")) : [];
  const listings = delivery.length ? delivery.filter((p) => p.boot).map((p) => join(cooked, p.directory, MANIFEST_FILE)) : [join(cooked, MANIFEST_FILE)];
  return [...new Set(listings.flatMap((listing) => {
    if (!existsSync(listing)) return [];
    return [...decodeBundleManifest(new Uint8Array(readFileSync(listing))).modules];
  }))].sort();
}

/** Whether a cooked bundle's project profile is 2D (`profile === "2d"` in `bundle.ogb`). */
function is2dProfile(cooked: string): boolean {
  const listing = join(cooked, MANIFEST_FILE);
  if (!existsSync(listing)) return false;
  return decodeBundleManifest(new Uint8Array(readFileSync(listing))).profile === "2d";
}

/** The words after which a `/` starts a regular expression, not a division. */
const BEFORE_REGEX = new Set(["return", "typeof", "instanceof", "in", "of", "new", "delete", "void", "throw", "case", "do", "else", "yield", "await"]);

/**
 * JS/TS source without its comments and regular expression literals (each
 * a space), its strings and template literals kept (a template's `${…}` is
 * code again): a `"` or a `//` inside a regular expression opens no string
 * or comment. A `/` starts a regular expression where an operand is due
 * (after an operator, an opening bracket, a keyword, or nothing; never
 * after `<`, which is a JSX or HTML closing tag's); one that does not close
 * on its line was a division.
 */
function stripComments(text: string): string {
  let out = "";
  let at = 0;
  /** Code from `at` to the end, or to the `}` closing a template's `${` (`nested`). */
  const code = (nested: boolean): void => {
    let depth = 0;
    let last = "";
    while (at < text.length) {
      const c = text[at]!;
      const next = text[at + 1];
      if (c === "/" && next === "/") {
        while (at < text.length && text[at] !== "\n") at++;
        out += " ";
      } else if (c === "/" && next === "*") {
        const end = text.indexOf("*/", at + 2);
        at = end < 0 ? text.length : end + 2;
        out += " ";
      } else if (c === '"' || c === "'") {
        const from = at++;
        while (at < text.length && text[at] !== c && text[at] !== "\n") at += text[at] === "\\" ? 2 : 1;
        at++;
        out += text.slice(from, at);
        last = c;
      } else if (c === "`") {
        out += text[at++];
        while (at < text.length && text[at] !== "`") {
          if (text[at] === "\\") {
            out += text.slice(at, at + 2);
            at += 2;
          } else if (text[at] === "$" && text[at + 1] === "{") {
            out += "${";
            at += 2;
            code(true);
          } else out += text[at++];
        }
        if (at < text.length) out += text[at++];
        last = "`";
      } else if (c === "/" && (last === "" || /[(,=:[!&|?{};+\-*%>~^]/.test(last) || BEFORE_REGEX.has(last))) {
        let i = at + 1;
        let inClass = false;
        while (i < text.length && text[i] !== "\n" && (inClass || text[i] !== "/")) {
          if (text[i] === "\\") i++;
          else if (text[i] === "[") inClass = true;
          else if (text[i] === "]") inClass = false;
          i++;
        }
        if (text[i] === "/") {
          at = i + 1;
          while (at < text.length && /[a-z]/.test(text[at]!)) at++;
          out += " ";
          last = ")";
        } else {
          out += c;
          at++;
          last = c;
        }
      } else {
        if (nested && c === "{") depth++;
        if (nested && c === "}" && depth-- === 0) {
          out += c;
          at++;
          return;
        }
        out += c;
        at++;
        // The last token: a word (a keyword, or an operand), or one punctuation character.
        if (/[A-Za-z0-9_$]/.test(c)) last = /[A-Za-z0-9_$]/.test(text[at - 2] ?? "") ? last + c : c;
        else if (!/\s/.test(c)) last = c;
      }
    }
  };
  code(false);
  return out;
}

/** Procedural modelling calls on `og.render` that live in the `shape` split module. */
const SHAPE_RENDER_CALL = /\bog\.render\.(?:(?:shape|extrude|lathe|polyhedron|icosahedron|dodecahedron|octahedron|tetrahedron|sweep|csg)Geometry|mergeGeometries)\b/;

/**
 * The split modules a project references (og-build.json `modules`): those
 * its boot content needs as the cook recorded them ({@link cookedModules}),
 * and those whose IDL module's members its code names (`og.RigidBody`,
 * `og.physics.castRay`; bindings.json `splits` and each record's `split`),
 * resolving `physics` to the simulation of the project's profile and
 * `destruction` to `destruction2d` or `destruction3d` by the calls made (a
 * 2D call, `og.destruction.carve2d`, is destruction2d's), or, named by
 * neither a call nor a record, by the profile. When `reachedFiles` (the
 * bundler's import graph) is given, only those project files are scanned;
 * otherwise the project's source tree is walked. Comments and regular
 * expressions are left out ({@link stripComments}), so a commented-out
 * reference prefetches nothing.
 */
export function referencedModules(project: string, bindings: Bindings, reachedFiles?: readonly string[]): string[] {
  const records = new Map<string, readonly string[]>();
  for (const r of [...bindings.components, ...bindings.resources, ...bindings.events]) if (r.split) records.set(r.name, r.split);
  const cooked = join(project, "cooked");
  const found = new Set<string>(cookedModules(cooked));
  const scan = (path: string) => {
    const text = stripComments(readFileSync(path, "utf8"));
    for (const m of text.matchAll(/\bog\.([a-z][A-Za-z0-9]*)\.([A-Za-z0-9_]*)/g)) {
      for (const o of bindings.splits[m[1]!] ?? []) found.add(o);
      // og.destruction's 2D calls (carve2d, cell2d, …) are destruction2d's, the rest destruction3d's.
      if (m[1] === "destruction") found.add(m[2]!.endsWith("2d") ? "destruction2d" : "destruction3d");
    }
    for (const m of text.matchAll(/\bog\.([A-Z][A-Za-z0-9]*)\b/g)) for (const o of records.get(m[1]!) ?? []) found.add(o);
    if (SHAPE_RENDER_CALL.test(text)) found.add("shape");
  };
  if (reachedFiles) {
    const prefix = project.endsWith("/") || project.endsWith("\\") ? project : `${project}/`;
    const prefixWin = `${project}\\`;
    for (const path of reachedFiles) {
      if (!(path.startsWith(prefix) || path.startsWith(prefixWin))) continue;
      if (!SOURCES.test(path) || !existsSync(path)) continue;
      const parts = path.slice(prefix.length).split(/[\\/]/);
      if (parts.some((p) => SKIP.has(p))) continue;
      scan(path);
    }
  } else {
    const walk = (dir: string) => {
      for (const e of readdirSync(dir, { withFileTypes: true })) {
        if (SKIP.has(e.name)) continue;
        const path = join(dir, e.name);
        if (e.isDirectory()) walk(path);
        else if (e.isFile() && SOURCES.test(e.name)) scan(path);
      }
    };
    walk(project);
  }
  const is2d = is2dProfile(cooked);
  if (found.has("physics") && !found.has("physics2d") && !found.has("physics3d")) found.add(is2d ? "physics2d" : "physics3d");
  if (found.has("destruction")) {
    found.delete("destruction");
    if (!found.has("destruction2d") && !found.has("destruction3d")) found.add(is2d ? "destruction2d" : "destruction3d");
  }
  return [...found].sort();
}

/**
 * The canonical async WASM capability sidecars (`physics3d`, `nav`, `procgen`,
 * `story`, `motion`, `av1`) statically required by `project`.
 */
export function referencedCapabilities(project: string, bindings: Bindings, reachedFiles?: readonly string[]): CapabilityName[] {
  const raw = referencedModules(project, bindings, reachedFiles);
  const caps = new Set<CapabilityName>();
  for (const tag of raw) {
    const cap = toCapabilityName(tag);
    if (cap) caps.add(cap);
  }
  return [...caps].sort();
}
