import { defineSystem, og, type World, vec3 } from "@origingame/engine";

/** The wind at the height of the gale's gusts, m/s: what its sound is loudest and highest at. */
const HOWL = 43;

/** The air the island is heard through: the wind and the rain, each a live synth whose knobs follow the weather. */
export function startSoundscape(world: World): void {
  // Wind: noise through a band the passing gusts move (Soundscape), with a slight flutter of its own.
  const wind = og.audio.createLiveSynth(world, {
    layers: [{ source: "noise", filter: "bandpass", lfo: "random", cutoff: 400, resonance: 1.4, lfoRate: 2, lfoCutoff: 0.12, lfoGain: 0.1 }],
    glide: 0.1,
  });
  // Rain: a broad hiss, its level what falls.
  const rain = og.audio.createLiveSynth(world, {
    layers: [{ source: "noise", filter: "bandpass", lfo: "random", cutoff: 2400, resonance: 0.8, lfoRate: 3, lfoCutoff: 0.15, lfoGain: 0.15 }],
    glide: 0.5,
  });
  if (!wind.ok) throw new Error(wind.reason);
  if (!rain.ok) throw new Error(rain.reason);
  for (const [name, sound] of [["air/wind", wind.value], ["air/rain", rain.value]] as const) {
    const source = world.spawn({ name });
    if (!source.ok) throw new Error(source.reason);
    world.insert(source.value, og.AudioSource, { sound, playing: true, volume: 0, fade: 1 });
  }
}

/** How fast the air moves past the camera, which hears it (the gust passing there, and a wisp's or a shrine's push), and what falls, mm an hour. */
function air(world: World): { speed: number; rain: number } {
  const camera = world.resource(og.Camera);
  const wind = camera.ok ? og.atmosphere.windAt(world, camera.value.position) : camera;
  if (!wind.ok) throw new Error(wind.reason);
  const weather = world.resource(og.Weather);
  return { speed: vec3.length(wind.value), rain: weather.ok ? weather.value.drawnPrecipitation : 0 };
}

/** The wind's band and level at a speed: a breeze is a low murmur, a gale's gusts a loud howl over two octaves higher.
 * A narrow band of noise carries little energy, so its source plays it above 1. */
const windCutoff = (speed: number) => 260 + 52 * Math.min(speed, HOWL);
const windVolume = (speed: number) => 1.6 * Math.min(1, 0.3 + (0.7 * speed) / HOWL);
/** The rain's level: drizzle a hush, a downpour (8 mm an hour and over) full. */
const rainVolume = (rain: number) => 0.5 * Math.min(1, rain / 8);

export const Soundscape = defineSystem(
  "Soundscape",
  { access: { resources: [og.Camera, og.Wind, og.WindState, og.Weather], read: [og.WindMotor, og.Transform, og.Parent], write: [og.AudioSource] }, state: "session", value: "playing" },
  (_q, _time, world) => {
    const { speed, rain } = air(world);
    const wind = world.find("air/wind");
    const windSource = wind === null ? null : world.get(wind, og.AudioSource);
    if (wind !== null && windSource?.ok) {
      // Its knobs glide, so a turn a tick is one sweep; its level is its source's.
      og.audio.setLiveSynth(world, windSource.value.sound, { cutoff: windCutoff(speed), resonance: 1.2 + 0.05 * speed });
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
