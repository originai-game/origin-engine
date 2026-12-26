// What stands and does not break: the pass's ground, the gatehouse, the
// towers, the far bays, the bailey with its bell, and the night's lights.
// lib/plan.ts lays it out; the weak bays and the gate leaves are walls.ts's.
import { og, type Entity, type Material, type World } from "@origingame/engine";
import { groundHeight } from "../lib/ground.ts";
import { masonry, merlons, moved, turned, type Box } from "../lib/masonry.ts";
import { BAYS, BELL, GATE, TOWERS, WALL, bayBoxes } from "../lib/plan.ts";
import { LAYER_WALL, LAYER_WORLD, SURFACE_STONE, SURFACE_WOOD } from "./layers.ts";
import { must } from "./must.ts";

/** Towards the moon: over the horde's shoulder, so its crowd is rimmed and the wall's face is lit. */
const MOON = { x: -0.5, y: 0.72, z: -0.66 } as const;
/** Fires that burn all night (x, y, z, size). */
export const FIRES: readonly (readonly [number, number, number, number])[] = [
  [-7.6, 0, -6.5, 1], [7.6, 0, -6.5, 1], [-28.2, 11.4, 0, 2.2], [28.2, 11.4, 0, 2.2], [-7.2, 12.4, -0.8, 2], [7.2, 12.4, -0.8, 2],
  [-17.6, 7.2, 0.4, 0.9], [17.6, 7.2, 0.4, 0.9],
  [-9, 0, 14, 1], [9, 0, 14, 1],
];

export function ashlar(world: World): Material {
  const texture = (k: string) => must(og.load.texture(world, `base/textures/ashlar-${k}`));
  const arm = texture("arm");
  return must(og.render.standardMaterial(world, {
    map: texture("diff"), normalMap: texture("nor"), roughnessMap: arm, metalnessMap: arm, aoMap: arm, roughness: 1, metalness: 1,
    heightMap: texture("height"), heightScale: 0.012, stains: 0.5,
  }));
}

/** A standing solid of ashlar, collided with as it is drawn. */
function stone(world: World, name: string, material: Material, x: number, z: number, solid: readonly Box[], cut: readonly Box[] = []): Entity {
  const skin = masonry(solid, cut, [x, z]);
  const geometry = must(og.render.bufferGeometry(world, { positions: new Float32Array(skin.positions), normals: new Float32Array(skin.normals), uvs: new Float32Array(skin.uvs), indices: new Uint32Array(skin.indices), physics: true }));
  const e = must(world.spawn({ name, position: { x, y: 0, z } }));
  must(world.insert(e, og.Mesh, { geometry, material, castShadow: true, receiveShadow: true }));
  must(world.insert(e, og.Collider, { shape: "trimesh", mesh: geometry, layers: LAYER_WORLD | LAYER_WALL, surfaceTag: SURFACE_STONE }));
  return e;
}

/** A square tower about its own axis: a battered foot, a corbelled head and its battlement. */
function tower(half: number, top: number): Box[] {
  const h = half, c = h + 0.35, t = 0.5;
  const rim: Box[] = [[-c, top, -c, c, top + 0.9, -c + t], [-c, top, c - t, c, top + 0.9, c], [-c, top, -c + t, -c + t, top + 0.9, c - t], [c - t, top, -c + t, c, top + 0.9, c - t]];
  const side = merlons(-c, c, top + 0.9, top + 1.8, -c, -c + t, 3);
  const far = moved(side, 0, 0, 2 * c - t);
  return [
    [-h, 0, -h, h, top - 0.8, h], [-h - 0.5, 0, -h - 0.5, h + 0.5, 0.8, h + 0.5], [-h - 0.25, 0.8, -h - 0.25, h + 0.25, 1.6, h + 0.25],
    [-h - 0.18, top - 1.2, -h - 0.18, h + 0.18, top - 0.8, h + 0.18], [-c, top - 0.8, -c, c, top, c],
    ...rim, ...side, ...far, ...turned(side), ...turned(far),
  ];
}
/** Arrow slits in a tower's north and south faces. */
const slits = (half: number, ys: readonly number[]): Box[] => ys.flatMap((y) => [[-0.09, y, -half - 0.6, 0.09, y + 1.2, -half + 0.7], [-0.09, y, half - 0.7, 0.09, y + 1.2, half + 0.6]] as Box[]);

/** Lifts a colour by what the planks' picture takes from it. */
const GRAIN = 5;
export function wood(world: World, color = { r: 0.11, g: 0.07, b: 0.045 }): Material {
  const { r, g, b } = color;
  return must(og.render.standardMaterial(world, { map: must(og.load.texture(world, "base/textures/gate-diff")), color: { r: r * GRAIN, g: g * GRAIN * 1.3, b: b * GRAIN * 1.6 }, roughness: 0.85 }));
}

export function buildFortress(world: World): void {
  const terrain = must(og.terrain.load(world, "base/terrain/pass"));
  const ground = must(world.spawn({ name: "ground" }));
  must(world.insert(ground, og.Terrain, { data: terrain.data, displacementDistance: 45 }));
  must(world.insert(ground, og.Collider, { shape: "heightfield", mesh: terrain.geometry, layers: LAYER_WORLD }));

  const rock = ashlar(world);
  for (const b of BAYS) if (!b.weak) stone(world, `bay-${b.id}`, rock, b.x, 0, moved(bayBoxes(), 0, 0, 0));
  for (const [i, t] of TOWERS.entries()) stone(world, `tower-${i}`, rock, t.x, 0, tower(t.half, 11.4), slits(t.half, [3.6, 7.4]));

  // The gatehouse: a passage under a chamber, two square towers shouldering it.
  const g = GATE.width / 2, d = 2.6, chamber = 9.6;
  stone(world, "gatehouse", rock, 0, 0, [
    [-9.6, 0, -1.2, 9.6, WALL.walk, 1.2],
    [-GATE.half, 0, -d, GATE.half, chamber, d],
    [-GATE.half, chamber, -d - 0.3, GATE.half, chamber + 0.9, -d + 0.3], [-GATE.half, chamber, d - 0.3, GATE.half, chamber + 0.9, d + 0.3],
    ...merlons(-GATE.half, GATE.half, chamber + 0.9, chamber + 1.8, -d - 0.3, -d + 0.3, 6),
    [-9.6, WALL.walk, -1.4, -GATE.half, WALL.walk + 0.8, -0.8], [GATE.half, WALL.walk, -1.4, 9.6, WALL.walk + 0.8, -0.8],
  ], [[-g, -1, -d - 1, g, GATE.height - 0.8, d + 1], [-g + 0.5, 0, -d - 1, g - 0.5, GATE.height - 0.4, d + 1], [-g + 1.1, 0, -d - 1, g - 1.1, GATE.height, d + 1]]);
  for (const s of [-1, 1]) stone(world, `gate-tower-${s < 0 ? "west" : "east"}`, rock, s * 7.2, -0.8, tower(2.3, 12.4), slits(2.3, [3, 6.4, 9]));

  for (const [x, y, z] of [[-7.2, 10.4, -3.42], [7.2, 10.4, -3.42], [-28.2, 9.6, -2.98], [28.2, 9.6, -2.98]] as const) banner(world, x, y, z);
  bailey(world, rock);
  lights(world);
}

/** The city's colours down a tower's face, stirred by the wind. */
function banner(world: World, x: number, y: number, z: number): void {
  const material = must(og.render.standardMaterial(world, { map: must(og.load.texture(world, "base/textures/banner-diff")), roughness: 0.9, side: "double" }));
  const e = must(world.spawn({ name: `banner-${x}`, position: { x, y, z }, quaternion: og.transform.fromHeading(Math.PI) }));
  must(world.insert(e, og.Cloth, { columns: 10, rows: 19, spacing: 0.22, density: 1.6, drag: 0.35, lift: 0.1, bending: 0.02, radius: 0, material, simulation: "visual" }));
}

function bailey(world: World, rock: Material): void {
  // The keep closes the pass behind the bell.
  stone(world, "keep", rock, 0, 44, [...moved(tower(9, 19), 0, 0, 0), ...moved(tower(3, 24), -9, 0, -6), ...moved(tower(3, 24), 9, 0, -6)], [[-1.6, 0, -10, 1.6, 3.4, -8], ...slits(9, [6, 11, 15])]);
  // The bell stands in the open on an oak frame, over a stepped plinth.
  stone(world, "bell-plinth", rock, BELL.x, BELL.z, [[-2.6, 0, -2.6, 2.6, 0.4, 2.6], [-2.1, 0.4, -2.1, 2.1, 0.8, 2.1]]);
  const oak = wood(world);
  const beam = (name: string, w: number, h: number, dd: number, x: number, y: number, z: number, tilt = 0) => {
    const e = must(world.spawn({ name, position: { x: BELL.x + x, y, z: BELL.z + z }, quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, tilt) }));
    must(world.insert(e, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: w, height: h, depth: dd })), material: oak, castShadow: true, receiveShadow: true }));
    must(world.insert(e, og.Collider, { shape: "box", size: { x: w, y: h, z: dd }, layers: LAYER_WORLD, surfaceTag: SURFACE_WOOD }));
  };
  for (const s of [-1, 1]) { beam(`bell-post-${s}`, 0.3, 8.6, 0.3, s * 2.35, 4.9, 0); beam(`bell-brace-${s}`, 0.2, 1.9, 0.2, s * 1.75, 8.35, 0, s * -0.8); }
  beam("bell-yoke", 5.6, 0.4, 0.42, 0, 9.2, 0);
  const bronze = must(og.render.standardMaterial(world, { color: { r: 0.42, g: 0.27, b: 0.1 }, metalness: 1, roughness: 0.42 }));
  const profile = [[0, 1.5], [0.36, 1.46], [0.46, 1.3], [0.5, 0.95], [0.58, 0.55], [0.74, 0.22], [0.92, 0], [0.86, 0], [0.68, 0.25], [0.5, 0.6], [0.42, 1.25], [0, 1.38]].map(([x, y]) => ({ x: x!, y: y! }));
  // High enough to hang over the view of who fights under it.
  const bell = must(world.spawn({ name: "bell", position: { x: BELL.x, y: 7, z: BELL.z }, scale: { x: 1.35, y: 1.35, z: 1.35 } }));
  must(world.insert(bell, og.Mesh, { geometry: must(og.render.latheGeometry(world, { points: profile, segments: 40 })), material: bronze, castShadow: true, receiveShadow: true }));
}

function lights(world: World): void {
  Object.assign(must(world.resource(og.Wind)), { direction: { x: 0.85, y: 0, z: 0.5 }, speed: 2.6 });
  const day = must(world.resource(og.DayNight));
  // Midnight: og.DirectionalLight is the sky's sun, under the horizon, and the full moon has its share of it. The
  // share is lifted far past nature's, so that moonlight holds its own beside the fires.
  Object.assign(day, { enabled: true, start: 0, speed: 0 });
  Object.assign(must(world.resource(og.Sky)), { moonDirection: MOON });
  const sun = must(world.spawn({ name: "sun" }));
  must(world.insert(sun, og.DirectionalLight, { color: { r: 0.62, g: 0.78, b: 1 }, intensity: 30000, castShadow: true, shadowDistance: 110 }));

  const flame = must(og.load.vfx(world, "base/fx/blaze"));
  const iron = must(og.render.standardMaterial(world, { color: { r: 0.06, g: 0.06, b: 0.065 }, metalness: 0.9, roughness: 0.5 }));
  const basket = must(og.render.cylinderGeometry(world, { radiusTop: 0.52, radiusBottom: 0.3, height: 0.5, radialSegments: 14, openEnded: false }));
  const pole = must(og.render.cylinderGeometry(world, { radiusTop: 0.06, radiusBottom: 0.09, height: 1.1, radialSegments: 8 }));
  for (const [i, [x, y, z, size]] of FIRES.entries()) {
    const at = { x, y: y + (y === 0 ? groundHeight(x, z) : 0), z };
    const b = must(world.spawn({ name: `fire-${i}/basket`, position: { x: at.x, y: at.y + 1.25, z: at.z } }));
    must(world.insert(b, og.Mesh, { geometry: basket, material: iron, castShadow: false, receiveShadow: true }));
    const p = must(world.spawn({ name: `fire-${i}/pole`, position: { x: at.x, y: at.y + 0.5, z: at.z } }));
    must(world.insert(p, og.Mesh, { geometry: pole, material: iron, castShadow: true, receiveShadow: true }));
    const e = must(world.spawn({ name: `fire-${i}`, position: { x: at.x, y: at.y + 1.5, z: at.z } }));
    must(world.insert(e, og.Vfx, { asset: flame, scale: 0.8 * size, seed: i + 1, startTick: world.tick, despawn: false }));
    must(world.insert(e, og.PointLight, { color: { r: 1, g: 0.5, b: 0.18 }, intensity: 26 * size, distance: 22, radius: 0.3, castShadow: i < 2 }));
  }
}
