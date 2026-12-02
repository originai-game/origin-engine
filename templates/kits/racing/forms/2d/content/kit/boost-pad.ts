import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "boost-pad",
    components: {
      "og.Sprite": { width: 3.1, height: 3.8, color: [0.09, 0.16, 0.26] },
      "og.Collider": { shape: "box", size: [3.4, 4.2, 1], sensor: true, layers: 8 },
    },
    children: [
      { name: "bar-0", components: { "og.Transform": { position: [0, 1.05, 0.12] }, "og.Sprite": { width: 2.4, height: 0.38, color: [0.16, 0.92, 1.0] } } },
      { name: "bar-1", components: { "og.Transform": { position: [0, 0.0, 0.12] }, "og.Sprite": { width: 2.4, height: 0.38, color: [0.16, 0.92, 1.0] } } },
      { name: "bar-2", components: { "og.Transform": { position: [0, -1.05, 0.12] }, "og.Sprite": { width: 2.4, height: 0.38, color: [0.16, 0.92, 1.0] } } },
      { name: "rail-l", components: { "og.Transform": { position: [-1.46, 0, 0.14] }, "og.Sprite": { width: 0.18, height: 3.8, color: [1.0, 0.82, 0.18] } } },
      { name: "rail-r", components: { "og.Transform": { position: [1.46, 0, 0.14] }, "og.Sprite": { width: 0.18, height: 3.8, color: [1.0, 0.82, 0.18] } } },
    ],
  },
});
