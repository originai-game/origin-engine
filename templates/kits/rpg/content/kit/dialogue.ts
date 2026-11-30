import { file } from "@origingame/engine/author";
export default file.dialogue({ name: "kit-healer", start: "request", nodes: [
  { id: "request", steps: [{ kind: "line", id: "request", text: { key: "kit.healer.request" } }, { kind: "end" }] },
  { id: "thanks", steps: [{ kind: "line", id: "thanks", text: { key: "kit.healer.thanks" } }, { kind: "end" }] },
] });
