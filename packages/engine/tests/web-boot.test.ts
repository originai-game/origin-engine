// Track 3A contract tests: explicit modular WASM capabilities, zero sync XHR,
// zero regex wasm-split, manifest.json v2 `"wasm"` schema, and 4-track Parallel
// DAG Web Boot (RFC-01 §3.4.5, §4.3, §6).

import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import {
  CAPABILITY_NAMES,
  parseWasmManifest,
} from "../src/web/capabilities.ts";
import { probeSharedWasmMemory, runParallelBootDag } from "../src/web/dag-boot.ts";
import { LANES_POOL_DEADLINE_MS, loadWebHost } from "../src/web/host.ts";

const PKG_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const REPO_ROOT = resolve(PKG_ROOT, "../..");

function walkFiles(dir: string): string[] {
  const out: string[] = [];
  if (!existsSync(dir)) return out;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) out.push(...walkFiles(full));
    else if (entry.isFile()) out.push(full);
  }
  return out.sort();
}

describe("Track 3A: zero regex wasm-split and zero sync XHR invariants", () => {
  test("obsolete wasm-split and sync XHR files are permanently deleted", () => {
    const deleted = [
      "packages/engine/scripts/wasm-modules.json",
      "packages/engine/scripts/wasm-split.ts",
      "packages/engine/scripts/wasm-split-data.ts",
      "packages/engine/scripts/wasm-profile.ts",
      "packages/engine/scripts/og-pool-split.js",
      "packages/engine/src/web/split.ts",
      "packages/engine/src/web/split-protocol.js",
      "packages/engine/src/web/split-protocol.d.ts",
    ];
    for (const rel of deleted) {
      expect(existsSync(join(REPO_ROOT, rel))).toBe(false);
    }
  });

  test("web host runtime has 0 XMLHttpRequest, 0 fetchResourceSync, 0 loadSync, and 0 WebAssembly.instantiate monkey-patches", () => {
    const files = [
      ...walkFiles(join(PKG_ROOT, "src/web")),
      ...walkFiles(join(PKG_ROOT, "scripts")),
    ];
    expect(files.length).toBeGreaterThan(10);
    for (const file of files) {
      const text = readFileSync(file, "utf8");
      expect(text).not.toMatch(/\bXMLHttpRequest\b/);
      expect(text).not.toMatch(/\bfetchResourceSync\b/);
      expect(text).not.toMatch(/\bloadSync\b/);
      expect(text).not.toMatch(/\binstantiateSplit\b/);
      expect(text).not.toMatch(/WebAssembly\s*\.\s*instantiate\s*=/);
      expect(text).not.toMatch(/wa\s*\[\s*k\s*\]\s*=/);
    }
  });

  test("lanes pool startup deadline is capped at 2 seconds (no 10s hang)", () => {
    expect(LANES_POOL_DEADLINE_MS).toBe(2_000);
  });
});

describe("Track 3A: manifest.json v2 wasm schema", () => {
  test("parses valid manifest.json v2 wasm section with canonical capabilities", () => {
    const parsed = parseWasmManifest({
      core: "og-core.abcdef012345.wasm",
      lanesCore: "og-core-lanes.012345abcdef.wasm",
      capabilities: {
        av1: "og-cap-av1.666666666666.wasm",
      },
    });
    expect(parsed.core).toBe("og-core.abcdef012345.wasm");
    expect(parsed.lanesCore).toBe("og-core-lanes.012345abcdef.wasm");
    expect(Object.keys(parsed.capabilities).sort()).toEqual([...CAPABILITY_NAMES].sort());
  });

  test("accepts null lanesCore and empty capabilities for pure 2D games", () => {
    const parsed = parseWasmManifest({
      core: "og-core.deadbeef1234.wasm",
      lanesCore: null,
      capabilities: {},
    });
    expect(parsed.lanesCore).toBeNull();
    expect(parsed.capabilities).toEqual({});
  });

  test("rejects unknown capability names and malformed manifests", () => {
    expect(() => parseWasmManifest({ core: "og-core.wasm", capabilities: { world3d: "x.wasm" } })).toThrow(/unknown capability/);
    expect(() => parseWasmManifest({ core: "", capabilities: {} })).toThrow(/wasm\.core/);
    expect(() => parseWasmManifest({ wasmSplit: {} })).toThrow(/wasm\.core/);
  });
});

describe("Track 3A: 4-track Parallel DAG Web Boot", () => {
  test("launches all 4 tracks (gpu, wasm, basis, bundle) concurrently before any track finishes", async () => {
    const events: string[] = [];
    const gates: Record<string, () => void> = {};
    const waitGate = (name: string) =>
      new Promise<void>((resolve) => {
        gates[name] = resolve;
      });

    let clock = 0;
    const bootPromise = runParallelBootDag(
      {
        trackGpu: async () => {
          events.push("start:gpu");
          await waitGate("gpu");
          clock += 10;
          events.push("end:gpu");
          return "webgpu";
        },
        trackWasm: async () => {
          events.push("start:wasm");
          await waitGate("wasm");
          clock += 20;
          events.push("end:wasm");
          return { core: "og-core.wasm", caps: ["physics3d", "nav"] };
        },
        trackBasis: async () => {
          events.push("start:basis");
          await waitGate("basis");
          clock += 5;
          events.push("end:basis");
          return new Uint8Array([1, 2, 3]);
        },
        trackBundle: async () => {
          events.push("start:bundle");
          await waitGate("bundle");
          clock += 15;
          events.push("end:bundle");
          return { files: 12 };
        },
      },
      () => clock,
    );

    // Every track MUST have started before a single gate is released (no serial waterfall).
    expect(events).toEqual(["start:gpu", "start:wasm", "start:basis", "start:bundle"]);

    // Release in arbitrary out-of-order completion order.
    gates.basis!();
    gates.gpu!();
    gates.bundle!();
    gates.wasm!();

    const result = await bootPromise;
    expect(result.gpu).toBe("webgpu");
    expect(result.wasm.caps).toEqual(["physics3d", "nav"]);
    expect(result.basis.length).toBe(3);
    expect(result.bundle.files).toBe(12);
    expect(result.timings.gpu.startedMs).toBe(0);
    expect(result.timings.wasm.startedMs).toBe(0);
    expect(result.timings.basis.startedMs).toBe(0);
    expect(result.timings.bundle.startedMs).toBe(0);
  });

  test("fast SAB memory probe completes synchronously without throwing", () => {
    const ok = probeSharedWasmMemory();
    expect(typeof ok).toBe("boolean");
  });
});

test("a browser without WebAssembly SIMD is told so before the module is compiled", async () => {
  const validate = WebAssembly.validate;
  let compiled = false;
  WebAssembly.validate = () => false;
  try {
    const glue = { default: async () => ((compiled = true), { memory: new WebAssembly.Memory({ initial: 1 }) }), og_web_init() {} };
    await expect(loadWebHost(glue)).rejects.toThrow("does not support WebAssembly SIMD");
    expect(compiled).toBe(false);
  } finally {
    WebAssembly.validate = validate;
  }
});
