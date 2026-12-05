// Skerra: an island in a northern sea to walk across, from its beaches
// through its woods to the snow on its summit, under a sky that turns from
// day to night and through the weather (README.md).
import { og, defineSystem, type WeatherKind, type WireValue, type World } from "@origingame/engine";
import { Climate, defineClimateInput, QUALITIES, Seasons, setHour, setQuality, setWeather, startClimate } from "./climate.ts";
import { must } from "./must.ts";
import { definePlayerInput, FIRST_PERSON, spawnPlayer, START, Walk } from "./player.ts";
import { arrival, mountHud, mountLoading } from "./loading.tsx";
import { Car, CAR_WRITES, Chase, defineCarInput, Drive, Effects, Marks, spawnCar, Speedo, toggleCar } from "./car.ts";
import { AERIALS, groundAt, Landing, placeAt, setView, VIEWS } from "./views.ts";
import { spawnSky, spawnWorld } from "./world.ts";

function spawnPost(world: World) {
  const post = must(world.resource(og.PostEffects));
  post.ao = true;
  post.aoRadius = 0.8;
  const settings = must(world.resource(og.RenderSettings));
  settings.bloom = true;
  settings.bloomIntensity = 0.18;
  settings.toneMapping = "agx";
  const fog = must(world.resource(og.Fog));
  fog.enabled = true;
  fog.density = 0.00012;
  fog.heightDensity = 0.004;
  fog.height = 0;
  fog.falloff = 0.025;
  fog.color = { r: 0.82, g: 0.88, b: 0.95 };
  fog.sky = 0.4;
}

/** The streaming groups the first frame needs (content/scenes/island.ts); the undergrowth follows once play starts. */
const START_GROUPS = ["ground", "trees"];

/** Builds the island on the tick its start groups are resident, then stands the walker on it. */
const Arrive = defineSystem("Arrive", {
  writes: [Landing, Climate, og.DayNight, og.Weather, og.Transform, og.Terrain, og.Collider, og.Water, og.TerrainWater, og.Sea,
    og.GroundCover, og.CoverModel, og.CoverBlades, og.CharacterController, og.Buoyancy, og.CoverPusher, og.FirstPersonCamera, og.Camera, ...CAR_WRITES],
}, (_q, _time, world) => {
  const landing = must(world.resource(Landing));
  // A view asked for while the island arrived: the walker is placed by now.
  if (landing.built && landing.spot > 0) {
    const spot = placeAt(landing.spot);
    landing.spot = 0;
    setView(world, spot);
  }
  if (landing.built) return;
  const { store, get } = arrival(world);
  const groups = START_GROUPS.map((g) => must(og.stream.status(world, g)));
  const bytes = groups.reduce((n, g) => n + g.bytes, 0);
  const received = groups.reduce((n, g) => n + g.received, 0);
  must(store.set({ ...get(), progress: bytes > 0 ? received / bytes : 1 }));
  if (!groups.every((g) => g.state === "resident")) return;
  spawnWorld(world);
  spawnCar(world);
  const player = spawnPlayer(world, { x: START.x, y: groundAt(world, START.x, START.z) + 0.05, z: START.z }, START.yaw);
  landing.built = true;
  // Unless a script asked for a place, the camera dives from the sky to the walker's eyes.
  if (landing.spot === 0) {
    must(world.remove(player, og.FirstPersonCamera));
    landing.dive = 0;
  }
  must(og.stream.request(world, "undergrowth"));
  must(store.set({ ...get(), progress: 1, done: true }));
  must(og.loading.done(world));
});

/** The arrival's dive, in seconds. */
const DIVE = 5;

/**
 * The camera comes down from high over the bay to the walker's eyes as the
 * island arrives: the terrain's finer tiles stream in and fade over their
 * parents as it nears the ground. Then the walker takes the camera.
 */
const Dive = defineSystem("Dive", { reads: [og.Transform], writes: [Landing, og.Camera, og.FirstPersonCamera] }, (_q, time, world) => {
  const landing = must(world.resource(Landing));
  if (landing.dive >= 1) return;
  const player = world.find("player")!;
  landing.dive = Math.min(1, landing.dive + time.dt / DIVE);
  if (landing.dive >= 1) {
    must(world.insert(player, og.FirstPersonCamera, { ...FIRST_PERSON, yaw: START.yaw }));
    og.assert.reachable("the dive hands the camera to the walker");
    return;
  }
  // Ease in and out; the height falls fastest at first, as a bird stoops.
  const k = landing.dive * landing.dive * (3 - 2 * landing.dive);
  const p = must(world.get(player, og.Transform)).position;
  const ahead = { x: p.x - Math.sin(START.yaw) * 60, z: p.z - Math.cos(START.yaw) * 60 };
  const eye = {
    x: p.x + (Math.sin(START.yaw) * 700) * (1 - k),
    y: p.y + 1.65 + 520 * (1 - k) * (1 - k),
    z: p.z + (Math.cos(START.yaw) * 700) * (1 - k),
  };
  const at = { x: ahead.x * k, y: groundAt(world, ahead.x, ahead.z) * k + 1.65 * k, z: ahead.z * k };
  const camera = must(world.resource(og.Camera));
  camera.position = eye;
  camera.quaternion = og.transform.lookAt(eye, at);
  og.assert.sometimes(eye.y > p.y + 400, "the dive starts high over the island");
  og.assert.sometimes(eye.y < p.y + 20, "the dive comes down near the ground");
});

export default og.game({
  resources: [Climate, Landing, Car],
  systems: [Arrive, Dive, Walk, Drive, Effects, Marks, ...og.systems.cameras, Chase, Speedo, Seasons],
  start(world) {
    definePlayerInput(world);
    defineClimateInput(world);
    defineCarInput(world);
    for (const g of START_GROUPS) must(og.stream.request(world, g));
    spawnSky(world);
    spawnPost(world);
    startClimate(world, 9.5);
    setQuality(world, 1);
  },
  ui(world) {
    mountLoading(world);
    mountHud(world);
  },
  commands: {
    spot: (world, [name]) => setView(world, name ?? ""),
    hour: (world, [hour]) => setHour(world, Number(hour)),
    weather: (world, [kind, intensity]) => setWeather(world, kind as WeatherKind, intensity === undefined ? 1 : Number(intensity), true),
    quality: (world, [name]) => setQuality(world, QUALITIES.indexOf(name as (typeof QUALITIES)[number])),
    drive: (world) => toggleCar(world),
  },
  commandHelp: {
    spot: { usage: "<name>", doc: `Stand at a reviewed place, or look from the air, at its hour and in its weather: ${[...Object.keys(VIEWS), ...Object.keys(AERIALS)].join(", ")}.` },
    hour: { usage: "<hours>", doc: "Set the clock, 0 to 24." },
    weather: { usage: "<kind>[:<intensity>]", doc: "Set the weather now." },
    quality: { usage: "<low|medium|high>", doc: "Apply a graphics quality preset." },
    drive: { usage: "", doc: "Get into the car parked above the south-western bay, or out of it." },
  },
  facts(world) {
    const player = world.find("player");
    const climate = must(world.resource(Climate));
    const weather = must(world.resource(og.Weather));
    const settings = must(world.resource(og.RenderSettings));
    const facts: Record<string, WireValue> = {
      hour: og.atmosphere.timeOfDay(world),
      weather: weather.kind,
      weatherDrawn: weather.drawnKind,
      built: must(world.resource(Landing)).built,
      dive: must(world.resource(Landing)).dive,
      quality: QUALITIES[climate.quality],
      qualityApplied: settings.quality,
      shadowCascades: settings.shadowCascades,
    };
    const car = must(world.resource(Car));
    facts.driving = car.driving;
    facts.kmh = car.kmh;
    facts.marks = car.marks;
    facts.smoking = car.smoking;
    if (player !== null && car.driving === 0) {
      const p = must(world.get(player, og.Transform)).position;
      const cc = must(world.get(player, og.CharacterController));
      facts.player = { x: p.x, y: p.y, z: p.z };
      facts.ground = groundAt(world, p.x, p.z);
      facts.grounded = cc.grounded;
      facts.submerged = must(world.get(player, og.Buoyancy)).submerged;
    }
    return facts;
  },
});
