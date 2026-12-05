// The scene as it starts: the backdrops, the level and what its objects
// name, the hero, the camera and the lights.
import { og } from "@origingame/engine";
import type { Entity, FlipbookInfo, TileObject, World } from "@origingame/engine";
import { Slime } from "./foes.ts";
import { HERO_GRAPH } from "./hero.ts";
import { buildRubble } from "./rubble.ts";
import { Assets, HERO_LAYER, Home, LAYER, Run, TEXELS, TOP, VIEW_HEIGHT, VIEW_WIDTH, must } from "./world.ts";

/** The camera's lowest centre: the view's bottom on the map's bottom row. */
export const CAMERA_LOW = VIEW_HEIGHT / 2;

const clipOf = (info: FlipbookInfo, name: string) => {
  const i = og.anim.clip(info, name);
  if (i < 0) throw new Error(`no flipbook clip ${name}`);
  return i;
};

function loadAssets(world: World): { props: FlipbookInfo } {
  const a = must(world.resource(Assets));
  const hero = must(og.load.flipbook(world, "base/sprites/hero"));
  const slime = must(og.load.flipbook(world, "base/sprites/slime"));
  const wisp = must(og.load.flipbook(world, "base/sprites/wisp"));
  const ember = must(og.load.flipbook(world, "base/sprites/ember"));
  const props = must(og.load.flipbook(world, "base/sprites/props"));
  const golem = must(og.load.rig2d(world, "base/golem/golem"));
  const rigClip = (name: string) => {
    const c = golem.clips.find((c) => c.name === name);
    if (!c) throw new Error(`no rig clip ${name}`);
    return c.clip;
  };
  const fx = (id: string) => must(og.load.vfx(world, `base/fx/${id}`));
  Object.assign(a, {
    hero: hero.sheet, heroW: hero.frameWidth / TEXELS, heroH: hero.frameHeight / TEXELS,
    slime: slime.sheet, slimeW: slime.frameWidth / TEXELS, slimeH: slime.frameHeight / TEXELS,
    wisp: wisp.sheet, wispW: wisp.frameWidth / TEXELS,
    ember: ember.sheet, emberW: ember.frameWidth / TEXELS,
    golem: golem.rig,
    idle: clipOf(hero, "idle"), heroGraph: must(og.anim.graph(world, HERO_GRAPH)),
    hud: must(og.load.font(world, "base/fonts/hud")),
    // The sheet is one frame of 8 x 6 tiles (content/tiles/terrain-set.ts): a tile is an eighth of its width.
    tileTexels: must(og.load.flipbook(world, "base/tiles/terrain")).frameWidth / 8,
    hop: clipOf(slime, "hop"), splat: clipOf(slime, "splat"),
    gIdle: rigClip("idle"), gSlam: rigClip("slam"), gHurt: rigClip("hurt"), gBreak: rigClip("break"),
    slash: fx("slash"), hit: fx("hit"), poof: fx("poof"), pickup: fx("pickup"), slam: fx("slam"),
    shrine: fx("shrine"), shrineGlow: fx("shrine-glow"), victory: fx("victory"), dust: fx("dust"),
  });
  return { props };
}

/**
 * The backdrops: maps repeated along x, each drawn at its parallax. A layer
 * drawn at parallax p sits at its corner plus (1 - p) of the camera's
 * position, so each corner is placed for its band to stand where it should
 * with the camera at its lowest.
 */
function backdrops(world: World): void {
  const bands: Array<[string, number, number, number]> = [
    // id, layer, parallax y, the band's top at the lowest camera
    ["sky", LAYER.sky, 0, CAMERA_LOW + 10.5],
    ["mountains", LAYER.mountains, 0.05, 19],
    ["ruins", LAYER.ruins, 0.12, 17],
    ["forest", LAYER.forest, 0.3, 21],
  ];
  for (const [id, layer, py, top] of bands) {
    const map = must(og.load.tilemap(world, `base/backdrop/${id}`));
    const e = must(world.spawn({ name: `backdrop-${id}`, position: { x: 0, y: top - (1 - py) * CAMERA_LOW, z: 0 } }));
    must(world.insert(e, og.Tilemap, { map: map.map, layer, collision: false }));
  }
}

function light(world: World, e: Entity, color: { r: number; g: number; b: number }, intensity: number, distance: number): void {
  must(world.insert(e, og.Light2D, { color, intensity, distance, falloff: 1.6, castShadows: false }));
}

const WARM = { r: 1, g: 0.62, b: 0.28 };

/**
 * The plants og.Wind moves: a texture each, cooked with wind parts
 * (content/sway/*.ts), at the size the cook conformed it to in texels.
 */
const SWAY: Record<string, { w: number; h: number }> = { ferns: { w: 32, h: 25 }, "flower-bush": { w: 48, h: 35 } };

function props(world: World, info: FlipbookInfo, o: TileObject, x: number, y: number): void {
  const name = o.properties["prop"] ?? "grass";
  const e = must(world.spawn({ name: o.name, position: { x, y, z: 0 } }));
  const sway = SWAY[name];
  if (sway) {
    const texture = must(og.load.texture(world, `base/sway/${name}`));
    must(world.insert(e, og.Sprite, { texture, width: sway.w / TEXELS, height: sway.h / TEXELS, anchor: { x: 0.5, y: 0 }, layer: LAYER.props, sway: 1 }));
    return;
  }
  must(world.insert(e, og.Sprite, { width: info.frameWidth / TEXELS, height: info.frameHeight / TEXELS, layer: LAYER.props }));
  must(world.insert(e, og.Flipbook, { sheet: info.sheet, clip: clipOf(info, name), playing: false }));
}

export function build(world: World): void {
  const { props: propSheet } = loadAssets(world);
  const a = must(world.resource(Assets));
  const run = must(world.resource(Run));

  backdrops(world);
  const level = must(og.load.tilemap(world, "base/tiles/level"));
  const ground = must(world.spawn({ name: "level", position: { x: 0, y: TOP, z: 0 } }));
  must(world.insert(ground, og.Tilemap, { map: level.map, layer: LAYER.level, collision: true }));

  // Dusk: a cool ambient over the lit layers, warm lamps against it.
  const lighting = must(world.resource(og.Lighting2D));
  Object.assign(lighting, { enabled: true, ambient: { r: 0.5, g: 0.48, b: 0.62 }, minLayer: LAYER.lit, maxLayer: 40 });

  for (const o of level.objects) {
    const x = o.position.x;
    const y = TOP + o.position.y;
    switch (o.kind) {
      case "spawn": {
        const hero = must(world.spawn({ name: "hero", position: { x, y, z: 0 } }));
        must(world.insert(hero, og.Sprite, { width: a.heroW, height: a.heroH, layer: LAYER.hero }));
        must(world.insert(hero, og.Flipbook, { sheet: a.hero, clip: a.idle }));
        must(world.insert(hero, og.AnimationGraph, { asset: a.heroGraph }));
        // Its own layer (HERO_LAYER), blocked by the level and the bridge only: the rubble's thrown pieces pass it by.
        must(world.insert(hero, og.Collider, { shape: "box", size: { x: 0.9, y: 2, z: 1 }, offset: { x: 0, y: 1, z: 0 }, layers: HERO_LAYER, mask: 1 | 2 }));
        must(world.insert(hero, og.PlatformerController, {
          maxSpeed: 6.5, jumpHeight: 4.2, timeToApex: 0.42, oneWayMask: 2, wallJumps: false, coyoteTime: 0.12,
        }));
        must(world.insert(hero, og.Follow2D, {
          offset: { x: 0, y: 3 }, deadZone: { x: 0.5, y: 1.5 }, smoothTime: 0.22, smoothTimeY: 0.45, lookAhead: 0.35,
          lookAheadMax: { x: 4, y: 0 }, clamp: true,
          boundsMin: { x: VIEW_WIDTH / 2, y: CAMERA_LOW }, boundsMax: { x: 141 - VIEW_WIDTH / 2 + 2, y: CAMERA_LOW + 1.5 },
        }));
        // The hero's lantern.
        const lantern = must(world.spawn({ name: "hero/lantern", parent: hero, position: { x: 0.6, y: 1.3, z: 0 } }));
        light(world, lantern, WARM, 1.4, 6);
        break;
      }
      case "slime": {
        const e = must(world.spawn({ name: `slime-${run.slimes++}`, position: { x, y, z: 0 } }));
        must(world.insert(e, og.Sprite, { width: a.slimeW, height: a.slimeH, layer: LAYER.creatures }));
        must(world.insert(e, og.Flipbook, { sheet: a.slime, clip: a.hop, time: (x * 0.37) % 0.6 }));
        must(world.insert(e, Slime, { home: x, range: Number(o.properties["range"] ?? 2), dir: run.slimes % 2 === 0 ? 1 : -1 }));
        break;
      }
      case "ember": {
        const e = must(world.spawn({ name: `ember-${run.emberCount++}`, position: { x, y: y + 0.5, z: 0 } }));
        must(world.insert(e, og.Sprite, { width: a.emberW, height: a.emberW, layer: LAYER.creatures, glow: 0.6 }));
        must(world.insert(e, og.Flipbook, { sheet: a.ember, clip: 0, time: (x * 0.13) % 0.6 }));
        must(world.insert(e, Home, { x, y: y + 0.5 }));
        light(world, e, { r: 1, g: 0.55, b: 0.2 }, 0.9, 2.5);
        break;
      }
      case "wisp": {
        const e = must(world.spawn({ name: `wisp-${run.wisps++}`, position: { x, y, z: 0 } }));
        must(world.insert(e, og.Sprite, { width: a.wispW, height: a.wispW, layer: LAYER.creatures, glow: 0.8 }));
        must(world.insert(e, og.Flipbook, { sheet: a.wisp, clip: 0, time: (x * 0.21) % 0.5 }));
        must(world.insert(e, Home, { x, y }));
        light(world, e, { r: 0.45, g: 1, b: 0.75 }, 1.1, 4);
        break;
      }
      case "lamp": {
        const e = must(world.spawn({ name: o.name, position: { x, y, z: 0 } }));
        must(world.insert(e, og.Sprite, { width: propSheet.frameWidth / TEXELS, height: propSheet.frameHeight / TEXELS, layer: LAYER.props }));
        must(world.insert(e, og.Flipbook, { sheet: propSheet.sheet, clip: clipOf(propSheet, "lamp-post"), playing: false }));
        const flame = must(world.spawn({ name: `${o.name}/flame`, parent: e, position: { x: 0.2, y: 2.4, z: 0 } }));
        light(world, flame, WARM, 1.5, 7);
        break;
      }
      case "shrine": {
        const e = must(world.spawn({ name: "shrine", position: { x, y, z: 0 } }));
        must(world.insert(e, og.Sprite, { width: propSheet.frameWidth / TEXELS, height: propSheet.frameHeight / TEXELS, layer: LAYER.props }));
        must(world.insert(e, og.Flipbook, { sheet: propSheet.sheet, clip: clipOf(propSheet, "shrine"), playing: false }));
        break;
      }
      case "guardian": {
        const e = must(world.spawn({ name: "guardian", position: { x, y, z: 0 } }));
        must(world.insert(e, og.Skeleton2D, { rig: a.golem, clip: a.gIdle, flipX: true, layer: LAYER.guardian, speed: 0 }));
        const core = must(world.spawn({ name: "guardian/core", parent: e, position: { x: 0, y: 3, z: 0 } }));
        light(world, core, { r: 1, g: 0.75, b: 0.3 }, 0, 6);
        break;
      }
      case "prop":
        props(world, propSheet, o, x, y);
        break;
    }
  }

  buildRubble(world);

  // A light breeze through the forest: the ferns and bushes lean and sway in it.
  must(world.resource(og.Wind)).speed = 3;

  // Ambient life: fireflies over the meadow and the arena, leaves past the ruins.
  for (const [asset, x, y] of [["fireflies", 15, 7.5], ["leaves", 72, 13], ["fireflies", 122, 7.5]] as const) {
    const e = must(world.spawn({ name: `ambient-${asset}-${x}`, position: { x, y, z: 0 } }));
    must(world.insert(e, og.Vfx, { asset: must(og.load.vfx(world, `base/fx/${asset}`)), startTick: world.tick, layered: true, layer: LAYER.ambient }));
  }

  const cam = must(world.resource(og.Camera));
  cam.orthographic = true;
  cam.height = VIEW_HEIGHT;
  cam.position = { x: VIEW_WIDTH / 2, y: CAMERA_LOW + 1, z: 50 };
  cam.background = { r: 0.12, g: 0.09, b: 0.2 };
}
