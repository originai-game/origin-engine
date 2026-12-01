import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "checkpoint",
    components: {
      "og.Collider": { shape: "box", size: [10.6, 2.6, 1], sensor: true, layers: 8 },
    },
  },
});
