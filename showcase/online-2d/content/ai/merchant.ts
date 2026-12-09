import { file } from "@origingame/engine/author";

// The merchant (src/merchant.ts): he keeps his stall a while, strolls about
// the yard on the farm's grid, and walks back to his stall.
export default file.behaviour({
  name: "merchant",
  root: {
    kind: "machine",
    initial: "stall",
    states: [
      { name: "stall", body: { kind: "action", name: "keep the stall", action: { kind: "stop" } }, transitions: [{ to: "stroll", after: 6 }] },
      { name: "stroll", body: { kind: "action", name: "stroll", action: { kind: "wander", radius: 3, wait: 1.5 } }, transitions: [{ to: "back", after: 9 }] },
      { name: "back", body: { kind: "action", name: "back to the stall", action: { kind: "move-to", point: [20.4, 21.2, 0] } }, transitions: [{ to: "stall", after: 5 }] },
    ],
  },
});
