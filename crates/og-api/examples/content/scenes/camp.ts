import { file, ref } from "@origingame/engine/author";

// The island's camp: a scatter's copies under one entity (`scene` also takes
// another scene or a district's buildings), a crate that falls and one fixed,
// each a cooked model with its collider, a lantern as the crate's child, placed
// from it, and a bare anchor the game finds by name.
const crate = (name: string, position: [number, number, number], kind: "fixed" | "dynamic") => ({
  name,
  model: ref("base/models/crate"),
  components: {
    "og.Transform": { position },
    "og.RigidBody": { kind },
    "og.Collider": { shape: "box", size: [0.8, 0.8, 0.8] } as const,
  },
});

export default file.scene({
  name: "Camp",
  entities: [
    { name: "woods", scene: ref("base/scatter/wood") },
    crate("stores", [-20, 8, 10], "dynamic"),
    {
      ...crate("table", [-18, 8, 10], "fixed"),
      children: [{
        name: "lantern",
        components: {
          "og.Transform": { position: [0, 0.7, 0] },
          "og.PointLight": { color: [1, 0.7, 0.4], intensity: 20, distance: 9 },
        },
      }],
    },
    { name: "spawn", components: { "og.Transform": { position: [-20, 8, 14] } } },
  ],
});
