/**
 * Shared CPU/memory admission for Cargo, rustc and Binaryen. Emits POSIX exports.
 * Only parallelism scales with the machine: compiler flags and codegen units
 * stay in .cargo/config.toml and Cargo.toml, so every Cargo call (bare, setup,
 * the gate) shares one fingerprint and one warm target.
 */
import { readFileSync } from "node:fs";
import { availableParallelism, totalmem } from "node:os";

const GiB = 1024 ** 3;
const read = (path: string) => { try { return readFileSync(path, "utf8").trim(); } catch { return ""; } };
function positive(value: string | undefined, name: string): number | undefined {
  if (value === undefined) return undefined;
  const n = Number(value);
  if (!Number.isSafeInteger(n) || n < 1) throw new Error(`${name} must be a positive integer`);
  return n;
}

export function buildEnv(mode: "native" | "wasm", groups = 1, profile = mode === "wasm" ? process.env.OG_WASM_PROFILE ?? "wasm-test" : "dev"): Record<string, string> {
  const env = process.env;
  let cores = availableParallelism(), memory = totalmem();
  // Node/Bun's affinity count sees cpusets; cgroup quotas may be smaller.
  if (process.platform === "linux") {
    const [quota, period] = read("/sys/fs/cgroup/cpu.max").split(/\s+/).map(Number);
    if (quota > 0 && period > 0) cores = Math.min(cores, Math.max(1, Math.floor(quota / period)));
    const limit = Number(read("/sys/fs/cgroup/memory.max"));
    if (limit > 0) memory = Math.min(memory, limit);
  }
  const shares = positive(env.OG_BUILD_SHARES, "OG_BUILD_SHARES") ?? 1;
  cores = Math.max(1, Math.floor(cores / shares));
  const development = ["dev", "test", "wasm-test"].includes(profile);
  // Reserve one GiB for the host. Main's 16-job dev build completed on this
  // 16c/16GiB orb; a two-GiB/job budget left it at 660% CPU and took 6m04s
  // versus main's 4m38s. Dev budgets one GiB/job, optimised builds two
  // (the earlier release peak was 6.3 GiB; peaks do not overlap uniformly).
  const capacity = Math.max(1, Math.min(cores, Math.floor((memory / shares - GiB) / ((development ? 1 : 2) * GiB))));
  const jobs = Math.max(1, Math.floor((positive(env.CARGO_BUILD_JOBS, "CARGO_BUILD_JOBS") ?? capacity) / groups));
  const result: Record<string, string> = {
    CARGO_BUILD_JOBS: String(jobs),
    OG_BUILD_CORES: String(cores),
    OG_BUILD_CONCURRENCY: String(jobs),
    BINARYEN_CORES: String(jobs),
    NEXTEST_TEST_THREADS: env.NEXTEST_TEST_THREADS ?? String(jobs),
    RUST_TEST_THREADS: env.RUST_TEST_THREADS ?? String(jobs),
    RAYON_NUM_THREADS: env.RAYON_NUM_THREADS ?? String(jobs),
  };
  return result;
}

if (import.meta.main) {
  const mode = process.argv[2] ?? "native";
  if (!["native", "wasm"].includes(mode)) throw new Error("build-env.ts [native|wasm] [concurrent Cargo groups] [profile]");
  const groups = positive(process.argv[3], "concurrent Cargo groups") ?? 1;
  for (const [key, value] of Object.entries(buildEnv(mode as "native" | "wasm", groups, process.argv[4]))) {
    console.log(`export ${key}='${value.replaceAll("'", "'\\''")}'`);
  }
}
