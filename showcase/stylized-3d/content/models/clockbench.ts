import { file } from "@origingame/engine/author";
import { face, model, turn } from "../../lib/workshop.ts";

const { box, drum, ring, items } = model();

// Ship's regulator, its moving bob mounted separately in front of the enamel backplate.
function dial(x: number, y: number, z: number, r: number, hour: number) {
  drum("paint", [x, y, z - 0.09], r * 1.1, 0.16, face);
  drum("ivory", [x, y, z], r, 0.025, face);
  ring("copper", [x, y, z], r, r * 0.082);
  ring("brass", [x, y, z + 0.013], r * 0.73, 0.006);
  for (let i = 0; i < 12; i++) {
    const a = i * Math.PI / 6;
    box("iron", [x - Math.sin(a) * r * 0.84, y + Math.cos(a) * r * 0.84, z + 0.016], [r * (i % 3 ? 0.044 : 0.09), r * 0.16, 0.008], turn(a));
  }
  for (const [a, length, depth] of [[hour, 0.54, 0.032], [-0.99, 0.82, 0.05]]) {
    box("iron", [x - Math.sin(a) * r * length * 0.4, y + Math.cos(a) * r * length * 0.4, z + depth], [0.032, r * length * 1.2, 0.014], turn(a));
  }
  drum("brass", [x, y, z + 0.06], 0.031, 0.03, face);
}
box("paint", [-0.2, 1.78, -2.395], [0.72, 1.29, 0.16]);
for (const x of [-0.55, 0.15]) box("brass", [x, 1.57, -2.3], [0.018, 0.86, 0.023]);
box("oak", [-0.2, 1.15, -2.31], [0.83, 0.07, 0.29]);
dial(-0.2, 2.26, -2.16, 0.47, 1.02);
dial(1.54, 2.22, -2.33, 0.26, 2.6);

// Riveted bench with shallow drawers and a turned stool.
box("oak", [-0.18, 0.88, -1.66], [2.72, 0.095, 0.99]);
box("tar", [-0.18, 0.73, -1.66], [2.48, 0.21, 0.86]);
for (const x of [-1.34, 0.98]) {
  for (const z of [-1.32, -2]) {
    box("tar", [x, 0.32, z], [0.125, 0.64, 0.125]);
    box("copper", [x, 0.068, z], [0.136, 0.136, 0.136]);
  }
  box("oak", [x, 0.22, -1.66], [0.078, 0.078, 0.68]);
}
box("tar", [-0.18, 0.22, -1.96], [2.35, 0.11, 0.085]);
for (const x of [-1.1, -0.49, 0.12, 0.73]) {
  box("oak", [x, 0.73, -1.218], [0.59, 0.17, 0.048]);
  box("brass", [x, 0.73, -1.189], [0.126, 0.05, 0.012]);
  drum("copper", [x, 0.73, -1.16], 0.031, 0.054, face);
}
drum("oak", [-0.94, 0.56, -0.66], 0.265, 0.078);
drum("iron", [-0.94, 0.36, -0.66], 0.045, 0.38);
drum("paint", [-0.94, 0.1, -0.66], 0.23, 0.2, undefined, 0.056);
ring("brass", [-0.94, 0.18, -0.66], 0.22, 0.015, face);
for (const a of [0, Math.PI / 2]) box("iron", [-0.94, 0.18, -0.66], [0.44, 0.02, 0.02], [0, Math.sin(a / 2), 0, Math.cos(a / 2)]);

// Parts drawers, numbered by their brass label holders. Screwdrivers hang by the ferrule.
box("tar", [1.77, 0.86, -2.08], [1.06, 1.72, 0.7]);
box("oak", [1.77, 1.74, -2.08], [1.15, 0.07, 0.78]);
for (let i = 0; i < 3; i++) for (let j = 0; j < 7; j++) {
  const x = 1.44 + i * 0.33, y = 0.2 + j * 0.23;
  box("paint", [x, y, -1.717], [0.302, 0.204, 0.065]);
  box("brass", [x, y, -1.67], [0.107, 0.046, 0.032]);
  box("ivory", [x, y, -1.652], [0.079, 0.027, 0.006]);
}
box("oak", [-1, 1.62, -2.37], [0.62, 0.06, 0.26]);
for (let i = 0; i < 6; i++) {
  const x = -1.25 + 0.1 * i;
  drum(i % 2 ? "paint" : "copper", [x, 1.73, -2.29], 0.026, 0.16 - i * 0.01);
  drum("brass", [x, 1.668, -2.29], 0.03, 0.032);
  drum("iron", [x, 1.52, -2.29], 0.009, 0.24 + i * 0.026);
}

// Open movements, teeth and spokes on a teal felt mat, a loupe and an oil bottle.
box("paint", [-0.24, 0.933, -1.56], [1.17, 0.01, 0.626]);
for (const [x, z, r] of [[-0.37, -1.52, 0.156], [-0.09, -1.56, 0.092], [0.13, -1.72, 0.125]]) {
  ring("brass", [x, 0.952, z], r, 0.014, face);
  drum("copper", [x, 0.96, z], 0.032, 0.041);
  for (let i = 0; i < 18; i++) {
    const a = Math.PI * i / 9;
    const rotation: [number, number, number, number] = [0, Math.sin(a / 2), 0, Math.cos(a / 2)];
    box("brass", [x + Math.cos(a) * (r + 0.016), 0.952, z - Math.sin(a) * (r + 0.016)], [0.021, 0.022, 0.018], rotation);
    if (i % 3 === 0 && i < 9) box("brass", [x, 0.953, z], [2 * r, 0.014, 0.017], rotation);
  }
}
drum("iron", [0.44, 0.982, -1.37], 0.073, 0.108, undefined, 0.049);
ring("brass", [0.44, 1.035, -1.37], 0.05, 0.009, face);
drum("paint", [-1.05, 1.04, -1.68], 0.081, 0.225);
drum("copper", [-1.05, 1.18, -1.68], 0.044, 0.07);
drum("ivory", [-1.05, 1.04, -1.68], 0.083, 0.076);

// Jointed task lamp; the light sits just below the shade, not inside the solid.
drum("iron", [0.94, 0.959, -1.71], 0.16, 0.062, undefined, 0.112);
drum("brass", [0.94, 1.35, -1.71], 0.024, 0.74);
box("brass", [0.71, 1.66, -1.71], [0.48, 0.04, 0.04], turn(0.25));
drum("copper", [0.94, 1.72, -1.71], 0.056, 0.085, face);
drum("copper", [0.48, 1.51, -1.71], 0.203, 0.19, undefined, 0.068);
ring("brass", [0.48, 1.415, -1.71], 0.204, 0.011, face);
drum("light", [0.48, 1.399, -1.71], 0.159, 0.033);

export default file.model({ kind: "geometry", desc: { items: items() } });
