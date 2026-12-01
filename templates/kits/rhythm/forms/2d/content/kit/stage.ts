import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Neon Pulse Highway 2D",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    { name: "receptor-0", prefab: ref("base/kit/receptor-0"), components: { "og.Transform": { position: [-2.7, -3.4, 0.2] } } },
    { name: "receptor-1", prefab: ref("base/kit/receptor-1"), components: { "og.Transform": { position: [-0.9, -3.4, 0.2] } } },
    { name: "receptor-2", prefab: ref("base/kit/receptor-2"), components: { "og.Transform": { position: [0.9, -3.4, 0.2] } } },
    { name: "receptor-3", prefab: ref("base/kit/receptor-3"), components: { "og.Transform": { position: [2.7, -3.4, 0.2] } } },
    { name: "flash-0", prefab: ref("base/kit/hit-flash"), components: { "og.Transform": { position: [-2.7, -3.4, 0.6], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "flash-1", prefab: ref("base/kit/hit-flash"), components: { "og.Transform": { position: [-0.9, -3.4, 0.6], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "flash-2", prefab: ref("base/kit/hit-flash"), components: { "og.Transform": { position: [0.9, -3.4, 0.6], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "flash-3", prefab: ref("base/kit/hit-flash"), components: { "og.Transform": { position: [2.7, -3.4, 0.6], scale: [0.0001, 0.0001, 0.0001] } } },
  ],
});
