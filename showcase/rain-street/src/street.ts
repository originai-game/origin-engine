// The block: one street along x, 6 m of asphalt between two pavements, five
// buildings a side. Three of them are open at the ground floor, and
// src/rooms.ts fills those.
import { math, og, type BuildingDesc, type Color, type Entity, type Geometry, type Material, type Quaternion, type SurfacePattern, type Vector3, type World } from "@origingame/engine";
import { must } from "./must.ts";

export const LAYER_WORLD = 1;
export const LAYER_BODIES = 2;
/** Furniture one sees and reaches over: solid, but in the way of neither the camera nor a hand. */
export const LAYER_LOW = 4;

/** Where the shop fronts stand, either side of the street (z), and the pavement's height. */
export const FRONT = 5.2;
export const KERB = 0.14;
/** How far he can walk either way, and how far the street is built. */
export const HALF = 26;
export const FAR = 62;
const DEPTH = 7.6;

export type Shop = "pawn" | "pharmacy" | "noodle";
interface Plot { name: string; side: -1 | 1; x0: number; x1: number; shop?: Shop; floors: number; wall: "mosaic" | "plaster"; tint: Color }

const c = (r: number, g: number, b: number): Color => ({ r, g, b });
const PLOTS: readonly Plot[] = [
  { name: "hotel", side: -1, x0: -26, x1: -15, floors: 5, wall: "plaster", tint: c(0.62, 0.55, 0.5) },
  { name: "pawn", side: -1, x0: -15, x1: -7, shop: "pawn", floors: 3, wall: "mosaic", tint: c(0.6, 0.66, 0.62) },
  { name: "pharmacy", side: -1, x0: -7, x1: 1, shop: "pharmacy", floors: 4, wall: "plaster", tint: c(0.66, 0.7, 0.66) },
  { name: "billiards", side: -1, x0: 1, x1: 11, floors: 4, wall: "mosaic", tint: c(0.72, 0.68, 0.58) },
  { name: "flats-n", side: -1, x0: 11, x1: 26, floors: 5, wall: "plaster", tint: c(0.55, 0.56, 0.6) },
  { name: "flats-w", side: 1, x0: -26, x1: -13, floors: 4, wall: "mosaic", tint: c(0.62, 0.64, 0.7) },
  { name: "godown", side: 1, x0: -13, x1: -4, floors: 3, wall: "plaster", tint: c(0.6, 0.52, 0.46) },
  { name: "noodle", side: 1, x0: -4, x1: 4, shop: "noodle", floors: 3, wall: "mosaic", tint: c(0.72, 0.62, 0.56) },
  { name: "flats-e", side: 1, x0: 4, x1: 15, floors: 4, wall: "plaster", tint: c(0.62, 0.6, 0.52) },
  { name: "tower", side: 1, x0: 15, x1: 26, floors: 6, wall: "mosaic", tint: c(0.5, 0.54, 0.56) },
  // Past the barriers, only to be seen.
  ...([-1, 1] as const).flatMap((end) => ([-1, 1] as const).flatMap((side) => [26, 38, 51].map((x, i): Plot => {
    const to = [38, 51, FAR][i]!, n = i * 4 + (end + 1) + (side + 1) / 2;
    return { name: `far${n}`, side, x0: end < 0 ? -to : x, x1: end < 0 ? -x : to, floors: 3 + ((n * 7) % 4), wall: n % 3 ? "plaster" : "mosaic", tint: [c(0.6, 0.58, 0.52), c(0.52, 0.56, 0.6), c(0.64, 0.55, 0.48)][n % 3]! };
  }))),
];

/** Each open shop's floor: its middle, its size, and the heading its door faces the street with. */
export const ROOMS: Record<Shop, { x: number; z: number; side: -1 | 1; width: number; depth: number; height: number }> = Object.fromEntries(
  PLOTS.filter((p) => p.shop).map((p) => [p.shop, { x: (p.x0 + p.x1) / 2, z: p.side * (FRONT + DEPTH / 2), side: p.side, width: p.x1 - p.x0 - 0.5, depth: DEPTH - 0.5, height: 3.3 }]),
) as never;

/** How far along its front a shop's door stands from the middle (`design`). */
export const DOOR_OFF = 2.3;
/** And, the other way, its window. */
export const WINDOW_OFF = 1.2;

/** A door's leaf: how it swings, closed at `yaw`. */
export interface DoorSpec { name: string; entity: Entity; yaw: number }

type Painted = "mosaic" | "paving" | "plaster" | "shutter" | "terrazzo" | "walltile" | "drawers" | "posters";
/** A material of one of the game's own textures, one repeat covering `metres`. */
export function painted(world: World, name: Painted, metres: number, more: Parameters<typeof og.render.standardMaterial>[1] = {}): Material {
  const repeat = { x: 1 / metres, y: 1 / metres };
  const orm = must(og.load.texture(world, `base/textures/${name}-orm`));
  return must(og.render.standardMaterial(world, {
    map: must(og.load.texture(world, `base/textures/${name}`)), mapRepeat: repeat,
    normalMap: must(og.load.texture(world, `base/textures/${name}-n`)), normalMapRepeat: repeat,
    roughnessMap: orm, metalnessMapRepeat: repeat, aoMap: orm, aoMapRepeat: repeat,
    ...more,
  }));
}

/** A material of the engine's own microstructures. */
export function surface(world: World, pattern: SurfacePattern, name: string, metres: number, color: Color, relief: number, more: Parameters<typeof og.render.standardMaterial>[1] = {}): Material {
  const s = must(og.procgen.surface({ pattern, side: 1024, size: { x: metres, y: metres }, relief, color, weathering: 0.4, seed: 7 }));
  const tex = (kind: "color" | "linear", rgba: Uint8Array, map: string) => must(og.load.imagePixels(world, `rain/${name}-${map}`, { width: s.side, height: s.side, rgba, kind })).texture;
  const repeat = { x: 1 / metres, y: 1 / metres };
  const orm = tex("linear", s.orm, "orm");
  return must(og.render.standardMaterial(world, {
    map: tex("color", s.albedo, "albedo"), mapRepeat: repeat, normalMap: tex("linear", s.normal, "normal"), normalMapRepeat: repeat,
    roughnessMap: orm, metalnessMap: orm, metalness: 1, metalnessMapRepeat: repeat, aoMap: orm, aoMapRepeat: repeat, ...more,
  }));
}

export interface Kit { wood: Material; darkWood: Material; steel: Material; black: Material; box(name: string, at: Vector3, size: Vector3, material: Material, layer?: number, quaternion?: Quaternion): Entity; glow(color: Color, strength: number): Material }
export function kit(world: World): Kit {
  /** A box whose texture runs in metres on every face, so no grain is stretched. */
  const boxes = new Map<string, Geometry>();
  const boxOf = (s: Vector3): Geometry => {
    const key = `${s.x} ${s.y} ${s.z}`;
    let g = boxes.get(key);
    if (g) return g;
    const positions: number[] = [], normals: number[] = [], uvs: number[] = [], indices: number[] = [];
    const [x, y, z] = [s.x / 2, s.y / 2, s.z / 2];
    // Each face: its normal, then its u axis; v is their cross product. The grain (v) runs along the longest side.
    for (const [n, u] of [[[1, 0, 0], [0, 0, -1]], [[-1, 0, 0], [0, 0, 1]], [[0, 1, 0], [1, 0, 0]], [[0, -1, 0], [1, 0, 0]], [[0, 0, 1], [1, 0, 0]], [[0, 0, -1], [-1, 0, 0]]] as const) {
      const v = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]] as const;
      const w = Math.abs(u[0] * x + u[1] * y + u[2] * z), h = Math.abs(v[0] * x + v[1] * y + v[2] * z), at = positions.length / 3;
      for (const [a, b] of [[-1, -1], [1, -1], [1, 1], [-1, 1]] as const) {
        positions.push((n[0] + a * u[0] + b * v[0]) * x, (n[1] + a * u[1] + b * v[1]) * y, (n[2] + a * u[2] + b * v[2]) * z);
        normals.push(...n);
        uvs.push(...(w > h ? [b * h, a * w] : [a * w, b * h]));
      }
      indices.push(at, at + 1, at + 2, at, at + 2, at + 3);
    }
    boxes.set(key, (g = must(og.render.bufferGeometry(world, { positions: new Float32Array(positions), normals: new Float32Array(normals), uvs: new Float32Array(uvs), indices: new Uint32Array(indices), physics: false }))));
    return g;
  };
  return {
    wood: surface(world, "wood", "wood", 1.2, c(0.2, 0.1, 0.045), 0.002, { weathering: 0, clearcoat: 0.35, clearcoatRoughness: 0.35 }),
    darkWood: surface(world, "wood", "dark-wood", 1.2, c(0.075, 0.032, 0.018), 0.002, { weathering: 0, clearcoat: 0.5, clearcoatRoughness: 0.28 }),
    steel: must(og.render.standardMaterial(world, { color: c(0.5, 0.5, 0.5), metalness: 1, roughness: 0.32 })),
    black: must(og.render.standardMaterial(world, { color: c(0.025, 0.026, 0.028), metalness: 0.4, roughness: 0.45 })),
    box(name, at, size, material, layer = LAYER_WORLD, quaternion) {
      const e = must(world.spawn({ name, position: at, ...(quaternion ? { quaternion } : {}) }));
      must(world.insert(e, og.Mesh, { geometry: boxOf(size), material, castShadow: true }));
      if (layer) must(world.insert(e, og.Collider, { shape: "box", size, layers: layer }));
      return e;
    },
    glow: (color, strength) => must(og.render.standardMaterial(world, { color: c(0.02, 0.02, 0.02), emissive: color, emissiveIntensity: strength, weathering: 0 })),
  };
}

/** What a building's front is made of, left to right from outside. */
function design(p: Plot): BuildingDesc {
  const z0 = p.side * FRONT, z1 = p.side * (FRONT + DEPTH);
  // The first edge is the front.
  const footprint = [{ x: p.x0, y: z0 }, { x: p.x1, y: z0 }, { x: p.x1, y: z1 }, { x: p.x0, y: z1 }];
  const frame = { frame: 0.06, frameDepth: 0.08, inset: 0.06, bar: 0.04, sill: null, lintel: null, canopy: null };
  const width = p.x1 - p.x0;
  const units = Math.max(2, Math.round(width / 3.2));
  return {
    footprint, seed: Math.round(p.x0 + 100), wall: 0.25,
    foundation: { level: "fixed", height: KERB, plinth: 0.02, depth: 0.4 },
    storeys: Array.from({ length: p.floors }, (_, i) => ({ height: i === 0 ? 3.6 : 3, inset: 0, slab: i === 0 ? 0 : 0.28 })),
    openings: [
      { width: 1.5, height: 1.5, sill: 0.95, rise: 0, kind: 1, depth: 0.14, dressing: { ...frame, fill: "glass", mullions: 1, transoms: 0, sill: { height: 0.08, projection: 0.1, overhang: 0.08 }, canopy: { height: 0.07, projection: 0.42, overhang: 0.12 } } },
      { width: 4.2, height: 2.15, sill: 0.55, rise: 0, kind: 2, depth: 0.1, dressing: { ...frame, fill: "glass", mullions: 2, transoms: 0 } },
      { width: 1.15, height: 2.45, sill: 0, rise: 0, kind: 3, depth: 0.1, dressing: { ...frame, fill: "leaf", mullions: 0, transoms: 0 } },
      { width: 2.5, height: 2.6, sill: 0.02, rise: 0, kind: 4, depth: 0.12, dressing: null },
    ],
    facades: [
      { parts: [{ size: "fill", length: 1, opening: null }] },
      { parts: [{ size: "repeat", length: 2.6, opening: 0 }] },
      { parts: [{ size: "fill", length: 0.4, opening: null }, { size: "abs", length: 4.6, opening: 1 }, { size: "abs", length: 1.6, opening: 2 }, { size: "fill", length: 0.4, opening: null }] },
      { parts: Array.from({ length: units }, () => ({ size: "fill" as const, length: 1, opening: 3 })) },
    ],
    uses: [
      { facade: 0, from: 0, to: 9, sides: "all" },
      { facade: 1, from: 1, to: 9, sides: "front" },
      { facade: p.shop ? 2 : 3, from: 0, to: 0, sides: "front" },
    ],
    roof: { kind: "flat", angle: 0, upper: 0, rise: 0, overhang: 0, thickness: 0.2, parapet: 0.9, coping: 0.08 },
    steps: { riser: 0, tread: 0.3, margin: 0 },
    courses: [
      { label: "band", from: 1, to: 1, bottom: -0.32, height: 0.34, projection: 0.09 },
      { label: "band", from: 2, to: 9, bottom: -0.2, height: 0.14, projection: 0.05 },
    ],
  };
}

/** The shops' doors, and the lips of the canopies that rain runs off. */
export function buildStreet(world: World, k: Kit): { doors: DoorSpec[]; lips: Vector3[] } {
  const lips: Vector3[] = [];
  const mesh = (name: string, geometry: Parameters<typeof og.render.bufferGeometry>[1], material: Material, solid = false): Entity => {
    const e = must(world.spawn({ name }));
    const g = must(og.render.bufferGeometry(world, { ...geometry, physics: solid }));
    must(world.insert(e, og.Mesh, { geometry: g, material, castShadow: true }));
    return e;
  };

  // The ground.
  const asphalt = surface(world, "asphalt", "asphalt", 2.4, c(0.05, 0.05, 0.053), 0.012, { stochastic: 1 });
  const paving = painted(world, "paving", 1.6, { color: c(0.62, 0.62, 0.64) });
  const kerb = surface(world, "concrete", "kerb", 1.5, c(0.2, 0.2, 0.195), 0.004);
  const slab = (name: string, x0: number, x1: number, z0: number, z1: number, y: number, material: Material) => {
    const [w, d] = [x1 - x0, z1 - z0];
    const e = must(world.spawn({ name, position: { x: (x0 + x1) / 2, y: 0, z: (z0 + z1) / 2 } }));
    // The street is cambered: water runs to the gutters.
    const n = 12, positions: number[] = [], uvs: number[] = [], indices: number[] = [];
    for (let i = 0; i <= n; i++) {
      const t = i / n, z = (t - 0.5) * d, h = y + (y === 0 ? 0.05 * (1 - (2 * t - 1) ** 2) - 0.03 : 0);
      positions.push(-w / 2, h, z, w / 2, h, z);
      uvs.push(0, t * d, w, t * d);
      if (i < n) indices.push(2 * i, 2 * i + 2, 2 * i + 1, 2 * i + 1, 2 * i + 2, 2 * i + 3);
    }
    must(world.insert(e, og.Mesh, { geometry: must(og.render.bufferGeometry(world, { positions: new Float32Array(positions), uvs: new Float32Array(uvs), indices: new Uint32Array(indices), physics: false })), material }));
    must(world.insert(e, og.Collider, { shape: "box", size: { x: w, y: 0.5, z: d }, offset: { x: 0, y: y - 0.25, z: 0 }, layers: LAYER_WORLD }));
  };
  slab("road", -FAR - 14, FAR + 14, -3, 3, 0, asphalt);
  for (const s of [-1, 1]) {
    slab(`pavement${s}`, -FAR, FAR, Math.min(s * 3.18, s * FRONT), Math.max(s * 3.18, s * FRONT), KERB, paving);
    k.box(`kerb${s}`, { x: 0, y: KERB / 2 - 0.05, z: s * 3.09 }, { x: FAR * 2, y: KERB + 0.1, z: 0.18 }, kerb);
  }

  // The buildings.
  const render = Object.fromEntries((["mosaic", "plaster"] as const).map((w) => [w, new Map<string, Material>()]));
  const glass = must(og.render.standardMaterial(world, { color: c(0.9, 0.95, 0.94), roughness: 0.03, transparent: true, opacity: 0.1, clearcoat: 1, clearcoatRoughness: 0.02, side: "double", weathering: 0 }));
  const frame = must(og.render.standardMaterial(world, { color: c(0.1, 0.13, 0.12), metalness: 0.6, roughness: 0.45 }));
  const shutter = painted(world, "shutter", 1.3, { metalness: 0.5, color: c(0.7, 0.72, 0.75) });
  const inside: Record<Shop, { wall: Material; floor: Material; door: Material }> = {
    noodle: { wall: painted(world, "walltile", 0.9, { weathering: 0 }), floor: painted(world, "terrazzo", 1.2, { weathering: 0, color: c(0.6, 0.58, 0.54) }), door: k.wood },
    pharmacy: { wall: painted(world, "plaster", 2.6, { weathering: 0, color: c(0.86, 0.95, 0.88) }), floor: painted(world, "terrazzo", 1.2, { weathering: 0, color: c(0.5, 0.56, 0.52) }), door: k.wood },
    pawn: { wall: painted(world, "plaster", 2.6, { weathering: 0, color: c(0.6, 0.45, 0.34) }), floor: k.darkWood, door: k.darkWood },
  };
  const ceiling = must(og.render.standardMaterial(world, { color: c(0.55, 0.53, 0.48), roughness: 0.95, weathering: 0 }));
  const windowMap = must(og.load.texture(world, "base/textures/windows"));
  const lit = must(og.render.standardMaterial(world, { color: c(0, 0, 0), emissive: c(1, 1, 1), emissiveMap: windowMap, emissiveIntensity: 0.0045, weathering: 0 }));
  const dark = must(og.render.standardMaterial(world, { map: windowMap, color: c(0.05, 0.06, 0.08), roughness: 0.5, weathering: 0 }));
  const doors: DoorSpec[] = [];

  for (const p of PLOTS) {
    const b = must(og.procgen.building(design(p)));
    let wall = render[p.wall]!.get(p.name);
    if (!wall) render[p.wall]!.set(p.name, (wall = painted(world, p.wall, p.wall === "mosaic" ? 1.15 : 3.4, { normalScale: p.wall === "mosaic" ? { x: 0.3, y: 0.3 } : { x: 1, y: 1 }, color: p.tint, stains: 0.6, grime: 0.7, grimeColor: c(0.03, 0.032, 0.026), grimeHeight: 1.2 })));
    const by: Record<string, Material> = {
      wall, reveal: wall, foundation: kerb, coping: kerb, roof: kerb, band: kerb, sill: kerb, canopy: kerb, lintel: kerb, frame, glass,
      interior: p.shop ? inside[p.shop].wall : ceiling, floor: p.shop ? inside[p.shop].floor : ceiling, ceiling,
    };
    for (const part of b.parts) mesh(`${p.name}/${part.label}`, part.mesh, by[part.label] ?? kerb);
    const near = Math.abs(p.x0 + p.x1) < HALF * 2;
    if (near) {
      const solid = must(world.spawn({ name: `${p.name}/solid` }));
      const shape = must(og.render.bufferGeometry(world, { positions: b.collision.positions, indices: b.collision.indices }));
      must(world.insert(solid, og.Collider, { shape: "trimesh", mesh: shape, layers: LAYER_WORLD }));
    }

    // Behind each upper window a room, lit or not; in each closed front a shutter.
    const quads = { lit: { positions: [] as number[], uvs: [] as number[], indices: [] as number[] }, dark: { positions: [] as number[], uvs: [] as number[], indices: [] as number[] }, shut: { positions: [] as number[], uvs: [] as number[], indices: [] as number[] } };
    b.pieces.forEach((piece, i) => {
      if (piece.kind !== 1 && piece.kind !== 4) return;
      const roll = (Math.imul(i + 3, 2654435761) ^ Math.imul(Math.round(p.x0 * 7) + 5, 40503)) >>> 0;
      const shut = piece.kind === 4;
      const q = shut ? quads.shut : roll % 100 < 42 ? quads.lit : quads.dark;
      const cell = (roll >>> 8) % 8, u0 = (cell % 4) / 4 + 0.008, v0 = Math.floor(cell / 4) / 2 + 0.02;
      const out = { x: math.sin(piece.yaw), z: math.cos(piece.yaw) }, back = shut ? 0 : 0.12;
      if (!shut && near && piece.position.y < 6) lips.push({ x: piece.position.x + out.x * 0.55, y: piece.position.y + piece.height, z: piece.position.z + out.z * 0.55 });
      const right = { x: out.z, z: -out.x }, n = q.positions.length / 3;
      for (const [a, h] of [[-0.5, 0], [0.5, 0], [0.5, 1], [-0.5, 1]] as const) {
        q.positions.push(piece.position.x + right.x * a * piece.width - out.x * back, piece.position.y + h * piece.height, piece.position.z + right.z * a * piece.width - out.z * back);
        if (shut) q.uvs.push(a * piece.width, -h * piece.height);
        else q.uvs.push(u0 + (a + 0.5) * 0.234, v0 + (1 - h) * 0.46);
      }
      q.indices.push(n, n + 1, n + 2, n, n + 2, n + 3);
    });
    for (const [name, q] of Object.entries(quads)) {
      if (!q.indices.length) continue;
      mesh(`${p.name}/${name}`, { positions: new Float32Array(q.positions), uvs: new Float32Array(q.uvs), indices: new Uint32Array(q.indices) }, name === "lit" ? lit : name === "dark" ? dark : shutter);
      if (name === "shut" && near) {
        const e = must(world.spawn({ name: `${p.name}/shut-solid`, position: { x: (p.x0 + p.x1) / 2, y: 1.4, z: p.side * (FRONT + 0.25) } }));
        must(world.insert(e, og.Collider, { shape: "box", size: { x: p.x1 - p.x0, y: 2.8, z: 0.1 }, layers: LAYER_WORLD }));
      }
    }

    // The shops' doors, which the player opens.
    for (const d of b.doors) {
      if (!d.leaf || !p.shop) continue;
      const leaf = d.leaf;
      const e = must(world.spawn({ name: `door/${p.shop}`, position: leaf.position, quaternion: og.transform.fromHeading(leaf.yaw) }));
      must(world.insert(e, og.Mesh, { geometry: must(og.render.bufferGeometry(world, { ...leaf.mesh, physics: false })), material: inside[p.shop].door, castShadow: true }));
      must(world.insert(e, og.RigidBody, { kind: "kinematic" }));
      must(world.insert(e, og.Collider, { shape: "box", size: { x: leaf.width, y: leaf.height, z: leaf.thickness }, offset: { x: leaf.width / 2, y: leaf.height / 2, z: 0 }, layers: LAYER_WORLD }));
      must(world.insert(e, og.Interactable, {}));
      must(world.insert(e, og.Door, {}));
      const handle = k.box(`door/${p.shop}/handle`, { x: leaf.width - 0.1, y: 1.05, z: 0 }, { x: 0.03, y: 0.32, z: leaf.thickness + 0.1 }, k.steel, 0);
      must(world.insert(handle, og.Parent, { entity: e }));
      doors.push({ name: p.shop, entity: e, yaw: leaf.yaw });
    }
  }

  return { doors, lips };
}
