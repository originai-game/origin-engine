import { file, ref } from "@origingame/engine/author";
import { PACK_SHEETS, PACK_TEXTURES } from "../../lib/streams.ts";
import { RITE_PACKS } from "../../lib/rite-packs.ts";

// What streams behind play, once the film is under way: the full-resolution
// night sky, which takes the start sky's place on the dais, and the
// Archive's gallery (every other pack's textures, the 2D volumes' sheets and
// their stages). It places nothing; the film preloads it (src/archive.ts)
// and the Archive waits for its gallery behind the loading screen.
const ids = (m: Readonly<Record<string, readonly string[]>>, keep: (pack: string) => boolean) =>
  Object.entries(m)
    .filter(([pack]) => keep(pack))
    .flatMap(([, list]) => list.map((id) => ref(`base/${id}`)));

export default file.scene({
  name: "Afterglow",
  streams: {
    sky: { priority: 5, assets: [ref("base/sky/archive-night")] },
    gallery: {
      priority: 1,
      assets: [
        ref("base/stages/pixel"),
        ref("base/stages/cartoon"),
        ...ids(PACK_TEXTURES, (p) => !RITE_PACKS.has(p)),
        ...ids(PACK_SHEETS, () => true),
      ],
    },
  },
  entities: [],
});
