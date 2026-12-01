import { file } from "@origingame/engine/author";

// 2D top-down arena raider state machine: patrol XY lanes around cover, flank gunfire noise,
// pursue the player on sight, and search the last seen point when occluded by cover.
export default file.behaviour({
  name: "shooter-raider-2d",
  routes: {
    sweep: [
      [-5.5, 4.2, 0],
      [0, 0.6, 0],
      [5.5, 4.2, 0],
      [0, -4.5, 0],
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
          action: { kind: "chase", key: "target", reach: 2.6 },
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
