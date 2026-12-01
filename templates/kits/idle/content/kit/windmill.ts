import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "windmill",
    model: ref("base/kit/windmill-model"),
    children: [
      {
        name: "rotor",
        model: ref("base/kit/windmill-rotor-model"),
        components: {
          "og.Transform": { position: [0, 1.82, 0.72] },
        },
      },
    ],
  },
});
