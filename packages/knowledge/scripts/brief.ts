// The art brief (docs/art.md §2.2): a game's look compiled into the request
// for one asset. `artBrief(look, kind, subject)` is a pure function: from the
// flattened look (its art blocks, the preset slug it extends, its resolved
// palette) and the style's catalogue entry it returns the prompt (the
// style's direction, the palette as named colours with hex, the sizes, the
// line, the shape language, what to avoid), the reference images (the
// style's preview, then the game's accepted assets the caller passes) and
// the generator's parameters (transparent and size for an image; the face
// budget and texture size for a model). `readLook(projectDir)` reads a
// project's fresh cook report (the checked, flattened inheritance chain,
// captured palettes, variant and mood) and
// `presetLook(slug)` a preset's alone, for a game not written yet (in its own
// mood, or the variant and mood `options` ask). A variant's catalogue text
// (its name, direction, palette, specs and avoid list) stands in for the
// style's in the brief. `authoredArt(look)` lists the art a
// `content` style needs made for it, which `artBrief` asks for by kind.
//
// The platform calls it: `artBrief`, `readLook`, `presetLook`, their option
// and result shapes, `ART_KINDS` and `ART_RESOURCES` are a public contract
// (README §The art brief), kept stable; a change to any of them is a break.
// @origingame/create-game re-exports them from this file itself (its
// bin/knowledge.ts imports it beside create/). It runs where the knowledge
// package is mounted alone, so it uses only packaged scripts and Node's own modules.
//
//   bun scripts/brief.ts <kind> "<subject>" [--project <dir> | --look <slug> [--variant <name>]]
//                        [--reference <path>]... [--metres <n>] [--json]
//   bun scripts/brief.ts audio [--role <role>] [--project <dir>] [--music <style> --mood <mood> --genre <genre>]
//                        [--premise "<line>"] [--json]

import { main } from "./brief-cli.ts";

export * from "./brief-types.ts";
export { artBrief, uiAllows } from "./brief-art.ts";
export { colourName, parsePalette } from "./brief-colour.ts";
export { authoredArt, catalogueFile, presetLook, presetsDir, profileOf, readLook, type ReadLookOptions } from "./brief-look.ts";
export * from "./brief-audio.ts";
export * from "./brief-rig.ts";
export * from "./brief-style.ts";

if (import.meta.main) {
  try {
    process.exit(main(process.argv.slice(2)));
  } catch (e) {
    console.error(`brief: ${e instanceof Error ? e.message : String(e)}`);
    process.exit(1);
  }
}
