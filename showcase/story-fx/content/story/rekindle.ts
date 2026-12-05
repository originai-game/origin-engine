import { file } from "@origingame/engine/author";

// The vigil's quest, shown in the HUD tracker: hear Orin out, choose a rite,
// then perform it (completed when the rite's segment ends).
export default file.quest({
  id: "rekindle",
  title: "quest.rekindle",
  summary: "quest.rekindle.summary",
  stages: [
    { id: "listen", summary: "quest.rekindle.listen", objectives: [{ id: "hear", text: { key: "quest.rekindle.hear" } }], next: "choose" },
    { id: "choose", summary: "quest.rekindle.choose", objectives: [{ id: "pick", text: { key: "quest.rekindle.pick" } }], next: "rite" },
    { id: "rite", summary: "quest.rekindle.rite", objectives: [{ id: "perform", text: { key: "quest.rekindle.perform" } }] },
  ],
});
