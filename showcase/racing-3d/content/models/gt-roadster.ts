import { file } from "@origingame/engine/author";

// Hardtop GT. Metres, +Z forward, tyre contact at Y=0.
type Point = [number, number, number];
function finish(name: string, color: Point, metalness: number, roughness: number, glow = 0) {
  return { name, color, metalness, roughness, glow, positions: [] as number[] };
}
const red = finish("scarlet", [0.78, 0.018, 0.01], 0.34, 0.24);
const trim = finish("graphite", [0.026, 0.032, 0.04], 0.45, 0.34);
const glass = finish("smoke", [0.022, 0.052, 0.083], 0.65, 0.14);
const tyre = finish("rubber", [0.014, 0.014, 0.016], 0, 0.8);
const alloy = finish("alloy", [0.64, 0.67, 0.7], 0.78, 0.23);
const tail = finish("tail", [1, 0.025, 0.008], 0, 0.25, 2.5);
const lamp = finish("lamp", [0.86, 0.96, 1], 0, 0.25, 1.2);

// Join successive counterclockwise sections, keeping each crease sharp.
function loft(material: typeof red, rings: Point[][]) {
  const p = material.positions;
  const first = rings[0], last = rings[rings.length - 1];
  for (let i = 1; i < first.length - 1; i++) {
    p.push(...first[0], ...first[i + 1], ...first[i], ...last[0], ...last[i], ...last[i + 1]);
  }
  for (let k = 1; k < rings.length; k++) {
    const a = rings[k - 1], b = rings[k];
    for (let i = 0; i < a.length; i++) {
      const j = (i + 1) % a.length;
      p.push(...a[i], ...a[j], ...b[j], ...a[i], ...b[j], ...b[i]);
    }
  }
}

function bar(material: typeof red, x: number, y: number, z: number, w: number, h: number, d: number, tilt = 0) {
  loft(material, [-1, 1].map(end => [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([u, v]): Point =>
    [x + u * w / 2, y + v * h / 2 + u * tilt, z + end * d / 2])));
}

// Rear valance to nose: station, half beam, shoulder height, arch opening.
const arch = (z: number, w: number, h: number) => [-0.4, -0.39, -0.33, -0.21, 0, 0.21, 0.33, 0.39, 0.4]
  .map(d => [z + d, w - 0.15 * d * d, h - 0.3 * d * d, Math.abs(d) === 0.4 ? 0.14 : 0.35 + Math.sqrt(0.16 - d * d)]);
loft(red, [
  [-2.13, 0.89, 0.8, 0.24], [-1.97, 0.98, 0.83, 0.14], ...arch(-1.3, 1.01, 0.87),
  [-0.52, 0.94, 0.78, 0.14], [0.56, 0.93, 0.78, 0.14], ...arch(1.3, 0.98, 0.82),
  [1.94, 0.92, 0.64, 0.14], [2.16, 0.81, 0.49, 0.16],
].map(([z, w, h, b]): Point[] => [
  [-w + 0.06, b, z], [w - 0.06, b, z], [w, h - 0.055, z], [w - 0.1, h, z],
  [0, h + 0.03, z], [-w + 0.1, h, z], [-w, h - 0.055, z],
]));
bar(trim, 0, 0.42, 0, 1.4, 0.54, 3.52);

function canopy(material: typeof red, sections: number[][]) {
  loft(material, sections.map(([z, w, y, top, t]): Point[] => [
    [-w, y, z], [w, y, z], [t, top - 0.025, z], [0, top, z], [-t, top - 0.025, z],
  ]));
}
canopy(glass, [[-1.55, 0.75, 0.78, 0.87, 0.69], [-0.66, 0.84, 0.72, 1.21, 0.635],
  [0.12, 0.82, 0.72, 1.2, 0.62], [0.96, 0.76, 0.71, 0.814, 0.7]]);
canopy(red, [[-0.73, 0.694, 1.15, 1.207, 0.61], [-0.42, 0.68, 1.15, 1.245, 0.61],
  [0.12, 0.656, 1.15, 1.23, 0.585], [0.2, 0.65, 1.15, 1.194, 0.57]]);

bar(trim, 0, 0.632, -2.13, 1.73, 0.202, 0.035);
bar(trim, 0, 0.254, -2.105, 1.66, 0.156, 0.12);
bar(trim, 0, 0.837, -2.086, 1.82, 0.076, 0.135);
bar(alloy, 0, 0.65, -2.155, 0.11, 0.034, 0.024);
bar(trim, 0, 0.28, 2.15, 1.43, 0.2, 0.08);
bar(trim, 0, 0.146, 2.07, 1.69, 0.046, 0.28);
for (const side of [-1, 1]) {
  // The rear pillars taper into the deck, framing the smoked rear window.
  loft(red, [[-1.52, 0.73, 0.87], [-0.68, 0.643, 1.199], [-0.49, 0.644, 1.193]]
    .map(([z, x, y]): Point[] => [
      [side * 0.81 - 0.065, 0.78, z], [side * 0.81 + 0.065, 0.78, z],
      [side * x + 0.05, y, z], [side * x - 0.05, y, z],
    ]));
  bar(trim, side * 0.905, 0.15, 0, 0.106, 0.068, 1.8);
  bar(trim, side * 0.845, 0.891, 0.46, 0.29, 0.038, 0.08);
  bar(red, side * 0.991, 0.93, 0.46, 0.18, 0.09, 0.14);
  bar(lamp, side * 0.586, 0.453, 2.164, 0.37, 0.038, 0.02, side * 0.02);
  bar(tail, side * 0.51, 0.665, -2.154, 0.625, 0.035, 0.024, side * 0.02);
  bar(tail, side * 0.658, 0.607, -2.154, 0.33, 0.026, 0.024, side * 0.01);
  bar(alloy, side * 0.61, 0.25, -2.166, 0.244, 0.096, 0.052);
  bar(tyre, side * 0.61, 0.25, -2.194, 0.212, 0.069, 0.01);
  for (const x of [0.105, 0.318]) bar(trim, side * x, 0.219, -2.13, 0.026, 0.174, 0.14);

  for (const z of [-1.3, 1.3]) {
    // Axial sections of the tyre, rim and hub, then ten radial spokes.
    function wheel(material: typeof red, sections: number[][]) {
      loft(material, sections.map(([x, r]) => Array.from({ length: 32 }, (_, i): Point => {
        const a = side * i * Math.PI / 16;
        return [side * x, 0.35 + r * Math.cos(a), z + r * Math.sin(a)];
      })));
    }
    wheel(tyre, [[0.68, 0.32], [0.71, 0.35], [0.96, 0.35], [0.985, 0.32]]);
    wheel(alloy, [[0.98, 0.278], [0.99, 0.278]]);
    wheel(trim, [[0.99, 0.256], [0.994, 0.256]]);
    wheel(alloy, [[0.994, 0.07], [1.01, 0.06]]);
    for (let i = 0; i < 10; i++) {
      const a = i * Math.PI / 5;
      loft(alloy, [0.993, 1.003].map(x => [[0.048, -0.02], [0.265, -0.012], [0.265, 0.012], [0.048, 0.02]]
        .map(([r, t]): Point => [side * x, 0.35 + r * Math.cos(a) - t * Math.sin(a), z + side * (r * Math.sin(a) + t * Math.cos(a))])));
    }
  }
}

export default file.model({ kind: "geometry", desc: {
  options: { lods: [1, 0.5, 0.2] },
  items: [red, trim, glass, tyre, alloy, tail, lamp].flatMap(({ name, color, metalness, roughness, glow, positions }) => [
    { name, input: { kind: "material" as const, desc: { color, metalness, roughness, emissive: color, emissiveIntensity: glow } } },
    { name: `${name}-mesh`, input: { kind: "part" as const, desc: { material: name, geometry: { kind: "bufferGeometry" as const, desc: { positions } } } } },
  ]),
} });
