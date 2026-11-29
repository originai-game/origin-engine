// `og doctor`'s engine checks, as one JSON line: does this package's native
// addon load, is the web host's wasm built, and can this machine render a
// frame headless (Metal on a Mac, Vulkan on a GPU). No renderer is a
// supported configuration, not a problem: the playtests' frames are then
// unchecked (OG_RENDERER=none makes any machine so).
//
//   bun src/node/doctor.ts

import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { addonPath, loadNativeHost, native } from "./index.ts";
import { createEngine, type GameToken } from "../runtime.ts";
import { og } from "../index.ts";
import { decodeWire } from "../runtime/wire.ts";

const here = dirname(fileURLToPath(import.meta.url));
const pkg = join(here, "..", "..");
const version = (JSON.parse(readFileSync(join(pkg, "package.json"), "utf8")) as { version: string }).version;

const report: Record<string, unknown> = { package: pkg, version };
const addon = addonPath();
try {
  if (!existsSync(addon)) throw new Error(`no addon at ${addon}`);
  loadNativeHost(addon);
  report.addon = { ok: true, path: addon, views: native().og_node_views_mode() };
} catch (e) {
  report.addon = { ok: false, path: addon, reason: e instanceof Error ? e.message : String(e) };
}
const wasm = join(pkg, "dist", "web", "origin-engine_bg.wasm");
report.wasm = existsSync(wasm) ? { ok: true, path: wasm, bytes: statSync(wasm).size } : { ok: false, path: wasm };
const publishWasm = join(pkg, "dist", "web-publish", "origin-engine_bg.wasm");
report.publishWasm = existsSync(publishWasm) ? { ok: true, path: publishWasm, bytes: statSync(publishWasm).size } : { ok: false, path: publishWasm };
// The lanes variant (wasm atomics) beside the publish wasm: `og build`
// ships it for cross-origin isolated pages (docs/web-export.md §Lanes).
const lanesWasm = join(pkg, "dist", "web-publish", "origin-engine-lanes_bg.wasm");
report.lanesWasm = existsSync(lanesWasm) ? { ok: true, path: lanesWasm, bytes: statSync(lanesWasm).size } : { ok: false, path: lanesWasm };

if ((report.addon as { ok: boolean }).ok) {
  try {
    const t0 = performance.now();
    const created = createEngine(og.game({}) as unknown as GameToken);
    if (!created.ok) throw new Error(created.reason);
    const attached = decodeWire<{ ok: boolean; value?: string; reason?: string }>(native().og_node_attach_offscreen(created.value.id, 64, 64));
    if (!attached.ok) throw new Error(attached.reason);
    const frame = created.value.probe.capture(64, 64) as { width: number } | null;
    if (!frame) throw new Error("the renderer attached but produced no frame");
    report.renderer = { ok: true, tier: attached.value, ms: +(performance.now() - t0).toFixed(0) };
  } catch (e) {
    report.renderer = { ok: false, reason: e instanceof Error ? e.message : String(e) };
  }
} else {
  report.renderer = { ok: false, reason: "needs the native addon" };
}
process.stdout.write(JSON.stringify(report) + "\n");
