/**
 * What a scene's picture may hold, from the ground to the air, and what of the
 * engine draws each: read beside the picture before the scene is built
 * (`og brief scene`), beside the game's own frame after (`og inspect scene`),
 * and by genre (`og api show <genre> --kind genre`). It is ordered by what is
 * seen and prescribes nothing: which of it a place has is the picture's to
 * say. A realistic, a stylised and a 2D game each have a list of their own.
 * `og api gen` refuses an entry the reference does not hold.
 */

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import type { BriefLook } from "./brief-types.ts";

/** One thing a picture shows, and the entries of `og api show` that draw it, the first to read first. */
export interface SceneThing {
  readonly seen: string;
  readonly use: readonly string[];
  /** A starting line or a command for a worked example. */
  readonly write?: string;
  /** What the engine draws of it unasked, and what turns that off. */
  readonly unasked?: string;
}

/** A part of the picture, with what an image model is asked to show of it. */
export interface ScenePart {
  readonly part: string;
  readonly show: string;
  readonly things: Readonly<Record<string, SceneThing>>;
}

export const SCENE_3D = [
  {
    part: "Ground",
    show: "what it is made of where people walk, where they do not, by the water and on the slopes, how those run into each other, and what lies loose on it; what stands beyond, as far as the eye goes",
    things: {
      land: { seen: "the lie of the land: a valley, ridges and gullies, cliffs, a road cut along a slope", use: ["file:terrain", "file:terrain/gullies", "file:terrain/cliffs", "file:terrain/roads"] },
      wilds: { seen: "a whole desert to walk out into: dunes, table mountains, a dry river's bed, cacti, stones, its light and haze", use: ["file:place"], write: "export default file.place({ use: \"desert\" })", unasked: "a kilometre of it with a navmesh; `land` sets its size, relief, wetness and season" },
      far: { seen: "what closes the view: far ridges, the other shore, a skyline", use: ["file:terrain/edge", "og.TerrainStamp"] },
      soils: { seen: "rock, scree, soil, sand and moss, each where slope, height and water put it", use: ["file:terrain/materials", "file:surface"] },
      paving: { seen: "paving, planks, asphalt, plaster: their joints, wear and patches", use: ["file:surface", "file:materials", "og.Decal"] },
      loose: { seen: "stones, twigs, fallen leaves and litter lying on it", use: ["og.CoverMesh", "og.procgen.litter"] },
      tracks: { seen: "wheel ruts, and the tracks people and wheels leave in snow, sand and grass", use: ["TerrainGround", "TerrainTrackLook", "og.CoverPusher"] },
    },
  },
  {
    part: "Water",
    show: "how deep and how clear, which way it runs, where it breaks and foams, what lies in it and along its edge",
    things: {
      river: { seen: "a river or a lake in its bed, with its banks, rapids and falls, and the wake of what wades it", use: ["file:terrain/water", "og.TerrainWater", "og.River", "og.Water"] },
      sea: { seen: "the sea or a harbour, and what floats and rocks on it", use: ["og.Sea", "og.Water", "og.Buoyancy"] },
      bank: { seen: "stones, moss, reeds and ferns along the water", use: ["og.procgen.riverbed", "og.procgen.riparian", "og.GroundCover"] },
    },
  },
  {
    part: "Plants",
    show: "several kinds, old and young, crowded and alone, some dead or fallen, and what grows under and on them",
    things: {
      trees: { seen: "trees of several kinds and ages, dead and fallen ones among them", use: ["file:model/plant", "file:scatter", "og.procgen.succession"], write: "og api show file:scatter/valley-wood", unasked: "a plant model cooks to several unlike plants; `variants: 1` for one" },
      under: { seen: "grass and flowers on meadow and woodland layers 0 and 1", use: ["og.GroundCover", "og.CoverBlades", "og.CoverModel"], write: "world.insert(grass, og.GroundCover, { data: info.data, layers: 3, roadMin: 0.3, waterDepthMax: 0 })", unasked: "a mixed meadow with litter and moss under trees; add og.CoverBlades for one species" },
      climbing: { seen: "ivy, creepers, moss and grass on walls and rock", use: ["og.procgen.climb", "og.procgen.dress"] },
    },
  },
  {
    part: "Things built",
    show: "how each is put together, what it is for, how old it is and what use and weather did to it; what shows through its windows; what hangs on and runs between them",
    things: {
      street: { seen: "a street or a village: houses, kerbs, lots", use: ["file:district", "file:buildings"] },
      fronts: { seen: "what hangs on a house: shop signs, awnings, shutters, flower boxes, gutters and downpipes, a lamp and a letter box at the door, washing across an alley", use: ["file:district", "file:model/prop", "og.procgen.prop"], write: "buildings: { fittings: { shutters: 0.8, awning: 1 } }", unasked: "a district hangs the usual ones; `fittings: false` for bare walls" },
      building: { seen: "one building, with its roof, openings and trim", use: ["og.procgen.building"] },
      rooms: { seen: "lit rooms behind the windows", use: ["file:shader/interior"] },
      age: { seen: "rust, streaks, bleaching, moss and dirt on what has stood or driven outside: walls, rails, cars, machines", use: ["og.procgen.weathering", "file:model/material"] },
      hung: { seen: "ropes, cables, flags, awnings and sheets that hang and blow", use: ["og.Rope", "og.Cloth"] },
      machines: { seen: "pipes, ducts, gears, a machine at work", use: ["og.procgen.pipes", "og.procgen.machine"] },
      furnished: { seen: "what stands in a room or a street: tables, chairs, beds, cupboards, shelves of goods, barrels, crates, lamps, a stove; stalls, signs, benches, fences, a well, a cart", use: ["file:model/prop", "og.procgen.prop"], write: "og api show file:model/inn-table" },
      armed: { seen: "weapons in a hand, on a rack or a wall: swords, axes, spears, bows, shields, guns; cannon", use: ["file:model/prop", "og.procgen.prop", "og.BoneAttachment", "og.HitVolume"], write: "og api show og.procgen.prop" },
      boats: { seen: "boats and ships, moored or under way: rowboats, motorboats, sailing ships, freighters", use: ["file:model/prop", "og.procgen.prop", "og.Buoyancy"], write: "og api show og.procgen.prop" },
      vehicles: { seen: "cars, vans and trucks, parked or driving: each of its own make, colour and age", use: ["file:model/prop", "og.procgen.prop", "og.Vehicle", "og.Driver"], write: "og api show og.procgen.prop" },
    },
  },
  {
    part: "People and animals",
    show: "how many, how each differs in build, age and dress, what each is doing with what, whom they look at; what the weather has done to them",
    things: {
      person: { seen: "a person: build, face, hair and dress", use: ["file:model/human", "og.groom.create"] },
      acts: { seen: "whole-body actions: search the asset library, then og api find --kind animation; file.move for missing gestures, hands and props", use: ["og.anim.libraryClip", "og.anim.playGroup", "og.AnimationGraph", "og.BoneAttachment", "file:move"] },
      reach: { seen: "a hand reaching a handle (on a separate chain entity)", use: ["og.IkChain"], write: "world.insert(chain, og.IkChain, { skeleton: person, bone: handName, target: handlePosition })" },
      many: { seen: "many of them, going about without walking into each other", use: ["og.CrowdAnimation", "og.Crowd", "og.NavAgent"], write: "og api show og.Crowd", unasked: "build, shade and stride vary per member; `variation: 0` for identical copies" },
      foes: { seen: "those who come for the player: from where, how many at once, and what they are after", use: ["og.Encounter", "og.EncounterSpawns", "og.Goal"], write: "og api show og.Encounter" },
      animals: { seen: "animals, on the ground, in the air, in the water", use: ["file:model/creature", "og.Gait", "og.Stroke"] },
      soaked: { seen: "wet, snowy or dusty people and vehicles", use: ["og.Weathered"], write: "world.insert(person, og.Weathered, {})" },
    },
  },
  {
    part: "Sky and weather",
    show: "the hour, the season, the clouds, what falls and how hard, which way the wind blows and everything it moves, and what the weather has left on the ground, the roofs and the branches",
    things: {
      hour: { seen: "the hour and the season: sun, moon, stars, the colour of the leaves", use: ["og.DayNight", "og.Sky", "og.Season"] },
      clouds: { seen: "clouds of their kind", use: ["og.Clouds"], unasked: "fair-weather clouds in the daytime sky; enabled: false for clear sky outside weather" },
      falls: { seen: "rain, snow, dust or fog, and its lightning", use: ["og.Weather"] },
      lies: { seen: "wet ground, puddles and rings in them, snow lying on ground and roofs", use: ["og.WeatherState"] },
      drops: { seen: "rain on the camera's glass", use: ["og.LensRain"], unasked: "rain on the lens in wet weather; set enabled to false for a dry lens" },
      wind: { seen: "wind in the leaves, the grass, the water and the smoke", use: ["og.Wind"], unasked: "a 3 m/s breeze; speed: 0 for still air outside weather" },
    },
  },
  {
    part: "Light and air",
    show: "where the light comes from and what it leaves dark, what each lamp lights and the beam it throws in the air, what mirrors what, and the smoke, steam, dust or mist between here and there",
    things: {
      lamps: { seen: "lamps, windows and headlights, and the pools they throw", use: ["og.SpotLight", "og.PointLight", "og.RectLight"] },
      beams: { seen: "light shafts inside an og.Volume", use: ["og.FogVolume"], write: "world.insert(mist, og.FogVolume, { density: 0.004 })" },
      haze: { seen: "haze over the whole scene", use: ["og.Fog"] },
      mirrors: { seen: "lights and walls mirrored in wet ground, metal and glass", use: ["og.PostEffects/ssr", "og.ReflectionProbe"], unasked: "a 3D game mirrors what is on screen; `ssr: false` for none" },
      bounce: { seen: "light bounced into the shade by what it falls on", use: ["og.GlobalIllumination"], unasked: "on in a 3D game; `enabled: false` for none" },
      smoke: { seen: "smoke, steam, breath, sparks, spray, dust, insects", use: ["file:vfx/emitter", "file:effect-texture"] },
      lens: { seen: "what the lens does: near and far out of focus, glow, grade", use: ["og.PostEffects", "file:look"] },
    },
  },
] as const satisfies readonly ScenePart[];

/** A stylised 3D scene: what the realistic one leaves to weather, age and optics, a style says in shape, line and colour. */
export const SCENE_STYLISED = [
  {
    part: "Ground",
    show: "its large shapes and how they lead the eye, where one colour meets the next, and the few details that say what it is made of",
    things: {
      land: SCENE_3D[0].things.land,
      surfaces: { seen: "a few surfaces, each its own colour, with a clean or a drawn edge between them", use: ["file:terrain/materials", "file:materials"] },
      marks: { seen: "marks on it: paths, stones, tufts, painted signs", use: ["og.CoverMesh", "og.Decal", "file:scatter"] },
    },
  },
  {
    part: "Water",
    show: "its colour, its edge and the shapes its waves and foam make in this style",
    things: {
      water: { seen: "a sea, a lake or a river", use: ["og.Water", "og.TerrainWater"] },
      own: { seen: "a surface of the game's own: flat, banded, patterned", use: ["file:shader"] },
    },
  },
  {
    part: "Things that stand",
    show: "each thing's silhouette, what is exaggerated in it and what is left out, and how no two of a kind are quite alike",
    things: {
      plants: { seen: "plants in the style's own shapes", use: ["file:model/part", "file:scatter", "og.CoverMesh"] },
      built: { seen: "houses, bridges, machines", use: ["file:model", "og.procgen.building", "file:district"] },
      furnished: { seen: "furniture, household things and street furniture", use: ["file:model/prop", "og.procgen.prop"] },
      hung: SCENE_3D[3].things.hung,
    },
  },
  {
    part: "Who is in it",
    show: "each one's shape, dress and pose, what it is doing with what, and whom it looks at",
    things: {
      acts: SCENE_3D[4].things.acts,
      reach: SCENE_3D[4].things.reach,
      many: SCENE_3D[4].things.many,
      foes: SCENE_3D[4].things.foes,
      animals: SCENE_3D[4].things.animals,
    },
  },
  {
    part: "Light, sky and air",
    show: "the few tones the light makes and the colour of the shade, what the sky is painted as, and what drifts, falls or glows in the air",
    things: {
      style: { seen: "the drawing itself: tones, coloured shade, outlines, a palette", use: ["og.MaterialStyle", "og.Stylise", "file:look"] },
      sky: { seen: "a sky in the style, and the hour", use: ["og.Environment", "og.DayNight", "og.Sky"] },
      lamps: SCENE_3D[6].things.lamps,
      air: { seen: "petals, snow, rain, smoke, sparks, drawn as the style draws them", use: ["file:vfx/flipbook", "file:vfx/emitter", "file:vfx2d"] },
    },
  },
] as const satisfies readonly ScenePart[];

export const SCENE_2D = [
  {
    part: "Place",
    show: "the ground the player stands on, what stands near and far behind it and what passes in front, and what each is made of",
    things: {
      tiles: { seen: "ground and walls whose edges and corners meet", use: ["file:tileset", "file:tilemap"] },
      depth: { seen: "layers near and far that slide past each other", use: ["og.Tilemap", "og.Sprite"] },
      water: { seen: "water with a surface that moves", use: ["og.WaterLine", "og.Water2D"] },
    },
  },
  {
    part: "Who is in it",
    show: "each one's shape, dress and pose, what it is doing and what it holds",
    things: {
      drawn: { seen: "characters drawn frame by frame", use: ["og.Flipbook", "file:flipbook"] },
      jointed: { seen: "characters made of jointed parts", use: ["file:rig2d", "og.Skeleton2D"] },
      foes: SCENE_3D[4].things.foes,
    },
  },
  {
    part: "Light and air",
    show: "where the light comes from, what casts a shadow, and what drifts, falls or glows in the air",
    things: {
      lamps: { seen: "lamps, fires and the shadows walls throw", use: ["og.Lighting2D", "og.Light2D", "og.Occluder2D"] },
      air: { seen: "what drifts, falls or burns in the air", use: ["file:vfx2d", "og.ParticleSystem"] },
      lens: { seen: "glow, grade and grain over the whole", use: ["og.PostEffects", "file:look"] },
    },
  },
] as const satisfies readonly ScenePart[];

/** A realistic 3D scene's things by name, for the genres that show them. */
type Things<P> = P extends { readonly things: infer T } ? keyof T : never;
export type SceneName = Things<(typeof SCENE_3D)[number]>;

/** The looks drawn as a camera sees. */
const REALISTIC = ["realistic-outdoor", "realistic-indoor", "cinematic"];

/** The list for a game's look; a look with no art of its own is the engine's, a realistic one. */
export function sceneParts(look: BriefLook): readonly ScenePart[] {
  if (look.profile === "2d") return SCENE_2D;
  const plain = look.extends === null && Object.keys(look.art).length === 0;
  return plain || REALISTIC.includes(look.extends ?? "") ? SCENE_3D : SCENE_STYLISED;
}

/** The things of a 3D scene named, in the picture's order. */
export function sceneThings(names: readonly SceneName[]): SceneThing[] {
  const selected = new Set<string>(names);
  if (selected.has("acts")) selected.add("reach");
  if (selected.has("beams")) selected.add("haze");
  return SCENE_3D.flatMap((p: ScenePart) => Object.entries(p.things).filter(([name]) => selected.has(name)).map(([, thing]) => thing));
}

/** The parts as lines: each thing seen, then what draws it. */
export function sceneText(parts: readonly ScenePart[]): string {
  return parts.map((p) => `${p.part}\n${Object.values(p.things).map((t) => `  ${t.seen}\n    ${t.use.join(", ")}${t.unasked ? `\n    drawn unasked: ${t.unasked}` : ""}`).join("\n")}`).join("\n");
}

/** Where a project's sources name an entry: `og.X`, a type, `file.terrain`, or a part of a file by its kind. */
function named(entry: string, sources: ReadonlyMap<string, string>): string[] {
  const [file, part] = entry.startsWith("file:") ? entry.slice(5).split("/") : [];
  const word = (w: string) => new RegExp(`(?<![\\w.])${w.replaceAll(".", "\\.")}(?![\\w])`);
  const tests = file === undefined
    ? [word(entry.split("/")[1] ?? entry)]
    : [new RegExp(`\\bfile\\.${file}\\b|\\bfile\\["${file}"\\]`), ...(part === undefined ? [] : [new RegExp(`\\bkind:\\s*["']${part}["']`)])];
  const lookKey = /^og\.([A-Z]\w*)$/.exec(entry)?.[1];
  const look = lookKey && new RegExp(`\\bfile\\.look\\s*\\([\\s\\S]*?\\b${lookKey}\\s*:`);
  return [...sources].filter(([, text]) => tests.every((t) => t.test(text)) || look && look.test(text)).map(([path]) => path);
}

/** Each thing a scene may show, with the project's files that name what draws it. */
export function sceneUse(root: string, parts: readonly ScenePart[]) {
  const sources = new Map<string, string>();
  const read = (dir: string) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) read(path);
      else if (/\.tsx?$/.test(entry.name)) sources.set(relative(root, path), readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\/|(?<!:)\/\/.*$/gm, ""));
    }
  };
  for (const dir of ["src", "content", "lib"]) if (existsSync(join(root, dir))) read(join(root, dir));
  return parts.map((p) => ({
    part: p.part,
    things: Object.values(p.things).map((t) => ({ seen: t.seen, ...(t.write ? { write: t.write } : {}), ...(t.unasked ? { unasked: t.unasked } : {}), use: t.use.map((name) => ({ name, in: named(name, sources) })) })),
  }));
}

if (import.meta.main) {
  // `og inspect scene` runs this: `bun scene.ts <project>`.
  const { readLook } = await import("./brief-look.ts");
  const root = process.argv[2]!;
  console.log(JSON.stringify(sceneUse(root, sceneParts(readLook(root)))));
}
