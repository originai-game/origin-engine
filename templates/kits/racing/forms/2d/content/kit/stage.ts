import { file, ref } from "@origingame/engine/author";

const STRAIGHT_HALF = 10;

function stadiumPath2D(radius: number): [number, number, number][] {
  // Maps 3D (x, z) -> 2D (x, -z): West straight goes UP (+Y), clockwise around oval.
  const pts: [number, number, number][] = [
    [-radius, 0, 0],
    [-radius, STRAIGHT_HALF, 0],
  ];
  for (let i = 1; i <= 5; i++) {
    const a = Math.PI - (i / 6) * Math.PI; // PI -> 0 (top arc, +Y)
    pts.push([Math.cos(a) * radius, STRAIGHT_HALF + Math.sin(a) * radius, 0]);
  }
  pts.push([radius, STRAIGHT_HALF, 0], [radius, 0, 0], [radius, -STRAIGHT_HALF, 0]);
  for (let i = 1; i <= 5; i++) {
    const a = -(i / 6) * Math.PI; // 0 -> -PI (bottom arc, -Y)
    pts.push([Math.cos(a) * radius, -STRAIGHT_HALF + Math.sin(a) * radius, 0]);
  }
  pts.push([-radius, -STRAIGHT_HALF, 0]);
  return pts;
}

export default file.scene({
  name: "Apex Oval Circuit 2D",
  paths: {
    "center-line": {
      points: stadiumPath2D(14.0),
      kind: "catmullRom",
      closed: true,
    },
    "rival-line-1": {
      points: stadiumPath2D(12.2),
      kind: "catmullRom",
      closed: true,
    },
    "rival-line-2": {
      points: stadiumPath2D(11.4),
      kind: "catmullRom",
      closed: true,
    },
  },
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "kit-player",
      prefab: ref("base/kit/player"),
      components: {
        "og.Transform": { position: [-15.2, -6.2, 0] },
      },
    },
    {
      name: "rival-1",
      prefab: ref("base/kit/rival1"),
      components: {
        "og.Transform": { position: [-12.2, -4.4, 0] },
      },
    },
    {
      name: "rival-2",
      prefab: ref("base/kit/rival2"),
      components: {
        "og.Transform": { position: [-11.4, -8.0, 0] },
      },
    },
    {
      name: "cp-0",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [-14, 0, 0] },
        "og.Collider": { shape: "box", size: [10.6, 2.6, 1], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-1",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [0, 24, 0] },
        "og.Collider": { shape: "box", size: [2.6, 10.6, 1], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-2",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [14, 0, 0] },
        "og.Collider": { shape: "box", size: [10.6, 2.6, 1], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-3",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [0, -24, 0] },
        "og.Collider": { shape: "box", size: [2.6, 10.6, 1], sensor: true, layers: 8 },
      },
    },
    {
      name: "boost-0",
      prefab: ref("base/kit/boost-pad"),
      components: {
        "og.Transform": { position: [-15.2, 5.5, -0.3] },
      },
    },
    {
      name: "boost-1",
      prefab: ref("base/kit/boost-pad"),
      components: {
        "og.Transform": { position: [14.0, 0.0, -0.3] },
      },
    },
  ],
});
