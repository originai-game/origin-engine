import { og, defineSystem } from "@origingame/engine";
import { must } from "./kit-support.ts";

// Keep at least a 4:3 horizontal play area on portrait screens; otherwise
// the platformer's next ledge and the arena's side lanes leave the frame.
export const KitFraming = defineSystem("KitFraming", {
  writes: [og.Camera],
}, (_q, _time, world) => {
  const viewport = og.ui.viewport(world);
  must(world.resource(og.Camera)).zoom = Math.min(1, viewport.width / viewport.height / (4 / 3));
});
