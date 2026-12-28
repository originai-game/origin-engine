// The art brief (scripts/brief.ts): the expected sizes and
// parameters below are worked out by hand from the looks' numbers (written
// beside each), never read back from the code under test. The cases are
// asymmetric: a 2D pixel style and a 3D shape style ask for different things
// for the same kind, a character's cell is taller than wide, and the sizes
// snap to cells that are not powers of two.

import { afterAll, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ART_KINDS, artBrief, audioBrief, presetLook, readAudioChoices, readLook } from "../scripts/brief.ts";
import { sceneStarts, sceneUse } from "../scripts/scene.ts";
import { readOgJson } from "../scripts/project-output.ts";

const temps: string[] = [];
afterAll(() => {
  for (const t of temps) rmSync(t, { recursive: true, force: true });
});

const catalogue = JSON.parse(readFileSync(join(import.meta.dir, "..", "looks", "catalogue.json"), "utf8")) as { styles: { slug: string; look: { presetReady: boolean } }[] };

test("every kind for every preset makes a complete brief", () => {
  for (const s of catalogue.styles.filter((x) => x.look.presetReady)) {
    const look = presetLook(s.slug);
    for (const kind of ART_KINDS) {
      const piece = (kind === "uiPart" || kind === "uiState") && artBrief(look, "icon", "x").image?.grid;
      const b = artBrief(look, kind, "a weathered signpost", piece ? { pixels: [96, 32] } : {});
      expect(b.style).toBe(s.slug);
      expect(b.prompt.split("\n")[0]).toContain("a weathered signpost");
      expect(b.prompt).toContain("Avoid: ");
      expect(b.references[0]?.role).toBe("style");
      expect((b.medium === "model") === (b.model !== undefined) && (b.medium === "image") === (b.image !== undefined)).toBe(true);
      if (b.image?.grid) expect([b.image.width, b.image.height]).toEqual([b.image.grid.width * b.image.grid.scale, b.image.grid.height * b.image.grid.scale]);
      if (b.model) expect(Math.log2(b.model.textureSize) % 1).toBe(0);
    }
  }
  expect(() => artBrief(presetLook("pixel"), "mesh" as never, "x")).toThrow(/asset kind/);
  expect(() => artBrief(presetLook("pixel"), "sprite", "  ")).toThrow(/subject/);
});

test("project stdout ends with an ok snapshot after progress and propagates install errors", () => {
  const project = { ok: true, startup: { look: "base/looks/t7", profile: "2d" }, input: { create: { music: "ambient" } } };
  const read = (stdout: string, status = 0, stderr = "") => readOgJson({ stdout, status, stderr });
  const native = JSON.stringify(project);
  expect(read(native)).toEqual(project);
  expect(read(`{"event":"resolve","version":"0.1.1"}\r\n{"event":"installed","cached":false}\r\n${native}\r\n`)).toEqual(project);
  expect(read(`{"event":"installed","cached":true}\n${native}\n`)).toEqual(project);
  expect(() => read('{"event":"error","code":"signature","message":"bad signature","retryable":false}\n', 1, "generic exit")).toThrow("signature: bad signature");
  expect(() => read(`{"event":"error","code":"checksum","message":"mismatch"}\n${native}`)).toThrow("checksum: mismatch");
  expect(() => read(`{"event":"installed"}\n`)).toThrow("missing terminal ok result");
  expect(read(`{"progress":"checking"}\n${native}\n`)).toEqual(project);
  expect(() => read(JSON.stringify({ ...project, ok: false }))).toThrow();
  expect(() => read("", 2, "invalid project")).toThrow("invalid project");
  expect(() => read("not JSON")).toThrow();
  expect(() => read("null")).toThrow("expected a JSON object");
});

test.skipIf(!process.env.OG_BIN)("project briefs use the restricted JSON/TS bootstrap and refresh imported choices", () => {
  const dir = mkdtempSync(join(tmpdir(), "og-brief-ts-"));
  temps.push(dir);
  mkdirSync(join(dir, "src"));
  mkdirSync(join(dir, "lib"));
  mkdirSync(join(dir, "content/looks"), { recursive: true });
  mkdirSync(join(dir, "assets/palettes"), { recursive: true });
  writeFileSync(join(dir, "og-project.json"), JSON.stringify({ engine: "0.9.0" }));
  writeFileSync(join(dir, "project.ts"), `import { defineProject } from "@origingame/engine/author";
import { choices } from "./lib/choices.ts";
export default defineProject({ name:"Brief", look: {$ogRef: "base/looks/brief"}, id:"brief", entry: "src/main.ts", create: choices });`);
  writeFileSync(join(dir, "src/main.ts"), "throw new Error('GAME_MUST_NOT_EXECUTE');");
  writeFileSync(join(dir, "lib/grade.ts"), 'export const mood = "cold";');
  writeFileSync(join(dir, "content/looks/base.ts"), 'import {file,ref} from "@origingame/engine/author"; export default file.look({extends:["pixel"],ArtPalette:{colors:ref("base/palettes/brief")}});');
  writeFileSync(join(dir, "content/looks/brief.ts"), 'import {file,ref} from "@origingame/engine/author"; import {mood} from "../../lib/grade.ts"; export default file.look({extends:[ref("base/looks/base")],mood});');
  writeFileSync(join(dir, "assets/palettes/brief.hex"), "#123456\n#abcdef\n");
  const choices = join(dir, "lib/choices.ts");
  writeFileSync(choices, 'export const choices = { form: "2d", music: "ambient", genre: "rpg" };');
  const cook = () => {
    const result = Bun.spawnSync([process.env.OG_BIN!, "cook", dir, "--json"]);
    expect(result.exitCode, new TextDecoder().decode(result.stderr)).toBe(0);
  };
  expect(() => readLook(dir)).toThrow("not cooked yet");
  // Not cooked yet, a screen drawn over a frame of the game goes by the frame, and one without by the project's own look.
  const screen = (...more: string[]) => Bun.spawnSync([process.env.OG_BIN!, "brief", "uiScreen", "a lantern gauge", "--project", dir, ...more]);
  expect(new TextDecoder().decode(screen("--reference", "play.png").stdout)).toContain("a lantern gauge");
  const own = screen("--json");
  const drawn = readOgJson<{ style: string; palette: { hex: string }[] }>({ status: own.exitCode, stdout: new TextDecoder().decode(own.stdout), stderr: new TextDecoder().decode(own.stderr) });
  expect([drawn.style, ...drawn.palette.map(c => c.hex)]).toEqual(["pixel", "#123456", "#abcdef"]);
  cook();
  const look = readLook(dir);
  expect([look.profile, look.style?.slug, look.mood]).toEqual(["2d", "pixel", "cold"]);
  expect(look.palette?.colours.map(c => c.hex)).toEqual(["#123456", "#abcdef"]);
  expect(readAudioChoices(dir)).toEqual({ music: "ambient", genre: "rpg", mood: "cold" });
  const audio = audioBrief(readAudioChoices(dir));
  expect(audio.presets.length).toBeGreaterThan(0);
  const requested = Bun.spawnSync([process.env.OG_BIN!, "brief", "audio", "--role", "title", "--project", dir, "--premise", "A quiet traveller", "--json"]);
  const selected = readOgJson<{ cues: { role: string; prompt: string }[]; sfx: unknown[]; presets: unknown[] }>({
    status: requested.exitCode,
    stdout: new TextDecoder().decode(requested.stdout),
    stderr: new TextDecoder().decode(requested.stderr),
  });
  expect(selected.cues.map(c => c.role)).toEqual(["title"]);
  expect(selected.cues[0]?.prompt).toContain("A quiet traveller");
  expect(selected.sfx).toEqual([]);
  expect(selected.presets).toEqual([]);
  const all = Bun.spawnSync([process.env.OG_BIN!, "brief", "audio", "--project", dir, "--json"]);
  const unfiltered = readOgJson<typeof audio>({
    status: all.exitCode,
    stdout: new TextDecoder().decode(all.stdout),
    stderr: new TextDecoder().decode(all.stderr),
  });
  expect(unfiltered.cues).toEqual(audio.cues);
  expect(unfiltered.sfx).toEqual(audio.sfx);
  expect(unfiltered.presets).toEqual(audio.presets);
  // Together these genres exercise every placeholder recipe through the cook.
  const declarations = new Map(audio.presets.map(p => [p.id, p]));
  for (const genre of ["action-platformer", "shooter"]) {
    for (const p of audioBrief({ music: "ambient", mood: "cold", genre }).presets) declarations.set(p.id, p);
  }
  for (const preset of declarations.values()) {
    expect(preset.file).toBe(`content/audio/${preset.id}.ts`);
    mkdirSync(join(dir, "content/audio"), { recursive: true });
    writeFileSync(join(dir, preset.file), preset.ts);
  }
  const cooked = Bun.spawnSync([process.env.OG_BIN!, "cook", dir, "--json"]);
  expect(cooked.exitCode, new TextDecoder().decode(cooked.stderr)).toBe(0);
  const indexed = Bun.spawnSync([process.env.OG_BIN!, "inspect", "assets", "--project", dir, "--json"]);
  expect(indexed.exitCode).toBe(0);
  const { assets } = readOgJson<{ assets: { id: string; kind: string }[] }>({
    status: indexed.exitCode,
    stdout: new TextDecoder().decode(indexed.stdout),
    stderr: new TextDecoder().decode(indexed.stderr),
  });
  for (const preset of declarations.values()) {
    expect(assets.find((a) => a.id === `base/audio/${preset.id}`)?.kind).toBe("sound");
  }
  // Entry, helper, transitive look and raw palette edits must all invalidate
  // a previously successful report, even if the chosen startup ID is unchanged.
  for (const file of ["content/looks/brief.ts", "lib/grade.ts", "content/looks/base.ts", "assets/palettes/brief.hex"]) {
    const path = join(dir, file);
    const original = readFileSync(path, "utf8");
    writeFileSync(path, original + (file.endsWith(".ts") ? "\n// edited\n" : "#fedcba\n"));
    expect(() => readLook(dir)).toThrow("refresh it automatically");
    cook();
    expect(readLook(dir).mood).toBe("cold");
    rmSync(path);
    expect(() => readLook(dir)).toThrow();
    writeFileSync(path, original);
    cook();
  }
  writeFileSync(choices, 'export const choices = { form: "3d", music: "orchestral", genre: "strategy" };');
  expect(() => readLook(dir)).toThrow("refresh it automatically");
  cook();
  expect(readLook(dir).profile).toBe("3d");
  expect(readAudioChoices(dir)).toEqual({ music: "orchestral", genre: "strategy", mood: "cold" });
  // Removing the look must not reuse the old report's pixel/cold contract.
  const projectSource = join(dir, "project.ts");
  writeFileSync(projectSource, readFileSync(projectSource, "utf8").replace('look: {$ogRef: "base/looks/brief"}, ', ""));
  for (const form of ["2d", "3d"]) {
    writeFileSync(choices, `export const choices = { form: "${form}", music: "ambient", genre: "rpg" };`);
    const plain = readLook(dir);
    expect(plain).toMatchObject({ profile: form, extends: null, art: {}, style: null, mood: null });
    expect(readAudioChoices(dir)).toEqual({ music: "ambient", genre: "rpg", mood: "bright" });
    const audio = audioBrief(readAudioChoices(dir));
    expect(audio.mood).toBe("bright");
    expect(audio.cues.find(c => c.role === "title")?.prompt).toContain("bright, hopeful and playful");
    const brief = artBrief(plain, "character", "a pilot");
    expect(brief.style).toBeNull();
    expect(brief.references).toEqual([]);
    if (form === "3d") expect(brief.model?.faceBudget).toBeNull();
    else expect(brief.image?.grid).toBeNull();
  }
  writeFileSync(choices, 'export const choices = { form: "3d", music: String(Date.now()), genre: "strategy" };');
  expect(() => readLook(dir)).toThrow();
}, 120_000);

test("a skin's pictures are held to the game's own once it has any", () => {
  const look = presetLook("cartoon");
  const screen = artBrief(look, "uiScreen", "a boss bar, the name GRIM", { references: ["play.png", "menu.png"], aspect: "13:6" });
  expect(screen.references.map((r) => r.path)).toEqual(["play.png", "menu.png"]);
  expect(screen.prompt).toContain("image 1 is a frame of the running game");
  expect(screen.avoid.join()).not.toContain("text, letters");
  // 1536 * 6 / 13 is 708.9: the nearest 16 is 704.
  expect([screen.image!.width, screen.image!.height, screen.image!.transparent]).toEqual([1536, 704, false]);
  // The world's own light is on the frame: a warm interior gives its interface no golden tint.
  const lit = artBrief(presetLook("realistic-indoor"), "uiScreen", "a depth gauge", { references: ["play.png"] });
  expect(lit.prompt).not.toMatch(/warm|golden/i);
  // Before the first screen there is only the style to go by.
  const first = artBrief(look, "uiScreen", "a boss bar");
  expect(first.references[0]!.role).toBe("style");
  expect(first.prompt).not.toContain("image 1");
  const part = artBrief(look, "uiPart", "a tall gate", { references: ["screen.png"], aspect: "1:2" });
  expect([part.image!.width, part.image!.height, part.image!.transparent]).toEqual([768, 1536, true]);
  expect(part.avoid.join()).toContain("text, letters");
});

test("a piece of a pixel-art skin is asked for on its own grid", () => {
  const look = presetLook("pixel");
  const part = artBrief(look, "uiPart", "a wooden sign", { references: ["screen.png"], pixels: [96, 32] });
  expect(part.image!.grid).toEqual({ width: 96, height: 32, scale: 16 });
  expect(part.prompt).toContain('conform: { kind: "sprite", size: 96 }');
  expect(part.prompt).not.toContain("high resolution");
  // No size to guess at, and none where the look has no grid.
  expect(() => artBrief(look, "uiPart", "a wooden sign", { aspect: "3:1" })).toThrow(/--pixels/);
  expect(() => artBrief(presetLook("cartoon"), "uiPart", "a wooden sign", { pixels: [96, 32] })).toThrow(/pixel grid/);
});

test("a scene's brief lists what its picture holds, by profile, and a project's sources say which of it they draw", () => {
  const deep = artBrief(presetLook("realistic-outdoor"), "scene", "a quay at night");
  const flat = artBrief(presetLook("pixel"), "scene", "a quay at night");
  expect(deep.scene!.flatMap((p) => Object.values(p.things)).some((t) => t.use.includes("file:terrain"))).toBe(true);
  expect(flat.scene!.flatMap((p) => Object.values(p.things)).some((t) => t.use.includes("file:tilemap"))).toBe(true);
  // A stylised game is not led to weathering and forests grown by the year.
  const drawn = artBrief({ ...presetLook("anime"), profile: "3d" }, "scene", "a quay at night");
  const entries = drawn.scene!.flatMap((p) => Object.values(p.things).flatMap((t) => t.use));
  expect(entries).toContain("og.MaterialStyle");
  for (const name of ["og.Weathered", "og.WeatherState", "og.procgen.succession", "og.Clouds"]) expect(entries).not.toContain(name);
  for (const part of deep.scene!) expect(deep.prompt).toContain(part.show);

  const dir = mkdtempSync(join(tmpdir(), "og-scene-"));
  try {
    mkdirSync(join(dir, "content"));
    mkdirSync(join(dir, "src"));
    writeFileSync(join(dir, "content/land.ts"), 'file.terrain({ generate: { stages: [{ kind: "cliffs" }] } })');
    writeFileSync(join(dir, "content/night.ts"), 'file.look({ DayNight: { start: 22 }, Fog: { enabled: true } })');
    writeFileSync(join(dir, "src/main.ts"), "// og.LensRain is left out\nworld.insertResource(og.WeatherState, {});");
    const used = sceneUse(dir, deep.scene!).flatMap((p) => p.things.flatMap((t) => t.use));
    const files = (name: string) => used.find((u) => u.name === name)!.in;
    expect(files("file:terrain/cliffs")).toEqual(["content/land.ts"]);
    expect(files("file:terrain/roads")).toEqual([]);
    expect(files("og.WeatherState")).toEqual(["src/main.ts"]);
    expect(files("og.DayNight")).toEqual(["content/night.ts"]);
    expect(files("og.Fog")).toEqual(["content/night.ts"]);
    // Neither a comment nor a longer name draws anything.
    expect(files("og.LensRain")).toEqual([]);
    expect(files("og.Weather")).toEqual([]);

    // A check offers what the game's subjects can take: never what a source names, what is drawn unasked, or another look's.
    const starts = () => sceneStarts(dir, deep.scene!).split("\n").map((l) => /og\.\w+/.exec(l.slice(l.indexOf("): ")))?.[0]);
    expect(starts()).toEqual(["og.GroundCover"]);
    writeFileSync(join(dir, "content/man.ts"), 'file.model({ kind: "human" })');
    writeFileSync(join(dir, "src/main.ts"), "og.Weather; og.SpotLight; og.BoneAttachment;");
    expect(starts()).toEqual(["og.Weathered", "og.Garment", "og.IkChain"]);
    expect(sceneStarts(dir, drawn.scene!)).toBe("");
    writeFileSync(join(dir, "src/main.ts"), "og.Weather; og.Weathered; og.SpotLight; og.BoneAttachment; og.IkChain;");
    expect(starts()).toEqual(["og.Garment", "og.FogVolume", "og.GroundCover"]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
