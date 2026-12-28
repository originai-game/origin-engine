import { file, ref } from "@origingame/engine/author";
import { riverX } from "../../lib/river.ts";

// The valley's wood, grown for 130 years rather than laid out: old spruce and the thickets that came up in
// their gaps, pines on the dry rocky shoulders, birch and sallow where the river lets in the light, and the
// dead standing and lying among them. A storm in its hundredth year opened the wood at three places.
const tree = (asset: string, radius: number) => ({
  target: { kind: "model", asset: ref(asset) },
  role: "collide",
  collider: { shape: "cylinder", radius, height: 6, offset: [0, 3, 0] },
} as const);
const bush = (asset: string) => ({ target: { kind: "model", asset: ref(asset) } } as const);

const SPRUCE = 0, YOUNG = 1, DEAD = 2, PINE = 3, BIRCH = 4, SALLOW = 5, SHRUB = 6;

export default file.scatter({
  kinds: [
    tree("base/models/spruce", 0.27), tree("base/models/spruce-young", 0.12), tree("base/models/spruce-dead", 0.24),
    tree("base/models/pine", 0.24), tree("base/models/birch", 0.15), bush("base/models/sallow"), bush("base/models/shrub"),
  ],
  project: ref("base/terrain/valley"),
  stands: [{
    seed: 17, years: 130, step: 3, decay: 32,
    disturbances: [
      { year: 100, area: { kind: "circle", centre: { x: -70, y: 40 }, radius: 24 }, share: 0.6, minSize: 0.4, leaves: "fallen", azimuth: 70 },
      { year: 104, area: { kind: "circle", centre: { x: 74, y: -120 }, radius: 28 }, share: 0.55, minSize: 0.4, leaves: "fallen", azimuth: 100 },
      { year: 112, area: { kind: "circle", centre: { x: 95, y: 150 }, radius: 22 }, share: 0.6, minSize: 0.4, leaves: "fallen", azimuth: 60 },
    ],
    species: [
      {
        forms: [{ from: 0, kind: YOUNG, size: 0.3 }, { from: 0.42, kind: SPRUCE }], snag: DEAD, log: DEAD,
        crown: 2.7, height: 22, growth: 22, life: 170, shade: 0.55, seeds: 0.7, arrival: 0.35, spread: 13, minScale: 1.05, maxScale: 1.7, sink: 0.05,
        habitat: [{ field: "slope", min: 0, max: 38, fade: 7 }, { field: "water", min: 13, max: 10000, fade: 9 }, { field: "layer0", min: 0, max: 0.35, fade: 0.4 }],
      },
      {
        forms: [{ from: 0, kind: PINE }],
        crown: 2.9, height: 15, growth: 20, life: 160, shade: 0.25, seeds: 0.45, arrival: 0.5, spread: 14, minScale: 0.85, maxScale: 1.35, tilt: 4,
        habitat: [{ field: "slope", min: 22, max: 46, fade: 7 }, { field: "convexity", min: 0, max: 100, fade: 0.05 }, { field: "water", min: 20, max: 10000, fade: 10 }],
      },
      {
        forms: [{ from: 0, kind: BIRCH }],
        crown: 2.3, height: 13, growth: 9, life: 75, shade: 0.14, seeds: 0.24, arrival: 0.75, spread: 18, minScale: 0.75, maxScale: 1.3, tilt: 5,
        habitat: [{ field: "slope", min: 0, max: 32, fade: 7 }, { field: "water", min: 7, max: 38, fade: 8 }],
      },
      {
        forms: [{ from: 0, kind: SALLOW }],
        crown: 1.4, height: 2.4, growth: 4, life: 30, shade: 0.35, seeds: 0.4, arrival: 0.6, spread: 7, minScale: 0.8, maxScale: 1.7,
        habitat: [{ field: "water", min: 1.6, max: 6.5, fade: 1.6 }, { field: "slope", min: 0, max: 36, fade: 8 }],
      },
      {
        forms: [{ from: 0, kind: SHRUB }],
        crown: 0.85, height: 1.4, growth: 4, life: 25, shade: 0.6, seeds: 1.1, spread: 5, minScale: 0.5, maxScale: 1.15,
        habitat: [{ field: "slope", min: 0, max: 36, fade: 7 }, { field: "water", min: 8, max: 10000, fade: 5 }],
      },
    ],
  }],
  // Hay was cut here once: the river's near bends are still open.
  edits: [
    { kind: "exclude", kinds: [YOUNG, SPRUCE, BIRCH, PINE, DEAD], area: { kind: "path", width: 26, points: [100, 80, 60, 40, 20, 0].map((z) => ({ x: riverX(z) - 4, y: z })) } },
    { kind: "exclude", kinds: [YOUNG, SPRUCE, BIRCH, PINE, DEAD, SHRUB], area: { kind: "circle", centre: { x: riverX(52) - 25, y: 52 }, radius: 13 } },
    // The track of a rockfall under the ledge on the west wall, and the view it left.
    ...[[-62, -1, 8], [-54, -7, 13], [-42, -16, 18], [-27, -27, 21]].map(([x, z, radius]) => (
      { kind: "exclude", kinds: [YOUNG, SPRUCE, BIRCH, PINE, DEAD], area: { kind: "circle", centre: { x: x!, y: z! }, radius: radius! } } as const
    )),
  ],
});
