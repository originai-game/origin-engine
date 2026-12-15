// Non-colliding course dressing. Batch the paint by colour and drape each
// corner over the finished terrain, including the dip through the ford.
import { og, type Entity, type World } from "@origingame/engine";
import { Course, along } from "./course.ts";
import { ROAD, START } from "../lib/circuit.ts";
import { groundAt } from "./hills.ts";
import { must, named } from "./must.ts";

export function dressRoad(world: World, circuit?: Entity): void {
  if (circuit) must(world.despawn(named(world, "practice")));
  const parent = circuit ?? must(world.spawn({ name: "practice" }));
  const length = circuit ? must(world.resource(Course)).length : ROAD.z1 - ROAD.z0;
  const edge = circuit ? 3.1 : 4.4;
  const at = (m: number) => circuit ? along(world, m) : {
    position: { x: START.x, z: ROAD.z0 + m }, left: { x: 1, z: 0 }, quaternion: og.transform.fromHeading(0),
  };
  function point(m: number, offset: number) {
    const { position, left } = at(m);
    const x = position.x + left.x * offset;
    const z = position.z + left.z * offset;
    return { x, y: groundAt(world, x, z), z };
  }
  const colours = [
    { r: 0.94, g: 0.95, b: 0.91 }, { r: 0.92, g: 0.035, b: 0.012 },
    { r: 0.025, g: 0.036, b: 0.055 }, { r: 1, g: 0.53, b: 0.018 },
  ];
  const paints = colours.map((color) => must(og.render.standardMaterial(world, { color, roughness: 0.65 })));
  const batches = paints.map(() => [] as number[]);
  function stripe(ink: number, from: number, to: number, l: number, r: number) {
    const vertices = batches[ink]!;
    for (const p of [point(from, l), point(to, l), point(to, r), point(from, r)]) vertices.push(p.x, p.y + 0.034, p.z);
  }
  const count = 2 * Math.round(length / 4);
  for (let i = 0; i < count * 3; i++) {
    const a = length * i / (count * 3);
    const b = length * (i + 1) / (count * 3);
    for (const side of [-1, 1]) {
      const x = side * edge;
      stripe(0, a, b, x - 0.08, x + 0.08);
      const shoulder = x + side * 0.48;
      stripe(Math.floor(i / 3) % 2, a, b, shoulder - 0.32, shoulder + 0.32);
    }
    if (i % 9 < 3 && a > (circuit ? 2 : 14) && b < length - 2) stripe(3, a, b, -0.06, 0.06);
  }
  const line = circuit ? 0 : START.z - ROAD.z0 + 6;
  const tiles = 2 * Math.round(edge / 0.4);
  const size = 2 * edge / tiles;
  for (let i = 0; i < tiles; i++) {
    const x = i * size - edge;
    for (let j = -1; j <= 1; j++) stripe((i + j + 1) % 2 * 2, line + j * size, line + (j + 1) * size, x, x + size);
  }
  batches.forEach((vertices, ink) => {
    const indices = [];
    const normals = [];
    for (let i = 0; i < vertices.length / 3; i += 4) {
      indices.push(i, i + 1, i + 2, i, i + 2, i + 3);
      normals.push(0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0);
    }
    const geometry = must(og.render.bufferGeometry(world, { positions: new Float32Array(vertices), normals: new Float32Array(normals), indices: new Uint32Array(indices) }));
    must(world.insert(must(world.spawn({ parent })), og.Mesh, { geometry, material: paints[ink]!, receiveShadow: true }));
  });

  const box = must(og.render.boxGeometry(world, {}));
  function block(root: Entity, ink: number, x: number, y: number, z: number, w: number, h: number, d: number) {
    const part = must(world.spawn({ parent: root, position: { x, y, z }, scale: { x: w, y: h, z: d } }));
    must(world.insert(part, og.Mesh, { geometry: box, material: paints[ink]!, castShadow: true }));
  }
  for (const m of circuit ? [12, 23, 44, 98, 109, 158, 194] : [6, 13, 25, 33]) {
    for (const s of [-1, 1]) {
      const flag = must(world.spawn({ parent, position: point(m, s * (edge + 2.5)), quaternion: at(m).quaternion }));
      block(flag, 2, 0, 2.3, 0, 0.09, 4.6, 0.09);
      block(flag, 3, s * 0.52, 3.1, 0, 1, 3, 0.055);
      for (const y of [2.05, 2.39]) block(flag, 2, s * 0.52, y, 0, 1, 0.18, 0.07);
      block(flag, 2, 0, 0.42, 0, 0.58, 0.84, 0.58);
    }
  }
  if (!circuit) {
    const bridge = must(world.spawn({ parent, position: point(21, 0) }));
    for (const s of [-1, 1]) {
      block(bridge, 2, 6 * s, 2.5, 0, 0.6, 5, 0.65);
      block(bridge, 3, 6 * s, 1, 0, 0.68, 2, 0.7);
      for (let i = 0; i < 5; i++) for (let j = 0; j < 2; j++) {
        if ((i + j) % 2 === 0) block(bridge, 0, (3.5 + i * 0.55) * s, 4.73 + j * 0.55, -0.35, 0.55, 0.55, 0.05);
      }
    }
    block(bridge, 2, 0, 5, 0, 13, 1.15, 0.65);
    block(bridge, 3, 0, 5.62, 0, 13, 0.14, 0.69);
    for (let i = -2; i <= 2; i++) block(bridge, 3, i * 0.8, 5, -0.35, 0.46, 0.46, 0.1);
  }
}
