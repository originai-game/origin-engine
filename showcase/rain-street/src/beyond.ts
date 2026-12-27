// What lies past the barriers and overhead: the cross street that closes the
// view, the city's lit windows over it in the rain, the wires, and what the
// street keeps on its pavements.
import { math, og, type Color, type Material, type Vector3, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { FAR, FRONT, HALF, KERB, LAYER_WORLD, type Kit } from "./street.ts";

const c = (r: number, g: number, b: number): Color => ({ r, g, b });
const nits = (v: number) => v / 28571;
const hash = (n: number) => ((Math.imul(n ^ (n >>> 15), 2654435761) ^ Math.imul(n + 11, 40503)) >>> 8) & 0xffff;

/** A city's windows at night, some lit: 64 by 64 of them, 3.2 m apart. */
function windows(world: World): Material {
  const cells = 64, cell = 8, side = cells * cell, rgba = new Uint8Array(side * side * 4).fill(255);
  const lamps = [[255, 190, 110], [255, 214, 160], [205, 226, 255], [255, 170, 84]] as const;
  for (let y = 0; y < side; y++) for (let x = 0; x < side; x++) {
    const n = hash(Math.floor(y / cell) * cells + Math.floor(x / cell) + 1), i = (y * side + x) * 4;
    const pane = x % cell > 1 && x % cell < 6 && y % cell > 1 && y % cell < 7;
    const on = pane && n % 100 < 24 ? 0.25 + ((n >> 7) % 8) / 10 : 0, lamp = lamps[(n >> 4) % 4]!;
    for (let j = 0; j < 3; j++) rgba[i + j] = Math.min(255, lamp[j]! * on);
  }
  const map = must(og.load.imagePixels(world, "rain/city-windows", { width: side, height: side, rgba, kind: "color" })).texture;
  return must(og.render.standardMaterial(world, { color: c(0.05, 0.05, 0.055), roughness: 0.9, weathering: 0, emissive: c(1, 1, 1), emissiveMap: map, emissiveMapRepeat: { x: 1 / 204.8, y: 1 / 204.8 }, emissiveIntensity: nits(90) }));
}

export function beyond(world: World, k: Kit, lips: readonly Vector3[]): void {
  const city = windows(world), shelves = must(og.load.texture(world, "base/textures/shelf"));
  /** A shop seen from far down the street: its shelves in its own light. */
  const shopfront = (color: Color) => must(og.render.standardMaterial(world, { color: c(0.02, 0.02, 0.02), weathering: 0, emissive: color, emissiveMap: shelves, emissiveMapRepeat: { x: 0.3, y: 0.43 }, emissiveIntensity: nits(210) }));
  for (const s of [-1, 1]) {
    // The cross street's far side, its shops still lit.
    for (let i = 0; i < 6; i++) k.box(`cross${s}${i}`, { x: s * (FAR + 19), y: 0, z: -24 + i * 9.4 }, { x: 10, y: 2 * (12 + (hash(i + s * 7) % 9)), z: 9.2 }, city, 0);
    for (const [i, [z, w, color]] of ([[-3.4, 4.2, c(1, 0.78, 0.5)], [2.2, 3.4, c(0.72, 0.92, 1)], [7.5, 3.6, c(1, 0.5, 0.36)]] as const).entries()) {
      k.box(`cross${s}/shop${i}`, { x: s * (FAR + 13.95), y: 1.6, z }, { x: 0.1, y: 2.3, z: w }, shopfront(color), 0);
      const l = must(world.spawn({ name: `cross${s}/shop-light${i}`, position: { x: s * (FAR + 12.6), y: 2.4, z } }));
      must(world.insert(l, og.PointLight, { color, intensity: 160 / 28571, distance: 18, radius: 0.5 }));
    }
    // The city over it.
    for (const [i, [d, z, w, h]] of ([[48, -13, 15, 38], [66, 6, 17, 56], [90, -34, 20, 70], [104, 24, 18, 62], [140, -7, 24, 96], [150, 44, 22, 84]] as const).entries()) k.box(`city${s}${i}`, { x: s * (FAR + d), y: 0, z: s * z }, { x: w, y: 2 * h, z: w }, city, 0);
    // The rain hangs in the lamplight down there.
    const haze = must(world.spawn({ name: `haze${s}`, position: { x: s * (FAR - 2), y: 8, z: 0 } }));
    must(world.insert(haze, og.Volume, { size: { x: 46, y: 18, z: 34 }, fade: 10 }));
    must(world.insert(haze, og.FogVolume, { density: 0.022, color: c(0.9, 0.94, 1) }));
  }

  // Roadworks close the street to him; no wall he cannot see further out.
  const hazard = must(og.render.standardMaterial(world, { color: c(0.5, 0.16, 0.02), roughness: 0.4 }));
  for (const s of [-1, 1]) {
    for (const z of [-4.2, -1.8, 0, 1.8, 4.2]) {
      const x = s * (HALF - 1.5), y = Math.abs(z) > 3 ? KERB : 0;
      k.box(`barrier${s}${z}`, { x, y: y + 0.82, z }, { x: 0.05, y: 0.26, z: 1.5 }, hazard, 0);
      for (const o of [-0.6, 0.6]) {
        k.box(`barrier${s}${z}/leg${o}`, { x, y: y + 0.48, z: z + o }, { x: 0.05, y: 0.96, z: 0.05 }, k.steel, 0);
        k.box(`barrier${s}${z}/foot${o}`, { x, y: y + 0.03, z: z + o }, { x: 0.5, y: 0.06, z: 0.07 }, k.steel, 0);
      }
    }
    const stop = must(world.spawn({ name: `stop${s}`, position: { x: s * (HALF - 1.5), y: 1.5, z: 0 } }));
    must(world.insert(stop, og.Collider, { shape: "box", size: { x: 0.2, y: 3, z: FRONT * 2 }, layers: LAYER_WORLD }));
  }

  // The wires: along both fronts from bracket to bracket, and across.
  const rubber = must(og.render.standardMaterial(world, { color: c(0.012, 0.012, 0.013), roughness: 0.4 }));
  const mix = (a: number, b: number, t: number) => a + (b - a) * t;
  const wire = (name: string, a: Vector3, b: Vector3, sag: number, radius = 0.011) => {
    const points = Array.from({ length: 13 }, (_, i) => { const t = i / 12; return { x: mix(a.x, b.x, t), y: mix(a.y, b.y, t) - sag * 4 * t * (1 - t), z: mix(a.z, b.z, t) }; });
    const e = must(world.spawn({ name }));
    must(world.insert(e, og.Mesh, { geometry: must(og.render.tubeGeometry(world, { points, radius, tubularSegments: 24, radialSegments: 5 })), material: rubber, castShadow: false }));
  };
  for (const s of [-1, 1]) {
    const at = [-26, -17.5, -9.5, -1.5, 6.5, 14.5, 26], y = (i: number) => 4.75 + (hash(i + s * 3) % 10) / 22, z = s * (FRONT - 0.32);
    at.forEach((x, i) => {
      k.box(`bracket${s}${i}`, { x, y: y(i) + 0.1, z: s * (FRONT - 0.17) }, { x: 0.05, y: 0.36, z: 0.34 }, k.black, 0);
      if (i % 2) k.box(`junction${s}${i}`, { x: x + 0.4, y: y(i) - 0.25, z: s * (FRONT - 0.08) }, { x: 0.32, y: 0.42, z: 0.16 }, k.steel, 0);
      if (i) for (const j of [0, 1, 2]) wire(`wire${s}${i}${j}`, { x: at[i - 1]!, y: y(i - 1) + j * 0.09, z }, { x, y: y(i) + j * 0.09, z }, 0.16 + j * 0.09 + (hash(i * 5 + j) % 8) / 50, j === 1 ? 0.016 : 0.009);
    });
  }
  for (const [i, [x, to, y, sag]] of ([[-21, -17, 8.2, 0.5], [-13.5, -14.6, 7.1, 0.7], [-6.2, -3.4, 8.6, 0.55], [3.2, 5.9, 7.6, 0.75], [4.1, 6.2, 7.9, 0.5], [12.4, 10.6, 8.4, 0.6], [21, 23, 9, 0.5], [34, 31, 8.4, 0.5], [-33, -35, 8.6, 0.6]] as const).entries()) {
    for (const j of [0, 1]) wire(`span${i}${j}`, { x: x + j * 0.12, y: y + j * 0.14, z: -FRONT }, { x: to - j * 0.2, y: y + 0.3, z: FRONT }, sag + j * 0.14, j ? 0.008 : 0.013);
  }

  // Rain runs off the canopies.
  const drip = must(og.load.emitter(world, "base/fx/drip"));
  lips.forEach((position, i) => must(world.insert(must(world.spawn({ name: `drip${i}`, position })), og.ParticleSystem, { emitter: drip, seed: i + 1 })));

  // On the pavements and along the kerbs.
  const keep = (name: string, as: string, x: number, z: number, heading: number, solid: Vector3) => {
    const e = must(world.instantiate(must(og.load.gltf(world, `base/models/${name}`)), { name: as, position: { x, y: Math.abs(z) > 3 ? KERB : 0.01, z }, quaternion: og.transform.fromHeading(heading) }));
    must(world.insert(e, og.Collider, { shape: "box", size: solid, offset: { x: 0, y: solid.y / 2, z: 0 }, layers: LAYER_WORLD }));
  };
  keep("bags", "bags0", 5.1, 4.65, 2.9, { x: 1.2, y: 0.7, z: 0.8 });
  keep("bags", "bags1", -14.6, -4.6, 0.3, { x: 1.2, y: 0.7, z: 0.8 });
  keep("bin", "bin0", -6.9, 4.7, Math.PI, { x: 0.8, y: 0.9, z: 0.6 });
  keep("bin", "bin1", 9.8, -4.7, 0, { x: 0.8, y: 0.9, z: 0.6 });
  keep("car", "car0", 15.5, 2.05, Math.PI / 2, { x: 1.7, y: 1.4, z: 4.2 });
  keep("car", "car1", -20, -2.05, -Math.PI / 2, { x: 1.7, y: 1.4, z: 4.2 });
}
