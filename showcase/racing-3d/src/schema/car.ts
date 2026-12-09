import { Color, bool, defineComponent, f32, list, str } from "@origingame/engine/schema";

/**
 * A car's tuning (base/tables/cars): its chassis' mass and colour and the
 * og.Vehicle fields it sets, each defaulting to og.Vehicle's own default.
 */
export const CarTuning = defineComponent("CarTuning", {
  /** Its name's i18n key. */
  name: str(32),
  paint: Color(),
  mass: f32(1000),
  wheelBase: f32(2.6),
  track: f32(1.6),
  wheelRadius: f32(0.4),
  mountHeight: f32(0.2),
  suspensionRest: f32(0.35),
  suspensionTravel: f32(0.25),
  suspensionStiffness: f32(30),
  compressionDamping: f32(0),
  reboundDamping: f32(0),
  maxSteer: f32(0.55),
  rollInfluence: f32(0),
  engineForce: f32(2500),
  maxSpeed: f32(40),
  grip: f32(1),
  drive: str(8, "rear"),
  model: str(12, "arcade"),
  automatic: bool(true),
  gears: list(f32(), 8),
  finalDrive: f32(3.6),
  maxRpm: f32(6800),
  engineInertia: f32(0),
  clutchStrength: f32(0),
  engineBraking: f32(0),
});
