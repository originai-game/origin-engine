// Bakes the wood, asphalt and concrete of src/street.ts into assets/textures,
// so the game loads them instead of generating them while it starts.
//
//   bun tools/surfaces.ts          then pin the files with scripts/assets.ts
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { procgen } from "@origingame/engine/generate";
import { loadNativeHost } from "@origingame/engine/node";

loadNativeHost();
const OUT = join(import.meta.dir, "../assets/textures"), SIDE = 1024;

const SURFACES = [
  { name: "wood", pattern: "wood", metres: 1.2, relief: 0.002, color: { r: 0.2, g: 0.1, b: 0.045 } },
  { name: "dark-wood", pattern: "wood", metres: 1.2, relief: 0.002, color: { r: 0.075, g: 0.032, b: 0.018 } },
  { name: "asphalt", pattern: "asphalt", metres: 2.4, relief: 0.012, color: { r: 0.05, g: 0.05, b: 0.053 } },
  { name: "concrete", pattern: "concrete", metres: 1.5, relief: 0.004, color: { r: 0.2, g: 0.2, b: 0.195 } },
] as const;

for (const s of SURFACES) {
  const made = procgen.surface({ pattern: s.pattern, side: SIDE, size: { x: s.metres, y: s.metres }, relief: s.relief, color: s.color, weathering: 0.4, seed: 7 });
  if (!made.ok) throw new Error(`${s.name}: ${made.reason}`);
  // Dark wood is the same wood in another stain: only its colour is its own.
  const maps = [["", made.value.albedo], ...(s.name === "dark-wood" ? [] : [["-n", made.value.normal], ["-orm", made.value.orm]] as const)] as const;
  for (const [suffix, rgba] of maps) {
    const file = join(OUT, `${s.name}${suffix}.png`);
    const run = spawnSync("magick", ["-size", `${SIDE}x${SIDE}`, "-depth", "8", "rgba:-", "-alpha", "off", "-strip", `PNG24:${file}`], { input: rgba });
    if (run.status !== 0) throw new Error(`${file}: ${run.stderr}`);
    console.log(file);
  }
}
