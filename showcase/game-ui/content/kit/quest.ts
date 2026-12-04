import { file } from "@origingame/engine/author";

export default file.quest({
  id: "kit-heal",
  title: "kit.rpg.quest.title",
  stages: [
    {
      id: "forage",
      objectives: [
        { id: "herbs", text: { key: "kit.rpg.quest.forage" }, target: 3, marker: [-4, 0, -4] },
      ],
    },
    {
      id: "delivery",
      objectives: [
        { id: "deliver", text: { key: "kit.rpg.quest.deliver" }, target: 1, marker: [-1.4, 0, 1.4] },
      ],
    },
  ],
});
