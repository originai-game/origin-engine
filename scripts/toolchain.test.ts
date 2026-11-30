// The vendored bun:test declarations move with bun (docs/ci.md §Toolchain):
// the version on packages/engine/vendor/bun-types/test.d.ts's first line,
// docs/ci.md's bun-types row and BUN_VERSION in scripts/install-tools.sh
// are one version.
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

const repo = join(import.meta.dir, "..");
const read = (path: string) => readFileSync(join(repo, path), "utf8");

test("the vendored bun-types, its docs/ci.md pin and BUN_VERSION are one version", () => {
  const bun = /^BUN_VERSION="\$\{BUN_VERSION:-([^}]+)\}"$/m.exec(read("scripts/install-tools.sh"))?.[1];
  const vendored = /^\/\/ bun-types (\S+):/.exec(read("packages/engine/vendor/bun-types/test.d.ts"))?.[1];
  const ci = read("docs/ci.md");
  const bunRow = /^\| bun \| ([^ |]+) \|/m.exec(ci)?.[1];
  const typesRow = /^\| bun-types [^|]*\| ([^ |]+) \|/m.exec(ci)?.[1];
  expect(bun, "BUN_VERSION in scripts/install-tools.sh").toBeDefined();
  expect({ vendored, bunRow, typesRow }, "move packages/engine/vendor/bun-types (README.md) and docs/ci.md with BUN_VERSION").toEqual({ vendored: bun, bunRow: bun, typesRow: bun });
  // The install test's image copies the same bun in.
  const dockerfile = read("tests/install/Dockerfile");
  expect(/COPY --from=oven\/bun:(\S+) \/usr\/local\/bin\/bun/.exec(dockerfile)?.[1]).toBe(bun);
});

// quick type-checks without building the web host, so a literal import of a
// build output (dist/) resolves only in a lane that happens to have one and
// fails quick in a fresh lane whatever its diff. Import it by a computed path.
test("type-checked engine sources import no build output by a literal path", () => {
  const glob = new Bun.Glob("{src,extensions,shell,tests,bench,scripts}/**/*.ts");
  const literal = /(?:\bfrom\s*|\bimport\s*\(\s*)["'][^"']*\/dist\//;
  const found = [...glob.scanSync(join(repo, "packages/engine"))].filter((f) => literal.test(read(`packages/engine/${f}`)));
  expect(found, "import dist/ modules by a computed path (fileURLToPath(new URL(...)))").toEqual([]);
});

test("build entry points scale dev work but preserve shipping codegen and flags", () => {
  const env = { ...process.env };
  for (const key of Object.keys(env)) if (/^(OG_BUILD_|CARGO_|RUSTFLAGS$|OG_GATE_THREADS$)/.test(key)) delete env[key];
  const command = (body: string, overrides: Record<string, string> = {}) => spawnSync("sh", ["-ec", body], { cwd: repo, env: { ...env, ...overrides }, encoding: "utf8" });
  const output = `bun -e 'console.log(JSON.stringify({jobs:process.env.CARGO_BUILD_JOBS, cores:process.env.OG_BUILD_CORES, flags:process.env.CARGO_ENCODED_RUSTFLAGS, cgu:process.env.CARGO_PROFILE_DEV_CODEGEN_UNITS, release:process.env.CARGO_PROFILE_RELEASE_CODEGEN_UNITS, perf:process.env.CARGO_PROFILE_PERF_CODEGEN_UNITS, wasm:process.env.CARGO_PROFILE_WASM_CODEGEN_UNITS}))'`;
  const run = (modes: string[], overrides: Record<string, string> = {}) => {
    const result = command([...modes.map(m => `value="$(bun scripts/build-env.ts ${m})"; eval "$value"`), output].join("; "), overrides);
    expect(result.status, result.stderr).toBe(0);
    return JSON.parse(result.stdout);
  };
  const native = run(["native"]), nested = run(["native", "wasm", "native"]);
  expect(nested).toEqual(native);
  expect(Number(native.jobs)).toBeGreaterThan(0);
  expect(Number(native.jobs)).toBeLessThanOrEqual(Number(native.cores));
  expect(native.cgu).toBe(native.cores);
  const shared = run(["native"], { OG_BUILD_SHARES: "999" });
  expect({ jobs: shared.jobs, cores: shared.cores, cgu: shared.cgu }).toEqual({ jobs: "1", cores: "1", cgu: "1" });
  const wasm = run(["native", "wasm 2"], { CARGO_BUILD_JOBS: "5" });
  expect(wasm.jobs).toBe("2");
  expect(wasm.flags).toBe(`-Zthreads=${wasm.cores}`);
  const supplied = run(["native", "wasm"], { CARGO_ENCODED_RUSTFLAGS: "--cfg\x1fcaller=\"with space\"", CARGO_PROFILE_PERF_CODEGEN_UNITS: "1", CARGO_PROFILE_WASM_CODEGEN_UNITS: "16" });
  expect(supplied.flags).toBe(`--cfg\x1fcaller="with space"\x1f-Zthreads=${supplied.cores}`);
  expect(supplied.perf).toBe("1");
  expect(supplied.wasm).toBe("16");
  for (const profile of ["release", "wasm", "perf"]) {
    const shipping = run(["native", `wasm 1 ${profile}`]);
    expect(shipping.flags).toBe("-Zthreads=4");
    expect(shipping.release).toBeUndefined();
    expect(shipping.perf).toBeUndefined();
    expect(shipping.wasm).toBeUndefined();
  }
  const invalid = command("bun scripts/build-env.ts native", { CARGO_BUILD_JOBS: "0" });
  expect(invalid.status).not.toBe(0);
  expect(invalid.stdout).toBe("");
});
