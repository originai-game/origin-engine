import type { ScenePart } from "./scene.ts";

/**
 * The kinds of asset a brief is written for: the game's own (sprite to icon),
 * then the UI's art slots (`UI_KINDS` has each
 * one's spec), the names og-ui's `SlotKind` gives them.
 */
export const ART_KINDS = [
  "sprite", "tileset", "portrait", "backdrop", "prop", "character", "texture", "icon",
  "keyArt", "capsule", "logo", "appIcon", "characterSplash", "fullBody", "bust", "vnSprite", "eventCg", "itemIcon",
  "abilityIcon", "cardArt", "cardFrame", "unitPortrait", "levelThumb", "songJacket", "saveThumb", "menuBackground",
  "menuPattern", "banner", "playerBanner", "emblem", "achievement", "emote", "currency", "mapGlyph", "talentIcon",
  "tutorial", "cosmeticPreview", "uiScreen", "uiPart", "uiState", "styleFrame", "styleButton", "ornament", "iconSet",
  "keyframe", "scene", "effect", "effectPart", "material", "facade",
] as const;
export type ArtKind = (typeof ART_KINDS)[number];

/** The moods a look takes (`mood "<word>"`): og-bundle's MOODS, held equal by the tests. */
export const MOODS = ["bright", "dark", "warm", "cold", "soft", "high-contrast"] as const;
export type Mood = (typeof MOODS)[number];

/** How a UI slot fills its rectangle with the art (og-ui's `Fit`). */
export type UiFit = "cover" | "contain" | "fill" | "nineSlice" | "tile";

/** What an art slot of a UI kind is: og-ui's `SlotKind::info`, held equal by og-ui's tests. */
export interface UiKindSpec {
  /** The sentence that opens the prompt; `{subject}` is the subject. */
  readonly about: string;
  /** The aspects it is drawn at as `w:h`, the first the default; empty: free (the art's own). */
  readonly aspects: readonly string[];
  /** Any aspect between these two is also allowed. */
  readonly range?: readonly [string, string];
  readonly transparent: boolean;
  readonly tiling: boolean;
  /** Where the subject sits, 0..1 from the top left: cropping keeps it. */
  readonly focal: readonly [number, number];
  /** Where text or controls lie over it (x0, y0, x1, y1, 0..1): nothing important there; null: none. */
  readonly safe: readonly [number, number, number, number] | null;
  readonly fit: UiFit;
  /** The smallest CSS px size it must read at; 0: no floor. */
  readonly legiblePx: number;
  /** Style art drawn as a nine-slice with declared insets. */
  readonly nineSlice: boolean;
  /** The states drawn, one image each, left to right on one sheet (style buttons). */
  readonly states: readonly string[];
  /** Made by an image generator; false: the engine renders it (a viewport), the brief only describes it. */
  readonly generated: boolean;
  /** Pixel sizes per aspect where a store asks for exact ones (Steamworks, 2024). */
  readonly pixels?: Readonly<Record<string, readonly [number, number]>>;
}

const centre = [0.5, 0.5] as const;
const ui = (about: string, aspects: readonly string[], transparent: boolean, focal: readonly [number, number], fit: UiFit, extra: Partial<UiKindSpec> = {}): UiKindSpec => ({
  about,
  aspects,
  transparent,
  tiling: false,
  focal,
  safe: null,
  fit,
  legiblePx: 0,
  nineSlice: false,
  states: [],
  generated: true,
  ...extra,
});

/** The states a style button is drawn in. */
export const BUTTON_STATES = ["normal", "hover", "pressed", "disabled", "focused"] as const;
/** The cells (columns x rows) a grid inventory's item takes. */
export const ITEM_CELLS: readonly (readonly [number, number])[] = [[1, 1], [1, 2], [2, 3], [2, 4]];

/** Each UI kind's spec. */
export const UI_KINDS = {
  keyArt: ui("Key art of {subject}: the game's title image, a full-bleed scene", ["16:9", "21:9", "9:16"], false, [0.66, 0.45], "cover", { safe: [0, 0, 0.4, 1] }),
  capsule: ui("A store capsule of {subject}: the game's artwork for a store listing, its logo laid over it separately", ["92:43", "77:29", "616:353", "187:224", "2:3", "96:31"], false, [0.5, 0.45], "cover", {
    pixels: { "92:43": [920, 430], "77:29": [462, 174], "616:353": [1232, 706], "187:224": [748, 896], "2:3": [600, 900], "96:31": [3840, 1240] },
  }),
  logo: ui("The game's logo: {subject}, lettered as one mark", [], true, centre, "contain"),
  appIcon: ui("An app icon of {subject}: one bold mark filling the square", ["1:1"], false, centre, "cover", { legiblePx: 32 }),
  characterSplash: ui("A character splash of {subject}: the character large and in action, the moment they are unlocked", ["16:9", "9:16"], false, [0.5, 0.3], "cover", { safe: [0, 0.78, 1, 1] }),
  fullBody: ui("A full-body character illustration of {subject}, head to feet, standing", ["9:16", "1:2"], true, [0.5, 0.18], "contain", { range: ["1:2", "9:16"] }),
  bust: ui("A character bust of {subject}, head and shoulders, facing three-quarters", ["1:1", "3:4"], true, [0.5, 0.35], "cover"),
  vnSprite: ui("A visual-novel sprite of {subject}: the character standing, knees up, on a clear background, layered so expressions swap", ["1:2"], true, [0.5, 0.15], "contain"),
  eventCg: ui("An event illustration of {subject}: a story moment in one frame", ["16:9"], false, [0.5, 0.4], "cover", { safe: [0, 0.72, 1, 1] }),
  itemIcon: ui("An inventory item icon of {subject}: the object alone, centred, seen at a three-quarter angle", ["1:1", "1:2", "2:3"], true, centre, "contain", { legiblePx: 32 }),
  abilityIcon: ui("An ability icon of {subject}: one symbol of the effect on a filled ground", ["1:1"], false, centre, "cover", { legiblePx: 24 }),
  cardArt: ui("Card art of {subject}: the picture in a card's art window", ["4:3"], false, [0.5, 0.45], "cover"),
  cardFrame: ui("A card frame for {subject}: the border, name banner and text box of a playing card, its art window and text box left empty", ["5:7"], true, centre, "contain"),
  unitPortrait: ui("A unit portrait of {subject}: the face or the building, filling a square", ["1:1"], false, [0.5, 0.4], "cover", { legiblePx: 32 }),
  levelThumb: ui("A level thumbnail of {subject}: the place at a glance", ["16:9", "4:3"], false, centre, "cover"),
  songJacket: ui("A song jacket of {subject}: album-cover artwork", ["1:1"], false, centre, "cover"),
  saveThumb: ui("A save-slot thumbnail of {subject}: the scene where the game was saved", ["16:9"], false, centre, "cover"),
  menuBackground: ui("A menu background of {subject}: a calm scene behind the game's menus", ["16:9", "21:9"], false, [0.68, 0.45], "cover", { safe: [0, 0, 0.45, 1] }),
  menuPattern: ui("A tiling menu pattern of {subject}: a quiet repeat behind panels", ["1:1"], false, centre, "tile", { tiling: true }),
  banner: ui("An event banner of {subject}: a promotion across the top of a shop or event screen", ["2:1", "16:9", "3:1"], false, [0.68, 0.5], "cover", { range: ["16:9", "2:1"], safe: [0, 0, 0.45, 1] }),
  playerBanner: ui("A player banner of {subject}: a calling card behind a player's name and rank", ["4:1", "5:1", "1:2"], false, [0.75, 0.4], "cover", { range: ["4:1", "5:1"], safe: [0, 0.55, 0.6, 1] }),
  emblem: ui("An emblem of {subject}: a crest or badge, symmetrical, on a clear background", ["1:1"], true, centre, "contain", { legiblePx: 32 }),
  achievement: ui("An achievement icon of {subject}: one symbol of the deed on a filled ground", ["1:1"], false, centre, "cover", { legiblePx: 32 }),
  emote: ui("An emote of {subject}: a sticker, one expression, bold outline, on a clear background", ["1:1"], true, centre, "contain", { legiblePx: 28 }),
  currency: ui("A currency icon of {subject}: one coin, gem or resource, on a clear background", ["1:1"], true, centre, "contain", { legiblePx: 16 }),
  mapGlyph: ui("A map glyph of {subject}: a flat symbol for a point of interest, on a clear background", ["1:1"], true, centre, "contain", { legiblePx: 16 }),
  talentIcon: ui("A talent node icon of {subject}: one symbol on a filled ground", ["1:1"], false, centre, "cover", { legiblePx: 32 }),
  tutorial: ui("A tutorial illustration of {subject}: the action shown plainly", ["16:9", "4:3"], false, centre, "cover"),
  cosmeticPreview: ui("A cosmetic preview of {subject}: the item rendered in the game, three-quarter view", ["1:1", "3:4"], false, [0.5, 0.45], "cover", { generated: false }),
  uiScreen: ui("The finished interface of a game screen: {subject}", ["16:9", "21:9", "9:16", "13:6"], false, centre, "contain"),
  uiPart: ui("One piece of a game's interface, empty: {subject}", [], true, centre, "contain"),
  uiState: ui("The same piece of the interface in another state: {subject}", [], true, centre, "contain"),
  styleFrame: ui("A UI frame of {subject}: a panel's border and ground, its centre plain so text reads on it", [], true, centre, "nineSlice", { nineSlice: true }),
  styleButton: ui("A UI button of {subject}: its border and face, its centre plain so a label reads on it", [], true, centre, "nineSlice", { nineSlice: true, states: BUTTON_STATES }),
  ornament: ui("A UI ornament of {subject}: a corner, flourish or divider, on a clear background", [], true, centre, "contain"),
  iconSet: ui("A UI icon of {subject} for the style's icon set: one flat symbol in a single colour, on a clear background", ["1:1"], true, centre, "contain", { legiblePx: 24 }),
} as const satisfies Readonly<Record<string, UiKindSpec>>;
export type UiKind = keyof typeof UI_KINDS;

/** The art contract's resources (the IDL's `art` module): the blocks of a look the brief reads. */
export const ART_RESOURCES = ["ArtPalette", "ArtPixels", "ArtTexels", "ArtShape", "ArtLine", "ArtMotion", "ArtCamera"] as const;
export type ArtResource = (typeof ART_RESOURCES)[number];

/**
 * A field's value as the look writes it: a number, `true`/`false`, a word
 * (an enum variant) or a string (a handle, an sRGB `"#rrggbb"`), or a list
 * of numbers (`spriteSizes 16 32`, `accents 3 7`, a linear colour `0.02
 * 0.02 0.03`; an empty list releases a list field).
 */
export type ArtValue = string | number | boolean | readonly number[];

/** The look's art blocks, flattened over its `extends` chain: each field the nearest look sets. */
export type ArtBlocks = { readonly [R in ArtResource]?: Readonly<Record<string, ArtValue>> };

/** One palette colour: a name a person can say and its sRGB hex. */
export interface PaletteColour {
  readonly name: string;
  /** `#rrggbb`, lowercase. */
  readonly hex: string;
}

/** The palette the look's assets sit on, read from its file. */
export interface BriefPalette {
  /** The handle the look names (`@palettes/dusk16`, `palettes/meadow.hex`). */
  readonly id: string;
  /** Which field named it: the art contract's, or (without one) the frame's quantise palette. */
  readonly from: "ArtPalette.colors" | "Stylise.palette";
  /** In file order: an accent's index is its place here. */
  readonly colours: readonly PaletteColour[];
}

/** The fields of a style catalogue entry the brief reads (packages/knowledge/looks/catalogue.json). */
export interface BriefStyle {
  readonly slug: string;
  readonly name: string;
  readonly descriptor: string;
  /** `previews/<slug>.webp`, against the root of the package carrying the catalogue. */
  readonly preview: string;
  readonly palette: { readonly size: string; readonly rules: string };
  readonly assets: Readonly<Record<string, string>>;
  readonly artBible: { readonly direction: string; readonly avoid: readonly string[] };
  /** The preset's variants (`variant "<name>"` in a game's look): each one's own text, which the brief reads in place of the style's. */
  readonly variants?: readonly BriefVariant[];
  readonly look: {
    readonly profiles: readonly ("2d" | "3d")[];
    /** The mood the preset is drawn in (current catalogue shape). */
    readonly mood?: Mood;
    /** A `content` style's art that conformance cannot make: each kind and what it must be (current catalogue shape). */
    readonly authored?: readonly AuthoredArt[];
  };
}

/** One variant of a style (the catalogue's `variants`): what the brief reads of it in place of the style's own. */
export interface BriefVariant {
  readonly name: string;
  readonly title: string;
  readonly descriptor: string;
  readonly mood: Mood;
  readonly palette: { readonly size: string; readonly rules: string };
  readonly assets: Readonly<Record<string, string>>;
  readonly artBible: { readonly direction: string; readonly avoid: readonly string[] };
  readonly authored?: readonly AuthoredArt[];
}

/** Art a `content` style needs made for it (the catalogue's `look.authored`): the brief kind and what the art must be. */
export interface AuthoredArt {
  readonly kind: ArtKind;
  readonly what: string;
}

/** The look a brief is compiled from. */
export interface BriefLook {
  /** The catalogue preset the look's `extends` chain reaches; null for a look that extends no preset. */
  readonly extends: string | null;
  /** The flattened art blocks. */
  readonly art: ArtBlocks;
  /** The variant of the preset the look is drawn in (`variant "<name>"`); null or unset for the preset itself. */
  readonly variant?: string | null;
  /** The game's profile, its creation form's (`profileOf`): a prop or character of a 2D game is a sprite, of a 3D game a model. Unset (a preset with no game): the style's only profile, else 3D. */
  readonly profile?: "2d" | "3d";
  /** The palette `ArtPalette.colors` names (else `Stylise.palette`), read; null or unset when the look names none. */
  readonly palette?: BriefPalette | null;
  /** The catalogue entry of `extends`, with its variant's text in place of its own when `variant` names one; null or unset when there is none. */
  readonly style?: BriefStyle | null;
  /** The style's preview as the caller can open it (a path or URL); unset, the entry's `preview`. */
  readonly preview?: string;
  /** The mood the look is drawn in: the one its chain asks of the preset (`mood "<word>"`), else the preset's own; null or unset when neither names one. */
  readonly mood?: Mood | null;
}

export interface BriefOptions {
  /** The game's accepted assets of this style (paths or URLs), passed on as references after the style's preview. */
  readonly references?: readonly string[];
  /** The asset's size in metres: a prop 1, a character 2, a texture's tile 2 by default. It sets the cell of a 2D sprite (ArtPixels.unit per metre) and the texture of a model (ArtTexels.density per metre). */
  readonly metres?: number;
  /** A UI kind's aspect as `w:h`, one of `UI_KINDS[kind].aspects` (or in its range); unset, the first. */
  readonly aspect?: string;
  /** The size of a skin's piece in the look's own pixels, as it stands on a screen `ArtPixels.logicalHeight` tall; a look drawn on a pixel grid needs it for `uiPart` and `uiState`, whose aspect it is. */
  readonly pixels?: readonly [number, number];
  /** An item icon's cells, columns and rows (one of `ITEM_CELLS`); unset, 1 x 1. */
  readonly cells?: readonly [number, number];
  /** A nine-slice's insets as fractions of the art (left, top, right, bottom); unset, a quarter each. */
  readonly insets?: readonly [number, number, number, number];
  /** A prop's or character's medium, over the profile's (a sprite in 2D, a model in 3D): a project mixes sprites, models and footage, so one asset may be the other. Refused for any other kind. */
  readonly medium?: "image" | "model";
}

/** What a UI kind's art must hold to fit its slot. */
export interface UiParams {
  /** The aspect drawn, `w:h`. */
  readonly aspect: string;
  /** Every aspect the kind allows (a range as `lo..hi`). */
  readonly aspects: readonly string[];
  readonly focal: readonly [number, number];
  readonly safe: readonly [number, number, number, number] | null;
  readonly fit: UiFit;
  readonly legiblePx: number;
  /** Style art: the nine-slice insets (fractions) and the states drawn, left to right; null otherwise. */
  readonly nineSlice: { readonly insets: readonly [number, number, number, number]; readonly states: readonly string[] } | null;
  /** An item's cells (columns, rows); null for other kinds. */
  readonly cells: readonly [number, number] | null;
  /** What the cook's conform pass will do to it under this look; empty: nothing. */
  readonly conform: readonly string[];
  /** Made by an image generator; false: rendered by the engine. */
  readonly generated: boolean;
}

/** One reference image to hand the generator. */
export interface BriefReference {
  /** `style`: the style's preview; `accepted`: an asset of the game already accepted in the style. */
  readonly role: "style" | "accepted";
  readonly path: string;
}

/** The generator parameters for an image (sprite, tile set, portrait, backdrop, icon, texture; a prop or character of a 2D game). */
export interface ImageParams {
  /** A clear background (sprites, icons, portraits); tile sets, backdrops and textures fill the frame. */
  readonly transparent: boolean;
  /** The size to generate, in pixels: for pixel art the logical grid times `grid.scale`. */
  readonly width: number;
  readonly height: number;
  /** The pixel-art grid: the asset's size in logical pixels and the whole number each is drawn at (the cook's conformance downscales by it); null without one. */
  readonly grid: { readonly width: number; readonly height: number; readonly scale: number } | null;
  /** The image repeats edge to edge (tile sets, textures). */
  readonly tiling: boolean;
}

/** The generator parameters for a model (a prop or character of a 3D game): the remesh's budget and the retexture's size. */
export interface ModelParams {
  /** The most triangles (ArtShape.propFaces or characterFaces); null when the look sets no budget. */
  readonly faceBudget: number | null;
  /** The texture's side in texels: ArtTexels.density times the size, to a power of two, at most ArtTexels.maxSize (1024 when neither is set). */
  readonly textureSize: number;
  /** ArtShape.normals: `any`, `smooth`, `flat` or `angle`. */
  readonly normals: string;
  /** ArtShape.voxel: the cube edge in metres, 0 none. */
  readonly voxel: number;
  /** ArtShape.bevel: the chamfer radius in metres, 0 none. */
  readonly bevel: number;
  /** ArtTexels.filter and mips: `any`, `nearest`/`linear`, `full`/`none`. */
  readonly filter: string;
  readonly mips: string;
  /** The size the texture was worked out for. */
  readonly metres: number;
}

/** The request for one asset. */
export interface ArtBrief {
  readonly kind: ArtKind;
  readonly subject: string;
  /** The catalogue slug, or null. */
  readonly style: string | null;
  /** `image` for a picture generator, `model` for a 3D one. */
  readonly medium: "image" | "model";
  /** The whole request as text, one statement per line. */
  readonly prompt: string;
  /** What the asset must not show (also the prompt's last line). */
  readonly avoid: readonly string[];
  /** The palette colours the prompt names (empty when the look names no palette). */
  readonly palette: readonly PaletteColour[];
  /** The style's preview first, then the accepted assets. */
  readonly references: readonly BriefReference[];
  /** Set when `medium` is `image`. */
  readonly image?: ImageParams;
  /** Set when `medium` is `model`. */
  readonly model?: ModelParams;
  /** Set for a UI kind (`UI_KINDS`). */
  readonly ui?: UiParams;
  /** Set for a `scene`: what its picture may hold, part by part, with the entries of `og api show` that draw each. */
  readonly scene?: readonly ScenePart[];
}
