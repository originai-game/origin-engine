import { file } from "@origingame/engine/author";

// Oak boards, one repeat 1.2 m across. The game loads the three textures and
// repeats them by the metre, on a mesh whose UVs are in metres:
//   const map = (part: string) => must(og.load.texture(world, `base/textures/boards${part}`));
//   const orm = map("#orm"), repeat = { x: 1 / 1.2, y: 1 / 1.2 };
//   og.render.standardMaterial(world, {
//     map: map(""), mapRepeat: repeat, normalMap: map("#normal"), normalMapRepeat: repeat,
//     roughnessMap: orm, metalnessMap: orm, metalness: 1, metalnessMapRepeat: repeat, aoMap: orm, aoMapRepeat: repeat,
//   });
export default file.surface({
  pattern: "wood", side: 1024, size: { x: 1.2, y: 1.2 }, relief: 0.002,
  color: { r: 0.2, g: 0.1, b: 0.045 }, weathering: 0.4, seed: 7,
});
