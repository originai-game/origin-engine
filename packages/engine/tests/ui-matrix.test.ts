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
  type World = { viewport?: { width: number; height: number; dpr: number } | undefined; textScale?: number | undefined; script?: string | undefined; destroyed: boolean };
  type Sample = { viewport?: { width: number; height: number; dpr: number } | undefined; textScale?: number | undefined; script?: string | undefined };
  const worlds: World[] = [];
  const samples: Sample[] = [];
  let residentOn = false;
  // Whole, for the modules that name its other exports as they load.
  const engine = await import("../src/index.ts");
  mock.module("../src/node/index.ts", () => ({
    loadNativeHost() {},
    native: () => ({
      og_node_resident: (on: boolean) => { residentOn = on; },
      og_node_ui_frame: (id: number) => {
        const w = worlds[id - 1];
        if (w) samples.push({ viewport: w.viewport, textScale: w.textScale, script: w.script });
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
      const world: World = { textScale: 1, destroyed: false };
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
  mock.module("../src/index.ts", () => ({ ...engine, og: {
    input: { actions: () => [], actionMaps: () => [] },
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
      expect(await run(mode, mode, ["--breakpoints", "desktop,ultrawide"])).toBe(0);
      // 2 viewports × 2 locales = 4 reused engine sessions covering all 8 scale cells.
      expect(worlds).toHaveLength(4);
      expect(samples).toHaveLength(8);
      expect(residentOn).toBe(false);
      expect(worlds.every(w => w.destroyed)).toBe(true);
      expect(samples.filter(w => w.viewport?.width === 2560 && w.viewport.height === 1080 && w.viewport.dpr === 1)).toHaveLength(4);
      expect(samples.filter(w => w.textScale === 1.5)).toHaveLength(4);
      expect(samples.filter(w => w.script?.includes("show:menu"))).toHaveLength(8);
      const report = read(mode, "check.json");
      expect(report.cells).toBe(8);
      expect(report.uncheckedCount).toBe(8);
      expect(new Set(report.frames.map((f: { cell: string }) => f.cell)).size).toBe(8);
      if (mode === "preview") {
        const index = read(mode, "index.json");
        expect(index.axes.breakpoints).toEqual(["desktop", "ultrawide"]);
        expect(index.sheets).toHaveLength(1);
        expect(index.sheets.every((s: string) => basename(s) === s && existsSync(join(dir, mode, s)))).toBe(true);
      }
    }
    worlds.length = 0;
    samples.length = 0;
    expect(await run("check", "defaults", [])).toBe(0);
    expect(worlds).toHaveLength(2);
    expect(samples).toHaveLength(4);
    expect(samples.every(w => w.viewport?.width === 1280)).toBe(true);

    worlds.length = 0;
    samples.length = 0;
    expect(await run("check", "all", ["--all"])).toBe(0);
    expect(worlds).toHaveLength(10); // five viewports × two explicit locales, reused across 2 scales
    expect(samples).toHaveLength(20);
    expect(samples.some(w => w.viewport?.width === 2560)).toBe(true);

    worlds.length = 0;
    samples.length = 0;
    expect(await run("preview", "film", ["--film", "open", "--at", "0,0.1"])).toBe(0);
    expect(worlds).toHaveLength(1);
    expect(read("film", "film.json").screen).toBe("menu");

    worlds.length = 0;
    samples.length = 0;
    expect(await run("check", "bad", ["--breakpoints", "nonexistent"])).toBe(2);
    expect(stderr).toContain("--breakpoints: 'nonexistent'");
    const { renderRevision } = await import("../src/node/ui-live.ts");
    const render = (revision: number, ...extra: string[]) => renderRevision({
      revision, entry, root: dir, out: join(dir, `live-${revision}`),
      args: ["--screen", "menu=show:menu", "--breakpoints", "desktop,phonePortrait", "--locales", "game,pseudo", ...extra],
    }, output.stderr);
    const first = await render(1);
    expect(first.revision).toBe(1);
    expect(first.cells).toBe(4);
    expect(first.uncheckedCount).toBe(4);
    expect(residentOn).toBe(true);
    writeFileSync(entry, 'throw new Error("bad edit");');
    expect((await render(2)).error).toContain("bad edit");
    writeFileSync(entry, "export default {};\n");
    expect((await render(3, "--require-checked")).error).toContain("GPU captures unchecked");
    const recovered = await render(4);
    expect(recovered.index).toBe(join(dir, "live-4", "index.json"));
    expect(read("live-4", "index.json").axes).toEqual({ screens: ["menu"], breakpoints: ["desktop", "phonePortrait"], locales: ["game", "pseudo"], scales: [100] });
    expect(worlds.every(w => w.destroyed)).toBe(true);
    expect(readdirSync(dir).filter(f => f.includes(".cell-"))).toEqual([]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

if (process.argv.includes("--matrix-host")) {
  await exerciseMatrix();
} else {
  test("inspect/preview UI cross breakpoints, locales and scales, record filmstrips and reject unknown breakpoints", () => {
    const result = Bun.spawnSync(["bun", fileURLToPath(import.meta.url), "--matrix-host"]);
    expect(new TextDecoder().decode(result.stderr)).toBe("");
    expect(result.exitCode).toBe(0);
  });
}
