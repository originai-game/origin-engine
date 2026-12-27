import { file } from "@origingame/engine/author";
import { billows, chaff, curve, sparks } from "../../lib/effects.ts";

// One stroke of the bell, from its foot: the sound crosses the field at 48 m a
// second (lib/tolls.ts), a shudder in the air, and drives what lies on the
// ground before it: dust and hot ash, and past the wall the dry grass.
const REACH = 92, SPEED = 48, LIFE = REACH / SPEED;
/** The ground is level this far from the bell; from here on is grass. */
const LEVEL = 60, GRASS = 26;
const front = Array.from({ length: LEVEL / 4 }, (_, i) => 4 * (i + 1));
export default file.vfx({
  duration: LIFE + 1.4,
  elements: [
    { node: { kind: "shake", trauma: 0.5 } },
    { life: 0.3, offset: [0, 4, 0], node: { kind: "light", color: [1, 0.7, 0.36], distance: 30, intensity: curve([0, 240], [1, 0]) } },
    { life: LIFE, offset: [0, 1.6, 0], rotate: [-90, 0, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.9, height: [0, 0.03], segments: 128 } }, scale: curve([0, 1], [1, REACH]), effect: { look: { kind: "distortion", strength: 0.1 }, doubleSided: true, softDepth: 0, alpha: curve([0, 1], [0.8, 0.7], [1, 0]) } } },
    ...front.flatMap((r) => {
      const at = r / SPEED, ring = { kind: "ring" as const, radius: r, inner: r - 4 };
      const lies = (y: number) => ({ at, offset: [0, y, 0] as [number, number, number] });
      return [
        { ...lies(0.25), node: billows({ burst: Math.round(12 + 1.6 * r) }, ring, [1.6, 3.6], { speed: [7, 15], spread: 7, alpha: 0.55, life: [0.7, 1.5], drag: 2.6, rise: 0.25 }) },
        { ...lies(0.15), node: sparks({ burst: Math.round(8 + 0.9 * r) }, ring, [5, 13], { spread: 24, life: [0.35, 0.9] }) },
        ...(r > GRASS ? [{ ...lies(0.2), node: chaff({ burst: Math.round(1.8 * r) }, ring, [6, 14]) }] : []),
      ];
    }),
  ],
});
