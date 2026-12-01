import { file, ref } from "@origingame/engine/author";

export default file.prefab({
  entity: {
    name: "conduit",
    model: ref("base/kit/conduit-model"),
    children: [
      {
        name: "orb",
        model: ref("base/kit/conduit-orb-model"),
        components: {
          "og.Transform": { position: [0, 2.25, 0] },
        },
      },
    ],
  },
});
