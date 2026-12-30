import { file } from "@origingame/engine/author";
export default file.model({ kind: "geometry", desc: { items: [
  { name: "rubber", input: { kind: "material", desc: { color: [0.02, 0.02, 0.02], roughness: 0.9 } } },
  { name: "tyre", input: { kind: "part", desc: { material: "rubber", geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.325, radiusBottom: 0.325, height: 0.22, radialSegments: 20 } }, placements: [{ transform: { quaternion: [0, 0, 0.7071068, 0.7071068] } }] } } },
] } });
