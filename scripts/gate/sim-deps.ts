#!/usr/bin/env bun
/**
 * Rendering never feeds back into simulation (AGENTS.md §Architecture): the
 * simulation crates link no renderer and no GPU API. Reads `cargo metadata`
 * (the gate's `$GATE_LOGS/cargo.json`, else a fresh one): a simulation crate's
 * normal and build dependencies, optional ones included, then everything
 * those reach. og-runtime assembles the renderer with the simulation, so it
 * is not on the list.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { execFileSync } from "node:child_process";

// Derive simulation crates dynamically from crates/og-core/tests/layers.rs so
// adding a new simulation crate to LAYERS automatically enters this gate.
const PRESENTATION_OR_IO_DOMAINS = new Set([
  "og-audio",
  "og-bake",
  "og-gpu",
  "og-probe",
  "og-render",
  "og-text",
  "og-ui",
  "og-ui-paint",
  "og-video",
  "og-video-wasm",
]);
const SIM_DATA_CRATES = new Set([
  "og-cover",
  "og-generation",
  "og-interop",
  "og-physics-data",
  "og-shape",
  "og-shape-tools",
  "og-tilemap",
  "og-timeline",
  "og-worldgen",
]);

function simulationCratesFromLayers(): string[] {
  const src = readFileSync("crates/og-core/tests/layers.rs", "utf8");
  const parseLayer = (labelPattern: string): string[] => {
    const re = new RegExp(`\\(\\s*(?://[^\\n]*\\n\\s*)*${labelPattern}\\s*,\\s*&\\[([\\s\\S]*?)\\]\\s*,?\\s*\\)`);
    const m = re.exec(src);
    if (!m) throw new Error(`sim-deps: could not parse layer ${labelPattern} in crates/og-core/tests/layers.rs`);
    return [...m[1]!.matchAll(/"(og-[a-z0-9-]+)"/g)].map(x => x[1]!);
  };
  const foundation = parseLayer(`"foundation"`).filter(c => c !== "og-core-derive");
  const data = parseLayer(`"data"`).filter(c => SIM_DATA_CRATES.has(c));
  const domain = parseLayer(`DOMAIN`).filter(c => !PRESENTATION_OR_IO_DOMAINS.has(c));
  return [...new Set([...foundation, ...data, ...domain])];
}

const SIMULATION = simulationCratesFromLayers();
const FORBIDDEN = new Set(["og-render", "og-gpu", "og-ui-paint", "og-ui", "wgpu", "wgpu-core", "wgpu-hal"]);
// `crate feature`: an opt-in GPU path the simulation never reads. og-anim's
// `motion` runs pose inference (presentation) on wgpu compute.
const ALLOWED = new Set(["og-anim motion"]);

interface Dep { name: string; kind: string | null; optional: boolean; path?: string }
interface Package { id: string; name: string; source: string | null; dependencies: Dep[]; features: Record<string, string[]> }
const meta = JSON.parse(process.env.GATE_LOGS
  ? readFileSync(join(process.env.GATE_LOGS, "cargo.json"), "utf8")
  : execFileSync("cargo", ["metadata", "--locked", "--format-version=1"], { encoding: "utf8", maxBuffer: 1 << 28 }));
const packages: Package[] = meta.packages;
const byId = new Map(packages.map(p => [p.id, p]));
const local = new Map(packages.filter(p => p.source === null).map(p => [p.name, p]));
// External crates: the resolved graph's normal edges.
const resolved = new Map<string, string[]>(meta.resolve.nodes.map((n: any) =>
  [n.id, n.deps.filter((d: any) => d.dep_kinds.some((k: any) => k.kind !== "dev")).map((d: any) => d.pkg)]));

const failures: string[] = [];
for (const root of SIMULATION) {
  const start = local.get(root);
  if (!start) { failures.push(`${root}: not a workspace crate (update SIMULATION)`); continue; }
  const seen = new Set<string>(), queue: [string, string[]][] = [[`local:${root}`, [root]]];
  while (queue.length) {
    const [key, chain] = queue.shift()!;
    if (seen.has(key)) continue;
    seen.add(key);
    const [where, name] = key.split(/:(.*)/s);
    if (FORBIDDEN.has(where === "local" ? name : byId.get(name)!.name)) {
      failures.push(`${root} depends on ${chain.at(-1)}: ${chain.join(" -> ")}`);
      continue;
    }
    if (where === "local") {
      const pkg = local.get(name)!;
      for (const dep of pkg.dependencies) {
        if (dep.kind === "dev") continue;
        if (dep.optional) {
          const by = Object.entries(pkg.features).filter(([, on]) => on.includes(`dep:${dep.name}`) || on.includes(dep.name)).map(([f]) => f);
          if (by.length && by.every(f => ALLOWED.has(`${name} ${f}`))) continue;
        }
        const next = chain.concat(dep.name);
        if (local.has(dep.name) && dep.path) queue.push([`local:${dep.name}`, next]);
        else if (FORBIDDEN.has(dep.name)) failures.push(`${root} depends on ${dep.name}: ${next.join(" -> ")}`);
        else {
          const id = (resolved.get(pkg.id) ?? []).find(i => byId.get(i)?.name === dep.name);
          if (id) queue.push([`ext:${id}`, next]);
        }
      }
    } else {
      for (const id of resolved.get(name) ?? []) queue.push([`ext:${id}`, chain.concat(byId.get(id)!.name)]);
    }
  }
}
if (failures.length) {
  console.error([...new Set(failures)].join("\n"));
  console.error("sim-deps: a simulation crate links the renderer or a GPU API");
  process.exit(1);
}
console.log(`sim-deps: ${SIMULATION.length} simulation crates link no renderer or GPU API`);
