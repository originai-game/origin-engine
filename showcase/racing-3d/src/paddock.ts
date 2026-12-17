// Non-colliding course dressing. Batch the paint by colour and drape each
// corner over the finished terrain, including the dip through the ford.
import { og, quat, type Entity, type World } from "@origingame/engine";
import { Course, along } from "./course.ts";
import { ROAD, START } from "../lib/circuit.ts";
import { groundAt } from "./hills.ts";
import { must, named } from "./must.ts";

/** Build a double-sided tapered rally feather flag geometry in local XY (mast at x=0, sail extending +X). */
function featherSailGeometry(world: World, y0: number, y1: number, widthAt: (t: number) => number) {
  const segs = 10;
  const positions: number[] = [];
  const normals: number[] = [];
  const indices: number[] = [];
  for (const side of [1, -1]) {
    const base = positions.length / 3;
    for (let i = 0; i <= segs; i++) {
      const t = i / segs;
      const y = y0 + (y1 - y0) * t;
      const w = widthAt(t);
      const z = side * 0.012;
      positions.push(0.03, y, z, 0.03 + w, y, z);
      normals.push(0, 0, side, 0, 0, side);
    }
    for (let i = 0; i < segs; i++) {
      const a = base + i * 2;
      const b = a + 1;
      const c = a + 2;
      const d = a + 3;
      if (side > 0) indices.push(a, b, d, a, d, c);
      else indices.push(a, d, b, a, c, d);
    }
  }
  return must(og.render.bufferGeometry(world, {
    positions: new Float32Array(positions),
    normals: new Float32Array(normals),
    indices: new Uint32Array(indices),
  }));
}

export function dressRoad(world: World, circuit?: Entity): void {
  if (circuit) must(world.despawn(named(world, "practice")));
  const parent = circuit ?? must(world.spawn({ name: "practice" }));
  const course = circuit ? must(world.resource(Course)) : null;
  const length = course ? course.length : ROAD.z1 - ROAD.z0;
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
  const trussMat = must(og.render.standardMaterial(world, { color: { r: 0.34, g: 0.38, b: 0.43 }, metalness: 0.72, roughness: 0.34 }));
  const batches = paints.map(() => ({ metres: [] as number[], offsets: [] as number[] }));
  function stripe(ink: number, from: number, to: number, l: number, r: number) {
    const batch = batches[ink]!;
    batch.metres.push(from, to, to, from);
    batch.offsets.push(l, l, r, r);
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
  const data = must(world.get(named(world, "hills"), og.Terrain)).data;
  batches.forEach(({ metres, offsets }, ink) => {
    const line = course ? must(og.path.sampleMany(world, course.line, Float32Array.from(metres, m => ((m / length) % 1 + 1) % 1))) : null;
    const xz = new Float32Array(metres.length * 2);
    for (let i = 0; i < metres.length; i++) {
      const offset = offsets[i]!;
      xz[2 * i] = line ? line.positions[3 * i]! + line.tangents[3 * i + 2]! * offset : START.x + offset;
      xz[2 * i + 1] = line ? line.positions[3 * i + 2]! - line.tangents[3 * i]! * offset : ROAD.z0 + metres[i]!;
    }
    const { heights } = must(og.terrain.samplePoints(world, { data, xz }));
    const positions = new Float32Array(metres.length * 3);
    for (let i = 0; i < metres.length; i++) {
      positions[3 * i] = xz[2 * i]!;
      positions[3 * i + 1] = heights[i]! + 0.034;
      positions[3 * i + 2] = xz[2 * i + 1]!;
    }
    const indices = [];
    const normals = [];
    for (let i = 0; i < metres.length; i += 4) {
      indices.push(i, i + 1, i + 2, i, i + 2, i + 3);
      normals.push(0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0);
    }
    const geometry = must(og.render.bufferGeometry(world, { positions, normals: new Float32Array(normals), indices: new Uint32Array(indices) }));
    must(world.insert(must(world.spawn({ parent })), og.Mesh, { geometry, material: paints[ink]!, receiveShadow: true }));
  });

  const box = must(og.render.boxGeometry(world, {}));
  function block(root: Entity, ink: number, x: number, y: number, z: number, w: number, h: number, d: number) {
    const part = must(world.spawn({ parent: root, position: { x, y, z }, scale: { x: w, y: h, z: d } }));
    must(world.insert(part, og.Mesh, { geometry: box, material: paints[ink]!, castShadow: true }));
  }

  // Tapered rally feather banners on slim carbon masts with compact weighted bases.
  const sailMain = featherSailGeometry(world, 0.95, 4.15, (t) => 0.78 * Math.pow(1 - t * 0.86, 0.72));
  const sailBand = featherSailGeometry(world, 1.85, 2.28, (t) => 0.72 * Math.pow(1 - (0.3 + t * 0.14) * 0.86, 0.72) + 0.01);
  for (const m of circuit ? [12, 23, 44, 98, 109, 158, 214] : [6, 13, 24, 35]) {
    for (const s of [-1, 1]) {
      const flag = must(world.spawn({
        parent,
        position: point(m, s * (edge + 2.75)),
        quaternion: quat.multiply(at(m).quaternion, og.transform.fromHeading(s < 0 ? Math.PI : 0)),
      }));
      block(flag, 2, 0, 2.1, 0, 0.055, 4.2, 0.055);
      block(flag, 2, 0, 0.08, 0, 0.42, 0.16, 0.42);
      const main = must(world.spawn({ parent: flag }));
      must(world.insert(main, og.Mesh, { geometry: sailMain, material: paints[3]!, castShadow: true }));
      const band = must(world.spawn({ parent: flag, position: { x: 0, y: 0, z: 0 }, scale: { x: 1, y: 1, z: 1.35 } }));
      must(world.insert(band, og.Mesh, { geometry: sailBand, material: paints[2]! }));
    }
  }

  // Non-colliding motorsport safety barriers, corner chevrons, and grandstands.
  const guardrail = must(og.load.gltf(world, "base/models/guardrail"));
  const tireBarrier = must(og.load.gltf(world, "base/models/tire-barrier"));
  const chevron = must(og.load.gltf(world, "base/models/chevron-sign"));
  const grandstand = must(og.load.gltf(world, "base/models/grandstand"));

  function place(asset: typeof guardrail, m: number, offset: number, yaw: number, sink = 0.04) {
    const pos = point(m, offset);
    pos.y -= sink;
    const orientation = quat.multiply(at(m).quaternion, og.transform.fromHeading(yaw));
    must(world.instantiate(asset, { parent, position: pos, quaternion: orientation }));
  }

  if (circuit) {
    // Start/finish straight steel guardrails (both sides, clear of cam/start at m≈226 and gate-0 posts at ±8 m).
    for (const m of [6, 9.85, 13.7, 17.55, 21.4, 25.25, 29.1]) {
      for (const s of [-1, 1]) place(guardrail, m, s * (edge + 1.55), -s * Math.PI * 0.5);
    }
    // Circuit turns clockwise (+1 is outside of turns, -1 is inside):
    // tunnel approach outside rail (keep m<46 clear for destructible barrier run-off),
    // post-tunnel outside sweep, back-straight infield (stops before GATE_AT=150),
    // and final bend infield rail framing the grandstand and finish straight.
    for (const m of [46, 49.85, 53.7]) place(guardrail, m, edge + 1.55, -Math.PI * 0.5);
    for (const m of [88, 91.85, 95.7, 99.55, 103.4]) place(guardrail, m, edge + 1.55, -Math.PI * 0.5);
    for (const m of [134, 137.85, 141.7]) place(guardrail, m, -(edge + 1.55), Math.PI * 0.5);
    for (const m of [194, 197.85, 201.7, 205.55, 209.4]) place(guardrail, m, -(edge + 1.55), Math.PI * 0.5);

    // Tire barrier stacks on corner braking zones (hairpin outside stands well behind CONES_AT=118 at +3.2 m).
    for (const m of [57.2, 59.5]) place(tireBarrier, m, edge + 1.85, -Math.PI * 0.5);
    for (const m of [115, 117.3, 119.6, 121.9, 124.2]) place(tireBarrier, m, edge + 2.8, -Math.PI * 0.5);
    for (const m of [188.5, 190.8]) place(tireBarrier, m, -(edge + 1.9), Math.PI * 0.5);

    // Reflective corner chevrons on the outside (+1) of right-hand curves facing oncoming traffic.
    for (const m of [38, 43, 200, 208]) {
      place(chevron, m, edge + 2.55, Math.PI + 0.25);
    }
    for (const m of [116, 121, 126]) {
      place(chevron, m, edge + 3.6, Math.PI + 0.25);
    }

    // Spectator grandstands overlooking the start/finish straight and final turn.
    place(grandstand, 18, -(edge + 7.4), Math.PI * 0.5, 0.12);
    place(grandstand, 204, -(edge + 7.8), Math.PI * 0.5, 0.12);
  } else {
    // Free-drive pit straight dressing: guardrails, tire stack, and grandstand clear of the start bridge (m=21).
    for (const m of [4, 7.85, 11.7, 15.55, 25, 28.85, 32.7, 36.55]) {
      for (const s of [-1, 1]) place(guardrail, m, s * (edge + 1.55), -s * Math.PI * 0.5);
    }
    for (const m of [14, 16.5]) place(tireBarrier, m, -(edge + 2.65), Math.PI * 0.5);
    place(grandstand, 30.5, -(edge + 7.6), Math.PI * 0.5, 0.12);

    const bridge = must(world.spawn({ parent, position: point(21, 0) }));
    const strutPos = og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, 0.68);
    const strutNeg = og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -0.68);
    for (const s of [-1, 1]) {
      for (const z of [-0.26, 0.26]) {
        const col = must(world.spawn({ parent: bridge, position: { x: 6 * s, y: 2.65, z }, scale: { x: 0.16, y: 5.3, z: 0.16 } }));
        must(world.insert(col, og.Mesh, { geometry: box, material: trussMat, castShadow: true }));
      }
      block(bridge, 2, 6 * s, 0.55, 0, 0.58, 1.1, 0.84);
      block(bridge, 3, 6 * s, 1.25, 0, 0.62, 0.32, 0.88);
      for (let k = 0; k < 5; k++) {
        const brace = must(world.spawn({
          parent: bridge,
          position: { x: 6 * s, y: 1.7 + k * 0.68, z: 0 },
          quaternion: k % 2 === 0 ? strutPos : strutNeg,
          scale: { x: 0.08, y: 0.08, z: 0.76 },
        }));
        must(world.insert(brace, og.Mesh, { geometry: box, material: trussMat, castShadow: true }));
      }
      for (let i = 0; i < 5; i++) for (let j = 0; j < 2; j++) {
        if ((i + j) % 2 === 0) block(bridge, 0, (3.5 + i * 0.55) * s, 4.73 + j * 0.55, -0.35, 0.55, 0.55, 0.05);
      }
    }
    block(bridge, 2, 0, 5, 0, 13, 1.05, 0.58);
    block(bridge, 3, 0, 5.58, 0, 13, 0.12, 0.64);
    const topChord = must(world.spawn({ parent: bridge, position: { x: 0, y: 5.95, z: 0 }, scale: { x: 13.2, y: 0.12, z: 0.58 } }));
    must(world.insert(topChord, og.Mesh, { geometry: box, material: trussMat, castShadow: true }));
    for (let x = -5.6; x <= 5.6; x += 1.4) {
      const v = must(world.spawn({ parent: bridge, position: { x, y: 5.78, z: 0 }, scale: { x: 0.09, y: 0.34, z: 0.5 } }));
      must(world.insert(v, og.Mesh, { geometry: box, material: trussMat, castShadow: true }));
    }
    for (let i = -2; i <= 2; i++) block(bridge, 3, i * 0.8, 5, -0.35, 0.46, 0.46, 0.1);
  }
}
