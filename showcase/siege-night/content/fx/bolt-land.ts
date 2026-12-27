import { file } from "@origingame/engine/author";
import { flames, sparks } from "../../lib/effects.ts";

// A fire-bolt strikes and goes on burning where it stands.
export default file.vfx({
  duration: 1.7,
  elements: [
    { offset: [0, 0.1, 0], node: sparks({ burst: 14 }, { kind: "sphere", radius: 0.1 }, [2, 7], { life: [0.2, 0.7], spread: 80 }) },
    { life: 1.3, node: flames({ rate: 11 }, { kind: "sphere", radius: 0.06 }, [0.4, 0.75], { spread: 8 }) },
  ],
});
