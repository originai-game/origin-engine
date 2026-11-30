import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Village Garden 2D",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, -2.0, 0] } } },
    { name: "healer", prefab: ref("base/kit/healer"), components: { "og.Transform": { position: [-1.4, -1.5, 0] } } },
    { name: "guardian", prefab: ref("base/kit/guardian"), components: { "og.Transform": { position: [0, 5.6, 0] } } },
    { name: "herb-0", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [0, 1.6, 0] } } },
    { name: "herb-1", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [-4.5, 3.6, 0] } } },
    { name: "herb-2", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [4.5, 3.6, 0] } } },
    { name: "herb-3", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [-5.2, -0.2, 0] } } },
    { name: "herb-4", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [5.2, -0.2, 0] } } },
  ],
});
