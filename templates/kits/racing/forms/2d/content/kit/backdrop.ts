import { file } from "@origingame/engine/author";

const STRAIGHT_HALF = 10;
const CENTER_R = 14;
const INNER_R = 9.4;
const OUTER_R = 18.6;
const CURB_INNER_R = 9.25;
const CURB_OUTER_R = 18.75;
const WALL_INNER_R = 8.4;
const WALL_OUTER_R = 19.65;

const quatZ = (angle: number): [number, number, number, number] => [0, 0, Math.sin(angle * 0.5), Math.cos(angle * 0.5)];

interface ChildDef {
  readonly name: string;
  readonly components: Record<string, unknown>;
}

const children: ChildDef[] = [];

// Straight asphalt sections (West & East).
children.push(
  {
    name: "road-west",
    components: {
      "og.Transform": { position: [-CENTER_R, 0, 0.5] },
      "og.Sprite": { width: 9.4, height: 20.4, color: [0.15, 0.17, 0.21] },
    },
  },
  {
    name: "road-east",
    components: {
      "og.Transform": { position: [CENTER_R, 0, 0.5] },
      "og.Sprite": { width: 9.4, height: 20.4, color: [0.15, 0.17, 0.21] },
    },
  },
);

// Curved asphalt segments around North (y = +10) and South (y = -10) hairpins.
const ROAD_SEGS = 24;
for (let i = 0; i < ROAD_SEGS; i++) {
  const aN = ((i + 0.5) / ROAD_SEGS) * Math.PI; // 0 .. PI (upper half, +Y)
  children.push({
    name: `road-n-${i}`,
    components: {
      "og.Transform": {
        position: [Math.cos(aN) * CENTER_R, STRAIGHT_HALF + Math.sin(aN) * CENTER_R, 0.5],
        quaternion: quatZ(aN),
      },
      "og.Sprite": { width: 9.4, height: 2.9, color: [0.15, 0.17, 0.21] },
    },
  });
  const aS = Math.PI + ((i + 0.5) / ROAD_SEGS) * Math.PI; // PI .. 2PI (lower half, -Y)
  children.push({
    name: `road-s-${i}`,
    components: {
      "og.Transform": {
        position: [Math.cos(aS) * CENTER_R, -STRAIGHT_HALF + Math.sin(aS) * CENTER_R, 0.5],
        quaternion: quatZ(aS),
      },
      "og.Sprite": { width: 9.4, height: 2.9, color: [0.15, 0.17, 0.21] },
    },
  });
}

// Alternating red & white curbs around straight & curved edges.
let curbIdx = 0;
function addCurb(x: number, y: number, rotZ: number) {
  const red = curbIdx % 2 === 0;
  children.push({
    name: `curb-${curbIdx++}`,
    components: {
      "og.Transform": { position: [x, y, 0.7], quaternion: quatZ(rotZ) },
      "og.Sprite": {
        width: 0.45,
        height: 1.9,
        color: red ? [0.88, 0.16, 0.16] : [0.95, 0.96, 0.98],
      },
    },
  });
}
for (const sideX of [-OUTER_R - 0.15, -INNER_R + 0.15, INNER_R - 0.15, OUTER_R + 0.15]) {
  for (let i = 0; i < 10; i++) addCurb(sideX, -STRAIGHT_HALF + 1 + i * 2, 0);
}
for (let i = 0; i < 20; i++) {
  const aN = ((i + 0.5) / 20) * Math.PI;
  addCurb(Math.cos(aN) * CURB_OUTER_R, STRAIGHT_HALF + Math.sin(aN) * CURB_OUTER_R, aN);
  const aS = Math.PI + ((i + 0.5) / 20) * Math.PI;
  addCurb(Math.cos(aS) * CURB_OUTER_R, -STRAIGHT_HALF + Math.sin(aS) * CURB_OUTER_R, aS);
}
for (let i = 0; i < 12; i++) {
  const aN = ((i + 0.5) / 12) * Math.PI;
  addCurb(Math.cos(aN) * CURB_INNER_R, STRAIGHT_HALF + Math.sin(aN) * CURB_INNER_R, aN);
  const aS = Math.PI + ((i + 0.5) / 12) * Math.PI;
  addCurb(Math.cos(aS) * CURB_INNER_R, -STRAIGHT_HALF + Math.sin(aS) * CURB_INNER_R, aS);
}

// Checkered start/finish line across West straight (-14, 0).
for (let row = 0; row < 2; row++) {
  for (let col = 0; col < 10; col++) {
    const light = (row + col) % 2 === 0;
    children.push({
      name: `sf-${row}-${col}`,
      components: {
        "og.Transform": { position: [-18.2 + col * 0.92, -0.46 + row * 0.92, 0.85] },
        "og.Sprite": {
          width: 0.9,
          height: 0.9,
          color: light ? [0.96, 0.97, 0.98] : [0.08, 0.09, 0.11],
        },
      },
    });
  }
}

// Start/Finish overhead gantry posts & sector beacons.
children.push(
  {
    name: "gantry-left",
    components: {
      "og.Transform": { position: [-19.4, 0, 1.0] },
      "og.Sprite": { width: 0.7, height: 1.4, color: [0.16, 0.85, 0.98] },
    },
  },
  {
    name: "gantry-right",
    components: {
      "og.Transform": { position: [-8.6, 0, 1.0] },
      "og.Sprite": { width: 0.7, height: 1.4, color: [0.16, 0.85, 0.98] },
    },
  },
  {
    name: "infield-tower",
    components: {
      "og.Transform": { position: [0, 0, 0.8] },
      "og.Sprite": { width: 5.4, height: 7.0, color: [0.12, 0.18, 0.28] },
    },
  },
  {
    name: "infield-tower-trim",
    components: {
      "og.Transform": { position: [0, 0, 0.9] },
      "og.Sprite": { width: 4.4, height: 5.6, color: [0.16, 0.80, 0.95] },
    },
  },
  {
    name: "sector-1-stripe",
    components: {
      "og.Transform": { position: [0, 24, 0.75] },
      "og.Sprite": { width: 0.35, height: 9.2, color: [0.98, 0.74, 0.18] },
    },
  },
  {
    name: "sector-2-stripe",
    components: {
      "og.Transform": { position: [14, 0, 0.75] },
      "og.Sprite": { width: 9.2, height: 0.35, color: [0.98, 0.74, 0.18] },
    },
  },
  {
    name: "sector-3-stripe",
    components: {
      "og.Transform": { position: [0, -24, 0.75] },
      "og.Sprite": { width: 0.35, height: 9.2, color: [0.98, 0.74, 0.18] },
    },
  },
);

// Static 2D outer & inner track barrier colliders (at z = 2 relative to backdrop z = -2 -> world z = 0).
children.push(
  {
    name: "wall-west-out",
    components: {
      "og.Transform": { position: [-WALL_OUTER_R, 0, 2] },
      "og.Sprite": { width: 0.5, height: 20.6, color: [0.76, 0.80, 0.86] },
      "og.Collider": { shape: "box", size: [0.6, 20.6, 1], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  },
  {
    name: "wall-east-out",
    components: {
      "og.Transform": { position: [WALL_OUTER_R, 0, 2] },
      "og.Sprite": { width: 0.5, height: 20.6, color: [0.76, 0.80, 0.86] },
      "og.Collider": { shape: "box", size: [0.6, 20.6, 1], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  },
  {
    name: "wall-west-in",
    components: {
      "og.Transform": { position: [-WALL_INNER_R, 0, 2] },
      "og.Sprite": { width: 0.5, height: 20.6, color: [0.76, 0.80, 0.86] },
      "og.Collider": { shape: "box", size: [0.6, 20.6, 1], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  },
  {
    name: "wall-east-in",
    components: {
      "og.Transform": { position: [WALL_INNER_R, 0, 2] },
      "og.Sprite": { width: 0.5, height: 20.6, color: [0.76, 0.80, 0.86] },
      "og.Collider": { shape: "box", size: [0.6, 20.6, 1], friction: 0.04, restitution: 0.15, layers: 1 },
    },
  },
);

const ARC_SEGS = 12;
for (let i = 0; i < ARC_SEGS; i++) {
  const aN = ((i + 0.5) / ARC_SEGS) * Math.PI;
  children.push(
    {
      name: `wall-n-out-${i}`,
      components: {
        "og.Transform": {
          position: [Math.cos(aN) * WALL_OUTER_R, STRAIGHT_HALF + Math.sin(aN) * WALL_OUTER_R, 2],
          quaternion: quatZ(aN),
        },
        "og.Sprite": { width: 0.5, height: 5.5, color: [0.76, 0.80, 0.86] },
        "og.Collider": { shape: "box", size: [0.6, 5.5, 1], friction: 0.04, restitution: 0.15, layers: 1 },
      },
    },
    {
      name: `wall-n-in-${i}`,
      components: {
        "og.Transform": {
          position: [Math.cos(aN) * WALL_INNER_R, STRAIGHT_HALF + Math.sin(aN) * WALL_INNER_R, 2],
          quaternion: quatZ(aN),
        },
        "og.Sprite": { width: 0.5, height: 2.5, color: [0.76, 0.80, 0.86] },
        "og.Collider": { shape: "box", size: [0.6, 2.5, 1], friction: 0.04, restitution: 0.15, layers: 1 },
      },
    },
  );
  const aS = Math.PI + ((i + 0.5) / ARC_SEGS) * Math.PI;
  children.push(
    {
      name: `wall-s-out-${i}`,
      components: {
        "og.Transform": {
          position: [Math.cos(aS) * WALL_OUTER_R, -STRAIGHT_HALF + Math.sin(aS) * WALL_OUTER_R, 2],
          quaternion: quatZ(aS),
        },
        "og.Sprite": { width: 0.5, height: 5.5, color: [0.76, 0.80, 0.86] },
        "og.Collider": { shape: "box", size: [0.6, 5.5, 1], friction: 0.04, restitution: 0.15, layers: 1 },
      },
    },
    {
      name: `wall-s-in-${i}`,
      components: {
        "og.Transform": {
          position: [Math.cos(aS) * WALL_INNER_R, -STRAIGHT_HALF + Math.sin(aS) * WALL_INNER_R, 2],
          quaternion: quatZ(aS),
        },
        "og.Sprite": { width: 0.5, height: 2.5, color: [0.76, 0.80, 0.86] },
        "og.Collider": { shape: "box", size: [0.6, 2.5, 1], friction: 0.04, restitution: 0.15, layers: 1 },
      },
    },
  );
}

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [0, 0, -2] },
      "og.Sprite": { width: 110, height: 120, color: [0.19, 0.46, 0.23] },
    },
    children,
  },
});
