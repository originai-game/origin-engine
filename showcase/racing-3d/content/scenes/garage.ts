import { file } from "@origingame/engine/author";

// The garage: a showroom on the hills' far corner where a car is chosen for
// free driving (src/garage.ts), lit by three lamps over the turntable.
export default file.scene({
  name: "Garage",
  entities: [
    { name: "garage/lamp-key", components: { "og.Transform": { position: [56, 9, 52] }, "og.PointLight": { color: [1, 0.92, 0.8], intensity: 400, distance: 30 } } },
    { name: "garage/lamp-fill", components: { "og.Transform": { position: [44, 7, 60] }, "og.PointLight": { color: [0.7, 0.8, 1], intensity: 160, distance: 25 } } },
    { name: "garage/lamp-back", components: { "og.Transform": { position: [50, 6, 44] }, "og.PointLight": { color: [1, 0.6, 0.35], intensity: 120, distance: 20 } } },
  ],
});
