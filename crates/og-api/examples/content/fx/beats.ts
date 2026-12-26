import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// Time only: what belongs to a beat names it, so moving an event moves all that hangs on it.
// The ball stands in for an effect's own shapes.
const ball = { kind: "mesh", shape: { kind: "sphere" }, effect: {} } as const;

export default file.vfx({
  duration: 1.4,
  events: [{ time: 0, name: "gather" }, { time: 0.6, name: "strike" }, { time: 0.75, name: "burst" }],
  elements: [
    { at: "gather", until: "strike", node: { ...ball, scale: curve([0, 0], [1, 0.6]) } },
    { at: "strike", until: "burst", node: { kind: "hit-stop" } },
    { at: "strike", until: "burst", node: { ...ball, scale: 0.3 } },
    { at: "burst", life: 0.5, node: { ...ball, scale: curve([0, 3], [1, 0]) } },
    { at: ["burst", 0.1], life: 0.4, node: { kind: "light", intensity: curve([0, 8], [1, 0]) } },
  ],
});
