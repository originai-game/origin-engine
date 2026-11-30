// Exercise build environment entry points without compiling engine artifacts.
import { expect, test } from "bun:test";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

const repo = join(import.meta.dir, "..");

test("build entry points scale dev work but preserve shipping codegen and flags", () => {
  const env = { ...process.env };
  for (const key of Object.keys(env)) if (/^(OG_BUILD_|CARGO_|RUSTFLAGS$|OG_GATE_THREADS$)/.test(key)) delete env[key];
  const command = (body: string, overrides: Record<string, string> = {}) => spawnSync("sh", ["-ec", body], { cwd: repo, env: { ...env, ...overrides }, encoding: "utf8" });
  const output = `bun -e 'console.log(JSON.stringify({jobs:process.env.CARGO_BUILD_JOBS, cores:process.env.OG_BUILD_CORES, flags:process.env.CARGO_ENCODED_RUSTFLAGS, release:process.env.CARGO_PROFILE_RELEASE_CODEGEN_UNITS, perf:process.env.CARGO_PROFILE_PERF_CODEGEN_UNITS, wasm:process.env.CARGO_PROFILE_WASM_CODEGEN_UNITS}))'`;
  const run = (modes: string[], overrides: Record<string, string> = {}) => {
    const result = command([...modes.map(m => `value="$(bun scripts/build-env.ts ${m})"; eval "$value"`), output].join("; "), overrides);
    expect(result.status, result.stderr).toBe(0);
    return JSON.parse(result.stdout);
  };
  const native = run(["native"]), nested = run(["native", "wasm", "native"]);
  expect(nested).toEqual(native);
  expect(Number(native.jobs)).toBeGreaterThan(0);
  expect(Number(native.jobs)).toBeLessThanOrEqual(Number(native.cores));
  const shared = run(["native"], { OG_BUILD_SHARES: "999" });
  expect(Number(shared.jobs)).toBeGreaterThan(0);
  expect(Number(shared.jobs)).toBeLessThanOrEqual(Number(native.jobs));
  const wasm = run(["native", "wasm 2"], { CARGO_BUILD_JOBS: "5" });
  expect(wasm.jobs).toBe("2");
  expect(wasm.flags).toBe(`-Zthreads=${wasm.cores}`);
  const supplied = run(["native", "wasm"], { CARGO_ENCODED_RUSTFLAGS: "--cfg\x1fcaller=\"with space\"", CARGO_PROFILE_PERF_CODEGEN_UNITS: "1", CARGO_PROFILE_WASM_CODEGEN_UNITS: "16" });
  expect(supplied.flags).toBe(`--cfg\x1fcaller="with space"\x1f-Zthreads=${supplied.cores}`);
  expect(supplied.perf).toBe("1");
  expect(supplied.wasm).toBe("16");
  for (const profile of ["release", "wasm", "perf"]) {
    const shipping = run(["native", `wasm 1 ${profile}`]);
    expect(shipping.flags).not.toContain("link-arg=");
    expect(shipping.release).toBeUndefined();
    expect(shipping.perf).toBeUndefined();
    expect(shipping.wasm).toBeUndefined();
  }
  const invalid = command("bun scripts/build-env.ts native", { CARGO_BUILD_JOBS: "0" });
  expect(invalid.status).not.toBe(0);
  expect(invalid.stdout).toBe("");
});
