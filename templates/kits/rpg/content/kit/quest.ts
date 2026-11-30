import { file } from "@origingame/engine/author";
export default file.quest({ id: "kit-heal", title: "kit.quest.title", stages: [
  { id: "delivery", objectives: [{ id: "deliver", text: { key: "kit.quest.deliver" }, target: 1, marker: [-1, -1, 0] }] },
] });
