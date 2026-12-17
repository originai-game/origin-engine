import { file, ref } from "@origingame/engine/author";

// The block past the street's end: spawned under its cell when the rider
// comes within its load distance, despawned past its unload distance.
const oak = (i: number, position: [number, number, number]) => ({ name: `far/tree/${i}`, model: ref("base/models/oak"), static: true, components: { "og.Transform": { position } } });

export default file.scene({
  name: "Far block",
  entities: [
    { name: "anchor/dropoff", components: { "og.Transform": { position: [0, 0, 0] } } },
    oak(0, [-6, 0, 4]),
    oak(1, [6, 0, -3]),
    oak(2, [-4, 0, -9]),
  ],
});
