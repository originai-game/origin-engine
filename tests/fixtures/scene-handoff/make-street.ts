// Writes assets/models/street.glb, the art a Blender handoff exports for a
// grey-box street: a parent empty per group, nodes rotated and scaled
// non-uniformly under them, one post mesh placed by six nodes, a punctual
// lamp (KHR_lights_punctual) under the first post, and an anchor empty the
// engine does not read (anchors travel in the scene). Pinned in og-assets.json:
//
//   bun tests/fixtures/scene-handoff/make-street.ts && bun scripts/assets.ts pin tests/fixtures/scene-handoff assets/models/street.glb
import { join } from "node:path";
import { Gltf, FACES, bounds } from "../../../scripts/gltf.ts";

const FLOAT = 5126,
  UINT = 5125,
  ARRAY = 34962,
  ELEMENTS = 34963;
const g = new Gltf();

/** A box of `size` about `centre`, 24 vertices with normals and UVs. */
function box(size: number[], centre: number[] = [0, 0, 0]) {
  const pos: number[] = [],
    nrm: number[] = [],
    uv: number[] = [],
    idx: number[] = [];
  for (const [n, u, v] of FACES) {
    const base = pos.length / 3;
    for (const [a, b] of [
      [-1, -1],
      [1, -1],
      [1, 1],
      [-1, 1],
    ]) {
      for (let k = 0; k < 3; k++) pos.push(centre[k]! + (size[k]! / 2) * (n![k]! + a! * u![k]! + b! * v![k]!));
      nrm.push(...n!);
      uv.push((a! + 1) / 2, (b! + 1) / 2);
    }
    idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
  }
  return {
    attributes: {
      POSITION: g.add(pos, "f", pos.length / 3, FLOAT, "VEC3", bounds(pos), ARRAY),
      NORMAL: g.add(nrm, "f", nrm.length / 3, FLOAT, "VEC3", null, ARRAY),
      TEXCOORD_0: g.add(uv, "f", uv.length / 2, FLOAT, "VEC2", null, ARRAY),
    },
    indices: g.add(idx, "I", idx.length, UINT, "SCALAR", null, ELEMENTS),
  };
}

const material = (name: string, color: number[], metallic: number, roughness: number) => ({
  name,
  pbrMetallicRoughness: { baseColorFactor: [...color, 1], metallicFactor: metallic, roughnessFactor: roughness },
});
const materials = [
  material("Asphalt", [0.16, 0.16, 0.17], 0, 0.9),
  material("Plaster", [0.74, 0.66, 0.56], 0, 0.8),
  material("Metal", [0.2, 0.2, 0.22], 0.8, 0.4),
  material("Timber", [0.5, 0.33, 0.2], 0, 0.7),
];
const meshes = [
  { name: "Ground", primitives: [{ ...box([40, 0.2, 80]), material: 0 }] },
  { name: "Block", primitives: [{ ...box([1, 1, 1], [0, 0.5, 0]), material: 1 }] },
  { name: "Post", primitives: [{ ...box([0.16, 4, 0.16], [0, 2, 0]), material: 2 }] },
  { name: "Ramp", primitives: [{ ...box([4, 0.4, 6]), material: 3 }] },
];
// Rotation about y (or x) by degrees, as a glTF quaternion.
const turnY = (deg: number) => [0, Math.sin((deg * Math.PI) / 360), 0, Math.cos((deg * Math.PI) / 360)];
const turnX = (deg: number) => [Math.sin((deg * Math.PI) / 360), 0, 0, Math.cos((deg * Math.PI) / 360)];

const nodes: Record<string, unknown>[] = [];
const node = (n: Record<string, unknown>) => nodes.push(n) - 1;
// Ground slab, its top at y 0.
const ground = node({ name: "Ground", mesh: 0, translation: [0, -0.1, 0] });
// Buildings along both kerbs, under a group empty moved 2 m along z.
const blocks = [
  [-13, -24, 6, 7, 10, 0],
  [-13, -8, 6, 11, 8, 0],
  [-13.5, 10, 7, 6, 12, 8],
  [13, -20, 6, 9, 14, 0],
  [13.5, 2, 7, 13, 9, -10],
  [13, 22, 6, 5, 10, 0],
].map(([x, z, w, h, d, deg], i) => node({ name: `Block.00${i + 1}`, mesh: 1, translation: [x, 0, z], rotation: turnY(deg!), scale: [w, h, d] }));
const buildings = node({ name: "Buildings", translation: [0, 0, 2], children: blocks });
// Six posts share one mesh; the first carries the lamp a little under its top.
const lamp = node({ name: "Lamp", translation: [0, 3.7, 0.4], extensions: { KHR_lights_punctual: { light: 0 } } });
const posts = [-30, -18, -6, 6, 18, 30].map((z, i) => node({ name: `Post.00${i}`, mesh: 2, translation: [i % 2 ? 7.5 : -7.5, 0, z], ...(i === 0 ? { children: [lamp] } : {}) }));
const postGroup = node({ name: "Posts", children: posts });
// The jump: a timber ramp rising towards -z, tilted 15 degrees.
const ramp = node({ name: "Ramp", mesh: 3, translation: [0, 0.6, 12], rotation: turnX(15) });
// What Blender exports for an empty; the engine draws nothing for it.
const anchor = node({ name: "Anchor_Spawn", translation: [0, 0, 30] });
const root = node({ name: "Street", children: [ground, buildings, postGroup, ramp, anchor] });

const bytes = g.write(join(import.meta.dir, "assets/models/street.glb"), {
  asset: { version: "2.0", generator: "origin-engine scene-handoff fixture" },
  extensionsUsed: ["KHR_lights_punctual"],
  extensions: { KHR_lights_punctual: { lights: [{ name: "Lamp", type: "point", color: [1, 0.78, 0.5], intensity: 60, range: 14 }] } },
  scene: 0,
  scenes: [{ name: "Scene", nodes: [root] }],
  nodes,
  meshes,
  materials,
});
console.log(`street.glb: ${bytes} bytes, ${nodes.length} nodes`);
