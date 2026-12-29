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
  const doc = creationDocument();
  expect(doc).not.toHaveProperty("schemaVersion");
  expect(doc.options.look[0]).toMatchObject({ id: "none", label: { en: "Realistic (engine default)", "zh-CN": "写实（引擎默认）" }, preview: { path: "previews/realistic-default.webp" }, variants: [] });
  expect(doc.schema.required).not.toContain("look");
  expect(doc.options).not.toHaveProperty("ui");
  for (const choices of Object.values(doc.defaults.byForm)) expect(choices.look).toBeUndefined();

  for (const [words, look] of [["cinematic", "cinematic"], ["电影感", "cinematic"], ["写实户外", "realistic-outdoor"], ["photorealistic interior", "realistic-indoor"]]) {
    expect(resolveCreationChoices(words!, { form: "3d" })).toMatchObject({ form: "3d", look });
  }
  expect(resolveCreationChoices("", { look: "cinematic" })).toMatchObject({ form: "3d", look: "cinematic" });
  expect(resolveCreationChoices("", { genre: "interactive-film", look: "cinematic" })).toMatchObject({ genre: "interactive-film", form: "3d", look: "cinematic" });
  // A style without a preset still makes a game, in the engine's own rendering; pixel art is 2D unless the form or view is named.
  for (const [words, form] of [["pixel adventure", "2d"], ["像素冒险", "2d"], ["a 16-bit role-playing game", "2d"], ["low poly racing", "3d"], ["低模赛车", "3d"], ["二次元冒险", "3d"]]) {
    const choices = resolveCreationChoices(words!);
    expect([words, choices.form, choices.look]).toEqual([words, form, undefined]);
  }
  expect(resolveCreationChoices("pixel adventure", { form: "3d" }).form).toBe("3d");
  // A name that is no preset is refused with what there is, `none` among it.
  for (const form of ["2d", "3d"] as const) {
    expect(() => resolveCreationChoices("", { form, look: "pixel" })).toThrow("no look preset 'pixel'; pick one of none, realistic-outdoor, realistic-indoor, cinematic");
  }
  expect(() => resolveCreationChoices("", { form: "2d", look: "cinematic" })).toThrow("does not draw 2d (side-2d); it draws third-person-3d, first-person-3d, isometric-2.5d. For side-2d pick one of none");
  expect(() => resolveCreationChoices("", { genre: "interactive-film", form: "2d", look: "cinematic" })).toThrow("does not draw 2d");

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
