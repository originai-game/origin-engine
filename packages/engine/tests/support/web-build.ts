import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { webBuildMismatch, type WebGlue } from "../../src/web/host.ts";
import { ENGINE_BUILD } from "../../src/build-identity.ts";
import { instantiateSplit } from "../../src/web/split.ts";

declare const Bun: {
  spawnSync(cmd: string[], options: { stdout: "pipe"; stderr: "pipe" }): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
};

// Keep wasm memory and split-loader hooks out of the test runner, as gpu.ts does.
if (import.meta.main) {
  const dir = new URL(`../../dist/${process.argv[2]}/`, import.meta.url);
  const script = fileURLToPath(new URL("origin-engine.js", dir));
  const wasm = fileURLToPath(new URL("origin-engine_bg.wasm", dir));
  let glue: Record<string, unknown> = {};
  if (existsSync(script) && existsSync(wasm)) {
    const module: WebGlue = await import(pathToFileURL(script).href);
    await instantiateSplit(null, () => module.default({ module_or_path: readFileSync(wasm) }));
    glue = module;
  }
  process.stdout.write(webBuildMismatch(glue, process.env.OG_ENGINE_BUILD ?? ENGINE_BUILD) ?? "");
}

/** Inspect the compiled host without binding a runtime or creating a world. */
export function webBuildReason(variant: "web" | "web-publish" = "web"): string | null {
  const probe = Bun.spawnSync(["bun", fileURLToPath(import.meta.url), variant], { stdout: "pipe", stderr: "pipe" });
  if (probe.exitCode !== 0) throw new Error(new TextDecoder().decode(probe.stderr));
  const reason = new TextDecoder().decode(probe.stdout).trim() || null;
  if (reason) console.warn(`${variant}: skipping cross-host checks: ${reason}`);
  return reason;
}
