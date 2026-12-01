import { file, ref } from "@origingame/engine/author";

const STRAIGHT_HALF = 10;

function stadiumPath(radius: number, y: number): [number, number, number][] {
  const pts: [number, number, number][] = [
    [-radius, y, 0],
    [-radius, y, -STRAIGHT_HALF],
  ];
  for (let i = 1; i <= 5; i++) {
    const a = Math.PI + (i / 6) * Math.PI;
    pts.push([Math.cos(a) * radius, y, -STRAIGHT_HALF + Math.sin(a) * radius]);
  }
  pts.push([radius, y, -STRAIGHT_HALF], [radius, y, 0], [radius, y, STRAIGHT_HALF]);
  for (let i = 1; i <= 5; i++) {
    const a = (i / 6) * Math.PI;
    pts.push([Math.cos(a) * radius, y, STRAIGHT_HALF + Math.sin(a) * radius]);
  }
  pts.push([-radius, y, STRAIGHT_HALF]);
  return pts;
}

export default file.scene({
  name: "Apex Oval Circuit",
  resources: {
    "og.RenderSettings": {
      autoExposure: false,
      exposure: 1.0,
      bloom: true,
      bloomThreshold: 1.1,
      bloomIntensity: 0.2,
    },
  },
  paths: {
    "center-line": {
      points: stadiumPath(14.0, 0.48),
      kind: "catmullRom",
      closed: true,
    },
    "rival-line-1": {
      points: stadiumPath(12.2, 0.48),
      kind: "catmullRom",
      closed: true,
    },
    "rival-line-2": {
      points: stadiumPath(11.4, 0.48),
      kind: "catmullRom",
      closed: true,
    },
  },
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.382683, -0.239118, -0.099046, 0.886399] },
        "og.DirectionalLight": { color: [1.0, 0.97, 0.92], intensity: 1.85 },
      },
    },
    {
      name: "kit-player",
      prefab: ref("base/kit/player"),
      components: {
        "og.Transform": {
          position: [-15.2, 0.72, 6.2],
          quaternion: [0, 1, 0, 0],
        },
      },
    },
    {
      name: "rival-1",
      prefab: ref("base/kit/rival1"),
      components: {
        "og.Transform": {
          position: [-12.2, 0.48, 4.4],
          quaternion: [0, 1, 0, 0],
        },
      },
    },
    {
      name: "rival-2",
      prefab: ref("base/kit/rival2"),
      components: {
        "og.Transform": {
          position: [-11.4, 0.48, 8.0],
          quaternion: [0, 1, 0, 0],
        },
      },
    },
    {
      name: "cp-0",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [-14, 1.2, 0] },
        "og.Collider": { shape: "box", size: [10.6, 3.0, 2.6], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-1",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [0, 1.2, -24] },
        "og.Collider": { shape: "box", size: [2.6, 3.0, 10.6], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-2",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [14, 1.2, 0] },
        "og.Collider": { shape: "box", size: [10.6, 3.0, 2.6], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-3",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [0, 1.2, 24] },
        "og.Collider": { shape: "box", size: [2.6, 3.0, 10.6], sensor: true, layers: 8 },
      },
    },
    {
      name: "boost-0",
      prefab: ref("base/kit/boost-pad"),
      components: {
        "og.Transform": { position: [-15.2, 0.02, -5.5] },
      },
    },
    {
      name: "boost-1",
      prefab: ref("base/kit/boost-pad"),
      components: {
        "og.Transform": { position: [14.0, 0.02, 0.0] },
      },
    },
  ],
});
