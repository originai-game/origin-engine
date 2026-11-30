#!/usr/bin/env bun
import { cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, rmdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import type { defineProject } from "@origingame/engine/author";
import { CREATION_CHOICES, defaultView, formOf } from "./knowledge.ts";
import type { Form, Genre, View } from "./knowledge.ts";

type ProjectInput = Parameters<typeof defineProject>[0];
const here = dirname(fileURLToPath(import.meta.url));
const outputScript = [join(here, "../../knowledge/scripts/project-output.ts"), join(here, "../../engine/knowledge/scripts/project-output.ts")].find(existsSync);
if (!outputScript) throw new Error("no knowledge/scripts/project-output.ts beside the creator; reinstall the engine distribution");
const { readOgJson }: typeof import("../../knowledge/scripts/project-output.ts") = await import(outputScript);

export interface KitManifest {
  readonly name: string;
  readonly forms: readonly string[];
  readonly views?: readonly string[];
  readonly summary: string;
  readonly controls: string;
  readonly schemas?: readonly string[];
  readonly rigs?: boolean;
}
export interface InstallKitOptions {
  readonly name: string;
  readonly project: string;
  readonly force?: boolean;
  /** The running engine executable; og add kit supplies its own absolute path. */
  readonly og?: string;
}

export function kitsDir(): string {
  const here = dirname(fileURLToPath(import.meta.url));
  for (const dir of [join(here, "../../../templates/kits"), join(here, "../kits")]) {
    if (existsSync(dir)) return dir;
  }
  throw new Error("no kits beside the creator; reinstall the engine distribution");
}
export function listKits(): KitManifest[] {
  const dir = kitsDir();
  return readdirSync(dir, { withFileTypes: true }).filter(e => e.isDirectory() && !e.name.startsWith("_") && existsSync(join(dir, e.name, "kit.json")))
    .map(e => JSON.parse(readFileSync(join(dir, e.name, "kit.json"), "utf8")) as KitManifest).sort((a, b) => a.name.localeCompare(b.name));
}
export function kitManifest(name: string): KitManifest {
  const kit = listKits().find(k => k.name === name);
  if (!kit) throw new Error(`unknown kit '${name}'; choose ${listKits().map(k => k.name).join(", ")}`);
  return kit;
}

/** Install white-box source into the connected shell, never evaluate project code here.
 * Authored files and the incremental cook's generated state are restored on failure. */
export function installKit(options: InstallKitOptions): { ok: true; kind: "kit"; ids: string[]; files: string[]; wired: string[]; cooked: true; entry: string; guidance: string } {
  const kit = kitManifest(options.name), root = resolve(options.project), source = join(kitsDir(), kit.name);
  const executable = options.og ?? process.env.OG_KIT_OG ?? process.env.OG_BIN ?? "og";
  const og = executable.includes("/") || executable.includes("\\") ? resolve(executable) : executable;
  function command<T extends object>(args: string[], input?: string) {
    return readOgJson<T>(spawnSync(og, [...args, "--json"], { cwd: root, encoding: "utf8", input }));
  }
  if (!existsSync(join(root, "og-project.json"))) throw new Error(`${root}: no og-project.json`);
  const checked = command<{ input: ProjectInput }>(["inspect", "project"]);
  const form = (checked.input.create?.form ?? "3d") as Form;
  if (!kit.forms.includes(form)) throw new Error(`kit ${kit.name} supports ${kit.forms.join(", ")}, not ${form}; choose a compatible project form`);
  if (checked.input.entry !== "src/main.ts") throw new Error("kits connect to src/main.ts; this project uses a different entry");
  if (kit.name !== "interactive-film" && checked.input.flow) throw new Error("clear project.ts's flow before installing a non-film kit");
  for (const path of ["src/shell-state.ts", "src/shell.tsx"]) if (!existsSync(join(root, path))) throw new Error(`kit needs the connected shell (${path})`);

  const projectView = checked.input.create?.view as View | undefined;
  let view: View | undefined;
  if (kit.views?.length) {
    if (projectView && kit.views.includes(projectView) && formOf(projectView) === form) view = projectView;
    else view = kit.views.find(v => formOf(v as View) === form) as View | undefined;
    if (!view) throw new Error(`kit ${kit.name} has no view for form ${form}`);
  } else if (projectView && formOf(projectView) === form) {
    view = projectView;
  } else if ((CREATION_CHOICES.genre as readonly string[]).includes(kit.name)) {
    view = defaultView(kit.name as Genre, form);
  }

  const files = new Map<string, Uint8Array>();
  function collect(dir: string, prefix = "", skipTop?: ReadonlySet<string>) {
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      if (e.isSymbolicLink()) throw new Error(`${dir}/${e.name}: kit sources cannot be symlinks`);
      if (["kit.json", ".og", "cooked", "dist", "og-out", "node_modules", ".DS_Store"].includes(e.name)) continue;
      if (prefix === "" && skipTop?.has(e.name)) continue;
      const path = prefix ? `${prefix}/${e.name}` : e.name;
      if (e.isDirectory()) collect(join(dir, e.name), path);
      else if (e.isFile()) files.set(path, readFileSync(join(dir, e.name)));
    }
  }
  if (kit.name !== "interactive-film") collect(join(kitsDir(), "_shared"));
  if (kit.rigs && view) {
    const rigDir = join(kitsDir(), "_rigs", view);
    if (existsSync(rigDir)) collect(rigDir);
  }
  collect(source, "", new Set(["forms", "views"]));
  const formDir = join(source, "forms", form);
  if (existsSync(formDir)) collect(formDir);
  if (view) {
    const viewDir = join(source, "views", view);
    if (existsSync(viewDir)) collect(viewDir);
  }
  if (kit.forms.length > 1 || (kit.views && kit.views.length > 1)) {
    const formUnion = kit.forms.map(f => JSON.stringify(f)).join(" | ");
    const viewUnion = kit.views?.length ? kit.views.map(v => JSON.stringify(v)).join(" | ") : "string";
    const lines = [
      "// Generated by og add kit from project.ts create choices; edit freely.",
      `export const kitForm: ${formUnion} = ${JSON.stringify(form)};`,
      ...(view ? [`export const kitView: ${viewUnion} = ${JSON.stringify(view)};`] : []),
      "",
    ];
    files.set("src/kit-config.ts", new TextEncoder().encode(lines.join("\n")));
  }

  // Keep kit string tables aligned with the project's declared locales so og cook sees no orphan locales.
  const locales = [...new Set(["en", ...(checked.input.create?.lang ?? ["en"])])];
  const stringGroups = new Map<string, Map<string, Uint8Array>>();
  for (const [path, bytes] of [...files.entries()]) {
    const match = /^content\/strings\/([^/]+)\.([^/.]+)\.ts$/.exec(path);
    if (!match) continue;
    files.delete(path);
    const [, stem, loc] = match as unknown as [string, string, string];
    let group = stringGroups.get(stem);
    if (!group) { group = new Map(); stringGroups.set(stem, group); }
    group.set(loc, bytes);
  }
  const localeImports: string[] = [];
  const decoder = new TextDecoder(), encoder = new TextEncoder();
  for (const [stem, byLocale] of [...stringGroups.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
    for (const locale of locales) {
      const isSimplifiedZh = /^zh(?:$|[-_])/i.test(locale) && !/(?:^|[-_])(hant|tw|hk|mo)(?:$|[-_])/i.test(locale);
      const exact = byLocale.get(locale);
      const picked = exact ?? (isSimplifiedZh ? byLocale.get("zh-CN") : undefined) ?? byLocale.get("en");
      if (!picked) continue;
      let bytes = picked;
      if (!exact) {
        const rewritten = decoder.decode(picked).replace(/locale\s*:\s*["'][^"']+["']/, `locale: ${JSON.stringify(locale)}`);
        bytes = encoder.encode(rewritten);
      }
      const targetPath = `content/strings/${stem}.${locale}.ts`;
      files.set(targetPath, bytes);
      localeImports.push(`import "../${targetPath}";`);
    }
  }
  let mergedLocales = false;
  if (localeImports.length && existsSync(join(root, "src/shell-locales.ts"))) {
    const existing = readFileSync(join(root, "src/shell-locales.ts"), "utf8");
    const lines = existing.split("\n").filter(Boolean);
    for (const line of localeImports) if (!lines.includes(line)) lines.push(line);
    files.set("src/shell-locales.ts", encoder.encode(`${lines.join("\n")}\n`));
    mergedLocales = true;
  }

  // Values here are command input, never authored TS. Reference values go
  // through the native literal writer, never a JSON rewrite of project.ts.
  const edits: { id: string; path: string; value: unknown }[] = [];
  function wire(path: string, old: unknown, value: unknown) {
    if (JSON.stringify(old) === JSON.stringify(value)) return;
    if (old !== undefined && old !== null && !options.force) throw new Error(`project.ts ${path} is already wired; use --force to replace it`);
    edits.push({ id: "project", path, value });
  }
  const schemas = [...checked.input.schemas ?? []];
  for (const file of kit.schemas ?? []) {
    if (schemas.includes(file)) continue;
    if (!checked.input.schemas && !schemas.length) edits.push({ id: "project", path: "/schemas", value: [] });
    edits.push({ id: "project", path: `/schemas/${schemas.length}`, value: file });
    schemas.push(file);
  }
  if (kit.name === "interactive-film") {
    if (!checked.input.flow) edits.push({ id: "project", path: "/flow", value: {} });
    wire("/flow/source", checked.input.flow?.source, { $ogRef: "base/story/film" });
  } else {
    if (!checked.input.scenes) edits.push({ id: "project", path: "/scenes", value: {} });
    wire("/scenes/kit", checked.input.scenes?.kit, { $ogRef: "base/kit/stage" });
    wire("/scene", checked.input.scene, "kit");
  }
  if (!checked.input.screens) edits.push({ id: "project", path: "/screens", value: {} });
  const playingScreen = checked.input.screens?.playing;
  if (playingScreen === undefined || playingScreen === "0:shell_show:playing") {
    wire("/screens/playing", undefined, "0.1:kit_new");
  }
  const original = new Map<string, Uint8Array | null>(), madeDirs: string[] = [];
  function safe(path: string) {
    let dir = root;
    for (const part of path.split("/")) {
      dir = join(dir, part);
      let stat;
      try { stat = lstatSync(dir); }
      catch (error) { if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error; }
      if (stat?.isSymbolicLink()) throw new Error(`${dir}: kit writes never follow symlinks`);
    }
  }
  const templateRoot = join(dirname(fileURLToPath(import.meta.url)), "../template");
  const scaffoldMain = readFileSync(join(templateRoot, "src/main.ts"));
  const scaffoldRoutes = readFileSync(join(templateRoot, "src/shell-routes.tsx"));
  for (const [path, bytes] of files) {
    safe(path);
    const target = join(root, path), old = existsSync(target) ? readFileSync(target) : null;
    const scaffold = (path === "src/main.ts" && old?.equals(scaffoldMain))
      || (path === "src/shell-routes.tsx" && old?.equals(scaffoldRoutes))
      || (path === "src/shell-locales.ts" && mergedLocales);
    if (old && !old.equals(bytes) && !scaffold && !options.force) throw new Error(`${path} already exists; use --force to replace project-owned files`);
    original.set(path, old);
  }
  if (edits.length) { safe("project.ts"); original.set("project.ts", readFileSync(join(root, "project.ts"))); }
  const backup = mkdtempSync(join(tmpdir(), "og-kit-"));
  const generated = [".og", "cooked"];
  const existed = new Set<string>();
  let writing = false;
  try {
    for (const path of generated) {
      safe(path);
      if (existsSync(join(root, path))) { cpSync(join(root, path), join(backup, path), { recursive: true, verbatimSymlinks: true }); existed.add(path); }
    }
    writing = true;
    for (const [path, bytes] of files) {
      let parent = dirname(join(root, path)), absent: string[] = [];
      while (!existsSync(parent)) { absent.push(parent); parent = dirname(parent); }
      for (const dir of absent.reverse()) { mkdirSync(dir); madeDirs.push(dir); }
      writeFileSync(join(root, path), bytes);
    }
    // `set --batch` owns the checked authoring transaction: one typecheck and
    // one incremental cook. Rechecking here would run the same gate twice.
    if (edits.length) command(["set", "--batch", "-"], JSON.stringify(edits));
    else { command(["check"]); command(["cook"]); }
    const ids = [...files.keys()].filter(file => file.startsWith("content/") && file.endsWith(".ts"))
      .map(file => `base/${file.slice("content/".length, -3)}`).sort();
    return { ok: true, kind: "kit", ids, files: [...original.keys()].sort(), wired: ["src/main.ts", ...edits.map(edit => `project.ts${edit.path}`)], cooked: true,
      entry: "src/main.ts", guidance: `${kit.name === "interactive-film" ? "Edit content/story/film.ts and content/segments/; src/main.ts connects the shell." : "Edit src/kit.ts, src/kit-hud.tsx and content/kit/ to own the gameplay."} ${kit.controls}` };
  } catch (error) {
    if (!writing) throw error;
    for (const [path, bytes] of original) {
      if (bytes === null) rmSync(join(root, path), { force: true });
      else writeFileSync(join(root, path), bytes);
    }
    for (const dir of madeDirs.reverse()) rmdirSync(dir);
    for (const path of generated) {
      rmSync(join(root, path), { recursive: true, force: true });
      if (existed.has(path)) cpSync(join(backup, path), join(root, path), { recursive: true, verbatimSymlinks: true });
    }
    throw error;
  } finally { rmSync(backup, { recursive: true, force: true }); }
}

function main(args: string[]) {
  let name: string | undefined, project = ".", force = false;
  const json = args.includes("--json");
  for (let i = 0; i < args.length; i++) {
    const arg = args[i]!;
    if (arg === "--project") { const value = args[++i]; if (!value || value.startsWith("--")) throw new Error("--project needs a directory"); project = value; }
    else if (arg === "--force") force = true;
    else if (arg === "--json") {}
    else if (arg === "--help" || arg === "-h") { console.log("usage: og add kit <name> [--project DIR] [--force] [--json]\nDiscover kits with og api list --kind kit."); return; }
    else if (arg.startsWith("-") || name !== undefined) throw new Error(`unexpected argument ${arg}`);
    else name = arg;
  }
  if (!name) throw new Error("name a kit (og api list --kind kit)");
  const result = installKit({ name, project, force });
  console.log(json ? JSON.stringify(result) : `Installed ${name}: ${result.files.length} project-owned files. ${result.guidance}`);
}
if (import.meta.main) {
  try { main(process.argv.slice(2)); }
  catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (process.argv.includes("--json")) console.log(JSON.stringify({ ok: false, error: message }));
    else console.error(`og add kit: ${message}`);
    process.exitCode = 1;
  }
}
