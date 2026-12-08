import { describe, expect, test } from "bun:test";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { bundleGame } from "../src/node/build.ts";
import { readProject, readStringTableIndex, type CheckedProject } from "../src/node/project.ts";

const FAKE_PROJECT: CheckedProject = {
  engine: "0.1.1",
  input: {
    name: "NoBoomerang",
    id: "no-boomerang",
    entry: "src/main.ts",
    create: { form: "2d", lang: ["en"] },
  } as CheckedProject["input"],
  startup: { profile: "2d" },
  publish: {},
  dependencies: [],
};

describe("build zero-boomerang preload", () => {
  test("readProject / readStringTableIndex / bundleGame skip og inspect spawns when preloaded", async () => {
    const dir = mkdtempSync(join(tmpdir(), "og-no-boomerang-"));
    const prevOgBin = process.env.OG_BIN;
    const prevProj = process.env.OG_PRELOADED_PROJECT_JSON;
    const prevStrings = process.env.OG_PRELOADED_STRINGS_JSON;
    try {
      mkdirSync(join(dir, "src"), { recursive: true });
      writeFileSync(join(dir, "og-project.json"), '{"engine":"0.1.1"}\n');
      const entry = join(dir, "src", "main.ts");
      writeFileSync(entry, "export default { name: 'ok' };\n");
      const out = join(dir, "out.js");

      // Point OG_BIN at a nonexistent executable so any accidental spawn fails hard.
      process.env.OG_BIN = join(dir, "og-must-not-spawn");
      delete process.env.OG_PRELOADED_PROJECT_JSON;
      delete process.env.OG_PRELOADED_STRINGS_JSON;

      // 1. Failing-first proof: without preload, readProject tries to spawn OG_BIN and throws.
      expect(() => readProject(dir)).toThrow();

      // 2. With env preload matching `dir`, zero spawns happen.
      process.env.OG_PRELOADED_PROJECT_JSON = JSON.stringify({ root: dir, data: FAKE_PROJECT });
      process.env.OG_PRELOADED_STRINGS_JSON = JSON.stringify({
        root: dir,
        data: [{ id: "ui/main", path: "content/ui.en.strings.ts" }],
      });
      expect(readProject(dir)).toEqual(FAKE_PROJECT);
      expect(readStringTableIndex(dir)).toEqual([{ id: "ui/main", path: "content/ui.en.strings.ts" }]);

      // 3. With explicit `preloaded` argument and NO env vars, bundleGame still spawns zero og processes.
      delete process.env.OG_PRELOADED_PROJECT_JSON;
      delete process.env.OG_PRELOADED_STRINGS_JSON;
      const bundled = await bundleGame(entry, out, "native", true, {}, undefined, {
        project: FAKE_PROJECT,
        stringTables: [],
      });
      expect(bundled.reason).toBeUndefined();
      expect(bundled.ok).toBe(true);
      expect(bundled.bytes).toBeGreaterThan(0);
    } finally {
      if (prevOgBin === undefined) delete process.env.OG_BIN;
      else process.env.OG_BIN = prevOgBin;
      if (prevProj === undefined) delete process.env.OG_PRELOADED_PROJECT_JSON;
      else process.env.OG_PRELOADED_PROJECT_JSON = prevProj;
      if (prevStrings === undefined) delete process.env.OG_PRELOADED_STRINGS_JSON;
      else process.env.OG_PRELOADED_STRINGS_JSON = prevStrings;
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
