import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "checkpoint",
    components: {
      "og.Collider": { shape: "box", size: [10.4, 3.0, 2.4], sensor: true, layers: 8 },
    },
  },
});
