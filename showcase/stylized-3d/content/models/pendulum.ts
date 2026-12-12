import { file } from "@origingame/engine/author";
import { face, model } from "../../lib/workshop.ts";

const { box, drum, ring, items } = model();
box("brass", [0, -0.28, 0], [0.026, 0.56, 0.022]);
drum("copper", [0, -0.55, 0], 0.129, 0.048, face);
// Diffuse enamel inlaid in the polished brass makes the probe lighting visible.
drum("ivory", [0, -0.55, 0.027], 0.108, 0.014, face);
ring("brass", [0, -0.55, 0.03], 0.112, 0.013);
drum("brass", [0, -0.55, 0.043], 0.03, 0.021, face);
export default file.model({ kind: "geometry", desc: { items: items() } });
