import { file } from "@origingame/engine/author";

// One opaque 16 × 9 m wall, UV 0..1. The recessed lights use the room
// projection while the mullions stay on the glass as the camera moves.
export default file.shader({
  code: {
    nodes: [
      { kind: "transform", name: "grid", uv: "uv", scale: [4, 3], offset: [0, 0] },
      { kind: "interior", name: "room", uv: "grid", size: [4, 3, 3] },
      { kind: "mask", name: "rear", value: "room.z", start: 0.96, end: 1.1, feather: 0.04 },
      { kind: "mix", name: "walls", a: [0.21, 0.12, 0.05], b: [0.65, 0.38, 0.16], factor: "rear" },
      { kind: "mask", name: "lamp", value: "room.y", start: 0.29, end: 0.345, feather: 0.01 },
      { kind: "mask", name: "span", value: "room.x", start: 0.35, end: 0.65, feather: 0.01 },
      { kind: "multiply", name: "area", a: "lamp", b: "span" },
      { kind: "mix", name: "light", a: "walls", b: [3, 2.4, 1.6], factor: "area" },
      { kind: "mix", name: "glass", a: [0.012, 0.02, 0.035], b: "light", factor: "room.z" },
      { kind: "mask", name: "pane", value: "room.w", start: 0.12, end: 2, feather: 0.03 },
      { kind: "mix", name: "facade", a: [0.025, 0.036, 0.046], b: "glass", factor: "pane" },
    ],
    color: "facade", alpha: 1,
  },
});
