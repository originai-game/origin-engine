import { file, ref } from "@origingame/engine/author";

const STRAIGHT_HALF = 10;
const WALL_INNER_R = 8.4;
const WALL_OUTER_R = 19.65;
const ARC_SEGS = 12;

const quatY = (angle: number): [number, number, number, number] => [0, Math.sin(angle * 0.5), 0, Math.cos(angle * 0.5)];

const wallColliders: Array<{
  readonly name: string;
  readonly components: {
    readonly "og.Transform": {
      readonly position: [number, number, number];
      readonly quaternion?: [number, number, number, number];
    };
    readonly "og.Collider": {
      readonly shape: "box";
      readonly size: [number, number, number];
      readonly friction: number;
      readonly restitution: number;
      readonly layers: number;
    };
  };
}> = [
  {
    name: "ground-col",
    components: {
      "og.Transform": { position: [0, -0.2, 0] },
      "og.Collider": { shape: "box", size: [120, 0.4, 130], friction: 1.0, restitution: 0, layers: 1 },
    },
  },
  {
    name: "wall-west-out",
    components: {
      "og.Transform": { position: [-WALL_OUTER_R, 0.6, 0] },
      "og.Collider": { shape: "box", size: [0.6, 1.4, 20.6], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  },
  {
    name: "wall-east-out",
    components: {
      "og.Transform": { position: [WALL_OUTER_R, 0.6, 0] },
      "og.Collider": { shape: "box", size: [0.6, 1.4, 20.6], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  },
  {
    name: "wall-west-in",
    components: {
      "og.Transform": { position: [-WALL_INNER_R, 0.6, 0] },
      "og.Collider": { shape: "box", size: [0.6, 1.4, 20.6], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  },
  {
    name: "wall-east-in",
    components: {
      "og.Transform": { position: [WALL_INNER_R, 0.6, 0] },
      "og.Collider": { shape: "box", size: [0.6, 1.4, 20.6], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  },
];

for (let i = 0; i < ARC_SEGS; i++) {
  const aN = Math.PI + ((i + 0.5) / ARC_SEGS) * Math.PI;
  wallColliders.push({
    name: `wall-n-out-${i}`,
    components: {
      "og.Transform": {
        position: [Math.cos(aN) * WALL_OUTER_R, 0.6, -STRAIGHT_HALF + Math.sin(aN) * WALL_OUTER_R],
        quaternion: quatY(-aN),
      },
      "og.Collider": { shape: "box", size: [0.6, 1.4, 5.5], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  });
  wallColliders.push({
    name: `wall-n-in-${i}`,
    components: {
      "og.Transform": {
        position: [Math.cos(aN) * WALL_INNER_R, 0.6, -STRAIGHT_HALF + Math.sin(aN) * WALL_INNER_R],
        quaternion: quatY(-aN),
      },
      "og.Collider": { shape: "box", size: [0.6, 1.4, 2.5], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  });

  const aS = ((i + 0.5) / ARC_SEGS) * Math.PI;
  wallColliders.push({
    name: `wall-s-out-${i}`,
    components: {
      "og.Transform": {
        position: [Math.cos(aS) * WALL_OUTER_R, 0.6, STRAIGHT_HALF + Math.sin(aS) * WALL_OUTER_R],
        quaternion: quatY(-aS),
      },
      "og.Collider": { shape: "box", size: [0.6, 1.4, 5.5], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  });
  wallColliders.push({
    name: `wall-s-in-${i}`,
    components: {
      "og.Transform": {
        position: [Math.cos(aS) * WALL_INNER_R, 0.6, STRAIGHT_HALF + Math.sin(aS) * WALL_INNER_R],
        quaternion: quatY(-aS),
      },
      "og.Collider": { shape: "box", size: [0.6, 1.4, 2.5], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  });
}

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    model: ref("base/kit/track-model"),
    children: wallColliders,
  },
});
