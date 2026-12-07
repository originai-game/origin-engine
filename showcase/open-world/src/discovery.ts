import { defineSystem, math, og, type Entity, type World } from "@origingame/engine";
import { GROTTO_CHAMBER } from "../lib/grotto.ts";
import { EXPLORER_TUNING, Expedition, Shrine, ShrineDiscovered, WEATHER_CYCLE } from "./state.ts";

export function applyWeather(world: World, index: number): void {
  const expRes = world.resource(Expedition);
  const weatherRes = world.resource(og.Weather);
  const nextIdx = ((index % WEATHER_CYCLE.length) + WEATHER_CYCLE.length) % WEATHER_CYCLE.length;
  const kind = WEATHER_CYCLE[nextIdx]!;
  if (expRes.ok) {
    expRes.value.weatherIndex = nextIdx;
    expRes.value.weatherKind = kind;
  }
  if (weatherRes.ok) {
    weatherRes.value.kind = kind;
    weatherRes.value.intensity = kind === "fog" ? 0.85 : 1.0;
    weatherRes.value.change = 0;
  }
}

export function advanceTimeOfDay(world: World, deltaHours: number): void {
  const dayNight = world.resource(og.DayNight);
  const expRes = world.resource(Expedition);
  const next = (((og.atmosphere.timeOfDay(world) + deltaHours) % 24) + 24) % 24;
  if (dayNight.ok) {
    const timeRes = world.resource(og.Time);
    const elapsed = timeRes.ok ? timeRes.value.elapsed : 0;
    dayNight.value.start = (((next - elapsed * dayNight.value.speed) % 24) + 24) % 24;
  }
  if (expRes.ok) expRes.value.hour = next;
}

export const WorldExploration = defineSystem(
  "WorldExploration",
  {
    queries: {
      shrines: {
        all: [Shrine, og.Transform],
        write: [Shrine],
      },
    },
    writes: [ShrineDiscovered],
    access: {
      read: [og.Transform],
      write: [og.PointLight],
      resources: [og.Time],
      resourcesWrite: [Expedition, og.Weather, og.DayNight],
    },
    state: "session",
    value: "playing",
  },
  (q, _time, world) => {
    const expRes = world.resource(Expedition);
    if (!expRes.ok) return;
    const exp = expRes.value;

    if (og.input.isActionJustPressed(world, "weather")) {
      applyWeather(world, exp.weatherIndex + 1);
    }
    if (og.input.isActionJustPressed(world, "time")) {
      advanceTimeOfDay(world, 3.0);
    } else {
      exp.hour = og.atmosphere.timeOfDay(world);
    }

    const explorer = world.find("explorer");
    if (explorer === null) return;
    const posRes = world.get(explorer, og.Transform);
    if (!posRes.ok) return;
    const p = posRes.value.position;

    // Discover coastal grotto chamber when approaching its interior.
    if (!exp.grottoDiscovered) {
      const gd = math.sqrt((p.x - GROTTO_CHAMBER.x) ** 2 + (p.z - GROTTO_CHAMBER.z) ** 2);
      if (gd <= 9.5) exp.grottoDiscovered = true;
    }

    // Check every shrine entity via decoupled query.
    const shrines: Entity[] = [];
    for (const arch of q.archetypes()) {
      for (let i = 0; i < arch.count; i++) shrines.push(arch.entity(i));
    }
    for (const shrineEnt of shrines) {
      const sRes = world.get(shrineEnt, Shrine);
      const tRes = world.get(shrineEnt, og.Transform);
      if (!sRes.ok || !tRes.ok || sRes.value.discovered) continue;
      const dist = math.sqrt((p.x - tRes.value.position.x) ** 2 + (p.z - tRes.value.position.z) ** 2);
      if (dist <= EXPLORER_TUNING.discoverRadius) {
        world.set(shrineEnt, Shrine, { ...sRes.value, discovered: true });
        if (sRes.value.beaconLight !== 0) {
          world.set(sRes.value.beaconLight, og.PointLight, { color: { r: 1.0, g: 0.82, b: 0.35 }, intensity: 36, distance: 30 });
        }
        exp.discoveredCount += 1;
        world.emit(ShrineDiscovered, { shrine: shrineEnt, index: sRes.value.index });
      }
    }
  },
);
