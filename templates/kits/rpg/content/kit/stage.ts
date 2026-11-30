import { file, ref } from "@origingame/engine/author";
export default file.scene({ name: "Healer's garden", entities: [
  { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
  { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, -1, 0] } } },
  { name: "healer", prefab: ref("base/kit/healer"), components: { "og.Transform": { position: [-1, -1, 0] } } },
  { name: "herb-0", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [-5, 3, 0] } } },
  { name: "herb-1", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [5, 3, 0] } } },
  { name: "herb-2", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [6, -3, 0] } } },
  { name: "herb-3", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [-5, -3, 0] } } },
  { name: "herb-4", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [0, 4, 0] } } },
] });
