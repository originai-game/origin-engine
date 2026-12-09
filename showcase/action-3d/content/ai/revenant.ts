import { file } from "@origingame/engine/author";

// The revenant: it stands dormant until it sees the knight, roars, then hunts
// him over the navmesh. In reach it strikes (a game action: src/revenant.ts
// plays the move and finishes the action when the move ends) and hunts again.
// Kept at a distance, it hurls a cinder (a game action: src/cinders.ts).
// Losing sight, it walks to where it last saw him.
export default file.behaviour({
  name: "revenant",
  root: {
    kind: "machine",
    initial: "dormant",
    states: [
      {
        name: "dormant",
        body: { kind: "action", name: "stand", action: { kind: "stop" } },
        transitions: [{ to: "roar", checks: [{ operand: "sees", op: "truthy" }] }],
      },
      {
        name: "roar",
        body: { kind: "action", name: "roar", action: { kind: "game", name: "roar", args: [] } },
        transitions: [{ to: "hunt", after: 1.6 }],
      },
      {
        name: "hunt",
        body: { kind: "action", name: "close in", action: { kind: "chase", key: "target", reach: 1.15 } },
        transitions: [
          { to: "strike", checks: [{ operand: "targetDistance", op: "below", value: 1.6 }, { operand: "Revenant.ready", op: "truthy" }] },
          { to: "hurl", checks: [{ operand: "targetDistance", op: "above", value: 6.5 }, { operand: "sees", op: "truthy" }, { operand: "Revenant.ready", op: "truthy" }] },
          { to: "search", checks: [{ operand: "sees", op: "is", value: false }] },
        ],
      },
      {
        name: "strike",
        body: { kind: "action", name: "strike", action: { kind: "game", name: "strike", args: [] } },
        transitions: [{ to: "hunt", after: 0.3, checks: [{ operand: "Revenant.striking", op: "is", value: false }] }],
      },
      {
        name: "hurl",
        body: { kind: "action", name: "hurl", action: { kind: "game", name: "hurl", args: [] } },
        transitions: [{ to: "hunt", after: 0.3, checks: [{ operand: "Revenant.striking", op: "is", value: false }] }],
      },
      {
        name: "search",
        body: { kind: "action", name: "check last seen", action: { kind: "move-to", key: "lastSeen" } },
        transitions: [
          { to: "hunt", checks: [{ operand: "sees", op: "truthy" }] },
          { to: "dormant", after: 4 },
        ],
      },
    ],
  },
});
