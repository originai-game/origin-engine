import { file } from "@origingame/engine/author";

// Ancient Ruins guardian state machine: patrol the northern sanctum,
// pursue intruders on sight, search last seen point, and resume patrol.
export default file.behaviour({
  name: "open-world-ruins-guardian",
  routes: {
    ruins: [
      [-2.2, 0, -4.6],
      [2.2, 0, -4.6],
      [2.2, 0, -6.4],
      [-2.2, 0, -6.4],
    ],
  },
  root: {
    kind: "machine",
    initial: "patrol",
    states: [
      {
        name: "patrol",
        body: {
          kind: "action",
          name: "patrol ruins",
          action: { kind: "patrol", route: "ruins", wait: 0.25, loops: true },
        },
        transitions: [
          { to: "chase", checks: [{ operand: "sees", op: "truthy" }] },
          { to: "investigate", checks: [{ operand: "heard", op: "truthy" }] },
        ],
      },
      {
        name: "investigate",
        body: {
          kind: "action",
          name: "check noise",
          action: { kind: "move-to", key: "heardAt" },
        },
        transitions: [
          { to: "chase", checks: [{ operand: "sees", op: "truthy" }] },
          { to: "patrol", after: 2.5 },
        ],
      },
      {
        name: "chase",
        body: {
          kind: "action",
          name: "pursue explorer",
          action: { kind: "chase", key: "target", reach: 1.1 },
        },
        transitions: [
          { to: "search", checks: [{ operand: "sees", op: "is", value: false }] },
        ],
      },
      {
        name: "search",
        body: {
          kind: "action",
          name: "inspect lastSeen",
          action: { kind: "move-to", key: "lastSeen" },
        },
        transitions: [
          { to: "chase", checks: [{ operand: "sees", op: "truthy" }] },
          { to: "patrol", after: 2.5 },
        ],
      },
    ],
  },
});
