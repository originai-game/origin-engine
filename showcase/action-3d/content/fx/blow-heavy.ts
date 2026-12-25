import { file } from "@origingame/engine/author";

// `blow` with all his weight behind it.
export default file.vfx({
  duration: 0.1,
  params: [{ name: "swing", default: 1 }],
  elements: [
    { life: 5 / 60, when: "swing", node: { kind: "hit-stop" } },
    { node: { kind: "shake", trauma: 0.45 } },
  ],
});
