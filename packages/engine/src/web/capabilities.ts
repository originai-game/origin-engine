// Explicit async modular WASM capability sidecars (RFC-01 §3.4.5, Seam 6).
//
// Each optional capability (`physics3d`, `nav`, `procgen`, `story`, `motion`,
// `av1`) ships as a standalone WebAssembly module (`og-cap-<name>.wasm`)
// declared statically in `manifest.json`'s `"wasm"` section.
//
// Invariants:
// - Zero `WebAssembly.instantiate` / `instantiateStreaming` monkey-patching.
// - Zero synchronous XHR or blocking network calls.
// - Every capability is streamed asynchronously during the 4-track Parallel
//   DAG Web Boot and registered into `og-host-web`'s `CapabilityVTable` after
//   verifying `CAPABILITY_ABI_VERSION`, `SIM_ABI_ID`, and `HOST_BUILD_ID`.

import { decodeWire } from "../runtime/wire.ts";
import type { Result } from "../runtime/result.ts";
import { fetchResource } from "./fetch.js";

/** Shared capability linear-memory ABI version matching `crates/og-runtime/src/capability.rs`. */
export const CAPABILITY_ABI_VERSION = 1;

/** Standard opcode: ABI handshake and build identity verification. */
export const CAP_OP_HANDSHAKE = 0;
/** Standard opcode: deterministic capability descriptor readout. */
export const CAP_OP_INFO = 1;
/** Standard opcode: deterministic domain self-check hash. */
export const CAP_OP_DOMAIN_HASH = 2;

/** All canonical async WASM capability identifiers in deterministic order. */
export const CAPABILITY_NAMES = ["physics3d", "nav", "procgen", "story", "motion", "av1"] as const;

export type CapabilityName = (typeof CAPABILITY_NAMES)[number];

/** Returns true when `name` is one of the 6 canonical capability identifiers. */
export function isCapabilityName(name: string): name is CapabilityName {
  return (CAPABILITY_NAMES as readonly string[]).includes(name);
}

/**
 * Release / web `manifest.json` v2 `"wasm"` section (RFC-01 §6, Platform Contract).
 */
export interface WasmManifest {
  readonly core: string;
  readonly lanesCore: string | null;
  readonly capabilities: Readonly<Partial<Record<CapabilityName, string>>>;
}

/**
 * Per-build capability loading descriptor passed from `og-config` to the engine Worker.
 */
export interface CapabilitySpec {
  /** Base URL (CDN or page-relative directory) containing the capability `.wasm` files. */
  readonly base: string;
  /** Capability name -> relative file path or filename under `base`. */
  readonly files: Readonly<Partial<Record<CapabilityName, string>>>;
  /** Capabilities statically required by this game, preloaded concurrently during boot. */
  readonly required: readonly CapabilityName[];
  /** Optional SHA-256 hex digests per capability, verified as SRI before instantiation. */
  readonly hashes?: Readonly<Partial<Record<CapabilityName, string>>>;
}

/** Expected core build identities checked against every loaded capability module. */
export interface CapabilityHandshake {
  readonly abiVersion?: number;
  readonly simAbiId?: string;
  readonly hostBuildId?: string;
}

/** Raw C-ABI exports provided by each `og-cap-*.wasm` `cdylib` module. */
interface RawCapabilityExports {
  readonly memory: WebAssembly.Memory;
  readonly cap_abi_version: () => number;
  readonly cap_id_ptr: () => number;
  readonly cap_id_len: () => number;
  readonly cap_sim_abi_ptr: () => number;
  readonly cap_sim_abi_len: () => number;
  readonly cap_host_build_ptr: () => number;
  readonly cap_host_build_len: () => number;
  readonly cap_alloc: (len: number) => number;
  readonly cap_free: (ptr: number, len: number) => void;
  readonly cap_result_ptr: () => number;
  readonly cap_result_len: () => number;
  readonly cap_call: (op: number, ptr: number, len: number) => number;
}

/** One instantiated, handshake-verified capability sidecar. */
export interface CapabilityInstance {
  readonly name: CapabilityName;
  readonly abiVersion: number;
  readonly simAbiId: string;
  readonly hostBuildId: string;
  /** Synchronous linear-memory dispatch into the already-instantiated module. */
  call(op: number, payload?: Uint8Array): Uint8Array;
}

/** Async loader for optional capability sidecars (purely non-blocking). */
export interface CapabilityHost {
  /** Loads and verifies capability `name` asynchronously (deduplicated). */
  load(name: CapabilityName): Promise<CapabilityInstance>;
  /** Starts background async fetches for `names` without blocking. */
  preload?(names: readonly CapabilityName[]): void;
  /** Names of capabilities statically declared as required by the build. */
  readonly required?: readonly CapabilityName[];
}

/** Minimal `og-host-web` surface used to register verified capability vtables. */
export interface CapabilityRegistrationGlue {
  og_web_capability_abi_version?(): number;
  og_web_sim_abi_id?(): string;
  og_web_host_build_id?(): string;
  og_web_register_capability?(
    name: string,
    abiVersion: number,
    simAbiId: string,
    hostBuildId: string,
    invoker: (op: number, payload: Uint8Array) => Uint8Array | number,
  ): Uint8Array;
  og_web_lock_capabilities?(): void;
}

const textDecoder = new TextDecoder();

function readUtf8(memory: WebAssembly.Memory, ptr: number, len: number): string {
  if (len === 0) return "";
  return textDecoder.decode(new Uint8Array(memory.buffer, ptr, len));
}

function sha256HexToSri(hex: string | undefined): string | undefined {
  if (!hex || !/^[0-9a-f]{64}$/i.test(hex)) return undefined;
  let bin = "";
  for (let i = 0; i < 64; i += 2) {
    bin += String.fromCharCode(parseInt(hex.slice(i, i + 2), 16));
  }
  return `sha256-${btoa(bin)}`;
}

/** Parses and validates the `"wasm"` section of `manifest.json` v2. */
export function parseWasmManifest(raw: unknown): WasmManifest {
  if (!raw || typeof raw !== "object") {
    throw new Error("manifest.json: missing or invalid 'wasm' object");
  }
  const obj = raw as Record<string, unknown>;
  if (typeof obj.core !== "string" || obj.core.length === 0) {
    throw new Error("manifest.json: 'wasm.core' must be a non-empty string");
  }
  const lanesCore =
    obj.lanesCore === undefined || obj.lanesCore === null
      ? null
      : typeof obj.lanesCore === "string" && obj.lanesCore.length > 0
        ? obj.lanesCore
        : (() => {
            throw new Error("manifest.json: 'wasm.lanesCore' must be a non-empty string or null");
          })();
  const capsRaw = obj.capabilities;
  if (!capsRaw || typeof capsRaw !== "object" || Array.isArray(capsRaw)) {
    throw new Error("manifest.json: 'wasm.capabilities' must be an object");
  }
  const capabilities: Partial<Record<CapabilityName, string>> = {};
  for (const [key, value] of Object.entries(capsRaw as Record<string, unknown>)) {
    if (!isCapabilityName(key)) {
      throw new Error(`manifest.json: unknown capability '${key}' in 'wasm.capabilities'`);
    }
    if (typeof value !== "string" || value.length === 0) {
      throw new Error(`manifest.json: 'wasm.capabilities.${key}' must be a non-empty string`);
    }
    capabilities[key] = value;
  }
  return { core: obj.core, lanesCore, capabilities };
}

/** Wraps an instantiated `og-cap-*.wasm` `WebAssembly.Instance` after strict ABI verification. */
export function bindCapabilityInstance(
  name: CapabilityName,
  instance: WebAssembly.Instance,
  expected?: CapabilityHandshake,
): CapabilityInstance {
  const exp = instance.exports as unknown as Partial<RawCapabilityExports>;
  if (
    !(exp.memory instanceof WebAssembly.Memory) ||
    typeof exp.cap_abi_version !== "function" ||
    typeof exp.cap_id_ptr !== "function" ||
    typeof exp.cap_id_len !== "function" ||
    typeof exp.cap_sim_abi_ptr !== "function" ||
    typeof exp.cap_sim_abi_len !== "function" ||
    typeof exp.cap_host_build_ptr !== "function" ||
    typeof exp.cap_host_build_len !== "function" ||
    typeof exp.cap_alloc !== "function" ||
    typeof exp.cap_free !== "function" ||
    typeof exp.cap_result_ptr !== "function" ||
    typeof exp.cap_result_len !== "function" ||
    typeof exp.cap_call !== "function"
  ) {
    throw new Error(`capability '${name}' does not export the required cap_* linear-memory ABI`);
  }
  const raw = exp as RawCapabilityExports;
  const abiVersion = raw.cap_abi_version();
  const wantAbi = expected?.abiVersion ?? CAPABILITY_ABI_VERSION;
  if (abiVersion !== wantAbi) {
    throw new Error(`capability '${name}' ABI version mismatch: expected ${wantAbi}, got ${abiVersion}`);
  }
  const declaredId = readUtf8(raw.memory, raw.cap_id_ptr(), raw.cap_id_len());
  if (declaredId !== name) {
    throw new Error(`capability module reports id '${declaredId}', expected '${name}'`);
  }
  const simAbiId = readUtf8(raw.memory, raw.cap_sim_abi_ptr(), raw.cap_sim_abi_len());
  const hostBuildId = readUtf8(raw.memory, raw.cap_host_build_ptr(), raw.cap_host_build_len());
  if (expected?.simAbiId && simAbiId !== expected.simAbiId) {
    throw new Error(`capability '${name}' SIM_ABI_ID mismatch: expected ${expected.simAbiId}, got ${simAbiId}`);
  }
  if (expected?.hostBuildId && hostBuildId !== expected.hostBuildId) {
    throw new Error(`capability '${name}' HOST_BUILD_ID mismatch: expected ${expected.hostBuildId}, got ${hostBuildId}`);
  }
  return {
    name,
    abiVersion,
    simAbiId,
    hostBuildId,
    call(op: number, payload: Uint8Array = new Uint8Array(0)): Uint8Array {
      const len = payload.byteLength;
      const ptr = len > 0 ? raw.cap_alloc(len) : 0;
      try {
        if (len > 0) {
          new Uint8Array(raw.memory.buffer, ptr, len).set(payload);
        }
        const status = raw.cap_call(op, ptr, len);
        if (status < 0) {
          throw new Error(`capability '${name}' op ${op} failed with status ${status}`);
        }
        const outLen = raw.cap_result_len();
        if (outLen === 0) return new Uint8Array(0);
        const outPtr = raw.cap_result_ptr();
        return new Uint8Array(raw.memory.buffer, outPtr, outLen).slice();
      } finally {
        if (len > 0) raw.cap_free(ptr, len);
      }
    },
  };
}

/** Instantiates a capability `.wasm` sidecar asynchronously from a `Response` or byte buffer. */
export async function instantiateCapability(
  name: CapabilityName,
  source: Response | Uint8Array | ArrayBuffer,
  expected?: CapabilityHandshake,
): Promise<CapabilityInstance> {
  let instance: WebAssembly.Instance;
  if (source instanceof Response) {
    if (typeof WebAssembly.instantiateStreaming === "function") {
      try {
        const result = await WebAssembly.instantiateStreaming(source.clone(), {});
        instance = result.instance;
      } catch {
        const bytes = await source.arrayBuffer();
        const result = await WebAssembly.instantiate(bytes, {});
        instance = result.instance;
      }
    } else {
      const bytes = await source.arrayBuffer();
      const result = await WebAssembly.instantiate(bytes, {});
      instance = result.instance;
    }
  } else {
    const buffer = source instanceof Uint8Array ? source : new Uint8Array(source);
    const result = await WebAssembly.instantiate(buffer as BufferSource, {});
    instance = result instanceof WebAssembly.Instance ? result : result.instance;
  }
  return bindCapabilityInstance(name, instance, expected);
}

/** Resolves the URL for capability `name` under `spec.base`. */
export function capabilityUrl(name: CapabilityName, spec: CapabilitySpec): string {
  const file = spec.files[name] ?? `capabilities/og-cap-${name}.wasm`;
  if (/^https?:\/\//i.test(file)) return file;
  const base = spec.base.endsWith("/") ? spec.base : `${spec.base}/`;
  return new URL(file, base).href;
}

/**
 * Browser async capability host: fetches `og-cap-*.wasm` via `fetchResource`
 * with CORS + SRI verification and compiles asynchronously (zero blocking I/O).
 */
export function fetchCapabilityHost(spec: CapabilitySpec, expected?: CapabilityHandshake): CapabilityHost {
  const inflight = new Map<CapabilityName, Promise<CapabilityInstance>>();

  const load = (name: CapabilityName): Promise<CapabilityInstance> => {
    const existing = inflight.get(name);
    if (existing) return existing;
    const url = capabilityUrl(name, spec);
    const integrity = sha256HexToSri(spec.hashes?.[name]);
    const promise = fetchResource(url, {
      mode: "cors",
      credentials: "omit",
      ...(integrity ? { integrity } : {}),
    })
      .then((response) => instantiateCapability(name, response, expected))
      .catch((error: unknown) => {
        if (inflight.get(name) === promise) inflight.delete(name);
        throw error;
      });
    inflight.set(name, promise);
    return promise;
  };

  const preload = (names: readonly CapabilityName[]): void => {
    for (const name of names) {
      load(name).catch(() => {});
    }
  };

  // Start downloading all statically declared required capabilities immediately.
  if (spec.required.length > 0) preload(spec.required);

  return { load, preload, required: spec.required };
}

/** Active capability registry state for the current JS Worker/process. */
export class CapabilityLoader {
  private readonly host: CapabilityHost | null;
  private readonly loaded = new Map<CapabilityName, CapabilityInstance>();
  private readonly inflight = new Map<CapabilityName, Promise<CapabilityInstance>>();
  private readonly registered = new Set<CapabilityName>();
  private locked = false;

  constructor(host: CapabilityHost | null = null) {
    this.host = host;
  }

  /** Whether simulation has started (no blocking loads allowed after lock). */
  get isLocked(): boolean {
    return this.locked;
  }

  /** Concurrently loads all named capabilities asynchronously. */
  async loadAll(names: readonly CapabilityName[]): Promise<CapabilityInstance[]> {
    const unique = [...new Set(names)];
    return Promise.all(unique.map((name) => this.load(name)));
  }

  /** Loads one capability asynchronously (deduplicated). */
  async load(name: CapabilityName): Promise<CapabilityInstance> {
    const cached = this.loaded.get(name);
    if (cached) return cached;
    const pending = this.inflight.get(name);
    if (pending) return pending;
    if (!this.host) {
      throw new Error(`capability '${name}' requested with no CapabilityHost configured`);
    }
    const promise = this.host
      .load(name)
      .then((instance) => {
        this.loaded.set(name, instance);
        this.inflight.delete(name);
        return instance;
      })
      .catch((err: unknown) => {
        this.inflight.delete(name);
        throw err;
      });
    this.inflight.set(name, promise);
    return promise;
  }

  /** Registers an already-loaded capability into `og-host-web`'s `CapabilityVTable`. */
  registerIntoHost(instance: CapabilityInstance, glue: CapabilityRegistrationGlue): void {
    if (this.registered.has(instance.name)) return;
    if (!glue.og_web_register_capability) {
      this.registered.add(instance.name);
      return;
    }
    const raw = glue.og_web_register_capability(
      instance.name,
      instance.abiVersion,
      instance.simAbiId,
      instance.hostBuildId,
      (op, payload) => {
        try {
          return instance.call(op, payload);
        } catch {
          return -1;
        }
      },
    );
    const answer = decodeWire<Result<void>>(raw);
    if (!answer.ok) {
      throw new Error(`failed to register capability '${instance.name}': ${answer.reason}`);
    }
    this.registered.add(instance.name);
  }

  /** Registers every loaded capability into `glue` and optionally locks for tick 0. */
  registerAllIntoHost(glue: CapabilityRegistrationGlue, lock = false): CapabilityName[] {
    const names = this.loadedNames();
    for (const name of names) {
      const inst = this.loaded.get(name);
      if (inst) this.registerIntoHost(inst, glue);
    }
    if (lock) this.lockForSimulation(glue);
    return names;
  }

  /** Waits for any async prefetch loads started before tick 0. */
  async settle(): Promise<void> {
    while (this.inflight.size > 0) {
      await Promise.allSettled([...this.inflight.values()]);
    }
  }

  /** Locks the loader and core WASM registry before tick 0. */
  lockForSimulation(glue?: CapabilityRegistrationGlue): void {
    this.locked = true;
    glue?.og_web_lock_capabilities?.();
  }

  /** Returns loaded capability names in canonical sorted order. */
  loadedNames(): CapabilityName[] {
    return CAPABILITY_NAMES.filter((name) => this.loaded.has(name));
  }

  /** Returns a loaded capability instance, or null if not loaded. */
  get(name: CapabilityName): CapabilityInstance | null {
    return this.loaded.get(name) ?? null;
  }
}

let activeLoader: CapabilityLoader = new CapabilityLoader(null);

/** Installs a fresh process-level {@link CapabilityLoader} for the current web host. */
export function initCapabilityLoader(host: CapabilityHost | null): CapabilityLoader {
  activeLoader = new CapabilityLoader(host);
  return activeLoader;
}

/** Returns the active {@link CapabilityLoader}. */
export function capabilityLoader(): CapabilityLoader {
  return activeLoader;
}

/** Loads the named capabilities asynchronously through the active loader. */
export async function loadCapabilities(names: readonly string[]): Promise<CapabilityInstance[]> {
  const valid = names.filter(isCapabilityName);
  if (valid.length === 0) return [];
  return activeLoader.loadAll(valid);
}

/** Waits for all in-flight capability loads in the active loader. */
export async function settleCapabilities(): Promise<void> {
  await activeLoader.settle();
}

/** Returns canonical names of capabilities loaded into the active loader. */
export function loadedCapabilities(): CapabilityName[] {
  return activeLoader.loadedNames();
}
