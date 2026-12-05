// What the scene's modules share: its numbers, its components and
// resources, and small helpers over the world.
import { og, bool, defineComponent, defineResource, f32, u32, Font, GraphAsset, FlipbookSheet, Rig2D, VfxAsset } from "@origingame/engine";
import type { Entity, World } from "@origingame/engine";

export function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** The level map's top-left corner is at (0, TOP): row r's top edge is at y TOP - r (content/tiles/level.ts). */
export const TOP = 22;
/** The look's 16 texels a metre (ArtPixels.unit). */
export const TEXELS = 16;
/** The view's height: the look's 240 lines at 16 texels a metre, one texel a pixel. */
export const VIEW_HEIGHT = 240 / TEXELS;
/** The view's width at 16:9. */
export const VIEW_WIDTH = (VIEW_HEIGHT * 16) / 9;

/** Sprite layers, back to front. Backdrops sit below Lighting2D's minLayer and stay as painted. */
export const LAYER = {
  sky: -100,
  mountains: -98,
  ruins: -96,
  forest: -94,
  lit: -40,
  ambient: -6,
  props: -4,
  level: 0, // the level map's five layers draw at 0 to 4
  guardian: 6,
  creatures: 8,
  hero: 10,
  fx: 12,
};

/** The hero's collision layer: the level (1) and the bridge (2) block it, nothing else. */
export const HERO_LAYER = 8;

/** The x of the places the level and the game agree on (content/tiles/level.ts). */
export const PLACE = { pitStart: 34, pitEnd: 46, shrine: 100, rubble: 106, arena: 112, wall: 141 };
/** The arena wall's doorway that opens once the guardian breaks: its columns and rows (content/tiles/level.ts). */
export const DOOR = { x0: 141, x1: 149, row0: 14, row1: 16 };

/** One run: what happened, for the facts, the assertions and the route. */
export const Run = defineResource("Pixel2dRun", {
  embers: u32(),
  kills: u32(),
  attacks: u32(),
  hits: u32(),
  jumps: u32(),
  landings: u32(),
  hurt: u32(),
  respawns: u32(),
  shrine: u32(),
  awake: u32(),
  slams: u32(),
  won: u32(),
  checkpointX: f32(6),
  /** True while the attract route drives the hero (src/route.ts); the player's first input ends it. */
  demo: bool(true),
  slimes: u32(),
  /** The hero's run steps and blade hits (its flipbook's step and hit events). */
  steps: u32(),
  strikes: u32(),
  /** The rockfall: pieces it broke into, blows it took, whether the way is clear. */
  rubble: u32(),
  rubbleHits: u32(),
  rubbleCleared: u32(),
  /** The arena wall's doorway cells opened once the guardian breaks. */
  door: u32(),
  emberCount: u32(),
  wisps: u32(),
});

/** The hero: what its og.PlatformerController does not keep. */
export const HeroState = defineResource("Pixel2dHero", {
  hp: u32(5),
  /** Seconds into the attack; below 0 when not attacking. */
  attack: f32(-1),
  /** Seconds of invulnerability left after a hit. */
  guard: f32(),
  /** Seconds the landing pose still shows. */
  land: f32(),
  facing: f32(1),
  /** The input this tick (the player's or the route's). */
  run: f32(),
  jump: bool(false),
  down: bool(false),
  attackPressed: bool(false),
});

/** Where an ember or a wisp started: it bobs and drifts about it. */
export const Home = defineComponent("Pixel2dHome", { x: f32(), y: f32() });

/** The guardian: dormant until the hero enters the arena, then idle and slamming, hurt, broken. */
export const GUARD = { dormant: 0, idle: 1, slam: 2, hurt: 3, broken: 4 } as const;
export const GuardianState = defineResource("Pixel2dGuardian", {
  hp: u32(12),
  state: u32(GUARD.dormant),
  /** Seconds until the next slam. */
  wait: f32(),
  /** Seconds since the state began. */
  t: f32(),
});

/** The loaded handles (og.load's answers), kept in the world so a system never loads. */
export const Assets = defineResource("Pixel2dAssets", {
  hero: FlipbookSheet(),
  /** The hero's sprite animation graph (src/hero.ts HERO_GRAPH). */
  heroGraph: GraphAsset(),
  heroW: f32(),
  heroH: f32(),
  slime: FlipbookSheet(),
  slimeW: f32(),
  slimeH: f32(),
  wisp: FlipbookSheet(),
  wispW: f32(),
  ember: FlipbookSheet(),
  emberW: f32(),
  golem: Rig2D(),
  idle: u32(),
  hop: u32(),
  splat: u32(),
  gIdle: u32(),
  gSlam: u32(),
  gHurt: u32(),
  gBreak: u32(),
  slash: VfxAsset(),
  hit: VfxAsset(),
  poof: VfxAsset(),
  pickup: VfxAsset(),
  slam: VfxAsset(),
  shrine: VfxAsset(),
  shrineGlow: VfxAsset(),
  victory: VfxAsset(),
  dust: VfxAsset(),
  hud: Font(),
  /** A tile of the terrain flipbook's conformed #sheet, in texels: what the tile set reads. */
  tileTexels: u32(),
});

/** The last ray the `ray` command cast (og.physics.castRay): hit 1 or 0 and where. */
export const Ray = defineResource("Pixel2dRay", { casts: u32(), hit: u32(), x: f32(), y: f32() });

/** A layered effect at a point, in the sprite order at `layer`; `mirror` turns it to face left. */
export function burst(world: World, asset: VfxAsset, x: number, y: number, mirror = false, layer = LAYER.fx): Entity {
  return must(og.vfx.spawn(world, {
    asset,
    position: { x, y, z: 0 },
    quaternion: mirror ? { x: 0, y: 1, z: 0, w: 0 } : { x: 0, y: 0, z: 0, w: 1 },
    layered: true,
    layer,
  }));
}

export function position(world: World, e: Entity): { x: number; y: number } {
  const p = must(world.get(e, og.Transform)).position;
  return { x: p.x, y: p.y };
}

export function place(world: World, e: Entity, x: number, y: number): void {
  must(world.set(e, og.Transform, { position: { x, y, z: 0 } }));
}

export const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
