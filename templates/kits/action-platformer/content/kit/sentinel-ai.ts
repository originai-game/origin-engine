import { file } from "@origingame/engine/author";

export default file.behaviour({
  name: "sentinel-patrol",
  routes: {
    ledge: [
      [-2.7, -0.6, 0],
      [-0.1, -0.6, 0],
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
          name: "patrol-ledge",
          action: {
            kind: "patrol",
            route: "ledge",
            wait: 0.25,
            speed: 1.8,
            loops: true,
          },
        },
        transitions: [
          {
            to: "chase",
            checks: [
              { operand: "sees", op: "truthy" },
              { operand: "targetDistance", op: "atMost", value: 3.0 },
            ],
          },
        ],
      },
      {
        name: "chase",
        body: {
          kind: "action",
          name: "chase-hero",
          action: {
            kind: "chase",
            key: "target",
            reach: 0.7,
            speed: 2.6,
          },
        },
        transitions: [
          {
            to: "patrol",
            checks: [{ operand: "targetDistance", op: "above", value: 3.4 }],
          },
          {
            to: "patrol",
            checks: [{ operand: "sees", op: "is", value: false }],
          },
        ],
      },
    ],
  },
});
