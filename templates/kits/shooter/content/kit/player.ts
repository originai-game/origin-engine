import { file, ref } from "@origingame/engine/author";
export default file.prefab({ entity: { name: "player", model: ref("base/kit/player-model"), components: {
  "og.Health": { value: 3 },
} } });
