import { bool, defineComponent, defineEvent, defineResource, Entity, f32, i32, u32 } from "@origingame/engine";

/** Pixel-art coordinate constants (16 texels per metre on 240 logical lines). */
export const TEXELS = 16;
export const VIEW_HEIGHT = 15;
export const VIEW_WIDTH = (VIEW_HEIGHT * 16) / 9;
export const LEVEL_TOP = 22;

/** Draw layers (back to front). */
export const LAYER = {
  sky: 0,
  mountains: 2,
  ruins: 4,
  forest: 6,
  lit: 10,
  level: 12,
  props: 14,
  creatures: 16,
  hero: 18,
  vfx: 22,
} as const;

export const HERO_TUNING = {
  maxHp: 5,
  maxSpeed: 6.8,
  jumpHeight: 4.3,
  timeToApex: 0.4,
  dashSpeed: 15.0,
  dashTicks: 10,
  dashCooldownTicks: 34,
  attackTicks: 16,
  attackReach: 2.3,
  invulnTicks: 54,
} as const;

/** Hero platformer state (read by HUD via useRecord). */
export const Runner = defineComponent("Runner", {
  hp: u32(HERO_TUNING.maxHp),
  maxHp: u32(HERO_TUNING.maxHp),
  facing: i32(1),
  dashTicks: u32(0),
  dashCooldown: u32(0),
  attackTicks: u32(0),
  invulnTicks: u32(0),
  landTimer: f32(0),
  slashActive: bool(false),
});

/** Collectible glowing shard. */
export const Shard = defineComponent("Shard", {
  collected: bool(false),
  homeY: f32(0),
  phase: f32(0),
});

/** Patrolling cavern slime hazard. */
export const PatrolSlime = defineComponent("PatrolSlime", {
  homeX: f32(0),
  range: f32(3),
  dir: i32(1),
  hp: u32(2),
  hurtTicks: u32(0),
  dead: bool(false),
});

/** Destructible cavern crate block. */
export const BreakCrate = defineComponent("BreakCrate", {
  hp: u32(1),
  broken: bool(false),
});

/** Cavern run resource (read by HUD via useResource). */
export const CavernRun = defineResource("CavernRun", {
  shards: u32(0),
  totalShards: u32(0),
  foesDefeated: u32(0),
  cratesBroken: u32(0),
  checkpointX: f32(6),
});

export const ShardCollected = defineEvent("ShardCollected", {
  shard: Entity(),
  total: u32(),
});

export const RunnerHit = defineEvent("RunnerHit", {
  damage: u32(),
  remainingHp: u32(),
});
