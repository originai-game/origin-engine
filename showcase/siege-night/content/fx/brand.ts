import { file } from "@origingame/engine/author";
import { flames, sparks } from "../../lib/effects.ts";

const tongue = (rate: number, radius: number, size: [number, number], life: [number, number]) => {
  const f = flames({ rate, prewarm: true }, { kind: "sphere", radius }, size, { life, speed: [0.05, 0.4], spread: 6, rise: 0.5 });
  return { ...f, asset: { ...f.asset, space: "local" as const, wind: 0 } };
};

// A torch's fire: it stays on the head however fast it is carried, and only its sparks are left behind.
export default file.vfx({
  duration: 4, looping: true,
  elements: [
    { node: tongue(14, 0.12, [1, 1.7], [0.35, 0.6]) },
    { node: tongue(9, 0.18, [0.5, 0.9], [0.25, 0.45]) },
    { offset: [0, 0.4, 0], node: sparks({ rate: 5, prewarm: true }, { kind: "sphere", radius: 0.15 }, [0.6, 1.8], { rise: 1.6, life: [0.5, 1.4], spread: 25 }) },
  ],
});
