import { file, ref } from "@origingame/engine/author";
export default file.scene({ name: "Gem ascent", resources: { "og.Physics": { gravity: [0, -22, 0] } }, entities: [
  { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
  { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [-8, -3.58, 0] } } },
  { name: "ledge-0", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [-8, -4.2, 0] }, "og.Sprite": { width: 4 }, "og.Collider": { size: [4, 0.4, 1] } } },
  { name: "ledge-1", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [-3.8, -3, 0] } } },
  { name: "ledge-2", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [0, -1.8, 0] } } },
  { name: "ledge-3", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [3.8, -0.6, 0] } } },
  { name: "ledge-4", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [8, 0.6, 0] }, "og.Sprite": { width: 3.2, color: [0.2, 0.8, 0.4] }, "og.Collider": { size: [3.2, 0.4, 1] } } },
  { name: "coin-0", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [-3.8, -1.9, 0] } } },
  { name: "coin-1", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [0, -0.7, 0] } } },
  { name: "coin-2", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [3.8, 0.5, 0] } } },
  { name: "exit", prefab: ref("base/kit/end"), components: { "og.Transform": { position: [8, 1.6, 0] } } },
] });
