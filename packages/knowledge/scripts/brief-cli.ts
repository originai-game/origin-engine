import { ART_KINDS, MOODS, type ArtKind, type Mood } from "./brief-types.ts";
import { artBrief } from "./brief-art.ts";
import { audioBrief, readAudioChoices, type AudioBriefInput } from "./brief-audio.ts";
import { sceneText } from "./scene.ts";
import { frameLook, presetLook, readLook } from "./brief-look.ts";

const USAGE = `usage: bun brief.ts <kind> "<subject>" [--project <dir> | --look <slug> [--variant <name>] [--mood <mood>]] [--reference <path>]... [--metres <n>] [--aspect <w:h>] [--pixels <w>x<h>] [--json]

Prints the request for one asset in the game's style: the
prompt, then the references and the generator's parameters.
  kind         ${ART_KINDS.join(", ")}
  --project    the game whose project.ts names its look (default: .; requires og or OG_BIN)
  --look       a catalogue preset instead of a project
  --variant    with --look, the variant of the preset a game would ask for
  --mood       with --look, the mood a game would ask of it (${MOODS.join(", ")})
  --reference  an accepted asset of the game to pass as a reference (repeat)
  --metres     the asset's size in metres (a prop 1, a character 2)
  --aspect     image aspect, w:h (a UI kind allows only its slot's aspects)
  --pixels     a uiPart's or uiState's size in the pixels of a pixel-art look
  --json       the whole brief as JSON

audio [--role <role>] [--project <dir>] [--music --mood --genre] [--premise "<line>"] [--json]
prints audioBrief's requests, optionally filtered by music role or cue/sound-effect
id (the project's music, mood and genre unless all three are given).`;

function audioMain(rest: string[]): number {
  let project = ".";
  let role: string | undefined;
  const asked: Record<string, string> = {};
  let json = false;
  for (let i = 0; i < rest.length; i++) {
    const a = rest[i]!;
    if (a === "--json") json = true;
    else if (["--role", "--project", "--music", "--mood", "--genre", "--premise"].includes(a)) {
      const value = rest[++i];
      if (value === undefined || value.startsWith("--")) throw new Error(`${a} needs a value. ${USAGE}`);
      if (a === "--project") project = value;
      else if (a === "--role") role = value;
      else asked[a.slice(2)] = value;
    } else throw new Error(`unknown option ${a}. ${USAGE}`);
  }
  const from = asked.music && asked.mood && asked.genre ? {} : readAudioChoices(project);
  const complete = audioBrief({ ...from, ...asked } as AudioBriefInput);
  const cues = complete.cues.filter(c => role === undefined || c.role === role || c.id === role);
  const sfx = complete.sfx.filter(e => role === undefined || e.id === role);
  if (role !== undefined && !cues.length && !sfx.length) {
    const roles = [...new Set([...complete.cues.map(c => c.role), ...complete.cues.map(c => c.id), ...complete.sfx.map(e => e.id)])];
    throw new Error(`unknown audio role '${role}'; choose ${roles.join(", ")}, or omit --role for every request`);
  }
  const presets = complete.presets.filter(p => sfx.some(e => e.preset === p.id));
  const brief = { ...complete, cues, sfx, presets };
  if (json) console.log(JSON.stringify(brief, null, 2));
  else {
    for (const c of brief.cues) console.log(`# music ${c.id} -> assets/${c.file}\n${c.prompt}\n`);
    for (const e of brief.sfx) console.log(`# sfx ${e.id} -> assets/${e.file}${e.preset ? ` (until then content/audio/${e.preset}.ts, loaded as base/audio/${e.preset})` : ""}\n${e.prompt}\n`);
  }
  return 0;
}

export function main(argv: string[]): number {
  if (argv[0] === "audio") return audioMain(argv.slice(1));
  const [kind, subject, ...rest] = argv;
  if (!kind || kind === "-h" || kind === "--help" || subject === undefined) {
    console.log(USAGE);
    return kind ? 0 : 1;
  }
  let project = ".";
  let projectGiven = false;
  let preset: string | undefined;
  let mood: Mood | undefined;
  let variant: string | undefined;
  let metres: number | undefined;
  let aspect: string | undefined;
  let pixels: [number, number] | undefined;
  let json = false;
  const references: string[] = [];
  for (let i = 0; i < rest.length; i++) {
    const a = rest[i]!;
    const value = () => {
      const v = rest[++i];
      if (v === undefined) throw new Error(`${a} needs a value. ${USAGE}`);
      return v;
    };
    if (a === "--project") { project = value(); projectGiven = true; }
    else if (a === "--look") preset = value();
    else if (a === "--mood") mood = value() as Mood;
    else if (a === "--variant") variant = value();
    else if (a === "--reference") references.push(value());
    else if (a === "--metres") {
      const raw = value();
      metres = Number(raw);
      if (!Number.isFinite(metres) || metres <= 0) throw new Error(`--metres must be a positive number, got ${raw}`);
    }
    else if (a === "--aspect") aspect = value();
    else if (a === "--pixels") {
      const raw = value();
      const m = /^([1-9]\d*)x([1-9]\d*)$/.exec(raw);
      if (!m) throw new Error(`--pixels is <w>x<h>, such as 96x32, got ${raw}`);
      pixels = [Number(m[1]), Number(m[2])];
    }
    else if (a === "--json") json = true;
    else throw new Error(`unknown option ${a}. ${USAGE}`);
  }
  if (projectGiven && preset !== undefined) throw new Error(`--project and --look cannot be used together. ${USAGE}`);
  if (preset === undefined && (mood !== undefined || variant !== undefined)) throw new Error(`--mood and --variant require --look (a project's look sets its own mood and variant). ${USAGE}`);
  const look = preset !== undefined ? presetLook(preset, { ...(mood !== undefined ? { mood } : {}), ...(variant !== undefined ? { variant } : {}) }) : kind === "uiScreen" && references.length > 0 ? frameLook(project) : readLook(project);
  const brief = artBrief(look, kind as ArtKind, subject, { references, ...(metres !== undefined ? { metres } : {}), ...(aspect !== undefined ? { aspect } : {}), ...(pixels !== undefined ? { pixels } : {}) });
  if (json) console.log(JSON.stringify(brief, null, 2));
  else {
    const params = brief.image ?? brief.model;
    console.log(`${brief.prompt}\n\n${brief.medium}: ${JSON.stringify(params)}${brief.ui ? `\nui: ${JSON.stringify(brief.ui)}` : ""}\nreferences:${brief.references.map((r) => `\n  ${r.role}: ${r.path}`).join("") || " none"}`);
    if (brief.kind === "character" && brief.medium === "model") console.log("\nIts import gives it bones and skin weights: file.import({ kind: \"model\", source, skeleton: {} }). A person then plays every humanoid clip; a four-legged animal walks with og.Gait.");
    if (brief.scene) console.log(`\nWhat such a picture may hold, and the entries that draw each (og api show <entry>). It is a list to look things up in, not a recipe: the picture says which of it this place has. Go down it with the picture beside you; without an image model, write what each line above says of this place, and go by that:\n\n${sceneText(brief.scene)}`);
  }
  return 0;
}
