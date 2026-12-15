import { math, og, type Vector3, type World } from "@origingame/engine";
import { GROTTO_CHAMBER, GROTTO_MOUTH, ISLAND_SIZE, SEA_LEVEL } from "../lib/landmarks.ts";
import { barrowAt } from "./earthworks.ts";
import { Explorer, explorerStart } from "./explorer.ts";
import { SURFACES } from "./footsteps.ts";
import { groundAt, ISLAND_SPACING, islandTerrain } from "./island.ts";
import { Lodge } from "./lodge.ts";

/** Metres from the barrow's middle the explorer stands to dig it, on its +z side. */
const BARROW_STAND = 2.5;
/** Metres from the hearth wayshrine the explorer stands inside its ward, on its +z side. */
const WARD_STAND = 5;
/** Metres in from the grotto's chamber towards its mouth: in the hermit's sight. */
const SIGHT_STAND = 5;

/** Metres short of the windward cache, on its +z side: inside its stream cell's reach, clear of the cache itself. */
const CACHE_SHORT = 12;

const toward = (from: Vector3, to: { x: number; z: number }) => math.atan2(to.x - from.x, to.z - from.z);

/** Metres between the points a surface stand is looked for at, and the reach of ground about it that is all that surface: a few strides. */
const SURFACE_GRID = 2;
const SURFACE_PATCH = 3;
/** The steepest ground a surface stand is on: the island's rock is its slopes over 32 degrees, and the explorer climbs 50. */
const SURFACE_SLOPE = 46;

/** The nearest dry, walkable strip long enough for several strides on one layer. */
function surfaceStand(world: World, layer: number): Vector3 | null {
  const island = islandTerrain(world);
  const origin = island === null ? null : world.get(island.entity, og.Transform);
  if (island === null || !origin?.ok) return null;
  const sample = (x: number, z: number) => og.terrain.sample(world, { data: island.data, origin: origin.value.position, x, z });
  const beach = SURFACES[layer] === "sand";
  const is = (x: number, z: number) => {
    const at = sample(x, z);
    // Roads and house pads share the sand layer. Seek the beach below them.
    if (beach && at.ok && at.value.height > SEA_LEVEL + 3) return false;
    return at.ok && at.value.inside && !at.value.hole && at.value.layer === layer && at.value.slope < SURFACE_SLOPE && at.value.height > SEA_LEVEL + 0.5;
  };
  const start = explorerStart(world).position;
  const half = ISLAND_SIZE / 2;
  let best: Vector3 | null = null;
  let bestD = Infinity;
  for (let z = -half; z <= half; z += SURFACE_GRID) {
    for (let x = -half; x <= half; x += SURFACE_GRID) {
      const d = (x - start.x) ** 2 + (z - start.z) ** 2;
      if (d >= bestD || !is(x, z)) continue;
      // Check the whole walk ahead, not just the patch's edge: a narrow
      // strip of another material can cross between the end points.
      const width = beach ? ISLAND_SPACING : SURFACE_PATCH;
      if (!is(x - width, z) || !is(x + width, z)) continue;
      let clear = true;
      for (let step = ISLAND_SPACING; step <= 2 * SURFACE_PATCH; step += ISLAND_SPACING) {
        if (!is(x, z - step)) clear = false;
      }
      if (!clear) continue;
      // Face across the slope. Running straight down a rock face can put the
      // walker in free fall before its first step, even on a climbable slope.
      const height = groundAt(world, x, z);
      if (Math.abs(groundAt(world, x, z - SURFACE_PATCH) - height) > 0.5) continue;
      best = { x, y: height + 0.2, z };
      bestD = d;
    }
  }
  return best;
}

/** The island's named stands, where the game puts the explorer and which way it faces there. */
function stand(world: World, place: string): { position: Vector3; heading: number } | null {
  if (place === "start") return explorerStart(world);
  const surface = (SURFACES as readonly string[]).indexOf(place);
  if (surface >= 0) {
    const position = surfaceStand(world, surface);
    return position === null ? null : { position, heading: Math.PI };
  }
  if (place === "barrow") {
    const BARROW = barrowAt(world);
    const position = { x: BARROW.x, y: groundAt(world, BARROW.x, BARROW.z + BARROW_STAND) + 0.1, z: BARROW.z + BARROW_STAND };
    return { position, heading: toward(position, BARROW) };
  }
  if (place === "ward") {
    const shrine = world.find("shrine-0");
    const at = shrine === null ? null : world.get(shrine, og.Transform);
    if (!at?.ok) return null;
    const s = at.value.position;
    const position = { x: s.x, y: groundAt(world, s.x, s.z + WARD_STAND) + 0.1, z: s.z + WARD_STAND };
    return { position, heading: toward(position, s) };
  }
  if (place === "cache" || place === "cache-near") {
    const cache = world.find("cache-feather");
    const at = cache === null ? null : world.get(cache, og.Transform);
    if (!at?.ok) return null;
    const c = at.value.position;
    const z = c.z + (place === "cache" ? 0 : CACHE_SHORT);
    const position = { x: c.x, y: groundAt(world, c.x, z) + 0.1, z };
    return { position, heading: toward(position, c) };
  }
  if (place === "sight") {
    const inX = GROTTO_MOUTH.x - GROTTO_CHAMBER.x;
    const inZ = GROTTO_MOUTH.z - GROTTO_CHAMBER.z;
    const length = math.sqrt(inX * inX + inZ * inZ);
    const position = { x: GROTTO_CHAMBER.x + (inX / length) * SIGHT_STAND, y: GROTTO_CHAMBER.y + 0.3, z: GROTTO_CHAMBER.z + (inZ / length) * SIGHT_STAND };
    return { position, heading: toward(position, GROTTO_CHAMBER) };
  }
  const lodge = world.resource(Lodge);
  if (!lodge.ok) return null;
  const l = lodge.value;
  if (place === "hall") {
    const position = { x: l.hallStandX, y: l.hallStandY, z: l.hallStandZ };
    return { position, heading: toward(position, { x: l.doorX, z: l.doorZ }) };
  }
  if (place === "yard") {
    const position = { x: l.yardStandX, y: l.yardStandY, z: l.yardStandZ };
    const door = world.get(l.lamp, og.Transform);
    return { position, heading: door.ok ? toward(position, door.value.position) : 0 };
  }
  return null;
}

function setHeading(world: World, heading: number): void {
  const explorer = world.find("explorer");
  if (explorer === null) return;
  world.set(explorer, Explorer, { heading });
  world.set(explorer, og.Transform, { quaternion: og.transform.fromHeading(heading) });
  world.set(explorer, og.OrbitCamera, { azimuth: heading + Math.PI });
}

/** `stand:<place>` puts the explorer at one of the island's stands; `face:<entity>` turns it to a named thing. */
export const standCommands = {
  stand(world: World, args: readonly string[]) {
    const at = stand(world, args[0] ?? "");
    const explorer = world.find("explorer");
    og.assert.always(at !== null, "a stand the game names", { place: args[0] ?? "" });
    if (at === null || explorer === null) return;
    world.set(explorer, og.Transform, { position: at.position });
    world.set(explorer, og.OrbitCamera, { primed: false });
    if (world.get(explorer, og.Velocity).ok) world.set(explorer, og.Velocity, { linear: { x: 0, y: 0, z: 0 } });
    setHeading(world, at.heading);
  },
  face(world: World, args: readonly string[]) {
    const explorer = world.find("explorer");
    const thing = world.find(args[0] ?? "");
    const from = explorer === null ? null : world.get(explorer, og.Transform);
    const to = thing === null ? null : og.transform.matrixWorld(world, thing);
    og.assert.always(thing !== null, "a thing the explorer faces is named", { name: args[0] ?? "" });
    if (!from?.ok || to === null || !to.ok) return;
    setHeading(world, toward(from.value.position, og.transform.decompose(to.value).position));
  },
};

export const standHelp = {
  stand: { usage: "<start|barrow|ward|cache-near|cache|sight|hall|yard|grass|rock|sand>", doc: "Put the explorer at one of the island's stands, facing what it is for; a surface names the nearest open ground of that terrain layer." },
  face: { usage: "<entity name>", doc: "Turn the explorer to face a named entity." },
};
