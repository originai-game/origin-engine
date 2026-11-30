import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Village Garden",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.382683, -0.239118, -0.099046, 0.886399] },
        "og.DirectionalLight": { color: [1.0, 0.96, 0.88], intensity: 1.5 },
      },
    },
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, 0.8, 2.0] } } },
    { name: "healer", prefab: ref("base/kit/healer"), components: { "og.Transform": { position: [-1.4, 0.78, 1.5] } } },
    { name: "guardian", prefab: ref("base/kit/guardian"), components: { "og.Transform": { position: [0, 0.75, -5.6] } } },
    { name: "herb-0", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [0, 0.3, -1.6] } } },
    { name: "herb-1", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [-4.5, 0.3, -3.6] } } },
    { name: "herb-2", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [4.5, 0.3, -3.6] } } },
    { name: "herb-3", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [-5.2, 0.3, 0.2] } } },
    { name: "herb-4", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [5.2, 0.3, 0.2] } } },
  ],
});
