import { file, ref } from "@origingame/engine/author";

// The film's flow: each node plays a segment (a timeline under
// content/segments/) and moves on at its cut. The vigil holds at its
// flow.hold until the conversation with Orin picks a rite, which the game
// takes as the node's #outcome. Every rite is an ending; the Archive's
// gallery follows each.
const outcome = (rite: string) => ({ id: rite, text: { key: `flow.rite.${rite}` }, tags: { outcome: rite }, goto: `rite_${rite}` });

export default file.dialogue({
  name: "archive",
  start: "prologue",
  nodes: [
    {
      id: "prologue",
      segment: ref("base/segments/prologue"),
      flow: { title: "flow.node.prologue", chapter: "flow.chapter.prologue" },
      steps: [{ kind: "goto", node: "vigil" }],
    },
    {
      id: "vigil",
      segment: ref("base/segments/vigil"),
      flow: { title: "flow.node.vigil", chapter: "flow.chapter.vigil", dissolve: 0.8 },
      choices: [outcome("flame"), outcome("storm"), outcome("frost")],
    },
    {
      id: "rite_flame",
      segment: ref("base/segments/rite-flame"),
      flow: { title: "flow.node.flame", ending: "flow.ending.flame", dissolve: 0.4 },
      steps: [{ kind: "goto", node: "archive" }],
    },
    {
      id: "rite_storm",
      segment: ref("base/segments/rite-storm"),
      flow: { title: "flow.node.storm", ending: "flow.ending.storm", dissolve: 0.4 },
      steps: [{ kind: "goto", node: "archive" }],
    },
    {
      id: "rite_frost",
      segment: ref("base/segments/rite-frost"),
      flow: { title: "flow.node.frost", ending: "flow.ending.frost", dissolve: 0.4 },
      steps: [{ kind: "goto", node: "archive" }],
    },
    {
      id: "archive",
      segment: ref("base/segments/archive"),
      flow: { title: "flow.node.archive", chapter: "flow.chapter.archive", dissolve: 1 },
      choices: [{ id: "leave", text: { key: "flow.leave" }, tags: { outcome: "leave" } }],
    },
  ],
});
