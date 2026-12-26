import { file } from "@origingame/engine/author";
import { billows, curve } from "../../lib/effects.ts";

// One stroke of the bell, from its foot: the sound itself crosses the field at
// 48 m a second (lib/tolls.ts), a shudder in the air with the dust lifting under it.
const REACH = 92, LIFE = REACH / 48;
export default file.vfx({
  duration: LIFE + 0.4,
  elements: [
    { node: { kind: "shake", trauma: 0.5 } },
    { life: 0.3, offset: [0, 4, 0], node: { kind: "light", color: [1, 0.7, 0.36], distance: 30, intensity: curve([0, 240], [1, 0]) } },
    { life: LIFE, offset: [0, 1.6, 0], rotate: [-90, 0, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.9, height: [0, 0.03], segments: 128 } }, scale: curve([0, 1], [1, REACH]), effect: { look: { kind: "distortion", strength: 0.1 }, doubleSided: true, softDepth: 0, alpha: curve([0, 1], [0.8, 0.7], [1, 0]) } } },
    { life: LIFE, offset: [0, 0.25, 0], rotate: [-90, 0, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.93, band: 0.7, segments: 160, height: [0.022, 0], colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]] } }, scale: curve([0, 1], [1, REACH]),
      effect: { look: { kind: "medium" }, doubleSided: true, softDepth: 0.6, color: [0.62, 0.56, 0.48, 0.75], erosion: curve([0, 0.25], [1, 0.6]), erosionSoftness: 0.45, noise: { uv: { tile: [48, 1], scroll: [0, 0.8] } }, alpha: curve([0, 0.5], [0.2, 1], [0.85, 0.6], [1, 0]) } } },
    { offset: [0, 1, 0], node: billows({ burst: 14 }, { kind: "ring", radius: 3 }, [1.2, 2.2], { speed: [6, 12], spread: 10, alpha: 0.35, life: [0.9, 1.8] }) },
  ],
});
