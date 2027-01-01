import { ART_KINDS, ITEM_CELLS, UI_KINDS, type ArtBrief, type ArtKind, type ArtValue, type BriefLook, type BriefOptions, type BriefReference, type ImageParams, type ModelParams, type Mood, type PaletteColour, type UiKind, type UiKindSpec, type UiParams } from "./brief-types.ts";
import { sceneParts } from "./scene.ts";
import { colourName, linearHex, rgbOf } from "./brief-colour.ts";

/** How each mood reads in a request: the light and colour the asset is drawn in. */
const MOOD_WORDS: Readonly<Record<Mood, string>> = {
  bright: "high-key light, open shadows and lively, clean colour",
  dark: "low-key light, most of the subject in its shadow tones, muted colour with cool shadows and a few small bright accents",
  warm: "golden light, amber highlights and warm shadows, cool colours only as small accents",
  cold: "cool blue light, blue-grey shadows and slightly drained colour, warm colours only as small accents",
  soft: "gentle low-contrast light, muted or pastel colour and lifted shadows, no harsh highlights",
  "high-contrast": "strong light against deep shadow, a wide range of values and bold, saturated colour",
};

// ---------------------------------------------------------------- the brief

const num = (v: ArtValue | undefined): number => (typeof v === "number" ? v : 0);
const list = (v: ArtValue | undefined): number[] => (Array.isArray(v) ? [...v] : typeof v === "number" ? [v] : []);
const word = (v: ArtValue | undefined, zero: string): string => (typeof v === "string" && v !== "" ? v : zero);
const bool = (v: ArtValue | undefined): boolean => v === true;
const lower = (s: string) => (/^[A-Z][a-z]/.test(s) ? s[0]!.toLowerCase() + s.slice(1) : s);

/** The smallest power of two at or above `n` (at least 1). */
function pow2(n: number): number {
  let p = 1;
  while (p < n) p *= 2;
  return p;
}

/** The largest power of two at or below `n`. */
function pow2Below(n: number): number {
  let p = 1;
  while (p * 2 <= n) p *= 2;
  return p;
}

/** `n` up to the next of the allowed cell sizes (the largest when it is past them all); `n` itself when none are given. */
function snapUp(n: number, sizes: readonly number[]): number {
  const sorted = [...sizes].sort((a, b) => a - b);
  if (sorted.length === 0) return Math.max(1, Math.ceil(n));
  return sorted.find((s) => s >= n) ?? sorted[sorted.length - 1]!;
}

/** What the kinds painted over the game's own frame, a skin's and an effect's, ask for beside their size, given that image 1 is the caller's (`of`) or not, that the look is drawn on a pixel grid or not, and the aspect asked for. */
const SKIN_LINES: Readonly<Partial<Record<ArtKind, (of: boolean, grid: boolean, aspect: string | undefined) => readonly string[]>>> = {
  uiScreen: (of, _grid, aspect) => [
    ...(of ? ["Scene: image 1 is a frame of the running game. Keep its scene, camera and light exactly as they are; take away any interface it shows and draw this one over it."] : ["Scene: behind it, a moment of this game as it is played, or the ground of its own where the screen covers the game."]),
    "Content: exactly the elements and the words named above, spelled so, and nothing else.",
    "Design: one idea from this game's world, said by every element: its lettering, its shapes, its colours. It may be an ornate object, cut paper, light on glass, or bare lettering and a few exact lines; whichever it is, all of it is one set, and nobody would take it for another game's or for a web page's cards and thin-lined boxes.",
    "States: what is chosen, recharging, spent or low looks it at a glance.",
    "Layout: every word reads at the size it is played at, nothing overlaps, every piece keeps clear of the screen's edge, and over play the middle stays open.",
    ...(aspect === "13:6" ? ["Hands: a phone held sideways in two hands. What they press is drawn in the same set as the rest, in the lower corners under the thumbs, each at least an eighth of the picture's height; the pause may stand in an upper corner. No keyboard key is shown."] : []),
  ],
  uiPart: (of, grid) => [
    ...(of ? [`Set: a production sprite for the approved screen or beside the approved piece in image 1: the same materials, ornament, edges and light, ${grid ? "redrawn on its own pixel grid" : "painted at high resolution"}.`] : []),
    "View: one object alone, seen perfectly straight on with no perspective, centred with a small even margin, its edges straight, and level unless it is named above as leaning.",
    "Openings: each channel, window or socket named above is a hole cut clean through the object, as clear as the area round it, with nothing painted in it: no liquid, no dark fill, no checkerboard. Each plate, ribbon or board named above is one calm, even, empty surface.",
  ],
  uiState: () => [
    "Edit: image 1 is the piece at rest. Keep the object: the same silhouette, size and place in the frame, the same ornament and bevel. Only what is named above changes, for the two are drawn one over the other.",
    "Surface: calm enough where a label lies to read it.",
  ],
  effect: (of) => [
    ...(of ? ["Scene: image 1 shows the game. Keep its camera, place, characters, their size and any interface exactly as they are, and add the effect to it."] : []),
    "Shape: one main shape with a direction, read at a glance as a silhouette; all else is smaller and serves it. Its edges are uneven in width and length, and taper.",
    "Light: three clear steps, the brightest small and at the source, then the colour, then a dark edge or smoke that sets it off; it lights what stands near it.",
    "Matter: what it is made of looks and moves as that does, at the detail of the scene round it.",
    "Layers: the main shape, what it throws off, what it does to the ground, the air and the characters, and what it leaves can be told apart, for each is built by itself.",
    "Moment: this beat alone, so that it differs from the ones before and after it in shape, size and brightness.",
  ],
  effectPart: () => [
    "Values: neutral grey only. White is where it is thickest or hottest, black is where there is none of it, with every step between; the engine gives it its colour and light.",
    "Edges: it breaks up and thins out to pure black well inside the frame on every side, uneven all the way round; no outline, no halo, no straight cut.",
    "Shape: one piece, whole and filling most of the frame, with large forms first and torn, fine detail inside them, so that it still reads when it is small, turned and laid over copies of itself.",
    "Light: none from any side: no shading, shadow, ground, scene or text.",
  ],
};

/** The longest side image generators draw: the pixel-art grid is scaled to the whole number nearest to it. */
const GENERATED = 1024;
/** The longest side of a screen, and of a piece of one that is not square. */
const SCREEN = 1536;
const TILESET = { columns: 4, rows: 4 };

const DEFAULT_METRES: Readonly<Partial<Record<ArtKind, number>>> = { sprite: 2, tileset: 1, portrait: 1, backdrop: 1, prop: 1, character: 2, texture: 2, icon: 1 };

/** `w:h` as numbers; null when it is not one. */
function aspectOf(s: string): [number, number] | null {
  const m = /^(\d+):(\d+)$/.exec(s.trim());
  return m && Number(m[1]) > 0 && Number(m[2]) > 0 ? [Number(m[1]), Number(m[2])] : null;
}

const ratio = (s: string) => {
  const [w, h] = aspectOf(s)!;
  return w / h;
};

/** Whether `aspect` is one a UI kind is drawn at (within half a percent, as og-ui's `SlotKind::allows`). */
export function uiAllows(kind: UiKind, aspect: string): boolean {
  const spec: UiKindSpec = UI_KINDS[kind];
  if (!aspectOf(aspect)) return false;
  const r = ratio(aspect);
  if (spec.aspects.length === 0 || spec.aspects.some((a) => Math.abs(ratio(a) / r - 1) < 0.005)) return true;
  if (!spec.range) return false;
  const [lo, hi] = [ratio(spec.range[0]), ratio(spec.range[1])].sort((a, b) => a - b) as [number, number];
  return r >= lo * 0.995 && r <= hi * 1.005;
}

const isUi = (kind: ArtKind): kind is UiKind => kind in UI_KINDS;
const pct = (v: number) => `${Math.round(v * 100)}%`;

/** Which sentence opens the prompt. */
function opening(kind: ArtKind, subject: string, medium: "image" | "model", metres: number): string {
  if (isUi(kind)) return `${UI_KINDS[kind].about.replace("{subject}", subject)}.`;
  switch (kind) {
    case "sprite":
      return `A game sprite of ${subject}.`;
    case "tileset":
      return `A tile set for ${subject}: ${TILESET.columns} x ${TILESET.rows} tiles on one grid, each tile meeting its neighbours edge to edge.`;
    case "portrait":
      return `A character portrait of ${subject}, head and shoulders.`;
    case "backdrop":
      return `A backdrop of ${subject}: a full-frame background layer with no characters in it.`;
    case "prop":
      return medium === "model" ? `A 3D model of ${subject}, a game prop about ${metres} m across, its base on the ground.` : `A game prop sprite of ${subject}.`;
    case "character":
      return medium === "model" ? `A 3D game character of ${subject}, full body, about ${metres} m tall, facing the front. It stands straight in an A-pose: arms held 45 degrees out from the body, feet a hip's width apart, hands empty, nothing joining an arm to the body or one leg to the other (a four-legged animal: head up, all four legs straight and apart).` : `A game character sprite of ${subject}, full body, standing.`;
    case "texture":
      return `A seamless tiling surface texture of ${subject}, seen straight on and evenly lit.`;
    case "material":
      return `The base colour of ${subject} for a PBR surface material, seamless across both pairs of edges, seen straight on with no perspective. Show the surface's own colours only: no illumination, shadows, highlights, ambient occlusion or specular reflections painted in. Fill the image edge to edge, no border or labels.`;
    case "facade":
      return `The base colour of one facade module showing ${subject}, seen straight on in an orthographic elevation with no perspective. Its left and right edges meet copies of the module along a street; its top and bottom keep their architectural meaning and do not wrap. No illumination, shadows, highlights or reflections painted in. Fill the image edge to edge, no border or labels.`;
    case "icon":
      return `A UI icon of ${subject}: one bold shape that reads at a glance.`;
    case "keyframe":
      return `A key frame of ${subject}: the first frame of a shot an image-to-video model animates, composed to fill the whole frame, its subject placed for the motion to come.`;
    case "scene":
      return `One moment of a game as its player sees it, everything in it finished: ${subject}.`;
    case "effect":
      return `One beat of a game's visual effect, a still of the moment it is at its fullest: ${subject}.`;
    case "effectPart":
      return `A greyscale mask a game's visual effect is built from, one piece alone on pure black: ${subject}.`;
  }
}

/**
 * The request for one asset of `kind` showing `subject`, in the look's
 * style: pure, the same look giving the same brief. See the module header
 * for what each field holds.
 */
export function artBrief(look: BriefLook, kind: ArtKind, subject: string, options: BriefOptions = {}): ArtBrief {
  if (!(ART_KINDS as readonly string[]).includes(kind)) throw new Error(`'${kind}' is not an asset kind: use one of ${ART_KINDS.join(", ")}`);
  const what = subject.trim();
  if (what === "") throw new Error("the brief needs a subject: what the asset shows, in a line");
  const style = look.style ?? null;
  const art = look.art;
  const palette = art.ArtPalette ?? {};
  const pixels = art.ArtPixels ?? {};
  const texels = art.ArtTexels ?? {};
  const shape = art.ArtShape ?? {};
  const line = art.ArtLine ?? {};
  const motion = art.ArtMotion ?? {};
  const camera = art.ArtCamera ?? {};
  const profile = look.profile ?? (style && style.look.profiles.length === 1 ? style.look.profiles[0]! : "3d");
  const either = kind === "prop" || kind === "character";
  if (options.medium !== undefined && !either) throw new Error(`a ${kind} is an image; only a prop or a character takes medium (image or model)`);
  const medium: "image" | "model" = either ? (options.medium ?? (profile === "3d" ? "model" : "image")) : "image";
  if (options.metres !== undefined && (!Number.isFinite(options.metres) || options.metres <= 0)) {
    throw new Error(`metres must be a positive number, got ${options.metres}`);
  }
  const metres = options.metres ?? (DEFAULT_METRES[kind] ?? 1);
  const surface = kind === "material" || kind === "facade";
  const uiSpec: UiKindSpec | null = isUi(kind) ? UI_KINDS[kind] : null;
  // A piece of the interface over the game's own frame: the frame shows the world, whose light and tint are not the interface's.
  const overFrame = uiSpec !== null && SKIN_LINES[kind] !== undefined;
  const framed = overFrame && (options.references ?? []).length > 0;
  const lines: string[] = [opening(kind, what, medium, metres)];
  const avoid: string[] = [...(framed ? [] : (style?.artBible.avoid ?? []))];

  if (framed) lines.push(`World: ${style ? `the game is drawn in the style ${style.name}, as image 1 shows` : "as image 1 shows it"}. The interface belongs to that world and has a design of its own; the light, the haze and the tint of the scene are not on it.`);
  else if (style) lines.push(`Style: ${style.name}. ${style.descriptor} ${style.artBible.direction}`);
  else if (look.extends === null && Object.keys(art).length === 0) lines.push("Realistic (engine default): natural proportions, materials and surface detail. No stylised art contract, imposed palette, outline or polygon budget.");
  const made = style?.look.authored?.find((a) => a.kind === kind);
  if (made) lines.push(`Authored: this style's ${kind} art is made for it, not something the engine adds: ${made.what}.`);
  // A mask: the engine colours it.
  const mask = kind === "effectPart";
  const mood = mask || overFrame || kind === "scene" ? null : look.mood ?? style?.look.mood ?? null;
  if (mood) lines.push(`Mood: ${mood === "high-contrast" ? "high contrast" : mood}: ${MOOD_WORDS[mood]}. The frame's own grading adds the rest, so keep the colours true to the palette rather than tinted.`);

  // The palette.
  const colours = mask ? [] : look.palette?.colours ?? [];
  const strict = bool(palette.strict);
  const said: string[] = [];
  if (colours.length > 0) {
    const named = colours.map((c) => `${c.name} ${c.hex}`).join(", ");
    said.push(strict ? `only these ${colours.length} colours, each pixel exactly one of them: ${named}` : `built on these ${colours.length} colours: ${named}`);
  }
  const maxColors = num(palette.maxColors);
  if (maxColors > 0 && !mask) said.push(`at most ${maxColors} distinct colours in this asset`);
  const ramp = num(palette.rampSteps);
  if (ramp > 0 && !mask) said.push(`at most ${ramp} shades per hue from shadow to highlight`);
  const accents = list(palette.accents)
    .map((i) => colours[i])
    .filter((c): c is PaletteColour => c !== undefined);
  if (accents.length > 0) said.push(`${accents.map((c) => `${c.name} ${c.hex}`).join(" and ")} kept for signals (the player, danger, the goal): only where this asset is one`);
  const dither = word(palette.dither, "none");
  if (dither !== "none") said.push(`tones between two colours mixed by a ${dither} dither pattern, never a smooth gradient`);
  else if (colours.length > 0) said.push("tones in flat bands of these colours, no dithering");
  if (style && !mask && !framed) said.push(`${style.palette.size}; ${lower(style.palette.rules).replace(/\.$/, "")}`);
  if (said.length > 0) lines.push(`Palette: ${said.join("; ")}.`);

  // Sizes: a pixel grid for images, texels for surfaces and models.
  const unit = num(pixels.unit);
  const logicalHeight = num(pixels.logicalHeight);
  const sizes = list(pixels.spriteSizes).filter((s) => s > 0);
  const density = num(texels.density);
  const maxSize = num(texels.maxSize);
  const filter = word(texels.filter, "any");
  const mips = word(texels.mips, "any");
  const textureSide = (m: number) => {
    let side = density > 0 ? pow2(density * m) : maxSize > 0 ? pow2Below(maxSize) : GENERATED;
    if (maxSize > 0) side = Math.min(side, pow2Below(maxSize));
    return Math.max(1, side);
  };
  let image: ImageParams | undefined;
  let model: ModelParams | undefined;
  let uiParams: UiParams | undefined;
  if (medium === "image") {
    const transparent = uiSpec ? uiSpec.transparent : kind === "sprite" || kind === "icon" || kind === "portrait" || kind === "prop" || kind === "character";
    const tiling = uiSpec ? uiSpec.tiling : kind === "tileset" || kind === "texture" || surface;
    let grid: { width: number; height: number } | null = null;
    const pixelArt = unit > 0 || sizes.length > 0;
    if (uiSpec) {
      // A UI kind: its slot's aspect, focal point, safe area and (style art) nine-slice.
      const kindName = kind as UiKind;
      const painted = kind === "uiPart" || kind === "uiState";
      if (options.pixels && !(painted && pixelArt)) throw new Error(`--pixels is the size of a uiPart or uiState of a look drawn on a pixel grid, not of ${kind}${pixelArt ? "" : " in this look"}`);
      if (painted && pixelArt && !options.pixels) throw new Error(`this look is drawn on a pixel grid: give the ${kind}'s size in its pixels as --pixels <w>x<h>${logicalHeight > 0 ? ` (the screen is ${logicalHeight} tall)` : ""}`);
      const aspect = (options.pixels ? `${options.pixels[0]}:${options.pixels[1]}` : options.aspect) ?? (options.cells ? `${options.cells[0]}:${options.cells[1]}` : uiSpec.aspects[0]) ?? "1:1";
      if (!aspectOf(aspect)) throw new Error(`'${aspect}' is not an aspect: write w:h, such as 16:9`);
      if (!uiAllows(kindName, aspect)) throw new Error(`${kind} art is drawn at ${[...uiSpec.aspects, ...(uiSpec.range ? [`${uiSpec.range[0]}..${uiSpec.range[1]}`] : [])].join(", ")}, not ${aspect}`);
      const cells = kind === "itemIcon" ? (options.cells ?? (aspectOf(aspect) as [number, number])) : null;
      if (cells && !ITEM_CELLS.some(([c, r]) => c === cells[0] && r === cells[1])) throw new Error(`an item is ${ITEM_CELLS.map(([c, r]) => `${c}x${r}`).join(", ")} cells, not ${cells[0]}x${cells[1]}`);
      const insets = options.insets ?? ([0.25, 0.25, 0.25, 0.25] as const);
      if (uiSpec.nineSlice && (insets.some((v) => v <= 0) || insets[0] + insets[2] >= 1 || insets[1] + insets[3] >= 1)) throw new Error("the insets are above 0 and leave a middle (left + right and top + bottom under 1)");
      const states = uiSpec.states.length > 0 ? uiSpec.states : ["normal"];
      const [aw, ah] = aspectOf(aspect)!;
      let w: number;
      let h: number;
      if (pixelArt) {
        const small = sizes.length > 0 ? Math.min(...sizes) : snapUp(unit, sizes);
        const tall = logicalHeight > 0 ? logicalHeight : 180;
        if (options.pixels) [w, h] = [options.pixels[0], options.pixels[1]];
        else if (uiSpec.nineSlice) [w, h] = [Math.max(...(sizes.length > 0 ? sizes : [small * 3])), Math.max(...(sizes.length > 0 ? sizes : [small * 3]))];
        else if (cells) [w, h] = [small * cells[0], small * cells[1]];
        else if (uiSpec.legiblePx > 0 && aw === ah) [w, h] = [small, small];
        else [w, h] = aw >= ah ? [Math.round((tall * aw) / ah), tall] : [tall, Math.round((tall * ah) / aw)];
        const sheet = uiSpec.nineSlice ? states.length : 1;
        grid = { width: w * sheet, height: h };
        const scale = Math.max(1, Math.round((SKIN_LINES[kind] ? SCREEN : GENERATED) / Math.max(grid.width, grid.height)));
        image = { transparent, width: grid.width * scale, height: grid.height * scale, grid: { ...grid, scale }, tiling };
        lines.push(`Size: pixel art on a ${grid.width} x ${grid.height} logical-pixel grid${sheet > 1 ? ` (${sheet} cells of ${w} x ${h})` : ""}, drawn at ${scale}x: every logical pixel one ${scale} x ${scale} block of one flat colour, hard edges, no anti-aliasing.`);
        avoid.push("anti-aliased or blurred edges", "soft gradients", "pixels of more than one size");
      } else {
        const exact = uiSpec.pixels?.[aspect];
        if (exact) [w, h] = [exact[0], exact[1]];
        else if (kind === "uiScreen" || ((kind === "uiPart" || kind === "uiState" || (kind === "styleFrame" && options.aspect !== undefined)) && aw !== ah)) {
          const short = Math.round((SCREEN * Math.min(aw, ah)) / Math.max(aw, ah) / 16) * 16;
          [w, h] = aw >= ah ? [SCREEN, short] : [short, SCREEN];
        } else if (uiSpec.nineSlice) [w, h] = [Math.floor(GENERATED / states.length / 8) * 8, Math.floor(GENERATED / states.length / 8) * 8];
        else [w, h] = aw >= ah ? [GENERATED, Math.round((GENERATED * ah) / aw / 8) * 8] : [Math.round((GENERATED * aw) / ah / 8) * 8, GENERATED];
        const sheet = uiSpec.nineSlice ? states.length : 1;
        image = { transparent, width: w * sheet, height: h, grid: null, tiling };
        lines.push(`Size: ${w * sheet} x ${h} pixels${sheet > 1 ? ` (${sheet} cells of ${w} x ${h})` : ""}${exact ? ", the store's exact size" : ""}.`);
      }
      const said: string[] = [`${aspect}`];
      const others = uiSpec.aspects.filter((a) => a !== aspect);
      if (others.length > 0) said.push(`the slot also takes ${others.join(", ")}`);
      lines.push(`Aspect: ${said.join("; ")}${cells ? `; ${cells[0]} x ${cells[1]} inventory cells` : ""}.`);
      if (uiSpec.fit === "cover") lines.push(`Focal point: the subject at ${pct(uiSpec.focal[0])} across and ${pct(uiSpec.focal[1])} down; the slot crops around it, so keep it whole within the middle of the frame.`);
      if (uiSpec.safe) {
        const [x0, y0, x1, y1] = uiSpec.safe;
        lines.push(`Safe area: from ${pct(x0)} to ${pct(x1)} across and ${pct(y0)} to ${pct(y1)} down, text or controls lie over the art: keep it calm and free of the subject and of detail there.`);
      }
      if (uiSpec.legiblePx > 0) lines.push(`Legibility: it must still read at ${uiSpec.legiblePx} x ${uiSpec.legiblePx} px: one clear silhouette, no fine detail, strong value contrast.`);
      if (uiSpec.nineSlice) {
        const [l, t, r, b] = insets;
        lines.push(`Nine-slice: the corners (${pct(l)} left, ${pct(t)} top, ${pct(r)} right, ${pct(b)} bottom of each cell) keep their size, the edges between them stretch along one axis and the centre both ways: put every ornament in the corners, keep the edges even along their length and the centre plain.`);
        if (uiSpec.states.length > 0) lines.push(`States: one cell each, left to right: ${uiSpec.states.join(", ")}; the same silhouette in each, the hover lighter, the pressed darker and pushed in, the disabled flat and muted, the focused with a clear ring.`);
      }
      lines.push(...(SKIN_LINES[kind]?.((options.references ?? []).length > 0, pixelArt, aspect) ?? []));
      if (!uiSpec.generated) lines.push("Rendered: the engine draws this from a viewport of the game's own model; this brief describes the framing and lighting for it.");
      if (kind === "logo") {
        lines.push("Lettering: the game's title, the only text in the image, as one designed mark.");
      }
      const conform: string[] = [];
      const colours0 = look.palette?.colours ?? [];
      if (colours0.length > 0 && bool(palette.strict)) conform.push(`every texel mapped to the nearest of the palette's ${colours0.length} colours${word(palette.dither, "none") !== "none" ? ` with a ${word(palette.dither, "none")} dither` : ""}`);
      if (pixelArt) {
        const to = options.pixels ? `resampled onto the grid above, once its import says conform: { kind: "sprite", size: ${Math.max(...options.pixels)} },` : sizes.length > 0 ? `resampled to cells of ${sizes.join(", ")} pixels` : "kept at its size,";
        conform.push(`${to} with a dominant-colour downscale, alpha cut to on or off`);
      }
      if (num(line.width) > 0 && transparent) conform.push(`the look's ${num(line.width)}-pixel outline drawn round the shape`);
      // A comp is for the eye: no import cooks it.
      if (kind === "uiScreen") conform.length = 0;
      if (conform.length > 0) lines.push(`Conform: the cook then ${conform.join("; ")}: draw for that.`);
      uiParams = {
        aspect,
        aspects: [...uiSpec.aspects, ...(uiSpec.range ? [`${uiSpec.range[0]}..${uiSpec.range[1]}`] : [])],
        focal: uiSpec.focal,
        safe: uiSpec.safe,
        fit: uiSpec.fit,
        legiblePx: uiSpec.legiblePx,
        nineSlice: uiSpec.nineSlice ? { insets, states } : null,
        cells,
        conform,
        generated: uiSpec.generated,
      };
    } else if (surface) {
      grid = null; // maps use the texel contract, not a sprite's grid
    } else if (kind === "texture" && density > 0) {
      grid = null; // a 3D surface: texels, below
    } else if (kind === "keyframe") {
      grid = null; // a video's frame: the project's aspect, below
    } else if ((kind === "backdrop" || kind === "effect" || kind === "scene") && logicalHeight > 0) {
      grid = { width: Math.round((logicalHeight * 16) / 9), height: logicalHeight };
    } else if (pixelArt) {
      const cell = (m: number) => (unit > 0 ? snapUp(unit * m, sizes) : Math.max(...sizes));
      switch (kind) {
        case "sprite":
        case "effectPart":
          grid = { width: cell(metres), height: cell(metres) };
          break;
        case "character": {
          const h = unit > 0 ? snapUp(unit * metres, sizes) : Math.max(...sizes);
          grid = { width: unit > 0 ? snapUp((unit * metres) / 2, sizes) : h, height: h };
          break;
        }
        case "prop":
          grid = unit > 0 ? { width: cell(metres), height: cell(metres) } : { width: Math.min(...sizes), height: Math.min(...sizes) };
          break;
        case "icon": {
          const s = sizes.length > 0 ? Math.min(...sizes) : snapUp(unit, sizes);
          grid = { width: s, height: s };
          break;
        }
        case "portrait": {
          const s = 2 * (sizes.length > 0 ? Math.max(...sizes) : snapUp(unit * 2, sizes));
          grid = { width: s, height: s };
          break;
        }
        case "tileset": {
          const t = unit > 0 ? snapUp(unit * metres, sizes) : Math.min(...sizes);
          grid = { width: t * TILESET.columns, height: t * TILESET.rows };
          break;
        }
        case "texture": {
          const t = unit > 0 ? Math.round(unit * metres) : Math.max(...sizes);
          grid = { width: t, height: t };
          break;
        }
        case "backdrop":
          break;
      }
    }
    if (uiSpec) {
      // Written above.
    } else if (grid) {
      const scale = Math.max(1, Math.round(GENERATED / Math.max(grid.width, grid.height)));
      image = { transparent, width: grid.width * scale, height: grid.height * scale, grid: { ...grid, scale }, tiling };
      const per = unit > 0 ? ` (${unit} pixels per metre${kind === "tileset" ? `, each tile ${grid.width / TILESET.columns} x ${grid.height / TILESET.rows}` : ""})` : kind === "tileset" ? ` (each tile ${grid.width / TILESET.columns} x ${grid.height / TILESET.rows})` : "";
      const screen = logicalHeight > 0 ? `, for a screen ${logicalHeight} logical pixels tall` : "";
      lines.push(
        `Size: pixel art on a ${grid.width} x ${grid.height} logical-pixel grid${per}${screen}, drawn at ${scale}x: every logical pixel one ${scale} x ${scale} block of one flat colour, hard edges, no anti-aliasing.`,
      );
      if (sizes.length > 0 && (kind === "sprite" || kind === "prop" || kind === "character")) lines.push(`Cells: each side of a sprite cell is one of ${sizes.join(", ")} logical pixels.`);
      avoid.push("anti-aliased or blurred edges", "soft gradients", "pixels of more than one size");
    } else if (surface) {
      const aspect = options.aspect ?? "1:1";
      const [aw, ah] = aspectOf(aspect) ?? (() => { throw new Error(`'${aspect}' is not an aspect: write w:h, such as 2:1`); })();
      const side = Math.max(textureSide(metres), GENERATED);
      const width = Math.max(8, Math.round(side * Math.min(1, aw / ah) / 8) * 8);
      const height = Math.max(8, Math.round(side * Math.min(1, ah / aw) / 8) * 8);
      image = { transparent: false, width, height, grid: null, tiling };
      lines.push(`Size: ${width} x ${height} pixels covering ${metres} m across and ${metres * ah / aw} m up; the maps are resampled by the authoring tool, then sampled with the look's ${filter} filter.`);
    } else if (kind === "texture") {
      const side = textureSide(metres);
      // Nearest-sampled texels are pixel art: drawn at a whole multiple, as a sprite's grid. Others are drawn at the generator's size and resampled by the cook.
      const scale = filter === "nearest" ? Math.max(1, Math.round(GENERATED / side)) : 1;
      const drawn = filter === "nearest" ? side * scale : Math.max(side, GENERATED);
      image = { transparent, width: drawn, height: drawn, grid: filter === "nearest" ? { width: side, height: side, scale } : null, tiling };
      const crisp = filter === "nearest" ? `, sampled nearest: drawn at ${scale}x, every texel one ${scale} x ${scale} block of one flat colour` : filter === "linear" ? ", sampled smoothly" : "";
      const at = drawn !== side && filter !== "nearest" ? `, drawn at ${drawn} x ${drawn} and resampled` : "";
      lines.push(`Size: ${side} x ${side} texels${density > 0 ? ` covering ${metres} m (${density} texels per metre)` : ""}${crisp}${at}${mips === "none" ? ", no mip maps: as crisp far away as near" : ""}.`);
      if (filter === "nearest") avoid.push("fine detail smaller than one texel");
    } else if (kind === "keyframe" || kind === "effect" || kind === "scene") {
      // The frame of the video or the game: the project's aspect (16:9 unless given), its long side 1536.
      const aspect = options.aspect ?? "16:9";
      const [aw, ah] = aspectOf(aspect) ?? (() => { throw new Error(`'${aspect}' is not an aspect: write w:h, such as 16:9`); })();
      const even = (n: number) => Math.round(n / 16) * 16;
      const [width, height] = aw >= ah ? [1536, even((1536 * ah) / aw)] : [even((1536 * aw) / ah), 1536];
      image = { transparent: false, width, height, grid: null, tiling: false };
      const effect = kind === "effect";
      lines.push(`Size: ${width} x ${height} pixels, ${aspect}, the frame of the ${kind === "keyframe" ? "video it starts" : "game it plays in"}.`);
      if (kind === "scene") lines.push("Frame: from the camera the game is played from, at its height and its lens, with the ground near it, the middle and the distance all in view; no interface, text, borders or split panels.");
      else lines.push(effect ? "Frame: one still moment, blurred only where something flies; no text, borders or split panels." : "Frame: one still moment, sharp, with no motion blur, text, borders or split panels; the camera's framing is the shot's.");
    } else if (mask) {
      const aspect = options.aspect ?? "1:1";
      const [aw, ah] = aspectOf(aspect) ?? (() => { throw new Error(`'${aspect}' is not an aspect: write w:h, such as 4:1 for a slash`); })();
      const [width, height] = [aw / ah, ah / aw].map((r) => Math.round((GENERATED * Math.min(1, r)) / 16) * 16) as [number, number];
      image = { transparent: false, width, height, grid: null, tiling: false };
      lines.push(`Size: ${width} x ${height} pixels${aw > ah ? ", its root at the left and its tip at the right" : ""}.`);
    } else {
      const [width, height] = kind === "backdrop" ? [1536, 864] : kind === "portrait" ? [1024, 1024] : [GENERATED, GENERATED];
      image = { transparent, width, height, grid: null, tiling };
      const spec = style ? [style.assets.logicalResolution && `resolution ${style.assets.logicalResolution}`, style.assets.spriteScale && `scale ${style.assets.spriteScale}`].filter(Boolean).join("; ") : "";
      lines.push(`Size: ${width} x ${height} pixels${spec ? ` (${spec})` : ""}.`);
    }
    if (kind === "scene") lines.push("Show each of these that this place has, and none that it would not:", ...sceneParts({ ...look, profile }).map((p) => `${p.part}: ${p.show}.`));
    if (kind === "effect" || mask) lines.push(...SKIN_LINES[kind]!((options.references ?? []).length > 0, pixelArt, options.aspect));
    if (transparent) {
      lines.push(`Background: fully transparent, nothing outside the ${kind === "icon" ? "icon" : "subject"}.`);
      avoid.push("a background or ground shadow");
    }
    if (tiling) lines.push("Tiling: the left edge continues the right and the top the bottom, with no seam.");
  } else {
    const budget = num(kind === "character" ? shape.characterFaces : shape.propFaces);
    model = {
      faceBudget: budget > 0 ? budget : null,
      textureSize: textureSide(metres),
      normals: word(shape.normals, "any"),
      voxel: num(shape.voxel),
      bevel: num(shape.bevel),
      filter,
      mips,
      metres,
    };
    const said3: string[] = [];
    if (model.faceBudget !== null) said3.push(`at most ${model.faceBudget} triangles`);
    else if (style?.assets.faceBudget) said3.push(style.assets.faceBudget);
    if (model.normals === "flat") said3.push("flat-shaded facets, every face one colour with a hard edge to its neighbour");
    else if (model.normals === "smooth") said3.push("smooth soft forms with no hard creases");
    else if (model.normals === "angle") said3.push(`hard edges where faces meet past ${num(shape.normalAngle) || 30} degrees, curves smooth`);
    if (model.voxel > 0) said3.push(`built of ${model.voxel} m cubes on one grid, each cube one colour`);
    if (model.bevel > 0) said3.push(`every hard edge rounded by a ${model.bevel} m chamfer`);
    const silhouette = num(shape.silhouette);
    if (silhouette > 0) said3.push(`no feature thinner than ${silhouette} m`);
    if (said3.length > 0) lines.push(`Shape: ${said3.join("; ")}.`);
    // An untextured style (flat normals and no ArtTexels size or filter, or voxels): the cook bakes each face, or cube, one colour.
    const baked = model.voxel > 0 || (model.normals === "flat" && density === 0 && num(texels.maxSize) === 0 && filter === "any");
    const tex = `${model.textureSize} x ${model.textureSize} texels${density > 0 ? ` (${density} per metre)` : ""}${filter === "nearest" ? ", sampled nearest" : ""}${mips === "none" ? ", no mip maps" : ""}`;
    if (baked) {
      lines.push(`Texture: none needed: the cook bakes each ${model.voxel > 0 ? "cube" : "face"} one flat colour, so give each part one material colour.`);
      avoid.push("painted texture detail");
    } else lines.push(`Texture: ${tex}.`);
    if (model.normals === "flat" || model.voxel > 0) avoid.push("smooth shading across facets");
  }

  // The line.
  const width = num(line.width);
  if (width > 0 && !mask) {
    const colour = typeof line.color === "string" && rgbOf(line.color) ? line.color.toLowerCase() : Array.isArray(line.color) ? linearHex(line.color) : linearHex([0.02, 0.02, 0.03]);
    const named = `${colourName(colour)} ${colour}`;
    if (medium === "image" && image?.grid) {
      const place = word(line.place, "outside");
      const where = place === "inside" ? "on the shape's own edge pixels" : place === "both" ? "centred on the shape's edge" : "round the outside of the shape";
      const brush = word(line.brush, "diamond");
      const corners = brush === "square" ? "corners filled" : brush === "circle" ? "rounded corners" : "corners left open";
      if (kind === "backdrop" || kind === "tileset" || kind === "texture" || (uiSpec !== null && !uiSpec.transparent)) lines.push(`Line: shapes standing in front carry a ${width}-pixel ${named} line ${where}; a tile's edge that meets the next tile carries none.`);
      else lines.push(`Line: a ${width}-pixel ${named} line ${where} (${corners}).`);
    } else if (medium === "model") {
      lines.push(`Line: the engine draws a ${width}-pixel ${named} outline round the model; paint none into the texture.`);
      avoid.push("outlines painted into the texture");
    } else lines.push(`Line: a ${named} line about ${width} pixels wide at the size it is seen.`);
  } else if (style?.assets.outlinePx && !mask && !framed) {
    const spec = style.assets.outlinePx.trim();
    const none = /^0(\s|$)/.exec(spec);
    lines.push(none ? `Line: none${spec.length > 1 ? ` ${spec.slice(1).trim()}` : ", no outline"}.` : `Line: ${spec}.`);
  }

  // The shape language of a 3D style seen in an image, motion and the camera.
  if (medium === "image" && (kind === "texture" || kind === "backdrop" || kind === "icon") && num(shape.voxel) > 0) lines.push(`Shape: forms read as ${num(shape.voxel)} m cubes.`);
  if (medium === "image" && (kind === "texture" || kind === "backdrop") && word(shape.normals, "any") === "flat") lines.push("Shape: surfaces read as flat facets, each one colour.");
  const stepFps = num(motion.stepFps);
  const maxFrames = num(motion.maxFrames);
  if ((kind === "sprite" || kind === "character") && (stepFps > 0 || maxFrames > 0)) {
    lines.push(`Motion: if animated, ${[stepFps > 0 && `each pose held at ${stepFps} frames a second`, maxFrames > 0 && `at most ${maxFrames} frames a clip`].filter(Boolean).join(", ")}.`);
  }
  if (kind !== "texture" && !surface && kind !== "icon" && kind !== "portrait" && !mask && !uiSpec) {
    const seen: string[] = [];
    if (bool(camera.fixedAngle)) {
      const pitch = num(camera.pitch);
      const yaw = num(camera.yaw);
      seen.push(pitch === 0 ? "side-on, level with the subject" : pitch === 90 ? "straight down from above" : `from ${pitch} degrees above${yaw !== 0 ? `, turned ${yaw} degrees` : ""}`);
    }
    if (word(camera.projection, "any") === "orthographic" && medium === "image") seen.push("orthographic, no perspective");
    if (seen.length > 0) lines.push(`View: ${seen.join(", ")}.`);
  }

  // References and what to avoid.
  const references: BriefReference[] = [];
  // A variant's palette and grid are not the preview's: only a preview the caller passes goes.
  // What a skin is painted from is held to the game's own pictures, once there are any.
  const own = SKIN_LINES[kind] !== undefined && (options.references ?? []).length > 0;
  const preview = own ? undefined : (look.preview ?? (look.variant ? undefined : style?.preview));
  if (preview) references.push({ role: "style", path: preview });
  for (const r of options.references ?? []) references.push({ role: "accepted", path: r });
  if (own) {
    if (references.length > 1) lines.push("References: after image 1, the others are this game's approved pictures: match their materials, ornament, line and light, not their content.");
  } else if (references.length > 0 && mask) {
    lines.push("References: they show how this game draws its shapes, how round, sharp or torn; take that alone, not their colour, line or content.");
  } else if (references.length > 0) {
    lines.push(
      references.length === 1
        ? "Reference: the image shows the style; match its palette, line and rendering, not its content."
        : "References: the first image shows the style; the others are this game's accepted assets: match their palette, line, proportions and rendering, not their content.",
    );
  }
  avoid.push(kind === "logo" ? "watermarks or any text but the title" : kind === "uiScreen" ? "watermarks or any words but those named" : "text, letters or watermarks");
  lines.push(`Avoid: ${avoid.join("; ")}.`);

  return {
    kind,
    subject: what,
    style: style?.slug ?? look.extends,
    medium,
    prompt: lines.join("\n"),
    avoid,
    palette: colours,
    references,
    ...(image ? { image } : {}),
    ...(model ? { model } : {}),
    ...(uiParams ? { ui: uiParams } : {}),
    ...(kind === "scene" ? { scene: sceneParts({ ...look, profile }) } : {}),
  };
}
