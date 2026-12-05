import { file } from "@origingame/engine/author";

// Cut into wooden chunks (og.Destructible): a blow splits the boards where it lands.
export default file.import({
  kind: "model",
  source: "assets/props/crate/wooden_crate_01_1k.gltf",
  streamTextures: true,
  fracture: { style: "wood", chunks: 14, seed: 7, interior: { color: [0.42, 0.3, 0.18], roughness: 0.9 } },
});
