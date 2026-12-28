import { file, ref } from "@origingame/engine/author";
import { type Dressing } from "../../lib/dressing.ts";
import { lanes } from "../../lib/dressing-stream.ts";
import { woods } from "../../lib/dressing-woods.ts";
import { yards } from "../../lib/dressing-yards.ts";

// Everything that stands about the valley, in one scatter: the stream's stones
// and its bridge, the woods, and what people planted and put up.
const parts: Dressing[] = [lanes, woods, yards];
const all: Required<Omit<Dressing, "roads">> = { kinds: [], points: [], layers: [], stands: [] };
for (const part of parts) {
  const from = all.kinds.length;
  all.kinds.push(...part.kinds);
  for (const p of part.points ?? []) all.points.push({ ...p, kind: p.kind + from });
  for (const l of part.layers ?? []) all.layers.push({ ...l, kind: (l.kind ?? 0) + from });
  for (const s of part.stands ?? []) all.stands.push({ ...s, species: s.species.map((sp) => ({ ...sp, ...(sp.snag == null ? {} : { snag: sp.snag + from }), forms: (sp.forms ?? []).map((f) => ({ ...f, kind: (f.kind ?? 0) + from })) })) });
}
export default file.scatter({ project: ref("base/terrain/valley"), roads: lanes.roads!, ...all });
