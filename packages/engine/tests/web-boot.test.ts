// Track 3A contract tests: explicit modular WASM capabilities, zero sync XHR,
// zero regex wasm-split, manifest.json v2 `"wasm"` schema, and 4-track Parallel
// DAG Web Boot (RFC-01 §3.4.5, §4.3, §6).

import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import {
  CAPABILITY_ABI_VERSION,
  CAPABILITY_NAMES,
  CapabilityLoader,
  instantiateCapability,
  parseWasmManifest,
  type CapabilityHost,
  type CapabilityName,
  type CapabilityRegistrationGlue,
} from "../src/web/capabilities.ts";
import { probeSharedWasmMemory, runParallelBootDag } from "../src/web/dag-boot.ts";
import { LANES_POOL_DEADLINE_MS } from "../src/web/host.ts";
import { encodeWire } from "../src/runtime/wire.ts";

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

// Minimal LEB128 unsigned encoder for hand-assembled test WASM modules.
function uleb(n: number): number[] {
  const out: number[] = [];
  let v = n >>> 0;
  do {
    let b = v & 0x7f;
    v >>>= 7;
    if (v !== 0) b |= 0x80;
    out.push(b);
  } while (v !== 0);
  return out;
}

function section(id: number, body: number[]): number[] {
  return [id, ...uleb(body.length), ...body];
}

function vec(items: number[][]): number[] {
  return [...uleb(items.length), ...items.flat()];
}

function wasmStr(s: string): number[] {
  const bytes = [...new TextEncoder().encode(s)];
  return [...uleb(bytes.length), ...bytes];
}

/**
 * Builds a real, valid, self-contained WebAssembly module implementing the
 * `og-cap-*.wasm` linear-memory C ABI (`cap_abi_version`, `cap_id_*`,
 * `cap_sim_abi_*`, `cap_host_build_*`, `cap_alloc`, `cap_free`,
 * `cap_result_*`, `cap_call`) for deterministic unit testing.
 *
 * Memory layout (1 page = 64 KiB):
 *   0x0000..0x00FF: id, simAbiId, hostBuildId UTF-8 strings
 *   0x0100..0x01FF: static scratch allocation returned by `cap_alloc`
 *   0x0200..0x02FF: result buffer returned by `cap_result_ptr`
 *   global 0 (mut i32): last result length
 */
function buildTestCapabilityWasm(
  id: string,
  simAbiId: string,
  hostBuildId: string,
  abiVersion = CAPABILITY_ABI_VERSION,
): Uint8Array {
  const enc = new TextEncoder();
  const idBytes = [...enc.encode(id)];
  const simBytes = [...enc.encode(simAbiId)];
  const hostBytes = [...enc.encode(hostBuildId)];

  const idPtr = 0;
  const simPtr = idPtr + idBytes.length;
  const hostPtr = simPtr + simBytes.length;
  const allocPtr = 0x100;
  const resultPtr = 0x200;

  // Types:
  // 0: () -> i32
  // 1: (i32) -> i32          (cap_alloc)
  // 2: (i32, i32) -> ()      (cap_free)
  // 3: (i32, i32, i32) -> i32 (cap_call)
  const types = vec([
    [0x60, 0x00, 0x01, 0x7f],
    [0x60, 0x01, 0x7f, 0x01, 0x7f],
    [0x60, 0x02, 0x7f, 0x7f, 0x00],
    [0x60, 0x03, 0x7f, 0x7f, 0x7f, 0x01, 0x7f],
  ]);

  const i32Const = (v: number): number[] => {
    // Signed LEB128 for small non-negative or negative values.
    const out: number[] = [0x41];
    let val = v | 0;
    for (;;) {
      const byte = val & 0x7f;
      val >>= 7;
      const done = (val === 0 && (byte & 0x40) === 0) || (val === -1 && (byte & 0x40) !== 0);
      out.push(done ? byte : byte | 0x80);
      if (done) break;
    }
    return out;
  };

  const fnConst = (v: number): number[] => [0x00, ...i32Const(v), 0x0b];
  const wrapBody = (b: number[]): number[] => [...uleb(b.length), ...b];

  // Functions:
  // 0: cap_abi_version -> abiVersion
  // 1: cap_id_ptr -> idPtr
  // 2: cap_id_len -> idBytes.length
  // 3: cap_sim_abi_ptr -> simPtr
  // 4: cap_sim_abi_len -> simBytes.length
  // 5: cap_host_build_ptr -> hostPtr
  // 6: cap_host_build_len -> hostBytes.length
  // 7: cap_alloc(len) -> allocPtr
  // 8: cap_free(ptr, len) -> ()
  // 9: cap_result_ptr -> resultPtr
  // 10: cap_result_len -> global.get 0
  // 11: cap_call(op, ptr, len) -> echoes [op_low_byte, ...first_byte_if_any] into resultPtr; returns -1 if op == 99
  const funcTypes = vec([
    [0], [0], [0], [0], [0], [0], [0], [1], [2], [0], [0], [3],
  ]);

  const callBody = [
    0x00, // 0 locals
    // if op == 99 -> return -1
    0x20, 0x00, // local.get 0 (op)
    ...i32Const(99),
    0x46, // i32.eq
    0x04, 0x40, // if void
    ...i32Const(0),
    0x24, 0x00, // global.set 0 (result_len = 0)
    ...i32Const(-1),
    0x0f, // return
    0x0b, // end if
    // result[0] = op & 0xff
    ...i32Const(resultPtr),
    0x20, 0x00,
    0x3a, 0x00, 0x00, // i32.store8
    // if len > 0: result[1] = mem[ptr], result_len = 2; else result_len = 1
    0x20, 0x02, // local.get 2 (len)
    ...i32Const(0),
    0x4a, // i32.gt_s
    0x04, 0x40, // if
    ...i32Const(resultPtr + 1),
    0x20, 0x01, // local.get 1 (ptr)
    0x2d, 0x00, 0x00, // i32.load8_u
    0x3a, 0x00, 0x00, // i32.store8
    ...i32Const(2),
    0x24, 0x00, // global.set 0
    0x05, // else
    ...i32Const(1),
    0x24, 0x00, // global.set 0
    0x0b, // end if
    ...i32Const(0), // return 0
    0x0b, // end func
  ];

  const bodies = vec([
    wrapBody(fnConst(abiVersion)),
    wrapBody(fnConst(idPtr)),
    wrapBody(fnConst(idBytes.length)),
    wrapBody(fnConst(simPtr)),
    wrapBody(fnConst(simBytes.length)),
    wrapBody(fnConst(hostPtr)),
    wrapBody(fnConst(hostBytes.length)),
    wrapBody(fnConst(allocPtr)),
    wrapBody([0x00, 0x0b]),
    wrapBody(fnConst(resultPtr)),
    wrapBody([0x00, 0x23, 0x00, 0x0b]),
    wrapBody(callBody),
  ]);

  // Memory section: 1 page minimum
  const memories = vec([[0x00, 0x01]]);
  // Global section: 1 mutable i32 = 0 (result_len)
  const globals = vec([[0x7f, 0x01, 0x41, 0x00, 0x0b]]);

  const exp = (name: string, kind: number, idx: number): number[] => [...wasmStr(name), kind, ...uleb(idx)];
  const exports = vec([
    exp("memory", 0x02, 0),
    exp("cap_abi_version", 0x00, 0),
    exp("cap_id_ptr", 0x00, 1),
    exp("cap_id_len", 0x00, 2),
    exp("cap_sim_abi_ptr", 0x00, 3),
    exp("cap_sim_abi_len", 0x00, 4),
    exp("cap_host_build_ptr", 0x00, 5),
    exp("cap_host_build_len", 0x00, 6),
    exp("cap_alloc", 0x00, 7),
    exp("cap_free", 0x00, 8),
    exp("cap_result_ptr", 0x00, 9),
    exp("cap_result_len", 0x00, 10),
    exp("cap_call", 0x00, 11),
  ]);

  const dataBytes = [...idBytes, ...simBytes, ...hostBytes];
  const data = vec([[0x00, ...i32Const(0), 0x0b, ...uleb(dataBytes.length), ...dataBytes]]);

  return new Uint8Array([
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
    ...section(1, types),
    ...section(3, funcTypes),
    ...section(5, memories),
    ...section(6, globals),
    ...section(7, exports),
    ...section(10, bodies),
    ...section(11, data),
  ]);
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
  test("parses valid manifest.json v2 wasm section with all 6 capabilities", () => {
    const parsed = parseWasmManifest({
      core: "og-core.abcdef012345.wasm",
      lanesCore: "og-core-lanes.012345abcdef.wasm",
      capabilities: {
        physics3d: "og-cap-physics3d.111111111111.wasm",
        nav: "og-cap-nav.222222222222.wasm",
        procgen: "og-cap-procgen.333333333333.wasm",
        story: "og-cap-story.444444444444.wasm",
        motion: "og-cap-motion.555555555555.wasm",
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

describe("Track 3A: explicit CapabilityLoader and CapabilityVTable registration", () => {
  const SIM_ABI = "a".repeat(64);
  const HOST_BUILD = "b".repeat(64);

  test("instantiates real WASM capability binary, verifies handshake, and dispatches via linear memory", async () => {
    const wasm = buildTestCapabilityWasm("physics3d", SIM_ABI, HOST_BUILD);
    const cap = await instantiateCapability("physics3d", wasm, {
      abiVersion: CAPABILITY_ABI_VERSION,
      simAbiId: SIM_ABI,
      hostBuildId: HOST_BUILD,
    });
    expect(cap.name).toBe("physics3d");
    expect(cap.abiVersion).toBe(CAPABILITY_ABI_VERSION);
    expect(cap.simAbiId).toBe(SIM_ABI);
    expect(cap.hostBuildId).toBe(HOST_BUILD);

    const out = cap.call(7, new Uint8Array([0x42]));
    expect([...out]).toEqual([7, 0x42]);
    expect(() => cap.call(99)).toThrow(/failed with status -1/);
  });

  test("rejects ABI version, SIM_ABI_ID, and HOST_BUILD_ID mismatches", async () => {
    const badAbi = buildTestCapabilityWasm("nav", SIM_ABI, HOST_BUILD, CAPABILITY_ABI_VERSION + 1);
    await expect(instantiateCapability("nav", badAbi)).rejects.toThrow(/ABI version mismatch/);

    const badSim = buildTestCapabilityWasm("nav", "c".repeat(64), HOST_BUILD);
    await expect(
      instantiateCapability("nav", badSim, { simAbiId: SIM_ABI, hostBuildId: HOST_BUILD }),
    ).rejects.toThrow(/SIM_ABI_ID mismatch/);

    const badHost = buildTestCapabilityWasm("nav", SIM_ABI, "d".repeat(64));
    await expect(
      instantiateCapability("nav", badHost, { simAbiId: SIM_ABI, hostBuildId: HOST_BUILD }),
    ).rejects.toThrow(/HOST_BUILD_ID mismatch/);
  });

  test("2D game loads 0 sidecars; 3D+Nav game loads both in parallel, registers vtables, and locks before tick 0", async () => {
    const requested: CapabilityName[] = [];
    const host: CapabilityHost = {
      async load(name: CapabilityName) {
        requested.push(name);
        const bytes = buildTestCapabilityWasm(name, SIM_ABI, HOST_BUILD);
        return instantiateCapability(name, bytes, { simAbiId: SIM_ABI, hostBuildId: HOST_BUILD });
      },
    };

    // 2D game: no sidecars requested.
    const loader2d = new CapabilityLoader(host);
    await loader2d.loadAll([]);
    expect(requested).toEqual([]);
    expect(loader2d.loadedNames()).toEqual([]);

    // 3D + Nav game: both loaded concurrently and registered into host vtable before tick 0.
    const loader3d = new CapabilityLoader(host);
    await loader3d.loadAll(["nav", "physics3d"]);
    expect(requested).toEqual(["nav", "physics3d"]);
    expect(loader3d.loadedNames()).toEqual(["physics3d", "nav"]);

    const registered = new Map<string, (op: number, payload: Uint8Array) => Uint8Array | number>();
    let locked = false;
    const mockGlue: CapabilityRegistrationGlue = {
      og_web_register_capability(name, abi, sim, hostId, invoker) {
        expect(abi).toBe(CAPABILITY_ABI_VERSION);
        expect(sim).toBe(SIM_ABI);
        expect(hostId).toBe(HOST_BUILD);
        registered.set(name, invoker);
        return encodeWire({ ok: true, value: null });
      },
      og_web_lock_capabilities() {
        locked = true;
      },
    };

    const names = loader3d.registerAllIntoHost(mockGlue, true);
    expect(names).toEqual(["physics3d", "nav"]);
    expect(locked).toBe(true);
    expect(loader3d.isLocked).toBe(true);
    expect(registered.has("physics3d")).toBe(true);
    expect(registered.has("nav")).toBe(true);
    expect([...(registered.get("physics3d")!(5, new Uint8Array([0x7f])) as Uint8Array)]).toEqual([5, 0x7f]);
  });
});
