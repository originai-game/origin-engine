import { file } from "@origingame/engine/author";
const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
// Four fans: ahead (+Z), up, to the right and slanted back; the last stands in the world without turning.
const fan = (at: [number, number, number], along: [number, number, number], color: [number, number, number, number]) => ({
  life: 1, offset: at, node: { kind: "mesh", along, shape: { kind: "rays", count: 16, spread: 70, inner: 0.1, length: [0.3, 1.8], width: 0.07, seed: 5 },
    scale: curve([0, 0.4], [0.3, 1], [1, 1]), effect: { look: { kind: "emissive" }, doubleSided: true, color, alpha: curve([0, 1], [0.7, 1], [1, 0]) } },
} as const);
export default file.vfx({
  duration: 1,
  elements: [
    fan([-1.8, 1, 0], [0, 1, 0], [1, 3, 6, 1]),
    fan([0, 1, 0], [1, 0, 0], [6, 2.4, 0.6, 1]),
    fan([-1.8, 0.6, 0], [-1, 0, 0], [5, 1, 1, 1]),
    fan([2.4, 1, 0], [1, 1, 0], [1, 5, 2, 1]),
    fan([0, 0.4, 0.6], [0, 0, 1], [4, 2, 5, 1]),
  ],
});
