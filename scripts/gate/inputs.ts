/** Cargo dependency closures and conservative content-snapshot selection. */
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, relative } from "node:path";
import { execFileSync } from "node:child_process";

export const ROOT = process.cwd();
export const LOGS = process.env.GATE_LOGS!;
export const GREEN = join(process.env.OG_TARGET_DIR!, "og-gate/green");
const TREE = process.env.OG_GATE_TREE ?? "";
export interface Metadata {
  packages: { id: string; name: string; manifest_path: string; targets: { kind: string[] }[] }[];
  workspace_members: string[];
  resolve: { nodes: { id: string; dependencies: string[] }[] };
}
let meta: Metadata;
export function metadata(): Metadata {
  return meta ??= JSON.parse(readFileSync(join(LOGS, "cargo.json"), "utf8"));
}

// Cargo gives CARGO_BIN_EXE_og to og-cli alone; og loads the built addon.
const RUNS: Record<string, string[]> = { "og-cli": ["og-host-node"] };
const reads = new Map<string, Set<string>>();
function pathReads(directory: string): Set<string> {
  if (reads.has(directory)) return reads.get(directory)!;
  const found = new Set<string>();
  const root = join(ROOT, directory);
  for (const path of new Bun.Glob("**/*.rs").scanSync({ cwd: root, dot: true, onlyFiles: false, followSymlinks: false })) {
    if (!statSync(join(root, path)).isFile()) continue;
    const source = readFileSync(join(root, path), "utf8");
    for (const match of source.matchAll(/(?:\.\.\/|crates\/)(og-[a-z0-9-]+(?:\/[A-Za-z0-9_.-]+)*)/g)) {
      if (existsSync(join(ROOT, "crates", match[1]))) found.add("crates/" + match[1]);
    }
  }
  reads.set(directory, found);
  return found;
}

export function crateInputs(names: string[]): Set<string> {
  const meta = metadata();
  const packages = new Map(meta.packages.map(p => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map(n => [n.id, n.dependencies]));
  const ids = new Map(meta.packages.filter(p => meta.workspace_members.includes(p.id)).map(p => [p.name, p.id]));
  const pending = meta.packages.filter(p => names.includes(p.name)).map(p => p.id);
  if (pending.length < new Set(names).size) return new Set(["."]);
  const seen = new Set<string>(), paths = new Set<string>();
  while (pending.length) {
    const id = pending.pop()!;
    if (seen.has(id)) continue;
    seen.add(id);
    const pkg = packages.get(id)!;
    pending.push(...nodes.get(id)!, ...(RUNS[pkg.name] ?? []).map(n => ids.get(n)!));
    const directory = relative(ROOT, dirname(pkg.manifest_path));
    if (directory !== ".." && !directory.startsWith("../") && !directory.startsWith("..\\") && !isAbsolute(directory)) {
      paths.add(directory || ".");
      for (const path of pathReads(directory)) paths.add(path);
    }
  }
  return paths;
}

function changed(key: string): Set<string> | null {
  try {
    if (process.env.FORCE_ALL === "1" || !TREE) return null;
    const base = readFileSync(join(GREEN, key), "utf8").trim();
    return new Set(execFileSync("git", ["diff", "--no-renames", "--name-only", "-z", base, TREE], { encoding: "utf8" }).split("\0").filter(Boolean));
  } catch { return null; }
}
function within(file: string, paths: Set<string>): boolean {
  return [...paths].some(p => p === "." || file === p || file.startsWith(p + "/"));
}
function inert(file: string): boolean {
  const parts = file.split("/");
  if (["AGENTS.md", "README.md"].includes(file)) return true;
  if (["docs", "tasks"].includes(parts[0])) return file.endsWith(".md");
  if (parts[0] === "changelog" && parts[1] === "unreleased") return true;
  if (parts.length >= 4 && parts[0] === "packages" && parts[2] === "tests") {
    return parts[3] === "support" || (parts.length === 4 && file.endsWith(".test.ts"));
  }
  return false;
}
export function unaffected(key: string, paths: Set<string>): boolean {
  const delta = changed(key);
  if (delta === null) return false;
  if (paths.has(".")) return delta.size === 0;
  // Only existing Rust sources have proven reachability through Cargo.
  const meta = metadata();
  const known = crateInputs(meta.packages.filter(p => meta.workspace_members.includes(p.id)).map(p => p.name));
  return [...delta].every(f => inert(f) || (f.endsWith(".rs") && existsSync(f) && statSync(f).isFile() && within(f, known) && !within(f, paths)));
}
/**
 * Workspace crates affected since `key` last passed (changed crates plus their
 * transitive reverse dependents). Returns null when unknown/non-Rust inputs
 * changed (caller must check the whole workspace), or an empty list when none.
 */
export function affectedCrates(key: string): string[] | null {
  const delta = changed(key);
  if (delta === null) return null;
  const active = [...delta].filter(f => !inert(f));
  if (!active.length) return [];
  const meta = metadata();
  const members = meta.packages.filter(p => meta.workspace_members.includes(p.id));
  const memberIds = new Set(members.map(p => p.id));
  const idToName = new Map(members.map(p => [p.id, p.name]));
  const crateDirs = new Map<string, string>();
  const known = new Set<string>();
  for (const pkg of members) {
    const dir = relative(ROOT, dirname(pkg.manifest_path));
    if (dir && dir !== ".." && !dir.startsWith("../") && !dir.startsWith("..\\") && !isAbsolute(dir)) {
      crateDirs.set(pkg.name, dir);
      known.add(dir);
      for (const p of pathReads(dir)) known.add(p);
    }
  }
  const direct = new Set<string>();
  for (const file of active) {
    if (!file.endsWith(".rs") || !existsSync(file) || !statSync(file).isFile() || !within(file, known)) return null;
    let matched = false;
    for (const [name, dir] of crateDirs) {
      if (file === dir || file.startsWith(dir + "/") || [...pathReads(dir)].some(p => file === p || file.startsWith(p + "/"))) {
        direct.add(name);
        matched = true;
      }
    }
    if (!matched) return null;
  }
  const reverse = new Map<string, string[]>();
  for (const node of meta.resolve.nodes) {
    const from = idToName.get(node.id);
    if (!from) continue;
    for (const dep of node.dependencies) {
      if (!memberIds.has(dep)) continue;
      const to = idToName.get(dep)!;
      const list = reverse.get(to) ?? [];
      list.push(from);
      reverse.set(to, list);
    }
  }
  const result = new Set(direct);
  const stack = [...direct];
  while (stack.length) {
    const cur = stack.pop()!;
    for (const dep of reverse.get(cur) ?? []) {
      if (!result.has(dep)) {
        result.add(dep);
        stack.push(dep);
      }
    }
  }
  return [...result].sort();
}
export function driftInputs(): Set<string> {
  const paths = crateInputs(["og-api", "og-idl", "og-cook"]);
  for (const p of [
    "crates/og-cli/src/commands/api.rs",
    "crates/og-cli/src/commands/ui",
    "crates/og-cli/src/ui_components.rs",
    "packages/engine/src/ui",
    "packages/engine/types",
    "packages/engine/schema",
    "packages/engine/src/generated",
    "packages/knowledge",
    "packages/vfx-packs",
    "templates/looks",
  ]) paths.add(p);
  return paths;
}
export function mark(key: string): void {
  if (!TREE) return;
  mkdirSync(GREEN, { recursive: true });
  writeFileSync(join(GREEN, key), TREE + "\n");
}
if (import.meta.main) {
  const [action, ...args] = process.argv.slice(2);
  if (action === "crates") console.log([...crateInputs(args)].sort().join(" "));
  else if (action === "drift") console.log([...driftInputs()].sort().join(" "));
  else if (action === "affected-crates") {
    const crates = affectedCrates(args[0]!);
    console.log(crates === null ? "__ALL__" : crates.length ? crates.join(" ") : "__NONE__");
  } else if (action === "fixture") {
    const paths = crateInputs(["og-cli", "og-host-node"]);
    for (const p of [args[0], "packages/engine", "packages/create"]) paths.add(p);
    const inputs = join(args[0], "inputs");
    if (existsSync(inputs)) for (const line of readFileSync(inputs, "utf8").split(/\r?\n/)) {
      const path = line.split("#", 1)[0].trim();
      if (path) paths.add(path);
    }
    console.log([...paths].sort().join(" "));
  } else if (action === "unchanged") process.exit(unaffected(args[0], new Set(args.slice(1).join(" ").split(/\s+/).filter(Boolean))) ? 0 : 1);
  else throw new Error(action);
}
