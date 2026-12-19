// The cavern as a tilemap (content/tiles/level.ts): its backdrops, its
// solid ground and one-way bridge, its lamps, wisps and plants in og.Wind,
// and the tiles the runners read and change as they play: the bridge's
// planks crumble under them and come back, the brambles hurt.
import { og, defineComponent, defineResource, defineSystem, bool, i32, u32, type Entity, type TileObject, type World } from "@origingame/engine";
import { texels, viewHeight } from "./art.ts";
import { ambient, burst, FxCue } from "./fx.ts";
import { hurtRunner, runnerOf } from "./runner.ts";
import { LAYER, LEVEL_TOP, must } from "./state.ts";

/** What the level's tiles did: planks that fell and came back, bramble stings. */
export const LevelLog = defineResource("CavernLevel", { planksFallen: u32(), planksBack: u32(), stings: u32() });

/** A plank of the bridge: its cell, its tile, and the ticks until it falls (counting) or comes back (fallen). */
export const Plank = defineComponent("CavernPlank", { x: i32(), y: i32(), tile: i32(), ticks: u32(), fallen: bool(false) });

/** A lamp's flame: its light pulses on the music's beat (src/audio.ts). */
export const Torch = defineComponent("CavernTorch", {});

/** Ticks a plank holds a runner before it falls, ticks before a fallen one's neighbours follow, ticks until it is back. */
const PLANK = { hold: 30, chain: 10, back: 300 };
const WARM = { r: 1, g: 0.64, b: 0.28 };

/** The level's objects of one kind (content/tiles/level.ts), with their world position. */
export function levelObjects(world: World, kind: string): Array<TileObject & { x: number; y: number }> {
  const map = must(og.load.tilemap(world, "base/tiles/level"));
  return map.objects.filter((o) => o.kind === kind).map((o) => ({ ...o, x: o.position.x, y: LEVEL_TOP + o.position.y }));
}

/** The level's entity (its og.Tilemap). */
export function levelEntity(world: World): Entity {
  const e = world.find("level");
  if (e === null) throw new Error("the level is not built");
  return e;
}

/**
 * The backdrops: maps repeated along x, each drawn at its own parallax
 * (content/backdrop). A layer drawn at parallax p sits at its corner plus
 * (1 - p) of the camera's position, so each corner is placed for its band's
 * top to stand where it should with the camera at its lowest.
 */
function backdrops(world: World): void {
  const low = viewHeight(world) / 2;
  const bands: ReadonlyArray<[string, number, number]> = [
    ["sky", LAYER.sky, low + 10.5],
    ["mountains", LAYER.mountains, 19],
    ["ruins", LAYER.ruins, 17],
    ["forest", LAYER.forest, 21],
  ];
  for (const [id, layer, top] of bands) {
    const map = must(og.load.tilemap(world, `base/backdrop/${id}`));
    const py = map.layers[0]?.parallax.y ?? 1;
    // Keep every painted band behind the shrine's solid carving.
    const e = must(world.spawn({ name: `backdrop-${id}`, position: { x: 0, y: top - (1 - py) * low, z: -10 } }));
    must(world.insert(e, og.Tilemap, { map: map.map, layer, collision: false }));
  }
}

/**
 * The plants og.Wind moves: textures cooked with sway parts
 * (content/sway), at their size in texels; the rest of the scenery are
 * stills of the props sheet.
 */
const SWAY: Record<string, { w: number; h: number }> = { ferns: { w: 32, h: 25 }, "flower-bush": { w: 48, h: 35 } };

function scenery(world: World): void {
  const px = texels(world);
  const props = must(og.load.flipbook(world, "base/sprites/props"));
  const still = (name: string, x: number, y: number, clip: string) => {
    const e = must(world.spawn({ name, position: { x, y, z: 0 } }));
    must(world.insert(e, og.Sprite, { width: props.frameWidth / px, height: props.frameHeight / px, layer: LAYER.props }));
    must(world.insert(e, og.Flipbook, { sheet: props.sheet, clip: og.anim.clip(props, clip), playing: false }));
    return e;
  };
  for (const o of levelObjects(world, "prop")) {
    const name = o.properties["prop"] ?? "grass";
    const sway = SWAY[name];
    if (sway) {
      const e = must(world.spawn({ name: o.name, position: { x: o.x, y: o.y, z: 0 } }));
      const texture = must(og.load.texture(world, `base/sway/${name}`));
      must(world.insert(e, og.Sprite, { texture, width: sway.w / px, height: sway.h / px, anchor: { x: 0.5, y: 0 }, layer: LAYER.props, sway: 1 }));
    } else still(o.name, o.x, o.y, name);
  }
  for (const o of levelObjects(world, "lamp")) {
    const lamp = still(o.name, o.x, o.y, "lamp-post");
    const torch = must(world.spawn({ name: `${o.name}/torch`, parent: lamp, position: { x: 0.2, y: 2.35, z: 0 } }));
    must(world.insert(torch, og.Light2D, { color: WARM, intensity: 1.85, distance: 8.5, falloff: 1.5, castShadows: true }));
    must(world.insert(torch, Torch, {}));
  }
  // Wisps: glowing moths drifting about their points on two out-of-step yoyo tweens.
  const wisp = must(og.load.flipbook(world, "base/sprites/wisp"));
  for (const o of levelObjects(world, "wisp")) {
    const e = must(world.spawn({ name: o.name, position: { x: o.x, y: o.y, z: 0 } }));
    must(world.insert(e, og.Sprite, { width: wisp.frameWidth / px, height: wisp.frameHeight / px, layer: LAYER.creatures, glow: 0.8 }));
    must(world.insert(e, og.Flipbook, { sheet: wisp.sheet, clip: 0, time: (o.x * 0.21) % 0.5 }));
    must(world.insert(e, og.Light2D, { color: { r: 0.45, g: 1, b: 0.75 }, intensity: 1.1, distance: 4, falloff: 1.6, castShadows: false }));
    must(og.tween.to(world, { entity: e, field: "position.x", to: 1.6, relative: true, duration: 2.3 + (o.x % 3) * 0.2, ease: "power1.inOut", yoyo: true, repeat: -1 }));
    must(og.tween.to(world, { entity: e, field: "position.y", to: 0.7, relative: true, duration: 1.1 + (o.x % 2) * 0.3, ease: "power1.inOut", yoyo: true, repeat: -1 }));
  }
}

export function startLevel(world: World): void {
  backdrops(world);
  const cliff = must(og.load.tilemap(world, "base/tiles/cliff"));
  const edge = must(world.spawn({ name: "cliff", position: { x: -16, y: LEVEL_TOP - 6, z: 0 } }));
  must(world.insert(edge, og.Tilemap, { map: cliff.map, layer: LAYER.level, collision: false }));
  const map = must(og.load.tilemap(world, "base/tiles/level"));
  const level = must(world.spawn({ name: "level", position: { x: 0, y: LEVEL_TOP, z: 0 } }));
  must(world.insert(level, og.Tilemap, { map: map.map, layer: LAYER.level, collision: true }));
  // The bridge's planks, one a cell of its layer (the level's `plank` objects).
  for (const o of levelObjects(world, "plank")) {
    const e = must(world.spawn({ name: o.name }));
    must(world.insert(e, Plank, { x: Number(o.properties["x"]), y: Number(o.properties["y"]), tile: Number(o.properties["tile"]) }));
  }

  // Dusk: a cool ambient over the lit layers, warm lamps against it.
  Object.assign(must(world.resource(og.Lighting2D)), { enabled: true, ambient: { r: 0.34, g: 0.33, b: 0.46 }, minLayer: LAYER.lit, maxLayer: 40 });
  // A light breeze through the forest: the ferns, the bushes, the vines and the banner lean and sway in it.
  Object.assign(must(world.resource(og.Wind)), { speed: 3, direction: { x: 1, y: 0, z: 0 }, gust: 0.6 });
  scenery(world);
  for (const [name, x, y] of [["fireflies", 16, 7.5], ["leaves", 72, 13], ["fireflies", 122, 7.5]] as const) ambient(world, name, x, y);
}

/** The runners on the level's tiles: a plank under one starts to give; a bramble under one stings. */
export const LevelTiles = defineSystem(
  "LevelTiles",
  {
    writes: [Plank, LevelLog, FxCue, og.Damaged, og.Parried, og.PoiseBroken, og.Died],
    access: { read: [og.Tilemap, og.Transform], write: [og.PlatformerController, og.Health, og.Hurt, og.Guard] },
    state: "session",
    value: "playing",
  },
  (q, _t, world) => {
    const level = levelEntity(world);
    const log = must(world.resource(LevelLog));
    const planks = new Map<string, Entity>();
    for (const a of q.archetypes()) for (let i = 0; i < a.count; i++) {
      const e = a.entity(i);
      const p = must(world.get(e, Plank));
      planks.set(`${p.x},${p.y}`, e);
    }
    const runners = [runnerOf(world, 0), runnerOf(world, 1)].filter((e): e is Entity => e !== null);
    for (const runner of runners) {
      const pc = must(world.get(runner, og.PlatformerController));
      const feet = must(world.get(runner, og.Transform)).position;
      const under = og.tilemap.cellAt(world, level, { x: feet.x, y: feet.y - 0.2, z: 0 });
      if (pc.grounded && under.inside && og.tilemap.getTile(world, level, "bridge", under.x, under.y) >= 0) {
        const plank = planks.get(`${under.x},${under.y}`);
        const p = plank === undefined ? null : must(world.get(plank, Plank));
        if (plank !== undefined && p && !p.fallen && p.ticks === 0) must(world.set(plank, Plank, { ticks: PLANK.hold }));
      }
      const at = og.tilemap.cellAt(world, level, { x: feet.x, y: feet.y + 0.3, z: 0 });
      if (at.inside && og.tilemap.getTile(world, level, "brambles", at.x, at.y) >= 0 && hurtRunner(world, runner, 1, { x: feet.x - 0.5, y: feet.y - 1 })) {
        log.stings += 1;
        og.assert.reachable("the brambles sting");
      }
    }
    for (const plank of planks.values()) {
      const p = must(world.get(plank, Plank));
      if (p.ticks === 0) continue;
      const ticks = p.ticks - 1;
      if (ticks > 0) {
        must(world.set(plank, Plank, { ticks }));
        continue;
      }
      const centre = og.tilemap.cellCenter(world, level, p.x, p.y);
      if (!p.fallen) {
        must(og.tilemap.setTile(world, { entity: level, layer: "bridge", x: p.x, y: p.y, tile: -1 }));
        must(world.set(plank, Plank, { fallen: true, ticks: PLANK.back }));
        burst(world, "dust", centre.x, centre.y - 0.3);
        log.planksFallen += 1;
        og.assert.reachable("a plank falls");
        // The planks beside it give way in turn.
        for (const n of og.tilemap.neighbours(world, must(world.get(level, og.Tilemap)).map, p.x, p.y)) {
          const next = planks.get(`${n.x},${n.y}`);
          if (next === undefined) continue;
          const np = must(world.get(next, Plank));
          if (!np.fallen && np.ticks === 0) must(world.set(next, Plank, { ticks: PLANK.chain }));
        }
      } else {
        must(og.tilemap.setTile(world, { entity: level, layer: "bridge", x: p.x, y: p.y, tile: p.tile }));
        must(world.set(plank, Plank, { fallen: false, ticks: 0 }));
        log.planksBack += 1;
        og.assert.reachable("a plank comes back");
      }
    }
  },
);

export function levelFacts(world: World) {
  const log = must(world.resource(LevelLog));
  return { planksFallen: log.planksFallen, planksBack: log.planksBack, stings: log.stings };
}
