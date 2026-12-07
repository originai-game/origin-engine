// The knowledge package's art/audio briefs and creation vocabulary, which create
// re-exports and reads without copying them: packages/knowledge in a checkout,
// or the engine package's knowledge/ beside create/ once packed (the release
// archive's engine/ and create/, or node_modules/@origingame/ after an npm
// install).
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
export { readStringTables } from "../../engine/src/node/project.ts";

const here = dirname(fileURLToPath(import.meta.url));
function knowledgeScript(name: string): string {
  const file = [join(here, "..", "..", "knowledge", "scripts", name), join(here, "..", "..", "engine", "knowledge", "scripts", name)].find((f) => existsSync(f));
  if (!file) throw new Error(`no knowledge/scripts/${name} beside ${join(here, "..")}: expected ../knowledge (the engine repository) or ../engine/knowledge (the engine package); reinstall the engine distribution`);
  return file;
}

const brief: typeof import("../../knowledge/scripts/brief.ts") = await import(knowledgeScript("brief.ts"));
const creation: typeof import("../../knowledge/scripts/creation.ts") = await import(knowledgeScript("creation.ts"));
const output: typeof import("../../knowledge/scripts/project-output.ts") = await import(knowledgeScript("project-output.ts"));
export type { StringTable } from "../../knowledge/scripts/string-tables.ts";
export const { readOgJson } = output;

export const { ART_KINDS, ART_RESOURCES, artBrief, audioBrief, authoredArt, colourName, MOODS, MUSIC_STYLES, parsePalette, presetLook, profileOf, readAudioChoices, readLook, RIG_TEMPLATES, rigParts, SFX_PRESETS } = brief;
export type { ArtBlocks, ArtBrief, ArtKind, ArtResource, ArtValue, AudioBrief, AudioBriefInput, AudioFormat, AuthoredArt, BriefLook, BriefOptions, BriefPalette, BriefReference, BriefStyle, ImageParams, ModelParams, Mood, MusicCueBrief, MusicRole, MusicStyle, PaletteColour, ReadLookOptions, RigJoint, RigPart, RigTemplate, SfxBrief, SfxPreset, SfxPresetBrief } from "../../knowledge/scripts/brief.ts";

export const { CHOICE_LABELS, CREATION_CHOICES, CREATION_FIELDS, creationSchema, defaultView, FILM_GENRE, FORM_VIEWS, formOf, GENRE_GUIDES, GENRE_VIEWS, genrePointers, inferCreationChoices, localized, LOOK_ZH, parseCreationInput, UI_STYLE_LABELS, UI_STYLES, VARIANT_ZH } = creation;
export type { CreationChoices, CreationInput, Form, Genre, GenreGuide, GenreNeed, GenrePointerNeed, GenrePointers, UiStyle, View } from "../../knowledge/scripts/creation.ts";
