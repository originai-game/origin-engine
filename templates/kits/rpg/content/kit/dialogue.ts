import { file } from "@origingame/engine/author";

export default file.dialogue({
  name: "kit-healer",
  start: "request",
  speakers: [{ id: "Healer", name: "kit.rpg.healer.name" }],
  nodes: [
    {
      id: "request",
      steps: [
        { kind: "line", id: "request", speaker: "Healer", text: { key: "kit.rpg.healer.request" } },
        { kind: "end" },
      ],
    },
    {
      id: "remind",
      steps: [
        { kind: "line", id: "remind", speaker: "Healer", text: { key: "kit.rpg.healer.remind" } },
        { kind: "end" },
      ],
    },
    {
      id: "thanks",
      steps: [
        { kind: "line", id: "thanks", speaker: "Healer", text: { key: "kit.rpg.healer.thanks" } },
        { kind: "end" },
      ],
    },
  ],
});
