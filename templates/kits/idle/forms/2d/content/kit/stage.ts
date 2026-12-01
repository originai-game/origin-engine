import { file, ref } from "@origingame/engine/author";

const HIDDEN = [0.0001, 0.0001, 0.0001] as [number, number, number];

export default file.scene({
  name: "Aether Foundry 2D",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "forge",
      prefab: ref("base/kit/forge"),
      components: { "og.Transform": { position: [0, 0, 0] } },
    },
    // Windmills (west arc)
    {
      name: "windmill-0",
      prefab: ref("base/kit/windmill"),
      components: { "og.Transform": { position: [-2.58, 2.16, 0], scale: HIDDEN } },
    },
    {
      name: "windmill-1",
      prefab: ref("base/kit/windmill"),
      components: { "og.Transform": { position: [-3.94, 0.49, 0], scale: HIDDEN } },
    },
    {
      name: "windmill-2",
      prefab: ref("base/kit/windmill"),
      components: { "og.Transform": { position: [-3.47, -1.42, 0], scale: HIDDEN } },
    },
    // Ore Extractors (east arc)
    {
      name: "extractor-0",
      prefab: ref("base/kit/extractor"),
      components: { "og.Transform": { position: [2.58, 2.16, 0], scale: HIDDEN } },
    },
    {
      name: "extractor-1",
      prefab: ref("base/kit/extractor"),
      components: { "og.Transform": { position: [3.94, 0.49, 0], scale: HIDDEN } },
    },
    {
      name: "extractor-2",
      prefab: ref("base/kit/extractor"),
      components: { "og.Transform": { position: [3.47, -1.42, 0], scale: HIDDEN } },
    },
    // Aether Conduits (north + south triad)
    {
      name: "conduit-0",
      prefab: ref("base/kit/conduit"),
      components: { "og.Transform": { position: [0.0, 2.83, 0], scale: HIDDEN } },
    },
    {
      name: "conduit-1",
      prefab: ref("base/kit/conduit"),
      components: { "og.Transform": { position: [1.37, -2.66, 0], scale: HIDDEN } },
    },
    {
      name: "conduit-2",
      prefab: ref("base/kit/conduit"),
      components: { "og.Transform": { position: [-1.37, -2.66, 0], scale: HIDDEN } },
    },
  ],
});
