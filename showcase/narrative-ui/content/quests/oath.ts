import { file } from "@origingame/engine/author";

// A side duty: keep the sanctum's oath through the inquiry; a covert choice breaks it.
export default file.quest({
  id: "oath",
  title: "quest.oath",
  category: "side",
  stages: [{ id: "keep", objectives: [{ id: "keep", text: { key: "quest.oath.keep" } }] }],
});
