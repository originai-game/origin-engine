import { bool, defineComponent, defineEvent, defineResource, Entity, f32, math, str, u32, type Quaternion, type Vector3 } from "@origingame/engine";

/** Collision layers for the courtyard arena. */
export const LAYER_WORLD = 1;
export const LAYER_BODIES = 2;
export const LAYER_RAGDOLLS = 4;

/** Tuned hero combat parameters. */
export const HERO_TUNING = {
  health: 150,
  stamina: 100,
  staminaRegen: 22,
  dodgeCost: 24,
  parryCost: 14,
  runSpeed: 5.2,
  rollSpeed: 7.8,
  rollTicks: 34,
  iframeTicks: 24,
  parryTicks: 18,
  parryCooldownTicks: 28,
  comboWindow: 3.5,
} as const;

/** Frame data for the knight's 3-hit melee combo (60 Hz ticks). */
export const MOVES = {
  slash: { startup: 17, active: 11, recovery: 16, damage: 24, volumes: 1, cancelOpen: 30, cancelClose: 44 },
  backslash: { startup: 21, active: 12, recovery: 18, damage: 30, volumes: 1, cancelOpen: 35, cancelClose: 51 },
  heavy: { startup: 42, active: 11, recovery: 24, damage: 48, volumes: 1, cancelOpen: 58, cancelClose: 77 },
} as const;

/** Revenant AI tuning. */
export const FOE_TUNING = {
  health: 120,
  maxStagger: 100,
  walkSpeed: 2.6,
  attackRange: 2.35,
  telegraphTicks: 34,
  attackTicks: 24,
  recoverTicks: 32,
  staggerTicks: 75,
  damage: 18,
} as const;

/** Hero simulation state (read directly by HUD via useRecord). */
export const Hero = defineComponent("Hero", {
  stamina: f32(HERO_TUNING.stamina),
  maxStamina: f32(HERO_TUNING.stamina),
  combo: u32(0),
  comboTimer: f32(0),
  rollTicks: u32(0),
  rollX: f32(0),
  rollZ: f32(-1),
  parryTicks: u32(0),
  parryCooldown: u32(0),
  flinchTicks: u32(0),
  facing: f32(Math.PI),
  lastSwing: u32(0),
  hurtFlash: f32(0),
});

/** Opponent combat AI state (read directly by BossBar via useRecord). */
export const Opponent = defineComponent("Opponent", {
  aiState: str(16, "engage"),
  stateTicks: u32(0),
  cooldownTicks: u32(36),
  stagger: f32(0),
  maxStagger: f32(FOE_TUNING.maxStagger),
  facing: f32(0),
  dead: bool(false),
  telegraphLight: Entity(),
});

/** Arena match state (read directly by HUD via useResource). */
export const Arena = defineResource("Arena", {
  foesAlive: u32(1),
  foesTotal: u32(1),
  victory: bool(false),
  defeat: bool(false),
  lastDamage: f32(0),
  parries: u32(0),
});

/** Emitted whenever a melee strike or parry resolves. */
export const DamageDealt = defineEvent("DamageDealt", {
  target: Entity(),
  amount: f32(),
  heavy: bool(),
  parried: bool(),
});

export function flatDistance(a: Vector3, b: Vector3): number {
  return math.sqrt((a.x - b.x) ** 2 + (a.z - b.z) ** 2);
}

export function headingOf(dx: number, dz: number): number {
  return math.atan2(dx, dz);
}

export function shortestTurn(from: number, to: number): number {
  let d = (to - from) % (Math.PI * 2);
  if (d > Math.PI) d -= Math.PI * 2;
  if (d < -Math.PI) d += Math.PI * 2;
  return d;
}

export function yawQuaternion(angle: number): Quaternion {
  return { x: 0, y: math.sin(angle * 0.5), z: 0, w: math.cos(angle * 0.5) };
}
