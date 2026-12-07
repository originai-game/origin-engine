// The public UI matrix contract without a GPU: run the real matrix driver
// against a recording host. Isolate module mocks from every other bun test.
import { expect, mock, test } from "bun:test";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

declare const Bun: {
  spawnSync(cmd: string[]): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
};

async function exerciseMatrix(): Promise<void> {
  type World = { layout?: string | undefined; viewport?: { width: number; height: number; dpr: number } | undefined; textScale?: number | undefined; script?: string | undefined; destroyed: boolean };
  type Sample = { layout?: string | undefined; viewport?: { width: number; height: number; dpr: number } | undefined; textScale?: number | undefined; script?: string | undefined };
  const worlds: World[] = [];
  const samples: Sample[] = [];
  let residentOn = false;
  mock.module("../src/node/index.ts", () => ({
    loadNativeHost() {},
    native: () => ({
      og_node_resident: (on: boolean) => { residentOn = on; },
      og_node_ui_frame: (id: number) => {
        const w = worlds[id - 1];
        if (w) samples.push({ layout: w.layout, viewport: w.viewport, textScale: w.textScale, script: w.script });
        return new Uint8Array();
      },
    }),
    attachRenderer: () => ({ ok: true, value: "none" }),
  }));
  mock.module("../src/node/platform.ts", () => ({ nativePlatform: () => ({}) }));
  mock.module("../src/node/project.ts", () => ({ readProject: () => null, readStringTables: () => [] }));
  mock.module("../src/node/ui-frame.ts", () => ({
    readNativeUiFrame: () => ({ ok: false, reason: "recording host: no GPU frame" }),
  }));
  mock.module("../src/runtime.ts", () => ({
    beginBundle() {},
    createEngine() {
      const world: World = { layout: "project-layout", textScale: 1, destroyed: false };
      worlds.push(world);
      return { ok: true, value: {
        id: worlds.length, world, rate: 60,
        attachPlatform() {}, advance: () => ({ ok: true }),
        frame: () => ({ ok: true, pending: 0 }),
        takeOutputs: () => [], takeLog: () => [],
        destroy() { world.destroyed = true; },
        probe: { commands(script: string) { world.script = script; return { untilTick: 1 }; } },
      } };
    },
  }));
  mock.module("../src/index.ts", () => ({ og: {
    load: { layout: (_world: World, id: string) => id === "missing" ? { ok: false, reason: "not found" } : { ok: true, value: id } },
    ui: {
      configure(world: World, desc: Partial<World>) { Object.assign(world, desc); },
      previewViewport(world: World, viewport: NonNullable<World["viewport"]>) { world.viewport = viewport; },
    },
  } }));
  const { runUi } = await import("../src/node/ui-run.ts");
  const dir = mkdtempSync(join(tmpdir(), "og-ui-matrix-"));
  const entry = join(dir, "game.js");
  writeFileSync(entry, "export default {};\n");
  let stderr = "";
  const output = { stdout: { write() {} }, stderr: { write(text: string) { stderr += text; } } };
  const run = (mode: string, name: string, args: string[]) => runUi([
    mode, "--entry", entry, "--root", dir, "--out", join(dir, name),
    "--screen", "menu=show:menu", "--locales", "game,pseudo", "--scales", "100,150", ...args,
  ], output);
  const read = (name: string, file: string) => JSON.parse(readFileSync(join(dir, name, file), "utf8"));
  try {
    for (const mode of ["check", "preview"]) {
      worlds.length = 0;
      samples.length = 0;
      expect(await run(mode, mode, ["--styles", "light,dark", "--layouts", " @layouts/standard, base/ui/hud ", "--breakpoints", "desktop,ultrawide"])).toBe(0);
      // 2 styles × 2 viewports × 2 locales = 8 reused engine sessions covering all 32 (layout × scale) cells.
      expect(worlds).toHaveLength(8);
      expect(samples).toHaveLength(32);
      expect(residentOn).toBe(false);
      expect(worlds.every(w => w.destroyed)).toBe(true);
      expect(samples.filter(w => w.layout === "@layouts/standard")).toHaveLength(16);
      expect(samples.filter(w => w.layout === "base/ui/hud")).toHaveLength(16);
      expect(samples.filter(w => w.viewport?.width === 2560 && w.viewport.height === 1080 && w.viewport.dpr === 1)).toHaveLength(16);
      expect(samples.filter(w => w.textScale === 1.5)).toHaveLength(16);
      expect(samples.filter(w => w.script?.includes("style:light") && w.script.includes("show:menu"))).toHaveLength(16);
      const report = read(mode, "check.json");
      expect(report.cells).toBe(32);
      expect(report.uncheckedCount).toBe(32);
      expect(new Set(report.frames.map((f: { cell: string }) => f.cell)).size).toBe(32);
      expect(new Set(report.frames.map((f: { layout: string }) => f.layout))).toEqual(new Set(["@layouts/standard", "base/ui/hud"]));
      if (mode === "preview") {
        const index = read(mode, "index.json");
        expect(index.axes.layouts).toEqual(["@layouts/standard", "base/ui/hud"]);
        expect(index.sheets).toHaveLength(4);
        expect(new Set(index.sheets).size).toBe(4);
        expect(index.sheets.every((s: string) => basename(s) === s && existsSync(join(dir, mode, s)))).toBe(true);
        expect(index.cells.map((c: { layout: string }) => c.layout)).toEqual(samples.map(w => w.layout));
      }
    }
    worlds.length = 0;
    samples.length = 0;
    expect(await run("check", "defaults", [])).toBe(0);
    expect(worlds).toHaveLength(10); // five default viewports × two locales, reused across 2 scales
    expect(samples).toHaveLength(20);
    expect(samples.every(w => w.layout === "project-layout")).toBe(true);
    expect(samples.some(w => w.viewport?.width === 2560)).toBe(true);

    worlds.length = 0;
    samples.length = 0;
    expect(await run("preview", "film", ["--layouts", "base/ui/hud,@layouts/standard", "--film", "open", "--at", "0,0.1"])).toBe(0);
    expect(worlds).toHaveLength(1);
    expect(worlds[0]!.layout).toBe("base/ui/hud");
    expect(read("film", "film.json").layout).toBe("base/ui/hud");

    worlds.length = 0;
    samples.length = 0;
    expect(await run("check", "bad", ["--layouts", "missing", "--breakpoints", "ultrawide"])).toBe(2);
    expect(stderr).toContain("--layouts: 'missing': not found");
    expect(worlds).toHaveLength(1);
    expect(worlds[0]!.destroyed).toBe(true);
    expect(readdirSync(dir).filter(f => f.includes(".cell-"))).toEqual([]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

if (process.argv.includes("--matrix-host")) {
  await exerciseMatrix();
} else {
  test("inspect/preview UI cross the layout axis, preserve defaults, select film layout and reject unknown IDs", () => {
    const result = Bun.spawnSync(["bun", fileURLToPath(import.meta.url), "--matrix-host"]);
    expect(new TextDecoder().decode(result.stderr)).toBe("");
    expect(result.exitCode).toBe(0);
  });
}
