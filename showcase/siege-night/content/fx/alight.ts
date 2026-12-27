import { file } from "@origingame/engine/author";
import { flames, sparks } from "../../lib/effects.ts";

// A man on fire: it rides him, and goes on over him where he falls.
export default file.vfx({
  duration: 3.6,
  elements: [
    { life: 3.2, offset: [0, 0.75, 0], node: flames({ rate: 15 }, { kind: "box", halfExtents: [0.2, 0.5, 0.2] }, [0.7, 1.3], { spread: 14 }) },
    { life: 3.2, offset: [0, 1.1, 0], node: sparks({ rate: 9 }, { kind: "sphere", radius: 0.3 }, [0.4, 1.8], { rise: 2, life: [0.6, 1.6] }) },
  ],
});
