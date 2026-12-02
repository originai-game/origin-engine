import { file } from "@origingame/engine/author";

// 2D top-down Stone Guardian boss state machine mirroring the 3D garden patrol & slam loop.
export default file.behaviour({
  name: "rpg-stone-guardian-2d",
  routes: {
    garden: [
      [-2.8, 4.8, 0],
      [2.8, 4.8, 0],
      [2.8, 6.2, 0],
      [-2.8, 6.2, 0],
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
          name: "patrol garden",
          action: { kind: "patrol", route: "garden", wait: 0.25, loops: true },
        },
        transitions: [
          { to: "chase", checks: [{ operand: "sees", op: "truthy" }] },
          { to: "chase", checks: [{ operand: "heard", op: "truthy" }] },
        ],
      },
      {
        name: "chase",
        body: {
          kind: "action",
          name: "pursue hero",
          action: { kind: "chase", key: "target", reach: 1.55 },
        },
        transitions: [
          {
            to: "telegraph",
            checks: [
              { operand: "sees", op: "truthy" },
              { operand: "targetDistance", op: "atMost", value: 2.15 },
            ],
          },
          { to: "search", checks: [{ operand: "sees", op: "is", value: false }] },
        ],
      },
      {
        name: "telegraph",
        enter: [{ kind: "stop" }],
        body: {
          kind: "action",
          name: "telegraph slam",
          action: { kind: "wait", seconds: 0.55 },
        },
        transitions: [
          { to: "strike", after: 0.55 },
        ],
      },
      {
        name: "strike",
        enter: [{ kind: "stop" }],
        body: {
          kind: "action",
          name: "guardian strike",
          action: { kind: "game", name: "strike", args: [] },
        },
        transitions: [
          { to: "recover", after: 0.2 },
        ],
      },
      {
        name: "recover",
        enter: [{ kind: "stop" }],
        body: {
          kind: "action",
          name: "recover stance",
          action: { kind: "wait", seconds: 0.65 },
        },
        transitions: [
          { to: "chase", after: 0.65, checks: [{ operand: "sees", op: "truthy" }] },
          { to: "patrol", after: 0.65 },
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
          { to: "patrol", after: 2.2 },
        ],
      },
    ],
  },
});
