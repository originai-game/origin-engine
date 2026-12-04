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
      ],
      choices: [
        {
          id: "blessing",
          text: { key: "kit.rpg.healer.choice.blessing" },
          steps: [
            { kind: "emit", name: "healer-gift", value: { kind: "literal", value: "blessing" } },
          ],
          goto: "blessing-reply",
        },
        {
          id: "supply",
          text: { key: "kit.rpg.healer.choice.supply" },
          steps: [
            { kind: "emit", name: "healer-gift", value: { kind: "literal", value: "supply" } },
          ],
          goto: "supply-reply",
        },
      ],
    },
    {
      id: "blessing-reply",
      steps: [
        { kind: "line", id: "blessing-reply", speaker: "Healer", text: { key: "kit.rpg.healer.blessingReply" } },
        { kind: "end" },
      ],
    },
    {
      id: "supply-reply",
      steps: [
        { kind: "line", id: "supply-reply", speaker: "Healer", text: { key: "kit.rpg.healer.supplyReply" } },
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
