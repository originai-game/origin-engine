import { file } from "@origingame/engine/author";

// 2D top-down colosseum rival state machine: patrol inner ring, chase player on sight,
// and investigate the last seen point if a pillar blocks vision.
export default file.behaviour({
  name: "arena-gladiator-2d",
  routes: {
    ring: [
      [0, 4.4, 0],
      [-3.4, 0, 0],
      [0, -4.4, 0],
      [3.4, 0, 0],
    ],
  },
  root: {
    kind: "machine",
    initial: "prowl",
    states: [
      {
        name: "prowl",
        body: {
          kind: "action",
          name: "patrol arena",
          action: { kind: "patrol", route: "ring", wait: 0.15, loops: true },
        },
        transitions: [
          { to: "engage", checks: [{ operand: "sees", op: "truthy" }] },
          { to: "search", checks: [{ operand: "heard", op: "truthy" }] },
        ],
      },
      {
        name: "engage",
        body: {
          kind: "action",
          name: "close in",
          action: { kind: "chase", key: "target", reach: 1.25 },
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
          { to: "prowl", after: 2.5 },
        ],
      },
    ],
  },
});
