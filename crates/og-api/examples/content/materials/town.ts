import { file } from "@origingame/engine/author";

// The surfaces the grammar's and district's labels resolve to.
export default file.materials({ materials: [
  { name: "plaster", labels: ["wall", "jamb"], surface: { color: [0.8, 0.76, 0.68], roughness: 0.9 } },
  { name: "glass", labels: ["glass"], surface: { color: [0.05, 0.07, 0.08], roughness: 0.1 } },
  { name: "tiles", labels: ["roof"], surface: { color: [0.45, 0.18, 0.12], roughness: 0.8 } },
  { name: "stone", labels: ["pavement", "kerb", "ground"], surface: { color: [0.5, 0.5, 0.48], roughness: 0.9 } },
  { name: "asphalt", labels: ["road"], surface: { color: [0.07, 0.07, 0.075], roughness: 0.95 } },
] });
