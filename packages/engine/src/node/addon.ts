import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { ENGINE_BUILD } from "../build-identity.ts";
import type { HostAbi } from "../generated/abi.ts";
import type { NativeExtras } from "./index.ts";

/**
 * The addon the native loader uses: `OG_NATIVE_ADDON`, else this package's
 * `native/origin-engine.<platform>-<arch>.node` (a checkout's build), else the
 * per-platform package npm installed through optionalDependencies
 * (`@origingame/engine-<platform>-<arch>/origin-engine.node`).
 */
export function addonPath(): string {
  const fromEnv = process.env.OG_NATIVE_ADDON;
  if (fromEnv) return resolve(fromEnv);
  const here = dirname(fileURLToPath(import.meta.url));
  const platform = `${process.platform}-${process.arch}`;
  const local = join(here, "..", "..", "native", `origin-engine.${platform}.node`);
  if (existsSync(local)) return local;
  try {
    const require = createRequire(import.meta.url) as unknown as { resolve(id: string): string };
    return require.resolve(`@origingame/engine-${platform}/origin-engine.node`);
  } catch {
    return local;
  }
}

/** How to rebuild a host built from other sources: og with its native addon, or the web host (`web`, or a publish build's `web-publish`). */
export function rebuildFix(host: "native" | "web" | "web-publish"): string {
  const packageRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
  const checkout = resolve(packageRoot, "..", "..");
  if (!existsSync(join(checkout, "Cargo.toml"))) return "reinstall the engine (curl -fsSL https://origin-engine-builds.s3.bhs.io.cloud.ovh.net/main/install.sh | sh) and run the og it installs";
  if (host === "web") return `rebuild the web host: \`RUSTC_WRAPPER= scripts/check.sh full --only web-ready\` in ${checkout}`;
  if (host === "web-publish") return `rebuild the publish web host: \`RUSTC_WRAPPER= bash scripts/release-wasm.sh --development && RUSTC_WRAPPER= OG_GATE=1 sh packages/engine/scripts/build.sh\` in ${checkout}`;
  let profile = "release";
  try {
    profile = readFileSync(join(packageRoot, "native", "build-profile"), "utf8").trim() || profile;
  } catch {}
  const build = {
    dev: "OG_GATE=1 sh packages/engine/scripts/build.sh --native",
    perf: "OG_PERF=1 sh packages/engine/scripts/build.sh --native",
    iterate: "sh packages/engine/scripts/build.sh --iterate",
  }[profile] ?? "OG_RELEASE=1 sh packages/engine/scripts/build.sh --native";
  return `rebuild og and the host library together: \`RUSTC_WRAPPER= ${build}\` in ${checkout} (rebuilding og alone leaves the host behind)`;
}

/** Load and check every native entry point before interpreting its ABI. */
export function loadAddon(path: string = addonPath()) {
  if (!existsSync(path)) {
    throw new Error(`no native addon at ${path}: build it with \`bun run build\` in packages/engine (scripts/build.sh), or point OG_NATIVE_ADDON at one`);
  }
  const addon = createRequire(import.meta.url)(path) as HostAbi<unknown> & NativeExtras & {
    og_node_build(): string;
    og_node_jsx(path: string, source: string): Uint8Array;
  };
  const expected = process.env.OG_ENGINE_BUILD ?? ENGINE_BUILD;
  const actual = addon.og_node_build?.();
  if (actual !== expected) {
    let fix = rebuildFix("native");
    if (process.env.OG_NATIVE_ADDON) fix += "; point OG_NATIVE_ADDON at that rebuilt host library, or unset it";
    throw new Error(`the native host library ${path} was built from other engine sources than this og: og expects build ${expected}, the library reports ${actual ?? "none (no build identity)"}. Fix: ${fix}`);
  }
  return addon;
}
