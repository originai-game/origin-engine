import { file, ref } from "@origingame/engine/author";
export default file.prefab({ entity: { name: "target", model: ref("base/kit/target-model"), components: {
  "og.Health": { value: 1 },
  "og.HurtVolume": { shape: "box", size: [0.9, 0.8, 0.9], team: 2 },
} } });
