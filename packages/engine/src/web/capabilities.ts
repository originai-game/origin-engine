// Release / web `manifest.json` `"wasm"` schema and capability identifier helpers.

/** All canonical async WASM capability identifiers in deterministic order. */
export const CAPABILITY_NAMES = ["physics3d", "nav", "procgen", "story", "motion", "av1"] as const;

export type CapabilityName = (typeof CAPABILITY_NAMES)[number];

/** Returns true when `name` is one of the 6 canonical capability identifiers. */
export function isCapabilityName(name: string): name is CapabilityName {
  return (CAPABILITY_NAMES as readonly string[]).includes(name);
}

/** Release / web `manifest.json` `"wasm"` section. */
export interface WasmManifest {
  readonly core: string;
  readonly lanesCore: string | null;
  readonly capabilities: Readonly<Partial<Record<CapabilityName, string>>>;
}

/** Per-build capability descriptor passed from `og-config` to the engine Worker. */
export interface CapabilitySpec {
  readonly base: string;
  readonly files: Readonly<Partial<Record<CapabilityName, string>>>;
  readonly required: readonly CapabilityName[];
  readonly hashes?: Readonly<Partial<Record<CapabilityName, string>>>;
}

/** Parses and validates the `"wasm"` section of `manifest.json`. */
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
