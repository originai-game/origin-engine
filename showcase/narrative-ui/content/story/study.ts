import { file, ref } from "@origingame/engine/author";

export default file.dialogue({
  name: "study",
  start: "arrival",
  nodes: [
    {
      id: "arrival",
      segment: ref("base/segments/arrival"),
      flow: { title: "story.node.arrival", chapter: "story.chapter.1" },
      choices: [
        { id: "inspect_ledger", text: { key: "story.choice.inspect_ledger" }, tags: { immediate: "" }, goto: "ledger" },
        { id: "question_seal", text: { key: "story.choice.question_seal" }, tags: { immediate: "" }, goto: "seal" },
      ],
    },
    {
      id: "ledger",
      segment: ref("base/segments/ledger"),
      flow: { title: "story.node.ledger", chapter: "story.chapter.1", dissolve: 0.35 },
      choices: [
        { id: "share_cipher", text: { key: "story.choice.share_cipher" }, tags: { immediate: "" }, goto: "reckoning" },
        { id: "pocket_cipher", text: { key: "story.choice.pocket_cipher" }, tags: { immediate: "" }, goto: "reckoning" },
      ],
    },
    {
      id: "seal",
      segment: ref("base/segments/seal"),
      flow: { title: "story.node.seal", chapter: "story.chapter.1", dissolve: 0.35 },
      choices: [
        { id: "confront_solen", text: { key: "story.choice.confront_solen" }, tags: { immediate: "" }, goto: "reckoning" },
        { id: "reassure_solen", text: { key: "story.choice.reassure_solen" }, tags: { immediate: "" }, goto: "reckoning" },
      ],
    },
    {
      id: "reckoning",
      segment: ref("base/segments/reckoning"),
      flow: { title: "story.node.reckoning", ending: "story.ending.reckoning", dissolve: 0.4 },
      choices: [
        { id: "reopen", text: { key: "story.choice.reopen" }, tags: { immediate: "" }, goto: "arrival" },
      ],
    },
  ],
});
