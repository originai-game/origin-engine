import { og, type Entity, type TerrainData, type Vector3, type World } from "@origingame/engine";
import { carveGrotto, GROTTO_CHAMBER, GROTTO_MOUTH, SEA_LEVEL } from "../lib/grotto.ts";
import { EXPLORER_TUNING, Expedition, Explorer, Shrine, WEATHER_CYCLE } from "./state.ts";

const FALLBACK_SHRINES: ReadonlyArray<{ title: string; x: number; z: number }> = [
  { title: "Hearthstone Cairn", x: 0, z: -14 },
  { title: "Windward Ridge", x: 34, z: -26 },
  { title: "Tidewatch Tor", x: -34, z: -22 },
];

const ROCK_SPOTS: ReadonlyArray<[number, number, number]> = [
  [-18, -10, 1.4],
  [22, -16, 1.8],
  [14, 24, 1.3],
  [-30, 10, 1.6],
  [44, 6, 2.0],
  [-44, -8, 1.7],
];

// Coastal pines placed strictly outside the |x| <= 8, z in [-20..16] shrine sprint lane.
const PINE_SPOTS: ReadonlyArray<[number, number, number, number]> = [
  [-13, -6, 5.2, 0.3],
  [-16, -15, 5.8, 1.1],
  [-11, -22, 4.8, 2.2],
  [12, -8, 5.4, -0.6],
  [16, -18, 6.0, 0.9],
  [11, -24, 4.9, 1.8],
  [-14, 4, 5.1, -1.2],
  [15, 4, 5.5, 2.5],
  [-24, -18, 6.2, 0.5],
  [26, -20, 5.7, -0.9],
  [-22, 16, 4.6, 1.4],
  [24, 18, 5.3, -2.0],
  [-36, -12, 5.9, 0.2],
  [36, -14, 5.6, 2.9],
];

function sampleGround(world: World, data: TerrainData, x: number, z: number): number {
  const hit = og.terrain.sample(world, { data, origin: { x: 0, y: 0, z: 0 }, x, z });
  return hit.ok ? hit.value.height : SEA_LEVEL + 4;
}

export function defineExploreInputs(world: World): void {
  og.input.defineAction(world, { name: "move", label: "Move", kind: "axis2", actionMap: "gameplay", bindings: [{ up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" }, { control: "pad.leftXY" }] });
  og.input.defineAction(world, { name: "look", label: "Look", kind: "axis2", actionMap: "gameplay", bindings: [{ control: "mouse.xy" }, { control: "pad.rightXY", scale: 12 }] });
  og.input.defineAction(world, { name: "jump", label: "Jump / Glide", actionMap: "gameplay", bufferTicks: 8, bindings: [{ control: "Space" }, { control: "pad.a" }] });
  og.input.defineAction(world, { name: "sprint", label: "Sprint", actionMap: "gameplay", bindings: [{ control: "ShiftLeft" }, { control: "pad.leftStick" }] });
  og.input.defineAction(world, { name: "weather", label: "Weather", actionMap: "gameplay", bindings: [{ control: "KeyR" }, { control: "pad.x" }] });
  og.input.defineAction(world, { name: "time", label: "Time", actionMap: "gameplay", bindings: [{ control: "KeyT" }, { control: "pad.y" }] });
}

export function buildIslandWorld(world: World): void {
  const terrainInfo = og.terrain.load(world, "base/terrain/island");
  if (!terrainInfo.ok) throw new Error(terrainInfo.reason);
  const data = terrainInfo.value.data;

  const islandRes = world.spawn({ name: "island" });
  if (!islandRes.ok) throw new Error(islandRes.reason);
  const island = islandRes.value;
  world.insert(island, og.Terrain, { data });
  world.insert(island, og.Collider, { shape: "heightfield", mesh: terrainInfo.value.geometry, layers: 1 });

  // Coastal grass ground cover over meadow layer 0.
  const grass = world.spawn({ name: "island/grass" });
  if (grass.ok) {
    world.insert(grass.value, og.GroundCover, { data, layers: 1, minScale: 0.7, maxScale: 1.25 });
    world.insert(grass.value, og.CoverBlades, { density: 18, height: 0.36, sway: 0.6 });
  }

  // Carved sea-grotto and rock arch via og.procgen.terrainVolume (Step::Volumes).
  const grotto = carveGrotto();
  const grottoMesh = og.render.bufferGeometry(world, {
    positions: grotto.positions,
    normals: grotto.normals,
    indices: grotto.indices,
    physics: true,
  });
  if (grottoMesh.ok) {
    const cave = world.spawn({ name: "coastal-grotto" });
    if (cave.ok) {
      world.insert(cave.value, og.TerrainStamp, { data, geometry: grottoMesh.value, blend: 1.5 });
      world.insert(cave.value, og.Collider, { shape: "trimesh", mesh: grottoMesh.value, layers: 1 });
    }
  }
  const grottoLamp = world.spawn({ name: "grotto-lamp", position: { x: GROTTO_CHAMBER.x, y: GROTTO_CHAMBER.y + 1.8, z: GROTTO_CHAMBER.z } });
  if (grottoLamp.ok) {
    world.insert(grottoLamp.value, og.PointLight, { color: { r: 0.35, g: 0.85, b: 0.95 }, intensity: 28, distance: 18 });
  }

  // Shoreline sea surrounding the island at SEA_LEVEL.
  const sea = world.spawn({ name: "sea", position: { x: 0, y: SEA_LEVEL, z: 0 } });
  if (sea.ok) {
    world.insert(sea.value, og.Water, { medium: "coastal", foamAmount: 0.7, caustics: 0.6 });
    world.insert(sea.value, og.Sea, { endless: true, seabed: island, choppiness: 0.45, shoreWaves: 0.8 });
  }

  // Query persisted og.WorldSemantics (sites & roads) deterministically.
  const sitesRes = og.terrain.sites(world, data);
  const roadsRes = og.terrain.roads(world, data);
  const nearestRes = og.terrain.nearestSite(world, data, 0, 0);

  const expRes = world.resource(Expedition);
  if (expRes.ok) {
    expRes.value.semanticsQueried = sitesRes.ok && roadsRes.ok;
    expRes.value.semanticSites = sitesRes.ok ? sitesRes.value.length : 0;
    expRes.value.semanticRoads = roadsRes.ok ? roadsRes.value.length : 0;
    expRes.value.nearestSiteName = nearestRes.ok && nearestRes.value ? nearestRes.value.name : "Hearthstone Cairn";
  }

  // Anchor the 3 shrines to persisted world semantics sites when present, else deterministic island landmarks.
  const shrineTargets: Array<{ title: string; x: number; z: number }> = [];
  if (sitesRes.ok && sitesRes.value.length > 0) {
    for (let i = 0; i < Math.min(3, sitesRes.value.length); i++) {
      const s = sitesRes.value[i]!;
      shrineTargets.push({ title: s.name || `Shrine ${i + 1}`, x: s.position.x, z: s.position.z });
    }
  }
  while (shrineTargets.length < 3) {
    shrineTargets.push(FALLBACK_SHRINES[shrineTargets.length]!);
  }

  const ruinAsset = og.load.gltf(world, "base/models/ruin");
  const wayshrineAsset = og.load.gltf(world, "base/models/wayshrine");
  const pineAsset = og.load.gltf(world, "base/models/pine-tree");
  const explorerAsset = og.load.gltf(world, "base/models/explorer");
  const gliderAsset = og.load.gltf(world, "base/models/glider");
  const boulderAsset = og.load.gltf(world, "base/models/boulder");
  const cottageAsset = og.load.gltf(world, "base/models/cottage");

  const pillarGeo = og.render.boxGeometry(world, { width: 1.0, height: 2.6, depth: 1.0 });
  const pillarMat = og.render.standardMaterial(world, { color: { r: 0.74, g: 0.72, b: 0.68 }, roughness: 0.82 });

  for (const [i, target] of shrineTargets.entries()) {
    const y = sampleGround(world, data, target.x, target.z);
    const shrineRes = world.spawn({ name: `shrine-${i}`, position: { x: target.x, y, z: target.z } });
    if (!shrineRes.ok) continue;
    const sEnt = shrineRes.value;
    if (wayshrineAsset.ok) {
      // Grounded monolith (pivot: bottom, height: 3.4m).
      world.instantiate(wayshrineAsset.value, {
        name: `shrine-${i}/monolith`,
        parent: sEnt,
        position: { x: 0, y: -0.08, z: 0 },
      });
    } else if (pillarGeo.ok && pillarMat.ok) {
      world.insert(sEnt, og.Mesh, { geometry: pillarGeo.value, material: pillarMat.value, castShadow: true, receiveShadow: true });
    }
    const light = world.spawn({ name: `shrine-${i}/beacon`, parent: sEnt, position: { x: 0, y: 3.1, z: 0 } });
    const beaconLight = light.ok ? light.value : (0 as Entity);
    if (light.ok) {
      world.insert(light.value, og.PointLight, { color: { r: 0.25, g: 0.92, b: 0.82 }, intensity: 8, distance: 18 });
    }
    world.insert(sEnt, Shrine, { index: i, title: target.title, discovered: false, beaconLight });
  }

  // Scenic landmarks grounded via og.terrain.sample.
  if (cottageAsset.ok) {
    const cy = sampleGround(world, data, 18, 12);
    world.instantiate(cottageAsset.value, { name: "keeper-cottage", position: { x: 18, y: cy, z: 12 }, scale: { x: 1.2, y: 1.2, z: 1.2 } });
  }
  if (ruinAsset.ok) {
    const ry = sampleGround(world, data, GROTTO_MOUTH.x + 6, GROTTO_MOUTH.z - 4);
    world.instantiate(ruinAsset.value, { name: "coastal-ruin", position: { x: GROTTO_MOUTH.x + 6, y: ry, z: GROTTO_MOUTH.z - 4 } });
  }
  if (boulderAsset.ok) {
    for (const [idx, [bx, bz, scale]] of ROCK_SPOTS.entries()) {
      const by = sampleGround(world, data, bx, bz);
      world.instantiate(boulderAsset.value, { name: `boulder-${idx}`, position: { x: bx, y: by - 0.2, z: bz }, scale: { x: scale, y: scale, z: scale } });
    }
  }
  if (pineAsset.ok) {
    for (const [idx, [px, pz, scale, yaw]] of PINE_SPOTS.entries()) {
      const py = sampleGround(world, data, px, pz);
      if (py <= SEA_LEVEL + 0.6) continue;
      // pine-tree is normalized to pivot: bottom, height: 5.6m.
      const s = scale / 5.6;
      world.instantiate(pineAsset.value, {
        name: `pine-${idx}`,
        position: { x: px, y: py - 0.15, z: pz },
        quaternion: { x: 0, y: Math.sin(yaw * 0.5), z: 0, w: Math.cos(yaw * 0.5) },
        scale: { x: s, y: s, z: s },
      });
    }
  }

  // Spawn the explorer on dry ground 10 m from the first shrine, oriented straight toward it.
  const first = shrineTargets[0]!;
  const offsetZ = sampleGround(world, data, first.x, first.z + 10) > SEA_LEVEL + 1.5 ? 10 : -10;
  const startX = first.x;
  const startZ = first.z + offsetZ;
  const startY = sampleGround(world, data, startX, startZ) + 0.1;
  const initialAzimuth = offsetZ > 0 ? 0 : Math.PI;
  const initialHeading = offsetZ > 0 ? Math.PI : 0;

  const explorerRes = world.spawn({
    name: "explorer",
    position: { x: startX, y: startY, z: startZ },
    quaternion: { x: 0, y: Math.sin(initialHeading * 0.5), z: 0, w: Math.cos(initialHeading * 0.5) },
  });
  if (!explorerRes.ok) throw new Error(explorerRes.reason);
  const explorer = explorerRes.value;

  if (explorerAsset.ok) {
    // Grounded explorer (pivot: bottom, height: 1.75m).
    world.instantiate(explorerAsset.value, {
      name: "explorer/body",
      parent: explorer,
      position: { x: 0, y: 0, z: 0 },
    });
  }

  // Glider wing wrapper (hidden on ground via zero scale, spreads cleanly when gliding).
  let wingEntity = 0 as Entity;
  const wing = world.spawn({ name: "explorer/glider", parent: explorer, position: { x: 0, y: 1.95, z: 0 }, scale: { x: 0.001, y: 0.001, z: 0.001 } });
  if (wing.ok) {
    wingEntity = wing.value;
    if (gliderAsset.ok) {
      world.instantiate(gliderAsset.value, {
        name: "explorer/glider-mesh",
        parent: wingEntity,
        position: { x: 0, y: 0, z: 0 },
        scale: { x: 2.6, y: 2.6, z: 2.6 },
      });
    }
  }

  world.insert(explorer, Explorer, { wingEntity, heading: initialHeading });
  world.insert(explorer, og.Collider, { shape: "capsule", radius: 0.34, height: 1.1, offset: { x: 0, y: 0.9, z: 0 }, layers: 2 });
  world.insert(explorer, og.CharacterController, {
    mass: 75,
    jumpSpeed: EXPLORER_TUNING.jumpSpeed,
    maxSlope: 50,
    stepHeight: 0.45,
    snapDistance: 0.4,
    coyoteTime: 0.14,
  });
  world.insert(explorer, og.OrbitCamera, {
    target: { x: 0, y: 1.6, z: 0 },
    shoulderOffset: { x: 0.4, y: 0.2 },
    distance: 5.5,
    minDistance: 2.5,
    maxDistance: 12,
    azimuth: initialAzimuth,
    polar: 1.32,
    minPolarAngle: 0.6,
    maxPolarAngle: 1.75,
    lookAction: "look",
    rotateSpeed: 1,
    smoothTime: 0.08,
    collide: true,
    radius: 0.3,
    recoverTime: 0.25,
    collisionMask: 1,
  });

  // Sun, atmosphere, and initial weather.
  const sun = world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.4, y: -0.7, z: 0.5 }) });
  if (sun.ok) world.insert(sun.value, og.DirectionalLight, { intensity: 1.1, castShadow: true, shadowDistance: 120 });

  const dayNight = world.resource(og.DayNight);
  if (dayNight.ok) {
    dayNight.value.enabled = true;
    dayNight.value.start = 10.5;
    dayNight.value.speed = 1 / 90;
    dayNight.value.azimuth = 65;
    dayNight.value.tilt = 32;
  }
  const weather = world.resource(og.Weather);
  if (weather.ok) {
    weather.value.kind = WEATHER_CYCLE[0]!;
    weather.value.intensity = 0.8;
    weather.value.change = 0;
  }
  const cam = world.resource(og.Camera);
  if (cam.ok) {
    cam.value.fov = 58;
    cam.value.near = 0.1;
    cam.value.far = 600;
  }
}

export function shrinePositions(world: World): ReadonlyArray<{ id: string; title: string; x: number; z: number; discovered: boolean }> {
  const out: Array<{ id: string; title: string; x: number; z: number; discovered: boolean }> = [];
  for (let i = 0; i < 3; i++) {
    const e = world.find(`shrine-${i}`);
    if (e === null) continue;
    const t = world.get(e, og.Transform);
    const s = world.get(e, Shrine);
    if (t.ok && s.ok) {
      out.push({ id: `shrine-${i}`, title: s.value.title, x: t.value.position.x, z: t.value.position.z, discovered: s.value.discovered });
    }
  }
  return out;
}
