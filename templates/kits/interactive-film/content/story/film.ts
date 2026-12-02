import { file, ref } from "@origingame/engine/author";

export default file.dialogue({
  name: "film",
  start: "opening",
  vars: [
    { name: "trust", value: 0, global: true },
    { name: "clue", value: false, global: true },
    { name: "steady", value: false, global: true },
  ],
  strings: {
    "film.choice.opening.stay": "Hold at the archway",
    "film.choice.opening.leave": "Step into the courtyard",
    "film.choice.gatehouse.hesitate": "Lower the lantern",
    "film.choice.gatehouse.signal": "Raise the signal",
    "film.choice.gatehouse.parley": "Invoke the Keeper's oath",
    "film.choice.parley.reason": "Requires Trust 2 (inspect the seal and hold the archway)",
    "film.choice.courtyard.retreat": "Slip into the fog",
    "film.choice.courtyard.intercept": "Seize the lantern",
    "film.choice.courtyard.confront": "Present the wax seal",
    "film.choice.confront.reason": "Inspect a clue first (Trust 1+)",
  },
  nodes: [
    {
      id: "opening",
      segment: ref("base/segments/opening"),
      flow: {
        title: "film.node.opening",
        chapter: "film.chapter.opening",
      },
      choices: [
        {
          id: "stay",
          text: { key: "film.choice.opening.stay" },
          tags: { default: "" },
          steps: [
            {
              kind: "set",
              name: "trust",
              value: {
                kind: "binary",
                op: "add",
                left: { kind: "variable", name: "trust" },
                right: { kind: "literal", value: 1 },
              },
            },
          ],
          goto: "gatehouse",
        },
        {
          id: "leave",
          text: { key: "film.choice.opening.leave" },
          goto: "courtyard",
        },
      ],
    },
    {
      id: "gatehouse",
      segment: ref("base/segments/gatehouse"),
      flow: {
        title: "film.node.gatehouse",
        chapter: "film.chapter.gatehouse",
        dissolve: 0.35,
      },
      choices: [
        {
          id: "hesitate",
          text: { key: "film.choice.gatehouse.hesitate" },
          tags: { default: "" },
          goto: "ending_vigil",
        },
        {
          id: "signal",
          text: { key: "film.choice.gatehouse.signal" },
          tags: { qte: "press:film.react" },
          steps: [
            {
              kind: "set",
              name: "trust",
              value: {
                kind: "binary",
                op: "add",
                left: { kind: "variable", name: "trust" },
                right: { kind: "literal", value: 1 },
              },
            },
            { kind: "set", name: "steady", value: { kind: "literal", value: true } },
          ],
          goto: "resolve_gate",
        },
        {
          id: "parley",
          text: { key: "film.choice.gatehouse.parley" },
          condition: {
            kind: "binary",
            op: "ge",
            left: { kind: "variable", name: "trust" },
            right: { kind: "literal", value: 2 },
          },
          reason: { key: "film.choice.parley.reason" },
          steps: [
            {
              kind: "set",
              name: "trust",
              value: {
                kind: "binary",
                op: "add",
                left: { kind: "variable", name: "trust" },
                right: { kind: "literal", value: 1 },
              },
            },
          ],
          goto: "resolve_gate",
        },
      ],
    },
    {
      id: "resolve_gate",
      steps: [
        {
          kind: "if",
          condition: {
            kind: "binary",
            op: "and",
            left: { kind: "variable", name: "clue" },
            right: {
              kind: "binary",
              op: "ge",
              left: { kind: "variable", name: "trust" },
              right: { kind: "literal", value: 3 },
            },
          },
          node: "ending_truth",
        },
        {
          kind: "if",
          condition: {
            kind: "binary",
            op: "and",
            left: { kind: "variable", name: "steady" },
            right: {
              kind: "binary",
              op: "ge",
              left: { kind: "variable", name: "trust" },
              right: { kind: "literal", value: 2 },
            },
          },
          node: "ending_escape",
        },
        { kind: "goto", node: "ending_vigil" },
      ],
    },
    {
      id: "courtyard",
      segment: ref("base/segments/courtyard"),
      flow: {
        title: "film.node.courtyard",
        chapter: "film.chapter.courtyard",
        dissolve: 0.35,
      },
      choices: [
        {
          id: "retreat",
          text: { key: "film.choice.courtyard.retreat" },
          tags: { default: "" },
          goto: "ending_escape",
        },
        {
          id: "intercept",
          text: { key: "film.choice.courtyard.intercept" },
          tags: { qte: "press:film.react", hotspot: "lantern" },
          steps: [
            {
              kind: "set",
              name: "trust",
              value: {
                kind: "binary",
                op: "add",
                left: { kind: "variable", name: "trust" },
                right: { kind: "literal", value: 1 },
              },
            },
            { kind: "set", name: "steady", value: { kind: "literal", value: true } },
          ],
          goto: "resolve_courtyard",
        },
        {
          id: "confront",
          text: { key: "film.choice.courtyard.confront" },
          condition: {
            kind: "binary",
            op: "and",
            left: { kind: "variable", name: "clue" },
            right: {
              kind: "binary",
              op: "ge",
              left: { kind: "variable", name: "trust" },
              right: { kind: "literal", value: 1 },
            },
          },
          reason: { key: "film.choice.confront.reason" },
          steps: [
            {
              kind: "set",
              name: "trust",
              value: {
                kind: "binary",
                op: "add",
                left: { kind: "variable", name: "trust" },
                right: { kind: "literal", value: 2 },
              },
            },
          ],
          goto: "ending_truth",
        },
      ],
    },
    {
      id: "resolve_courtyard",
      steps: [
        {
          kind: "if",
          condition: {
            kind: "binary",
            op: "and",
            left: {
              kind: "binary",
              op: "and",
              left: { kind: "variable", name: "clue" },
              right: { kind: "variable", name: "steady" },
            },
            right: {
              kind: "binary",
              op: "ge",
              left: { kind: "variable", name: "trust" },
              right: { kind: "literal", value: 2 },
            },
          },
          node: "ending_truth",
        },
        {
          kind: "if",
          condition: {
            kind: "binary",
            op: "and",
            left: { kind: "variable", name: "steady" },
            right: {
              kind: "binary",
              op: "ge",
              left: { kind: "variable", name: "trust" },
              right: { kind: "literal", value: 1 },
            },
          },
          node: "ending_vigil",
        },
        { kind: "goto", node: "ending_escape" },
      ],
    },
    {
      id: "ending_vigil",
      segment: ref("base/segments/ending-vigil"),
      flow: {
        title: "film.node.ending_vigil",
        ending: "film.ending.vigil",
        dissolve: 0.4,
      },
    },
    {
      id: "ending_escape",
      segment: ref("base/segments/ending-escape"),
      flow: {
        title: "film.node.ending_escape",
        ending: "film.ending.escape",
        dissolve: 0.4,
      },
    },
    {
      id: "ending_truth",
      segment: ref("base/segments/ending-truth"),
      flow: {
        title: "film.node.ending_truth",
        ending: "film.ending.truth",
        dissolve: 0.4,
      },
    },
  ],
});
