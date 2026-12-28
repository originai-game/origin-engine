import { file, ref } from "@origingame/engine/author";

// What stands about the village: a dry stone wall round the front of a yard,
// open at the gate, a birch and bushes inside it, and more of them wild beyond
// the plots.
type At = [number, number];
// The fronts of the walled plots, from corner to corner, the yard on the left.
const fronts: [At, At][] = [
  [[-51.3, 5.9], [-67, 10.4]], [[-31.1, 7.5], [-46.9, 5.4]], [[-48.9, 12.6], [-35.1, 13.7]], [[-8.6, 15.1], [5.9, 6.9]],
  [[33.5, -6.8], [17.6, -6]], [[27.5, 0.2], [42.6, 0.1]], [[53.8, -9.3], [37.4, -6.7]], [[11.8, 50.5], [14.2, 67.7]], [[20.4, 45.8], [26.3, 32.7]],
];
// The place `along` of a front (0 to 1) and `back` metres into its yard.
const place = ([[ax, az], [bx, bz]]: [At, At], along: number, back: number): At => {
  const dx = bx - ax, dz = bz - az, l = Math.hypot(dx, dz);
  return [ax + dx * along - dz / l * back, az + dz * along + dx / l * back];
};
// A wall from place to place, a panel every two metres.
const wall = ([ax, az]: At, [bx, bz]: At) => {
  const half = Math.atan2(bx - ax, bz - az) / 2, count = Math.round(Math.hypot(bx - ax, bz - az) / 2);
  return Array.from({ length: count }, (_, i) => ({
    at: [ax + (bx - ax) * (i + 0.5) / count, 0, az + (bz - az) * (i + 0.5) / count], turn: [0, Math.sin(half), 0, Math.cos(half)],
  }));
};
const walls = fronts.flatMap((f) => [
  ...wall(place(f, 0, 12), place(f, 0, 0)), ...wall(place(f, 0, 0), place(f, 0.36, 0)), ...wall(place(f, 0.58, 0), place(f, 1, 0)),
]);
const planted = (...spots: At[]) => fronts.flatMap((f) => spots.flatMap(([along, back]) => { const [x, z] = place(f, along, back); return [x, 0, z]; }));
const wild = [{ kind: "mask", field: "road", within: 3 }, { kind: "mask", field: "plots", threshold: 0.5 }] as const;

export default file.scatter({
  kinds: [
    { target: { kind: "model", asset: ref("base/models/yard-wall") } },
    { target: { kind: "model", asset: ref("base/models/birch") } },
    { target: { kind: "model", asset: ref("base/models/shrub") } },
  ],
  project: ref("base/terrain/village"),
  points: [
    { kind: 0, positions: walls.flatMap((w) => w.at), quaternions: walls.flatMap((w) => w.turn) },
    { kind: 1, positions: planted([0.08, 15]) },
    { kind: 2, positions: planted([0.92, 2], [0.07, 5]) },
  ],
  layers: [
    { kind: 1, seed: 3, radius: 7, clusterScale: 45, clusterThreshold: 0.5, footprint: 2, minScale: 0.7, maxScale: 1.3, exclude: wild },
    { kind: 2, seed: 4, radius: 4, clusterScale: 18, clusterThreshold: 0.62, footprint: 0.8, minScale: 0.6, maxScale: 1.2, exclude: wild },
  ],
});
