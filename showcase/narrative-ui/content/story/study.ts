import { file, ref } from "@origingame/engine/author";

const trustBy = (delta: number) => ({
  kind: "set" as const,
  name: "trust",
  value: { kind: "binary" as const, op: "add" as const, left: { kind: "variable" as const, name: "trust" }, right: { kind: "literal" as const, value: delta } },
});
const evidence = (row: string) => ({ kind: "emit" as const, name: "evidence", value: { kind: "literal" as const, value: row } });

// The investigation's flow: each node plays its segment in the study and holds on its choices.
export default file.dialogue({
  name: "study",
  start: "arrival",
  vars: [{ name: "trust", value: 50, global: true }],
  nodes: [
    {
      id: "arrival",
      segment: ref("base/segments/arrival"),
      flow: { title: "story.node.arrival", chapter: "story.chapter.1" },
      choices: [
        { id: "inspect_ledger", kind: "clue", text: { key: "story.choice.inspect_ledger" }, tags: { immediate: "" }, steps: [trustBy(10), evidence("ledger")], goto: "ledger" },
        { id: "question_seal", kind: "trust", text: { key: "story.choice.question_seal" }, tags: { immediate: "" }, steps: [trustBy(5), evidence("seal")], goto: "seal" },
      ],
    },
    {
      id: "ledger",
      segment: ref("base/segments/ledger"),
      flow: { title: "story.node.ledger", dissolve: 0.35 },
      choices: [
        { id: "share_cipher", kind: "trust", text: { key: "story.choice.share_cipher" }, tags: { immediate: "" }, steps: [trustBy(20), evidence("cipher"), evidence("key")], goto: "verdict" },
        { id: "pocket_cipher", kind: "secret", text: { key: "story.choice.pocket_cipher" }, tags: { immediate: "" }, steps: [trustBy(-15), evidence("cipher"), evidence("ribbon"), { kind: "emit", name: "oath_broken" }], goto: "verdict" },
      ],
    },
    {
      id: "seal",
      segment: ref("base/segments/seal"),
      flow: { title: "story.node.seal", dissolve: 0.35 },
      choices: [
        { id: "confront_solen", kind: "secret", text: { key: "story.choice.confront_solen" }, tags: { immediate: "" }, steps: [trustBy(-10), evidence("oath"), evidence("key"), { kind: "emit", name: "oath_broken" }], goto: "verdict" },
        { id: "reassure_solen", kind: "trust", text: { key: "story.choice.reassure_solen" }, tags: { immediate: "" }, steps: [trustBy(20), evidence("oath"), evidence("ribbon")], goto: "verdict" },
      ],
    },
    {
      id: "verdict",
      steps: [
        { kind: "if", condition: { kind: "binary", op: "ge", left: { kind: "variable", name: "trust" }, right: { kind: "literal", value: 60 } }, node: "reckoning_trusted" },
        { kind: "goto", node: "reckoning_guarded" },
      ],
    },
    {
      id: "reckoning_trusted",
      segment: ref("base/segments/reckoning-trusted"),
      flow: { title: "story.node.reckoning", ending: "story.ending.trusted", dissolve: 0.4 },
      choices: [{ id: "reopen", kind: "replay", text: { key: "story.choice.reopen" }, tags: { immediate: "" }, goto: "arrival" }],
    },
    {
      id: "reckoning_guarded",
      segment: ref("base/segments/reckoning-guarded"),
      flow: { title: "story.node.reckoning", ending: "story.ending.guarded", dissolve: 0.4 },
      choices: [{ id: "reopen", kind: "replay", text: { key: "story.choice.reopen" }, tags: { immediate: "" }, goto: "arrival" }],
    },
  ],
});
