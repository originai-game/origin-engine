import { file } from "@origingame/engine/author";

const size = 0.8; // metres
export default file.model({
  kind: "geometry",
  desc: {
    items: [{
      name: "crate",
      input: {
        kind: "part",
        desc: {
          geometry: { kind: "boxGeometry", desc: { width: size, depth: size, height: size } },
        },
      },
    }],
  },
});
