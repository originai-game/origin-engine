import { file } from "@origingame/engine/author";
import { billows, curve, sparks } from "../../lib/effects.ts";

// Everything that leaned on the shield, given back at once: the ground cracks
// under him, and a wall of dust and men goes out ahead (+Z).
export default file.vfx({
  duration: 2.2,
  elements: [
    { life: 0.05, node: { kind: "hit-stop" } },
    { node: { kind: "shake", trauma: 0.38 } },
    { life: 0.2, offset: [0, 1, 1], node: { kind: "screen", blur: curve([0, 0.16], [1, 0]), reach: 30 } },
    { life: 0.34, offset: [0, 1, 1], velocity: [0, 0, 20], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.2, band: 0.75, height: [-0.8, 0] } }, size: [1.5, 0.85, 1], scale: curve([0, 0.7], [1, 3.4]), effect: { look: { kind: "distortion", strength: 0.13 }, doubleSided: true, alpha: curve([0, 1], [0.6, 0.7], [1, 0]) } } },
    { life: 2.2, offset: [0, 0.03, 0.4], node: { kind: "mesh", shape: { kind: "cracks", seed: 7 }, scale: curve([0, 0.3], [0.05, 2.4], [1, 2.5]), effect: { look: { kind: "multiply" }, color: [0.06, 0.05, 0.04, 1], alpha: curve([0, 1], [0.7, 1], [1, 0]) } } },
    ...[-34, -17, 0, 17, 34].map((a, i) => ({ offset: [0, 0.2, 1] as [number, number, number], rotate: [80, a, 0] as [number, number, number], node: billows({ burst: 7 }, { kind: "cone", angleDegrees: 9, radius: 0.5 }, [0.9, 1.9], { speed: [7, 17], spread: 8, alpha: 0.5, life: [0.9, 2], drag: 2.8, grow: 2.3 + 0.1 * i }) })),
    { life: 1.8, offset: [0, 0.1, 1.2], rotate: [58, 0, 0], node: { kind: "debris", count: 60, size: [0.03, 0.2], speed: [5, 14], spread: 44, radius: 0.9, surface: { color: [0.09, 0.07, 0.05], roughness: 1 } } },
    { offset: [0, 1.1, 1], rotate: [80, 0, 0], node: sparks({ burst: 30 }, { kind: "sphere", radius: 0.5 }, [5, 13], { spread: 40, life: [0.2, 0.7] }) },
  ],
});
