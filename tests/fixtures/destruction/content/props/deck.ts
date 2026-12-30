import { file } from "@origingame/engine/author";

// One continuous deck on a fixed base. Both parking positions press the
// same chunk, so only the moment about its centre distinguishes them.
export default file.model({ kind: "geometry", desc: {
  items: [
    { name: "stone", input: { kind: "material", desc: { color: [0.42, 0.42, 0.4] } } },
    { name: "deck", input: { kind: "part", desc: { material: "stone", placements: [{ transform: { position: [0, 0, -2] } }],
      geometry: { kind: "extrudeGeometry", desc: { depth: 4, bevelEnabled: false, shapes: [{ commands: [{ op: "points", args: [
        [-0.6, 0], [0.6, 0], [0.6, 2.85], [3, 2.85], [3, 3.15], [-3, 3.15], [-3, 2.85], [-0.6, 2.85],
      ] }] }] } },
    } } },
  ],
  fracture: { style: "voronoi", pattern: "volume", sites: [[0, 2.6, 0], [0, 3, 0]] },
} });
