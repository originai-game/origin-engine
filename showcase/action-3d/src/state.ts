// The fight's record and each revenant's state: what the systems share, what
// the playtests read as facts, and what the revenants' behaviour checks
// (`Revenant.ready`, `Revenant.striking`).
import { Entity, bool, defineComponent, defineResource, f32, u32 } from "@origingame/engine";

/** The knight's moment-to-moment state and the fight's tallies. */
export const Fight = defineResource("Fight", {
  /** The `duel` command: the knight fights on his own (screens, the attract demo). */
  autopilot: bool(false),
  /** Ticks the autopilot waits before its next combo. */
  autoWait: u32(),
  // The knight.
  rollTicks: u32(),
  rollX: f32(),
  rollZ: f32(),
  flinchTicks: u32(),
  facing: f32(Math.PI),
  lastSwing: u32(),
  lastPhase: u32(),
  /** Seconds of red on the screen after the knight is hit. */
  hurtFlash: f32(),
  // Tallies.
  swings: u32(),
  hits: u32(),
  heavyHits: u32(),
  kills: u32(),
  propHits: u32(),
  playerHits: u32(),
  dodges: u32(),
  roars: u32(),
  strikes: u32(),
  /** Revenants that walked the navmesh to within striking reach of the knight. */
  reached: u32(),
  /** Bodies whose ragdoll came to rest. */
  settled: u32(),
  /** The highest a settled body's hips lie, cm: a body at rest lies on the cobbles. */
  restHeight: u32(),
  steps: u32(),
  hitStops: u32(),
  /** The ticks of the fight's first moments (0: not yet): what the screens' capture times are read from. */
  firstHit: u32(),
  firstHeavy: u32(),
  firstKill: u32(),
  firstStruck: u32(),
  firstDodge: u32(),
  // The combo: the moves started, two bits each from the low end (1 slash, 2 backslash, 3 charged).
  seq: u32(),
  starts: u32(),
  /** Roll presses while the swing could not be cut. */
  refused: u32(),
  /** Rolls og.abilities.use refused: no charge, locked, or too little stamina. */
  spent: u32(),
  /** Blows that met the knight's body and dealt nothing (his i-frames). */
  shrugged: u32(),
  /** The knight's og.Hurt.invulnerableUntil as the last tick left it. */
  guardUntil: u32(),
  /** A target struck twice by one swing of one blade: og.play reports each once, so 0. */
  dups: u32(),
  /** The knight's footfall markers, and those of the clip that weighed most. */
  markers: u32(),
  dominantSteps: u32(),
  /** The chunks broken crates fell into. */
  chunks: u32(),
  /** What the knight used (og.Interacted). */
  used: u32(),
  /** The scene the `drill` command set (0 the full yard). */
  drill: u32(),
  /** The bleed's og.Status on the knight once og.abilities has merged it (0: none), and whether a new stack waits to be found. */
  bleedStatus: Entity(),
  bleedScan: bool(),
});

/** The last swing that struck it, by blade: a target struck twice in one swing is a duplicate. */
export const Struck = defineComponent("Struck", {
  volume: Entity(),
  /** The swing plus one (0: never struck). */
  swing: u32(),
});

/** The last swing that met a breakable prop (or any of its chunks): a blow splits it once a swing. */
export const Splint = defineComponent("Splint", {
  volume: Entity(),
  swing: u32(),
});

/** A revenant's state beside its og.AiAgent, og.NavAgent and og.Attack. */
export const Revenant = defineComponent("Revenant", {
  /** Off cooldown: the behaviour may strike. */
  ready: bool(true),
  /** A strike is playing: the behaviour waits for it to end. */
  striking: bool(false),
  cooldown: u32(),
  /** The graph's action and the ticks it holds. */
  action: u32(),
  actionTicks: u32(),
  /** A blow's push, m/s, and the ticks it lasts. */
  knockX: f32(),
  knockZ: f32(),
  knockTicks: u32(),
  /** Which of its two moves it plays next. */
  strikes: u32(),
  reached: bool(false),
  dead: bool(false),
  /** Ticks its hips have lain still, once dead. */
  still: u32(),
  settled: bool(false),
  hipsX: f32(),
  hipsY: f32(),
  hipsZ: f32(),
});
