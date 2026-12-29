import { file } from "@origingame/engine/author";

export default file.quest({
  id: "crypt",
  title: "quest.crypt",
  stages: [
    { id: "clear", objectives: [{ id: "dead", text: { key: "quest.crypt.dead" } }], next: "leave" },
    { id: "leave", objectives: [{ id: "key", text: { key: "quest.crypt.key" } }, { id: "stair", text: { key: "quest.crypt.stair" } }] },
  ],
});
