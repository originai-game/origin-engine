import { file } from "@origingame/engine/author";

// Arena raider state machine: sweep lanes around cover, investigate gunfire noise,
// pursue the player on sight, and search the last seen position when line of sight breaks.
export default file.behaviour({
  name: "shooter-raider",
  routes: {
    sweep: [
      [-5.6, 0, -4.5],
      [0, 0, -0.4],
      [5.6, 0, -4.5],
      [0, 0, 5.4],
    ],
  },
  root: {
    kind: "machine",
    initial: "advance",
    states: [
      {
        name: "advance",
        body: {
          kind: "action",
          name: "sweep arena",
          action: { kind: "patrol", route: "sweep", wait: 0.2, loops: true },
        },
        transitions: [
          { to: "engage", checks: [{ operand: "sees", op: "truthy" }] },
          { to: "investigate", checks: [{ operand: "heard", op: "truthy" }] },
        ],
      },
      {
        name: "investigate",
        body: {
          kind: "action",
          name: "flank noise",
          action: { kind: "move-to", key: "heardAt" },
        },
        transitions: [
          { to: "engage", checks: [{ operand: "sees", op: "truthy" }] },
          { to: "advance", after: 3.0 },
        ],
      },
      {
        name: "engage",
        body: {
          kind: "action",
          name: "pursue player",
          action: { kind: "chase", key: "target", reach: 2.8 },
        },
        transitions: [
          { to: "search", checks: [{ operand: "sees", op: "is", value: false }] },
        ],
      },
      {
        name: "search",
        body: {
          kind: "action",
          name: "check lastSeen",
          action: { kind: "move-to", key: "lastSeen" },
        },
        transitions: [
          { to: "engage", checks: [{ operand: "sees", op: "truthy" }] },
          { to: "advance", after: 3.0 },
        ],
      },
    ],
  },
});
