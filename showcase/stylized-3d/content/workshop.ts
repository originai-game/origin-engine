import { file, ref } from "@origingame/engine/author";

// og bake lightmaps showcase/stylized-3d --scene base/workshop
// West sun stays stationary so the mullions cast sharp shadows even at low bake densities.
const pitch = -0.56, yaw = -1.19;
const cp = Math.cos(pitch / 2), sp = Math.sin(pitch / 2), cy = Math.cos(yaw / 2), sy = Math.sin(yaw / 2);
export default file.scene({
  name: "Quayside Chronometers",
  entities: [
    { name: "quayside", model: ref("base/models/quayside"), static: true },
    { name: "clockbench", model: ref("base/models/clockbench"), static: true },
    { name: "west-sun", components: {
      "og.Transform": { quaternion: [cy * sp, sy * cp, -sy * sp, cy * cp] },
      "og.DirectionalLight": { mobility: "stationary", color: [1, 0.94, 0.82], intensity: 1, castShadow: true, shadowDistance: 10 },
    } },
    { name: "bench-lamp", components: {
      "og.Transform": { position: [0.48, 1.34, -1.71] },
      "og.PointLight": { mobility: "stationary", color: [1, 0.43, 0.14], intensity: 0.36, radius: 0.09, distance: 2.7, castShadow: true },
    } },
    { name: "regulator-probes", components: {
      "og.Transform": { position: [-0.2, 1.55, -1.88] },
      "og.Volume": { size: [1.8, 1.1, 0.84] },
      "og.IrradianceRegion": { spacing: 0.18, update: "baked" },
    } },
    { name: "loft-reflections", components: {
      "og.Transform": { position: [0, 1.6, 0] },
      "og.Volume": { size: [5, 3.2, 5] },
      "og.ReflectionProbe": { mode: "baked", resolution: 128 },
    } },
  ],
});
