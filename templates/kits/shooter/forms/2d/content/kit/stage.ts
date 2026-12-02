import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Shooter Sector 2D",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, -4.5, 0] } } },
    { name: "cover-0", prefab: ref("base/kit/cover"), components: { "og.Transform": { position: [-4.0, -1.2, 0] } } },
    { name: "cover-1", prefab: ref("base/kit/cover"), components: { "og.Transform": { position: [4.0, -1.2, 0] } } },
    { name: "cover-2", prefab: ref("base/kit/cover"), components: { "og.Transform": { position: [-3.2, 2.4, 0] } } },
    { name: "cover-3", prefab: ref("base/kit/cover"), components: { "og.Transform": { position: [3.2, 2.4, 0] } } },
    { name: "supply-0", prefab: ref("base/kit/supply-ammo"), components: { "og.Transform": { position: [0, -2.4, 0] } } },
    { name: "target-0", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [0, 100, 0] } } },
    { name: "target-1", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [-5, 100, 0] } } },
    { name: "target-2", prefab: ref("base/kit/heavy"), components: { "og.Transform": { position: [5, 100, 0] } } },
    { name: "target-3", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [0, 100, 0] } } },
    { name: "target-4", prefab: ref("base/kit/heavy"), components: { "og.Transform": { position: [-5, 100, 0] } } },
    { name: "target-5", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [5, 100, 0] } } },
    { name: "target-6", prefab: ref("base/kit/heavy"), components: { "og.Transform": { position: [0, 100, 0] } } },
    { name: "target-7", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [-5, 100, 0] } } },
    { name: "target-8", prefab: ref("base/kit/heavy"), components: { "og.Transform": { position: [5, 100, 0] } } },
  ],
});
