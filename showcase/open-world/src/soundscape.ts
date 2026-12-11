import { defineSystem, og, type World } from "@origingame/engine";

/** The gale's wind, m/s: what the wind's sound is loudest and highest at. */
const GALE = 22;

/** The air the island is heard through: the wind and the rain, each a live synth whose knobs follow the weather. */
export function startSoundscape(world: World): void {
  // Wind: noise through a band the gusts move, wandering as og.Wind's gusts do.
  const wind = og.audio.createLiveSynth(world, { wave: "noise", filter: "bandpass", lfo: "random", cutoff: 400, resonance: 1.4, lfoRate: 0.25, lfoCutoff: 0.6, lfoGain: 0.4, glide: 0.4 });
  // Rain: a broad hiss, its level what falls.
  const rain = og.audio.createLiveSynth(world, { wave: "noise", filter: "bandpass", lfo: "random", cutoff: 2400, resonance: 0.8, lfoRate: 3, lfoCutoff: 0.15, lfoGain: 0.15, glide: 0.5 });
  if (!wind.ok) throw new Error(wind.reason);
  if (!rain.ok) throw new Error(rain.reason);
  for (const [name, sound] of [["air/wind", wind.value], ["air/rain", rain.value]] as const) {
    const source = world.spawn({ name });
    if (!source.ok) throw new Error(source.reason);
    world.insert(source.value, og.AudioSource, { sound, playing: true, volume: 0, fade: 1 });
  }
}

/** The wind's speed now (og.Wind's and what the weather adds), how gusty it is, and what falls, mm an hour. */
function air(world: World): { speed: number; gust: number; rain: number } {
  const wind = world.resource(og.Wind);
  const weather = world.resource(og.Weather);
  const brought = weather.ok ? weather.value.drawnWind : 0;
  return {
    speed: (wind.ok ? wind.value.speed : 0) + brought,
    gust: Math.max(wind.ok ? wind.value.gust : 0, weather.ok ? weather.value.drawnGust : 0),
    rain: weather.ok ? weather.value.drawnPrecipitation : 0,
  };
}

/** The wind's band and level at a speed: a breeze is a low murmur, a gale a loud howl an octave and a half higher.
 * A narrow band of noise carries little energy, so its source plays it above 1. */
const windCutoff = (speed: number) => 260 + 52 * Math.min(speed, GALE * 1.5);
const windVolume = (speed: number) => 1.6 * Math.min(1, 0.3 + (0.7 * speed) / GALE);
/** The rain's level: drizzle a hush, a downpour (8 mm an hour and over) full. */
const rainVolume = (rain: number) => 0.5 * Math.min(1, rain / 8);

export const Soundscape = defineSystem(
  "Soundscape",
  { access: { resources: [og.Wind, og.Weather], write: [og.AudioSource] }, state: "session", value: "playing" },
  (_q, _time, world) => {
    const { speed, gust, rain } = air(world);
    const wind = world.find("air/wind");
    const windSource = wind === null ? null : world.get(wind, og.AudioSource);
    if (wind !== null && windSource?.ok) {
      // Its knobs glide (0.4 s), so a turn a tick is one sweep; its level is its source's.
      og.audio.setLiveSynth(world, windSource.value.sound, { cutoff: windCutoff(speed), resonance: 1.2 + 0.05 * speed, lfoRate: 0.2 + 0.03 * speed, lfoCutoff: 0.3 + 0.7 * gust, lfoGain: 0.6 * gust });
      world.set(wind, og.AudioSource, { volume: windVolume(speed) });
    }
    const fall = world.find("air/rain");
    if (fall !== null) world.set(fall, og.AudioSource, { volume: rainVolume(rain) });
  },
);

export function soundscapeFacts(world: World) {
  const { speed, rain } = air(world);
  const volume = (name: string) => {
    const e = world.find(name);
    const s = e === null ? null : world.get(e, og.AudioSource);
    return s?.ok ? Math.round(s.value.volume * 100) / 100 : -1;
  };
  return { windSpeed: Math.round(speed * 10) / 10, windBand: Math.round(windCutoff(speed)), windVolume: volume("air/wind"), rainFall: Math.round(rain * 10) / 10, rainVolume: volume("air/rain") };
}
