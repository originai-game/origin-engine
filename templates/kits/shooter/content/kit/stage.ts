import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Shooter Sector",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.382683, -0.239118, -0.099046, 0.886399] },
        "og.DirectionalLight": { color: [0.96, 0.96, 1], intensity: 2.8 },
      },
    },
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, 0.8, 5.2] } } },
    { name: "cover-0", prefab: ref("base/kit/cover"), components: { "og.Transform": { position: [-4.0, 0.65, 1.6] } } },
    { name: "cover-1", prefab: ref("base/kit/cover"), components: { "og.Transform": { position: [4.0, 0.65, 1.6] } } },
    { name: "cover-2", prefab: ref("base/kit/cover"), components: { "og.Transform": { position: [-3.2, 0.65, -2.8] } } },
    { name: "cover-3", prefab: ref("base/kit/cover"), components: { "og.Transform": { position: [3.2, 0.65, -2.8] } } },
    // Nine wave targets held off-stage until the wave director activates each lane.
    { name: "target-0", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [0, 0.75, -100] } } },
    { name: "target-1", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [-5, 0.75, -100] } } },
    { name: "target-2", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [5, 0.75, -100] } } },
    { name: "target-3", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [0, 0.75, -100] } } },
    { name: "target-4", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [-5, 0.75, -100] } } },
    { name: "target-5", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [5, 0.75, -100] } } },
    { name: "target-6", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [0, 0.75, -100] } } },
    { name: "target-7", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [-5, 0.75, -100] } } },
    { name: "target-8", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [5, 0.75, -100] } } },
  ],
});
