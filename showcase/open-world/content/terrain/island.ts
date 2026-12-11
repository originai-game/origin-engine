import { file, ref } from "@origingame/engine/author";
import { carveGrotto } from "../../lib/carve.ts";
import { ISLAND_DESC, ISLAND_SAMPLES, holeEdits, islandHeights } from "../../lib/grotto.ts";

const tex = (name: string) => ref(`base/terrain/textures/${name}`);

// The island: Ustica's real elevation (lib/ustica.ts, by scripts/terrain-dem.ts)
// under the stages lib/grotto.ts describes (the same heights and description
// og.procgen.heightmap runs in the game), drawn with grass, rock and sand, with
// the cells the grotto replaces cut out by an edit layer.
const holes = carveGrotto().holes;
export default file.terrain({
  source: { kind: "heightfield", field: { columns: ISLAND_SAMPLES, rows: ISLAND_SAMPLES, heights: islandHeights() } },
  generate: { ...ISLAND_DESC, stages: [...(ISLAND_DESC.stages ?? []), { kind: "edit", edits: holes ? holeEdits(holes) : [] }] },
  // Render tiles of 40 quads (80 m): a pyramid of three levels whose finer tiles stream in as a view nears the ground.
  tile: 40,
  layers: [
    {
      albedo: tex("aerial_grass_rock_diff_1k"),
      normal: tex("aerial_grass_rock_nor_gl_1k"),
      color: [0.66, 0.78, 0.54],
      roughness: 0.94,
      tile: 7,
      antiTiling: 0.7,
      macroTint: 0.55,
      macroRelief: 0.5,
      surfaceOnly: true,
    },
    {
      albedo: tex("rock_face_03_grey_1k"),
      normal: tex("rock_face_03_nor_gl_1k"),
      color: [0.76, 0.75, 0.73],
      roughness: 0.9,
      tile: 12,
      triplanar: true,
      antiTiling: 0.5,
      normalStrength: 1.5,
      macroTint: 0.45,
      macroRelief: 0.5,
    },
    {
      albedo: tex("forest_ground_04_diff_1k"),
      normal: tex("forest_ground_04_nor_gl_1k"),
      color: [0.92, 0.85, 0.72],
      roughness: 0.95,
      tile: 3.5,
      antiTiling: 0.6,
      macroTint: 0.3,
      macroRelief: 0.3,
    },
  ],
});
