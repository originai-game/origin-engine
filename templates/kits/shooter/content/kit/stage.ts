import { file, ref } from "@origingame/engine/author";
export default file.scene({ name: "Shooter sector", entities: [
  { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
  { name: "key-light", components: { "og.Transform": { quaternion: [-0.382683, -0.239118, -0.099046, 0.886399] }, "og.DirectionalLight": { color: [0.85, 0.92, 1], intensity: 3 } } },
  { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, 0.45, 4] } } },
  // The wave driver brings these checked prefab instances into the sector.
  { name: "target-0", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [-5, 0.45, -100] } } },
  { name: "target-1", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [0, 0.45, -100] } } },
  { name: "target-2", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [5, 0.45, -100] } } },
  { name: "target-3", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [0, 0.45, -100] } } },
  { name: "target-4", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [-5, 0.45, -100] } } },
  { name: "target-5", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [0, 0.45, -100] } } },
  { name: "target-6", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [5, 0.45, -100] } } },
  { name: "target-7", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [0, 0.45, -100] } } },
  { name: "target-8", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [-5, 0.45, -100] } } },
  { name: "target-9", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [0, 0.45, -100] } } },
  { name: "target-10", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [5, 0.45, -100] } } },
  { name: "target-11", prefab: ref("base/kit/target"), components: { "og.Transform": { position: [0, 0.45, -100] } } },
] });
