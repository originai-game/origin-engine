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

/** What follows the picture of a screen or of a piece: the interface built from it. */
const INTERFACE = `An interface is one set, made for this game: one idea from its world, a face or two for its words, and pieces of its own: the frame of what runs low, the sockets, the plate of a menu's orders, the keys, the page of the settings. The picture of the whole screen (og brief uiScreen) is drawn before any piece: it decides their places and sizes and what has a plate at all, and as the --reference of the rest it makes them one set. For a phone the same moment is drawn again with --aspect 13:6 and that picture as --reference, its elements naming what the thumbs hold: the stick, a button for each action, the pause. The engine draws none of them by itself. The title, the pause menu, the settings and the result each have one too.

  og brief uiPart "<piece>" --reference design/hud.png    a painted piece; og process cut trims it
  og api show file:ui-part                                        a piece built of metal, wood, paper or glass, with no image model
  og inspect openings <piece>.png --at x,y --out marked.png       where content goes in it

How they are joined. What stands in <> comes from your design: its names, sizes, colours and places.

  // src/skin.ts: a part for each piece, and for each control the screens use
  export const SKIN: Skin = {
    designs: { playing: "design/hud.png", "playing/phoneLandscape": "design/hud-phone.png" },   // the picture each screen is made from
    theme: { colors: { <role>: "<colour>" } },
    parts: {
      "<piece>": { art: { src: "base/ui/<piece>", size: [<width>, <height>], open: { "<opening>": [<left>, <top>, <right>, <bottom>] } } },   // a picture drawn whole
      "<control>": { class: "<classes>", pieces: { "<inner piece>": "<classes>" } },                                                      // drawn by classes
    },
  };

  // src/main.ts: what the player does; \`label\` is what a prompt and a settings screen call it
  og.input.defineAction(world, { name: "<action>", label: "<its name to a player>", bindings: [{ control: "<key>" }] });

  // where a line tells the player what to press: the key is named by its action, so it follows a rebind, a gamepad and a phone
  <RichText markup={t("<hint>")} />                               // "<hint>": "Press <key=<action>/> to <do it>"

  // src/ui.tsx: GameDesc.ui; \`screens\` is the game's defineScreenStack
  const Piece = () => <Plate part="<piece>" width={<px>}><Opening name="<opening>"><Progress part="<control>" ... /></Opening></Plate>;
  // a phone's controls: your pieces, where your drawing has them, each joined to its action. TouchPrimitive.Root is the same with no look
  const Hands = () => <>
    <VirtualJoystick action="<move>" part="<ring and knob>" floating class="absolute <place and size>" />
    <TouchButton action="<action>" part="<button>" label={t("<action>")} class="absolute <place and size>"><Image hidden src="<icon>" /></TouchButton>
    <TouchPause part="<pause>" label={t("<pause>")} class="absolute <place>" />
  </>;
  export function mountUi(world: World) {
    setSkin(world, SKIN);
    mount(world, () => <Hud stack={screens} <place>={Piece} touch={Hands} />, {});
  }

  og play "show:playing;wait:1;screenshot:hud.png"                 look at it over the running game, and change what does not belong
  og preview ui --screen playing                                  the picture over the game as it is (compare-playing.png): change what differs
  og preview ui --screen playing --breakpoints phoneLandscape     the phone's picture over the phone
  og inspect ui                                                   what still has the engine's plain look; with --breakpoints phoneLandscape, the actions a phone has no control for

og api show Skin says how each is done; defineScreenStack, defineSettings and Hud do what is not seen.`;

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
    console.log(`${brief.prompt}\n\n${brief.medium}: ${JSON.stringify(params)}${brief.ui ? `\nui: ${JSON.stringify(brief.ui)}` : ""}\nreferences:${brief.references.map((r) => `\n  ${r.role}: ${r.path}`).join("") || (brief.kind === "uiPart" ? " none. The screen this piece belongs to is drawn before it, with og brief uiScreen, and is its --reference." : " none")}`);
    if (brief.kind === "character" && brief.medium === "model") console.log("\nIts import gives it bones and skin weights: file.import({ kind: \"model\", source, skeleton: {} }). A person then plays every humanoid clip; a four-legged animal walks with og.Gait.");
    if (brief.kind === "uiScreen" || brief.kind === "uiPart") console.log(`\n${INTERFACE}`);
    if (brief.scene) console.log(`\nWhat such a picture may hold, and the entries that draw each (og api show <entry>). It is a list to look things up in, not a recipe: the picture says which of it this place has. Go down it with the picture beside you; without an image model, write what each line above says of this place, and go by that:\n\n${sceneText(brief.scene)}`);
  }
  return 0;
}
