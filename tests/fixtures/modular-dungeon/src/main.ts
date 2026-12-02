// A two-level dungeon from og.procgen.modular: two og.procgen.bsp levels
// stacked, joined by a flight where a room lies over a room, shelled as
// textured stone with a trimesh collider. The kit's pieces are the game's:
// torches on some room walls (a bracket and a warm light), pillars at the
// rooms' outer corners and lintels over the doorways. Three views, 120
// ticks each: the lower room at the flight's foot, along the flight, the
// upper level.
//
//   og run tests/fixtures/modular-dungeon --headless --commands "1.6:screenshot;3.6:screenshot;5.6:screenshot;5.8:quit"
import { og, math, defineSystem } from "@origingame/engine";
import type { Material, ModularPiece, Vector3, World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

const W = 48;
const D = 32;
const SIZE = 2;
const STOREY = 3.6;
const ROOM = 1;
const CORRIDOR = 2;
const STAIRS = 9;
const enum Kind { Torch, Pillar, Lintel }

/** The two levels and the flight's foot (its first room cell with a room ahead and a room above). */
function grid(): { cells: Uint8Array; foot: { x: number; z: number } } {
  const lower = must(og.procgen.bsp({ seed: 3, width: W, height: D, minRoom: 4, maxRoom: 10, corridor: 2, loops: 0.2 }));
  const upper = must(og.procgen.bsp({ seed: 11, width: W, height: D, minRoom: 4, maxRoom: 10, corridor: 2, loops: 0.2 }));
  const cells = new Uint8Array(W * D * 2);
  cells.set(lower.cells, 0);
  cells.set(upper.cells, W * D);
  // A flight two cells long, in a room on both levels, rising along +z.
  for (let i = 0; i + 2 * W < W * D; i++) {
    if ([i, i + W, i + 2 * W].every((j) => lower.cells[j] === ROOM && upper.cells[j] === ROOM)) {
      cells[i] = STAIRS;
      cells[i + W] = STAIRS;
      return { cells, foot: { x: i % W, z: Math.floor(i / W) } };
    }
  }
  throw new Error("no room lies over a room");
}

const { cells, foot } = grid();
const kit = must(og.procgen.modular({
  seed: 7, width: W, depth: D, levels: 2, cells, turns: new Uint8Array(0), size: SIZE, storey: STOREY,
  space: [ROOM, CORRIDOR], stairs: [STAIRS],
  rules: [
    // Every room wall draws a torch; the game lights a share of them.
    { at: "wall", inside: [ROOM], outside: [], pieces: [{ kind: Kind.Torch, weight: 1 }] },
    { at: "cornerOut", inside: [ROOM, CORRIDOR], outside: [], pieces: [{ kind: Kind.Pillar, weight: 1 }] },
    { at: "threshold", inside: [ROOM], outside: [CORRIDOR], pieces: [{ kind: Kind.Lintel, weight: 1 }] },
  ],
  shell: { slab: 0.4, riser: 0.18 },
}));

/** The metres one texture covers, by shell label. */
const TILE: Record<string, number> = { floor: 2, stairs: 1.6, wall: 1.6, ceiling: 1.6, cap: 1.6 };

function build(world: World): void {
  const tex = (id: string) => must(og.load.texture(world, `base/textures/${id}`));
  const flag = must(og.render.standardMaterial(world, { map: tex("flagstone"), normalMap: tex("flagstone-n"), roughness: 0.85 }));
  const wall = must(og.render.standardMaterial(world, { map: tex("wall"), normalMap: tex("wall-n"), roughness: 0.9, color: { r: 0.8, g: 0.76, b: 0.7 } }));
  const ceiling = must(og.render.standardMaterial(world, { map: tex("wall"), normalMap: tex("wall-n"), roughness: 0.95, color: { r: 0.45, g: 0.42, b: 0.4 } }));
  const material: Record<string, Material> = { floor: flag, stairs: wall, wall, ceiling, cap: ceiling };
  for (const part of kit.parts) {
    const k = 1 / (TILE[part.label] ?? 2);
    const geometry = must(og.render.bufferGeometry(world, {
      positions: part.mesh.positions, normals: part.mesh.normals, indices: part.mesh.indices,
      uvs: part.mesh.uvs.map((v) => v * k),
    }));
    const e = must(world.spawn({ name: `dungeon-${part.label}` }));
    must(world.insert(e, og.Mesh, { geometry, material: material[part.label] ?? wall, castShadow: true, receiveShadow: true }));
  }
  const solid = must(og.render.bufferGeometry(world, { positions: kit.collision.positions, indices: kit.collision.indices, physics: true }));
  must(world.insert(must(world.spawn({ name: "dungeon-collision" })), og.Collider, { shape: "trimesh", mesh: solid }));

  const box = (w: number, h: number, d: number) => must(og.render.boxGeometry(world, { width: w, height: h, depth: d }));
  const iron = must(og.render.standardMaterial(world, { color: { r: 0.08, g: 0.07, b: 0.06 }, roughness: 0.5, metalness: 0.8 }));
  const flame = must(og.render.standardMaterial(world, { color: { r: 1, g: 0.6, b: 0.2 }, emissive: { r: 1, g: 0.55, b: 0.15 }, emissiveIntensity: 8 }));
  const bracket = box(0.08, 0.35, 0.25);
  const cup = box(0.14, 0.12, 0.14);
  const pillar = box(0.5, STOREY - 0.4, 0.5);
  const lintel = box(SIZE, 0.35, 0.45);
  const place = (p: ModularPiece, name: string, at: Vector3, geometry: ReturnType<typeof box>, m: Material) => {
    const e = must(world.spawn({ name, position: at, quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, p.yaw) }));
    must(world.insert(e, og.Mesh, { geometry, material: m, castShadow: true }));
    return e;
  };
  let torches = 0;
  for (const [i, p] of kit.pieces.entries()) {
    const { x, y, z } = p.position;
    // The piece's +z faces its space: a wall piece's into its room.
    const out = { x: math.sin(p.yaw), z: math.cos(p.yaw) };
    if (p.kind === Kind.Torch) {
      // Every fourth torch the kit draws, so rooms are lit, not floodlit.
      if (torches++ % 4 !== 0) continue;
      const at = { x: x + out.x * 0.15, y: y + 1.9, z: z + out.z * 0.15 };
      place(p, `torch-${i}`, at, bracket, iron);
      place(p, `flame-${i}`, { x: at.x + out.x * 0.12, y: at.y + 0.2, z: at.z + out.z * 0.12 }, cup, flame);
      const light = must(world.spawn({ name: `torch-light-${i}`, position: { x: at.x + out.x * 0.4, y: at.y + 0.35, z: at.z + out.z * 0.4 } }));
      must(world.insert(light, og.PointLight, { intensity: 18, distance: 12, color: { r: 1, g: 0.62, b: 0.32 } }));
    } else if (p.kind === Kind.Pillar) {
      place(p, `pillar-${i}`, { x, y: y + (STOREY - 0.4) / 2, z }, pillar, wall);
    } else if (p.kind === Kind.Lintel) {
      place(p, `lintel-${i}`, { x, y: y + 2.4, z }, lintel, wall);
    }
  }
  // A dark interior lit by its torches: no sky, a trace of ambient and a
  // fixed exposure (auto exposure would lift the dark to mid-grey).
  const settings = must(world.resource(og.RenderSettings));
  settings.sky = false;
  must(world.resource(og.Environment)).intensity = 0.04;
  settings.autoExposure = false;
  settings.exposure = 1;
}

/** Whether level `l`'s cell (x, z) is space. */
const open = (l: number, x: number, z: number) =>
  x >= 0 && z >= 0 && x < W && z < D && cells[(l * D + z) * W + x] !== 0;
/** The farthest of up to `n` space cells from (x, z) along dz on level `l`. */
const back = (l: number, x: number, z: number, dz: number, n: number) => {
  let k = 0;
  while (k < n && open(l, x, z + dz * (k + 1))) k++;
  return z + dz * k;
};
const at = (x: number, y: number, z: number): Vector3 => ({ x: (x + 0.5) * SIZE, y, z: (z + 0.5) * SIZE });
/** The farthest of up to `n` space cells from (x, z) along dx on level `l`. */
const aside = (l: number, x: number, z: number, dx: number, n: number) => {
  let k = 0;
  while (k < n && open(l, x + dx * (k + 1), z)) k++;
  return k;
};
// Beside the flight, as far into the room as it goes on either side.
const [left, right] = [aside(0, foot.x, foot.z + 1, -1, 6), aside(0, foot.x, foot.z + 1, 1, 6)];
const side = right >= left ? right : -left;
const highEye = back(1, foot.x, foot.z + 2, 1, 4);
const VIEWS = [
  { eye: at(foot.x + side, 1.7, foot.z + 1.4), at: at(foot.x, 1.6, foot.z + 0.6), name: "lower room" },
  { eye: at(foot.x, 1.7, foot.z - 0.6), at: at(foot.x, STOREY + 1.2, foot.z + 3), name: "up the flight" },
  { eye: at(foot.x, STOREY + 1.7, highEye), at: at(foot.x, STOREY + 0.6, foot.z), name: "upper level" },
] as const;

const view = defineSystem("View", { writes: [og.Camera] }, (_query, time, world) => {
  const camera = must(world.resource(og.Camera));
  const v = VIEWS[Math.min(VIEWS.length - 1, Math.floor(time.tick / 120))]!;
  camera.position = v.eye;
  camera.quaternion = og.transform.lookAt(v.eye, v.at);
  og.assert.reachable(v.name);
});

export default og.game({ systems: [view], start: build });
