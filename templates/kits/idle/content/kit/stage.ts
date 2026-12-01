import { file, ref } from "@origingame/engine/author";

function faceCenterQuat(x: number, z: number): [number, number, number, number] {
  const angle = Math.atan2(-x, -z);
  const half = angle * 0.5;
  return [0, Math.sin(half), 0, Math.cos(half)];
}

const HIDDEN = [0.0001, 0.0001, 0.0001] as [number, number, number];

export default file.scene({
  name: "Aether Foundry Diorama",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.36, -0.26, -0.10, 0.89] },
        "og.DirectionalLight": { color: [1.0, 0.94, 0.84], intensity: 1.75 },
      },
    },
    {
      name: "forge-light",
      components: {
        "og.Transform": { position: [0, 3.2, 0] },
        "og.PointLight": { color: [1.0, 0.78, 0.36], intensity: 28, distance: 14, radius: 0.6 },
      },
    },
    {
      name: "forge",
      prefab: ref("base/kit/forge"),
      components: { "og.Transform": { position: [0, 0.36, 0] } },
    },
    // Windmills (west arc)
    {
      name: "windmill-0",
      prefab: ref("base/kit/windmill"),
      components: { "og.Transform": { position: [-2.8, 0.28, -3.33], quaternion: faceCenterQuat(-2.8, -3.33), scale: HIDDEN } },
    },
    {
      name: "windmill-1",
      prefab: ref("base/kit/windmill"),
      components: { "og.Transform": { position: [-4.28, 0.28, -0.76], quaternion: faceCenterQuat(-4.28, -0.76), scale: HIDDEN } },
    },
    {
      name: "windmill-2",
      prefab: ref("base/kit/windmill"),
      components: { "og.Transform": { position: [-3.77, 0.28, 2.18], quaternion: faceCenterQuat(-3.77, 2.18), scale: HIDDEN } },
    },
    // Ore Extractors (east arc)
    {
      name: "extractor-0",
      prefab: ref("base/kit/extractor"),
      components: { "og.Transform": { position: [2.8, 0.28, -3.33], quaternion: faceCenterQuat(2.8, -3.33), scale: HIDDEN } },
    },
    {
      name: "extractor-1",
      prefab: ref("base/kit/extractor"),
      components: { "og.Transform": { position: [4.28, 0.28, -0.76], quaternion: faceCenterQuat(4.28, -0.76), scale: HIDDEN } },
    },
    {
      name: "extractor-2",
      prefab: ref("base/kit/extractor"),
      components: { "og.Transform": { position: [3.77, 0.28, 2.18], quaternion: faceCenterQuat(3.77, 2.18), scale: HIDDEN } },
    },
    // Aether Conduits (north + south triad)
    {
      name: "conduit-0",
      prefab: ref("base/kit/conduit"),
      components: { "og.Transform": { position: [0.0, 0.28, -4.35], quaternion: faceCenterQuat(0.0, -4.35), scale: HIDDEN } },
    },
    {
      name: "conduit-1",
      prefab: ref("base/kit/conduit"),
      components: { "og.Transform": { position: [1.49, 0.28, 4.09], quaternion: faceCenterQuat(1.49, 4.09), scale: HIDDEN } },
    },
    {
      name: "conduit-2",
      prefab: ref("base/kit/conduit"),
      components: { "og.Transform": { position: [-1.49, 0.28, 4.09], quaternion: faceCenterQuat(-1.49, 4.09), scale: HIDDEN } },
    },
  ],
});
