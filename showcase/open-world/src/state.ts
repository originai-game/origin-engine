import { bool, defineComponent, defineEvent, defineResource, Entity, f32, str, u32, type WeatherKind } from "@origingame/engine";

export const WEATHER_CYCLE: readonly WeatherKind[] = ["fair", "cloudy", "rain", "fog", "storm"];

export const EXPLORER_TUNING = {
  walkSpeed: 5.5,
  sprintSpeed: 9.2,
  glideSpeed: 10.5,
  jumpSpeed: 8.6,
  maxStamina: 100,
  sprintDrain: 18,
  glideDrain: 10,
  staminaRegen: 26,
  discoverRadius: 6.5,
} as const;

/** Explorer simulation state (read by HUD via useRecord). */
export const Explorer = defineComponent("Explorer", {
  stamina: f32(EXPLORER_TUNING.maxStamina),
  maxStamina: f32(EXPLORER_TUNING.maxStamina),
  sprinting: bool(false),
  gliding: bool(false),
  heading: f32(0),
  airTicks: u32(0),
  wingEntity: Entity(),
});

/** Shrine beacon entity state (read by Compass / Minimap / discovery system). */
export const Shrine = defineComponent("Shrine", {
  index: u32(0),
  title: str(32, ""),
  discovered: bool(false),
  beaconLight: Entity(),
});

/** World exploration state (read by HUD via useResource). */
export const Expedition = defineResource("Expedition", {
  discoveredCount: u32(0),
  totalShrines: u32(3),
  grottoDiscovered: bool(false),
  weatherIndex: u32(0),
  weatherKind: str(16, "fair"),
  hour: f32(10.5),
  semanticSites: u32(0),
  semanticRoads: u32(0),
  semanticsQueried: bool(false),
  nearestSiteName: str(32, ""),
});

/** Emitted when the explorer discovers and kindles a shrine beacon. */
export const ShrineDiscovered = defineEvent("ShrineDiscovered", {
  shrine: Entity(),
  index: u32(),
});
