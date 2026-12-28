import { file, ref } from "@origingame/engine/author";
import { ROAD_LINE } from "../../lib/route.ts";

const trunk = (radius: number) => ({ shape: "cylinder", radius, height: 9, offset: [0, 4.5, 0] }) as const;
const tree = (name: string, radius: number) => ({
  target: { kind: "model", asset: ref(`base/models/${name}`) }, role: "collide", collider: trunk(radius),
  colorVariation: 0.22, hueVariation: 0.16, sway: 1,
}) as const;
const rock = (name: string, radius: number) => ({
  target: { kind: "model", asset: ref(`base/nature/${name}`) }, role: "collide", collider: { shape: "sphere", radius }, colorVariation: 0.15,
}) as const;
/** Off the road: at least `min` metres from its edge as it was laid. */
const off = (min: number) => ({ field: "road", min, max: 100, fade: 0.5 }) as const;
const WOOD = { field: "layer4", min: 0.45, max: 1, fade: 0.25 } as const;

// A beech wood 260 years old, grown and not laid out: saplings crowd where an old tree fell and
// let the light in, and its trunk lies among them. Storms opened gaps the road runs past. In it
// mossed rock, coprosma and shield fern; bushes along its edge; grey boulders out on the flats.
// Every grown trunk and boulder is solid.
const KINDS = [
  tree("beech-old", 0.36), tree("beech-tall", 0.24),
  { target: { kind: "model", asset: ref("base/models/beech-young") }, sway: 1 },
  { target: { kind: "model", asset: ref("base/nature/bush-a") }, colorVariation: 0.3, hueVariation: 0.2, sway: 1 },
  { target: { kind: "model", asset: ref("base/nature/bush-b") }, colorVariation: 0.3, hueVariation: 0.2, sway: 1 },
  rock("moss-rock-a", 1.1), rock("moss-rock-b", 0.85), rock("moss-rock-c", 0.75), rock("boulder", 0.6), rock("slab", 0.4),
  { target: { kind: "model", asset: ref("base/nature/log") }, colorVariation: 0.2 },
  { target: { kind: "model", asset: ref("base/nature/stump") }, colorVariation: 0.2 },
  { target: { kind: "model", asset: ref("base/models/coprosma") }, sway: 1 },
  { target: { kind: "model", asset: ref("base/models/shield-fern") }, sway: 1 },
  { target: { kind: "model", asset: ref("base/models/beech-low") }, sway: 1 },
  rock("boulder-snow", 0.6),
  tree("beech-edge", 0.24),
  { target: { kind: "model", asset: ref("base/models/olearia") }, colorVariation: 0.3, hueVariation: 0.2, sway: 1 },
] as const;
const OLD = 0, TALL = 1, YOUNG = 2, BUSH_A = 3, BUSH_B = 4, MOSS_A = 5, MOSS_B = 6, MOSS_C = 7, BOULDER = 8, SLAB = 9, LOG = 10, STUMP = 11, COPROSMA = 12, FERN = 13, LOW = 14, SNOWED = 15, EDGE = 16, OLEARIA = 17;
const MOSS = { radius: 7, priority: 1, clusterScale: 30, clusterThreshold: 0.5, minScale: 0.25, maxScale: 1, scaleSkew: 1.1, scaleJitter: 0.2, tilt: 14, align: 0.6, sink: 0.18 } as const;
const GREY = { radius: 9, priority: 1, clusterScale: 45, clusterThreshold: 0.5, minScale: 0.3, maxScale: 2, scaleSkew: 1.5, scaleJitter: 0.25, tilt: 18, align: 0.6, sink: 0.15 } as const;
/** Where a storm felled the wood beside the road: x and z, how far round, and the year. */
const GAPS = [[335, 577, 13, 216], [335, 512, 16, 238], [281, 458, 15, 205], [332, 375, 14, 226], [275, 343, 17, 244], [233, 279, 14, 212], [172, 256, 16, 232], [189, 192, 18, 220]] as const;

/** The wood's outermost strip, where its layer gives way to the grass; not along the road that runs through it. */
const MARGIN = [off(7), { field: "layer4", min: 0.16, max: 0.6, fade: 0.14 }] as const;

export default file.scatter({
  kinds: [...KINDS],
  project: ref("base/terrain/valley"),
  stands: [{
    years: 260, seed: 7, step: 4, decay: 75,
    species: [{
      forms: [{ kind: YOUNG, from: 0, size: 0.25 }, { kind: TALL, from: 0.42 }, { kind: OLD, from: 0.86 }], log: LOG, stump: STUMP,
      habitat: [off(3.4), { field: "layer4", min: 0.6, max: 1, fade: 0.35 }], height: 15, crown: 3.4, growth: 34, life: 240, shade: 0.62, seeds: 0.35, arrival: 0.12, spread: 9, minScale: 0.62, maxScale: 1.3, tilt: 5, sink: 0.03,
    }, {
      // Beside it what cannot bear its shade, low and leafy to the ground: it closes the wood's edge and fills what storms opened.
      forms: [{ kind: LOW, from: 0 }], stump: STUMP,
      habitat: [off(3.6), { field: "layer4", min: 0.22, max: 1, fade: 0.2 }], height: 5.5, crown: 1.7, growth: 9, life: 55, shade: 0.22, seeds: 1.1, arrival: 0.5, spread: 14, minScale: 0.6, maxScale: 1.25, tilt: 9, sink: 0.03,
    }, {
      // Where light comes in from the side beech keeps its limbs to the ground, and stands as a wall before the bare stems.
      forms: [{ kind: LOW, from: 0, size: 0.55 }, { kind: EDGE, from: 0.55 }], stump: STUMP,
      habitat: [...MARGIN], height: 10, crown: 2.7, growth: 20, life: 130, shade: 0.35, seeds: 0.8, arrival: 0.4, spread: 10, minScale: 0.6, maxScale: 1.3, tilt: 7, sink: 0.03,
    }],
    disturbances: [
      // Snow and wind have thinned it again and again, so trees of every age stand together.
      ...([[120, 0.3, "nothing"], [165, 0.3, "nothing"], [205, 0.2, "fallen"], [232, 0.16, "fallen"]] as const).map(([year, share, leaves]) => ({ year, share, minSize: 0.45, leaves }) as const),
      ...GAPS.map(([x, y, radius, year]) => ({ year, share: 0.9, minSize: 0.2, leaves: "fallen", azimuth: 60, area: { kind: "circle", centre: { x, y }, radius } }) as const),
    ],
  }],
  layers: [
    // Between the woods beech stands singly and in open groves, a few of them tall, thinning out onto the
    // tussock: no wood ends in a line.
    ...([[TALL, 9, 0.6, 1.25, 0.66], [EDGE, 6.5, 0.45, 1.2, 0.62], [LOW, 5, 0.35, 1.2, 0.59], [OLEARIA, 3.2, 0.45, 1.3, 0.57], [COPROSMA, 2.6, 0.6, 1.5, 0.55]] as const).map(([kind, radius, minScale, maxScale, clusterThreshold]) => ({ kind, seed: 95, radius, priority: 2, footprint: 1.2, density: [off(3), { field: "layer2", max: 0.3, fade: 0.2 }, { field: "layer4", max: 0.4, fade: 0.2 }], clusterScale: 85, clusterThreshold, minScale, maxScale, scaleSkew: 0.4, tilt: 6, sink: 0.03 }) as const),
    ...[BUSH_A, BUSH_B].map((kind) => ({ kind, seed: 4 + kind, radius: 5, priority: 1, footprint: 0.7, density: [off(1.2), { field: "layer0", min: 0.4, max: 1, fade: 0.3 }], clusterScale: 38, clusterThreshold: 0.62, minScale: 0.5, maxScale: 1.2, scaleSkew: 0.6 }) as const),
    // The wood's edge, where its layer gives way to tussock, is a thicket of them.
    ...[BUSH_A, COPROSMA].map((kind) => ({ kind, seed: 60 + kind, radius: 2.4, priority: 1, footprint: 0.5, density: [off(0.9), { field: "layer4", min: 0.2, max: 0.6, fade: 0.12 }], clusterScale: 14, clusterThreshold: 0.45, minScale: 0.6, maxScale: 1.5, scaleSkew: 0.5 }) as const),
    // Before the first trees tree daisy closes the gaps between them, and beech of a few years' growth has stepped out past it.
    { kind: OLEARIA, seed: 71, radius: 2.7, priority: 1, footprint: 0.7, density: [...MARGIN], clusterScale: 13, clusterThreshold: 0.36, minScale: 0.45, maxScale: 1.35, scaleSkew: 0.2, tilt: 8, sink: 0.03 },
    { kind: YOUNG, seed: 73, radius: 3.4, priority: 1, footprint: 0.5, density: [off(7), { field: "layer4", min: 0.06, max: 0.5, fade: 0.08 }], clusterScale: 19, clusterThreshold: 0.45, minScale: 0.35, maxScale: 1.15, scaleSkew: 0.3, tilt: 7 },
    ...[MOSS_A, MOSS_B, MOSS_C].map((kind) => ({ ...MOSS, kind, seed: 10 + kind, density: [off(1.1), WOOD] }) as const),
    ...[BOULDER, SLAB].map((kind) => ({ ...GREY, kind, seed: 18 + kind, density: [off(1.4), { field: "layer2", min: 0.4, max: 1, fade: 0.2 }] }) as const),
    ...[BOULDER, SLAB].map((kind) => ({ ...GREY, kind, seed: 28 + kind, radius: 22, density: [off(1.4), { field: "layer0", min: 0.4, max: 1, fade: 0.2 }] }) as const),
    // Moraine boulders stand out of the snow.
    { ...GREY, kind: SNOWED, seed: 46, radius: 24, maxScale: 2.6, sink: 0.3, density: [off(2.5), { field: "layer9", min: 0.4, max: 1, fade: 0.2 }] },
    // Near the road some lie in loose groups, few of them large.
    { ...GREY, kind: SNOWED, seed: 48, radius: 5, minScale: 0.15, maxScale: 1.1, scaleSkew: 1.8, clusterScale: 21, clusterThreshold: 0.68, sink: 0.25, density: [{ field: "road", min: 3.5, max: 34, fade: 2 }, { field: "layer9", min: 0.3, max: 1, fade: 0.2 }] },
    { kind: LOG, seed: 40, radius: 9, priority: 1, density: [off(1.6), WOOD], minScale: 1.6, maxScale: 3.4, align: 0.95, sink: 0.05 },
    // Beech seedlings, knee-high thickets of them where the floor is not already taken.
    { kind: YOUNG, seed: 48, radius: 0.9, footprint: 0.15, density: [off(0.9), WOOD], clusterScale: 9, clusterThreshold: 0.52, minScale: 0.1, maxScale: 0.4, scaleSkew: 0.8, tilt: 8 },
    { kind: COPROSMA, seed: 44, radius: 2.6, footprint: 0.4, density: [off(0.7), WOOD], clusterScale: 17, clusterThreshold: 0.56, minScale: 0.5, maxScale: 1.4, scaleSkew: 0.4 },
    { kind: FERN, seed: 46, radius: 1.5, footprint: 0.3, density: [off(0.4), WOOD], clusterScale: 11, clusterThreshold: 0.54, minScale: 0.35, maxScale: 0.8, tilt: 8, align: 0.6 },
  ],
  // The lake lies open to the road. The start is cleared for its arch, and what fell across the road the crews have sawn away.
  edits: [{ kind: "exclude", kinds: [TALL, LOW, EDGE, OLEARIA], area: { kind: "circle", centre: { x: -185, y: -255 }, radius: 85 } }, { kind: "exclude", area: { kind: "path", points: [{ x: 386, y: 627 }, { x: 370, y: 601 }], width: 17 } }, { kind: "exclude", kinds: [LOG], area: { kind: "path", points: ROAD_LINE, width: 17 } }],
});
