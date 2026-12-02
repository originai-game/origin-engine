import { file } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "spikes",
    components: {
      "og.Sprite": { width: 0.96, height: 0.28, color: [0.94, 0.24, 0.28] },
      "og.Collider": { shape: "box", size: [0.92, 0.28, 1], sensor: true },
    },
  },
});
