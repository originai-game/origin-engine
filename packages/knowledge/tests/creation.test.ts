import { expect, test } from "bun:test";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createProject, creationDocument, genrePointers, resolveCreationChoices, resolveTargetDir } from "../../create/bin/create.ts";

test("creation offers the lookless engine default and only explicit style words select stylisation", () => {
  for (const form of ["2d", "2.5d", "3d"] as const) {
    for (const premise of ["", "Third-person action", "FPS", "Racing RPG", "第三人称射击游戏", "interactive film"]) {
      const choices = resolveCreationChoices(premise, { form });
      expect(choices.look).toBeUndefined();
      expect(choices).not.toHaveProperty("ui");
    }
    expect(resolveCreationChoices("pixel adventure", { form, look: "none" }).look).toBeUndefined();
  }
  expect(() => resolveCreationChoices("", { variant: "paper" })).toThrow("requires a look");
  // --ui accepts shipped Style Kits or "default" (which clears to omitted), and rejects unknown slugs.
  expect(resolveCreationChoices("", { ui: "pixel-crisp" }).ui).toBe("pixel-crisp");
  expect(resolveCreationChoices("", { ui: "default" }).ui).toBeUndefined();
  expect(() => resolveCreationChoices("", { ui: "nonexistent" } as never)).toThrow("ui: choose default");
  const doc = creationDocument();
  expect(doc).not.toHaveProperty("schemaVersion");
  expect(doc.options.look[0]).toMatchObject({ id: "none", label: { en: "Realistic (engine default)", "zh-CN": "写实（引擎默认）" }, preview: { path: "previews/realistic-default.webp" }, variants: [] });
  expect(doc.schema.required).not.toContain("look");
  expect(doc.schema.required).not.toContain("ui");
  expect(doc.options.ui.map(o => o.id)).toContain("dark-fantasy");
  for (const choices of Object.values(doc.defaults.byForm)) expect(choices.look).toBeUndefined();

  for (const [words, look] of [["low poly", "low-poly"], ["toy", "low-poly"], ["低模赛车", "low-poly"], ["comic", "cartoon"], ["漫画射击", "cartoon"], ["卡通", "cartoon"], ["霓虹", "neon"], ["anime", "anime"], ["二次元冒险", "anime"]]) {
    expect(resolveCreationChoices(words!, { form: "3d" })).toMatchObject({ form: "3d", look });
  }
  expect(resolveCreationChoices("像素冒险", { form: "2d" }).look).toBe("pixel");
  expect(resolveCreationChoices("pixel adventure")).toMatchObject({ form: "2d", look: "pixel" });
  expect(resolveCreationChoices("cartoon platformer", { form: "2d" }).look).toBe("cartoon");
  expect(resolveCreationChoices("", { look: "pixel" })).toMatchObject({ form: "2d", look: "pixel" });
  expect(resolveCreationChoices("pixel interactive film")).toMatchObject({ genre: "interactive-film", form: "2d", look: "pixel" });
  expect(resolveCreationChoices("", { genre: "interactive-film", look: "anime" })).toMatchObject({ genre: "interactive-film", form: "3d", look: "anime" });
  expect(() => resolveCreationChoices("", { genre: "interactive-film", form: "3d", look: "pixel" })).toThrow("does not draw 3d");

  const pointers = genrePointers("puzzle-match");
  expect(pointers.genre).toBe("puzzle-match");
  expect(pointers.needs.length).toBeGreaterThan(0);
  expect(pointers.needs.flatMap((n) => n.apiEntries)).not.toContain("og.systems.viewportFit");
  expect(resolveTargetDir(["--name", "Sky Quest", "--no-prompt"]).endsWith("sky-quest")).toBe(true);
});

test.skipIf(!process.env.OG_BIN)("a fresh scaffold writes no look for any form or interactive film", () => {
  const dir = mkdtempSync(join(tmpdir(), "og-lookless-"));
  try {
    for (const form of ["2d", "2.5d", "3d"] as const) {
      for (const genre of ["shooter", "interactive-film"] as const) {
        const root = join(dir, `${form}-${genre}`);
        const made = createProject({ dir: root, id: "lookless", choices: { form, genre } });
        expect(made.choices.look).toBeUndefined();
        expect(JSON.parse(readFileSync(join(root, "og-project.json"), "utf8"))).not.toHaveProperty("look");
        expect(existsSync(join(root, "content/looks"))).toBe(false);
        expect(readFileSync(join(root, "project.ts"), "utf8")).not.toContain('"look"');
      }
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}, 120_000);
