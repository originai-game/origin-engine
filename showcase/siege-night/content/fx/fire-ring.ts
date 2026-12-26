import { file } from "@origingame/engine/author";
import { billows, curve, flames, sparks } from "../../lib/effects.ts";

// The fire the enraged Bellbreaker's slam sends along the ground: its front
// runs at the pace src/warlord.ts tests, 4.6 m to 17 m out.
const LIFE = (17 - 4.6) / 13, SPOKES = 20;
export default file.vfx({
  duration: 1.9,
  elements: [
    // Each spoke is a fire that runs outwards and leaves its flames behind it.
    ...Array.from({ length: SPOKES }, (_, i) => {
      const a = (i / SPOKES) * Math.PI * 2, x = Math.sin(a), z = Math.cos(a);
      return { life: LIFE, offset: [x * 4.6, 0, z * 4.6] as [number, number, number], velocity: [x * 13, 0, z * 13] as [number, number, number], node: flames({ rate: 34 }, { kind: "sphere", radius: 0.9 }, [1.1, 2.2], { life: [0.22, 0.45], speed: [0, 0.6] }) };
    }),
    { life: LIFE, offset: [0, 0.1, 0], rotate: [-90, 0, 0], node: { kind: "mesh", scale: curve([0, 4.6], [1, 17]), shape: { kind: "ring", ring: { inner: 0.88, band: 0.75, segments: 96, colors: [[1, 0.8, 0.5, 0], [1, 1, 1, 1], [1, 0.3, 0.1, 0]] } },
      effect: { look: { kind: "emissive" }, doubleSided: true, softDepth: 0, color: [5, 1.2, 0.16, 1], erosion: curve([0, 0.2], [0.8, 0.45], [1, 1]), erosionSoftness: 0.35, noise: { uv: { tile: [26, 1], scroll: [0, 1.2] } } } } },
    { life: LIFE, offset: [0, 0.9, 0], node: { kind: "light", color: [1, 0.42, 0.12], distance: 24, intensity: curve([0, 170], [1, 0]) } },
    { offset: [0, 0.3, 0], node: billows({ burst: 18 }, { kind: "ring", radius: 4 }, [1.4, 2.4], { grey: [0.1, 0.085, 0.075], speed: [7, 13], alpha: 0.35, life: [0.9, 1.8], drag: 1 }) },
    { offset: [0, 0.4, 0], node: sparks({ burst: 60 }, { kind: "ring", radius: 4 }, [5, 12], { life: [0.4, 1.2], spread: 40 }) },
  ],
});
