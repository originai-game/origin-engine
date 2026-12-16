import { file, ref } from "@origingame/engine/author";

// The garage: a showroom on the hills' far corner where a car is chosen for
// free driving (src/garage.ts), lit by three studio lamps, an overhead area
// softbox (og.RectLight), and a reflection probe bounded by the studio walls.
export default file.scene({
  name: "Garage",
  entities: [
    { name: "garage/turntable", model: ref("base/models/turntable") },
    { name: "garage/east", model: ref("base/models/rally-car") },
    { name: "garage/west", model: ref("base/models/coupe-car") },
    { name: "garage/lamp-key", components: { "og.Transform": { position: [56, 9, 52] }, "og.PointLight": { color: [1, 0.93, 0.82], intensity: 420, distance: 32 } } },
    { name: "garage/lamp-fill", components: { "og.Transform": { position: [44, 7, 60] }, "og.PointLight": { color: [0.68, 0.82, 1], intensity: 180, distance: 26 } } },
    { name: "garage/lamp-back", components: { "og.Transform": { position: [50, 6, 44] }, "og.PointLight": { color: [1, 0.64, 0.36], intensity: 150, distance: 22 } } },
    {
      name: "garage/softbox",
      components: {
        "og.Transform": { position: [50, 8.2, 52], quaternion: [Math.SQRT1_2, 0, 0, Math.SQRT1_2] },
        "og.RectLight": { color: [0.98, 0.98, 1.0], intensity: 18, width: 6.5, height: 3.2 },
      },
    },
    {
      name: "garage/probe",
      components: {
        "og.Transform": { position: [50, 5.2, 52] },
        "og.Volume": { size: [18, 7, 16], fade: 0.5 },
        "og.ReflectionProbe": { mode: "baked", resolution: 64 },
      },
    },
  ],
});
