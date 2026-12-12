import { file } from "@origingame/engine/author";
import { face, model, turn } from "../../lib/workshop.ts";

const { box, drum, ring, items } = model();
// A 5 m square loft. The west opening is real, from sill to lintel; no glass occludes the bake.
box("wet", [0, -0.06, 0], [5, 0.12, 5]);
box("tar", [0, 3.26, 0], [5, 0.12, 5]);
for (const z of [-2.58, 2.58]) box("lime", [0, 1.6, z], [5.32, 3.2, 0.16]);
box("lime", [2.58, 1.6, 0], [0.16, 3.2, 5]);
box("lime", [-2.58, 0.36, 0], [0.16, 0.72, 5]);
box("lime", [-2.58, 3, 0], [0.16, 0.4, 5]);
for (const z of [-2.25, 1.85]) box("lime", [-2.58, 1.76, z], [0.16, 2.08, z < 0 ? 0.5 : 1.3]);
for (let i = 0; i <= 5; i++) {
  const w = i === 0 || i === 5 ? 0.13 : 0.052;
  box("paint", [-2.55, 1.76, -2 + i * 0.64], [0.18, 2.08, w]);
}
for (const y of [0.74, 1.42, 2.1, 2.78]) box("paint", [-2.54, y, -0.4], [0.19, 0.058, 3.3]);
box("oak", [-2.43, 0.71, -0.4], [0.46, 0.085, 3.55]);
for (const z of [-2.38, -0.42, 1.52, 2.38]) {
  box("tar", [0, 3.07, z], [5, 0.25, 0.2]);
  for (const s of [-1, 1]) box("tar", [s * 2.06, 2.78, z], [0.93, 0.13, 0.14], turn(-s * 0.68));
}
for (const x of [-2.37, -1.44, 0.93, 2.37]) {
  box("tar", [x, 1.48, -2.4], [0.18, 2.96, 0.19]);
  box("copper", [x, 0.2, -2.4], [0.19, 0.23, 0.2]);
}
for (const y of [0.1, 1.04, 2.82]) box("tar", [0, y, -2.43], [5, 0.1, 0.15]);
box("paint", [0, 0.52, -2.47], [5, 1, 0.07]);

// A life ring on the pier, mooring bollards, spars and the waterline beyond the casements.
box("paint", [-6.2, -0.79, -2], [8, 0.05, 10]);
box("tar", [-3.5, -0.18, -2], [1.7, 0.2, 8]);
for (const z of [-4.5, -2.6, -0.7, 1.2]) {
  drum("tar", [-4.25, 0.08, z], 0.105, 1.48);
  drum("copper", [-4.25, 0.78, z], 0.112, 0.09);
}
for (const z of [-6.4, -4, -2.5, 0]) {
  drum("tar", [-7, 1.8, z], 0.065, 5.1, undefined, 0.029);
  box("tar", [-7, 2.5, z], [0.07, 0.07, 1.72]);
  box("ivory", [-7, 3.76, z - 0.31], [0.03, 0.29, 0.62]);
}
ring("copper", [-1.93, 1.86, -2.32], 0.31, 0.076);
for (const s of [-1, 1]) {
  drum("ivory", [-1.93 + s * 0.305, 1.86, -2.32], 0.08, 0.108);
  drum("ivory", [-1.93, 1.86 + s * 0.305, -2.32], 0.08, 0.108, turn(Math.PI / 2));
}
// Coils of line under the sill.
for (let i = 0; i < 5; i++) ring("oak", [-2.02, 0.032 + i * 0.061, -0.39], 0.24, 0.032, face);

export default file.model({ kind: "geometry", desc: { items: items() } });
