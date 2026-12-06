#!/usr/bin/env bun
/**
 * Gate configuration invariants (fast, runs in `quick`):
 * 1. Every `package(<name>)` filter in `.config/nextest.toml` names a real
 *    workspace member (prevents stale package names breaking `nextest list`).
 * 2. Every crate under `crates/` that has an `#[ignore = "requires GPU"]`
 *    integration test wires `tests/gpu.rs` (`#![test_runner(gpu_tests::run)]`)
 *    in its integration test entrypoint so GPU tests are never silently skipped.
 */
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { execFileSync } from "node:child_process";

const root = process.cwd();
const failures: string[] = [];

// 1. Load workspace member package names from $GATE_LOGS/cargo.json or cargo metadata.
interface CargoMeta {
  packages: { id: string; name: string }[];
  workspace_members: string[];
}
let meta: CargoMeta;
const cachedCargo = process.env.GATE_LOGS ? join(process.env.GATE_LOGS, "cargo.json") : "";
if (cachedCargo && existsSync(cachedCargo)) {
  meta = JSON.parse(readFileSync(cachedCargo, "utf8")) as CargoMeta;
} else {
  const out = execFileSync("cargo", ["metadata", "--no-deps", "--format-version=1"], {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 1 << 26,
  });
  meta = JSON.parse(out) as CargoMeta;
}
const memberIds = new Set(meta.workspace_members);
const workspacePackages = new Set(
  meta.packages.filter((p) => memberIds.has(p.id)).map((p) => p.name),
);

// Check every `package(<name>)` in `.config/nextest.toml`.
const nextestPath = join(root, ".config/nextest.toml");
const nextestText = readFileSync(nextestPath, "utf8");
for (const [idx, line] of nextestText.split("\n").entries()) {
  const code = line.replace(/#.*$/, "");
  for (const m of code.matchAll(/\bpackage\(([A-Za-z0-9_-]+)\)/g)) {
    const pkg = m[1]!;
    if (!workspacePackages.has(pkg)) {
      failures.push(`.config/nextest.toml:${idx + 1}: unknown workspace package(${pkg})`);
    }
  }
}

// 2. Check every crate with `#[ignore = "requires GPU"]` under `crates/*/tests/` wires `tests/gpu.rs`.
function walkRs(dir: string): string[] {
  const out: string[] = [];
  if (!existsSync(dir)) return out;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) out.push(...walkRs(full));
    else if (entry.isFile() && entry.name.endsWith(".rs")) out.push(full);
  }
  return out;
}

const cratesDir = join(root, "crates");
let gpuCrates = 0;
for (const entry of readdirSync(cratesDir, { withFileTypes: true })) {
  if (!entry.isDirectory()) continue;
  const crateDir = join(cratesDir, entry.name);
  const testsDir = join(crateDir, "tests");
  if (!existsSync(testsDir) || !statSync(testsDir).isDirectory()) continue;
  const rsFiles = walkRs(testsDir);
  const gpuFiles = rsFiles.filter((f) => /#\[\s*ignore\s*=\s*"requires GPU"\s*\]/.test(readFileSync(f, "utf8")));
  if (gpuFiles.length === 0) continue;
  gpuCrates++;
  const wired = rsFiles.some((f) => {
    const src = readFileSync(f, "utf8");
    return src.includes("gpu_tests::run") && src.includes("tests/gpu.rs");
  });
  if (!wired) {
    failures.push(
      `crates/${entry.name}: has #[ignore = "requires GPU"] in ${gpuFiles.map((f) => f.slice(root.length + 1)).join(", ")} but does not wire tests/gpu.rs (#![test_runner(gpu_tests::run)])`,
    );
  }
}

if (failures.length > 0) {
  for (const f of failures) console.error(`gate-config: ${f}`);
  process.exit(1);
}
console.log(`gate-config: ok (${workspacePackages.size} workspace packages, ${gpuCrates} GPU-wired test crates)`);
