import { file } from "@origingame/engine/author";

// A block of the cliffs' limestone fallen onto their talus apron: broken
// along its joints and bedding (og.rockGeometry), a metre across at scale
// 1, in the faces' own stone.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "limestone", input: { kind: "material", desc: {
    map: "assets/terrain/textures/rock_face_03_grey_1k.jpg", normalMap: "assets/terrain/textures/rock_face_03_nor_gl_1k.jpg",
    color: [0.8, 0.78, 0.74], roughness: 0.92,
  } } },
  { name: "block", input: { kind: "part", desc: { material: "limestone", geometry: { kind: "rockGeometry", desc: {
    size: { x: 0.9, y: 0.75, z: 0.8 }, seed: 12, anisotropy: 0.35, dip: 0.6, chips: 14, relief: 0.03, detail: 2, uvRepeat: { x: 0.35, y: 0.35 },
  } } } } },
] } });
