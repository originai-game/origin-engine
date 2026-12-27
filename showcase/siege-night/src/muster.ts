// Who the two hosts are made of. The horde is rust, hide and red; the city is
// steel and blue: so the sides are told apart before a face is seen. What each
// man is dealt follows from his seed and is only seen: his health, reach and
// pace are his kind's.
import { CrowdMakeup, defineResource, og, type World } from "@origingame/engine";
import { FIT, type Fit } from "../lib/fit.ts";
import { must } from "./must.ts";

/** What the men of each kind are dealt from. */
export const Muster = defineResource("Muster", { raider: CrowdMakeup(), brute: CrowdMakeup(), watch: CrowdMakeup() });
export function startMuster(world: World): void {
  const m = must(world.resource(Muster));
  m.raider = raiders(world); m.brute = brutes(world); m.watch = watch(world);
}

type Body = "captain" | keyof typeof FIT;
type Rgb = readonly [number, number, number];

/** `gear` for each of `men` it fits, in its own place on him. */
function piece(world: World, men: readonly Body[], gear: string, weight = 1, hides: string[] = []) {
  return men.flatMap((body, i) => {
    const at = body === "captain" ? undefined : (FIT[body] as Record<string, Fit>)[gear];
    return at ? [{ model: must(og.load.gltf(world, `base/models/gear/${gear}`)), bone: at.bone, position: at.position, quaternion: at.quaternion, scale: at.scale, weight, bodies: [i], hides }] : [];
  });
}
const bodies = (world: World, men: readonly (readonly [Body, number])[]) => men.map(([body, weight]) => ({ model: must(og.load.gltf(world, `base/models/${body}`)), weight }));
const dyes = (material: string, colours: readonly Rgb[]) => ({ material, colours: colours.map(([r, g, b]) => ({ r, g, b })) });

/** What was modelled in a man's hand goes when he is dealt arms. */
const HELD = ["axe"];

function raiders(world: World): CrowdMakeup {
  const men = [["raider", 3], ["horde-lean", 4], ["horde-stocky", 1.5], ["horde-tall", 3]] as const;
  const on = men.map((m) => m[0]);
  return must(og.anim.crowdMakeup(world, {
    bodies: bodies(world, men),
    slots: [
      { name: "right hand", pieces: [...piece(world, on, "arm-axe", 3, HELD), ...piece(world, on, "arm-cleaver", 3, HELD), ...piece(world, on, "arm-mace", 2, HELD), ...piece(world, on, "arm-spear", 3, HELD)] },
      { name: "head", none: 1, pieces: [...piece(world, on, "helm-spiked", 2), ...piece(world, on, "helm-hood", 2), ...piece(world, on, "helm-skull", 1)] },
      { name: "left arm", none: 2, pieces: piece(world, on, "shield-round") },
    ],
    colours: [
      dyes("body", [[0.86, 0.8, 0.74], [0.62, 0.58, 0.55], [0.74, 0.6, 0.5], [0.95, 0.88, 0.8], [0.52, 0.54, 0.52], [0.44, 0.41, 0.41], [0.68, 0.46, 0.38], [0.5, 0.42, 0.34]]),
      dyes("hide", [[0.88, 0.82, 0.74], [0.5, 0.49, 0.5], [0.64, 0.42, 0.33], [0.34, 0.32, 0.32], [0.58, 0.63, 0.68], [0.72, 0.57, 0.38]]),
      dyes("Material_0", [[1.05, 1.02, 0.98], [0.78, 0.76, 0.74], [0.95, 0.78, 0.64], [0.7, 0.72, 0.76]]),
      dyes("helm", [[1, 1, 1], [0.7, 0.66, 0.62], [0.9, 0.72, 0.58]]),
    ],
    height: { x: 0.95, y: 1.05 }, girth: { x: 0.93, y: 1.08 }, mud: { x: 0.1, y: 0.65 }, dust: { x: 0, y: 0.3 },
  }));
}

function brutes(world: World): CrowdMakeup {
  const on = ["brute"] as const;
  return must(og.anim.crowdMakeup(world, {
    bodies: bodies(world, [["brute", 1]]),
    slots: [
      { name: "right hand", pieces: [...piece(world, on, "arm-axe", 2, HELD), ...piece(world, on, "arm-cleaver", 1, HELD), ...piece(world, on, "arm-mace", 1, HELD)] },
      { name: "left arm", none: 2, pieces: piece(world, on, "shield-round") },
    ],
    colours: [dyes("Material_0", [[1.05, 1, 0.95], [0.72, 0.7, 0.7], [1, 0.74, 0.58], [0.82, 0.82, 0.86]])],
    height: { x: 0.95, y: 1.06 }, girth: { x: 0.94, y: 1.1 }, mud: { x: 0.1, y: 0.65 }, dust: { x: 0, y: 0.3 },
  }));
}

/** The city's own, darker than the captain among them, who must be found at a glance. */
function watch(world: World): CrowdMakeup {
  const men = [["captain", 2], ["city-young", 3], ["city-old", 3]] as const;
  const on = men.map((m) => m[0]);
  return must(og.anim.crowdMakeup(world, {
    bodies: bodies(world, men),
    slots: [{ name: "head", none: 1, pieces: [...piece(world, on, "helm-sallet", 2), ...piece(world, on, "helm-kettle", 2)] }],
    colours: [
      dyes("Material_0", [[0.42, 0.48, 0.62], [0.52, 0.6, 0.76], [0.46, 0.54, 0.72]]),
      dyes("body", [[0.5, 0.54, 0.64], [0.62, 0.66, 0.76], [0.56, 0.62, 0.78], [0.66, 0.64, 0.66]]),
      dyes("helm", [[0.8, 0.82, 0.86], [0.55, 0.57, 0.62]]),
    ],
    height: { x: 0.96, y: 1.05 }, girth: { x: 0.95, y: 1.06 },
  }));
}
