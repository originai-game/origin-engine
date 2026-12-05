import { file, ref } from "@origingame/engine/author";
import { RITE_PACKS } from "../../lib/rite-packs.ts";
import { PACK_TEXTURES } from "../../lib/streams.ts";

// The Ember Dais at night above the sea of clouds: the painted sky lights the
// stone, the moon keys it cold from behind, and the brazier and lanterns warm
// it from within. Every live segment (the vigil, the rites, the Archive's
// gallery) plays on this stage.
/** The turn that points a light's -Z from `from` at `to`. */
function aim(from: readonly [number, number, number], to: readonly [number, number, number]): [number, number, number, number] {
  const f = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
  const yaw = Math.atan2(-f[0]!, -f[2]!);
  const pitch = Math.atan2(f[1]!, Math.hypot(f[0]!, f[2]!));
  const [cy, sy, cp, sp] = [Math.cos(yaw / 2), Math.sin(yaw / 2), Math.cos(pitch / 2), Math.sin(pitch / 2)];
  // yaw about +Y, then pitch about the turned +X
  return [cy * sp, sy * cp, -sy * sp, cy * cp];
}

// What the dais needs in place before its first live segment draws: the
// start sky, the portraits, the rites' sounds and the rites' packs'
// textures (effects and Mira's skinned figure cannot stream; they are
// small). The dais streams its own texture levels after it is drawn
// (content/models/dais.ts), and the full sky and the gallery's textures
// arrive behind play in the afterglow scene's groups (content/scenes/afterglow.ts).
const riteTextures = Object.entries(PACK_TEXTURES)
  .filter(([pack]) => RITE_PACKS.has(pack))
  .flatMap(([, list]) => list.map((id) => ref(`base/${id}`)));

export default file.scene({
  name: "Ember Dais",
  streams: {
    stage: {
      priority: 10,
      assets: [
        ref("base/sky/archive-night-start"),
        ref("base/portraits/mira"),
        ref("base/portraits/orin"),
        ...["summon", "ignite", "thunder", "frost", "page", "gutter"].map((s) => ref(`base/sfx/${s}`)),
        ...riteTextures,
      ],
    },
  },
  resources: {
    "og.Environment": { map: ref("base/sky/archive-night-start"), background: true, intensity: 0.55, backgroundIntensity: 1 },
    "og.RenderSettings": { autoExposure: false, exposure: 1.0, bloom: true, bloomThreshold: 0.9, bloomIntensity: 0.35 },
  },
  entities: [
    { name: "dais", model: ref("base/models/dais") },
    {
      name: "mira",
      model: ref("base/models/mira"),
      components: { "og.Transform": { position: [0, 0, 1.05] } },
    },
    {
      name: "moon",
      components: {
        "og.Transform": { position: [-4, 8, -6], quaternion: aim([-4, 8, -6], [0, 0, 0]) },
        "og.DirectionalLight": { color: [0.62, 0.74, 1.0], intensity: 2.2, castShadow: true },
      },
    },
    {
      name: "brazier-light",
      components: {
        "og.Transform": { position: [0, 1.1, 0] },
        "og.PointLight": { color: [1, 0.62, 0.3], intensity: 9, distance: 9, radius: 0.3 },
      },
    },
    {
      name: "lantern-left",
      components: {
        "og.Transform": { position: [-2.3, 1.2, 1.1] },
        "og.PointLight": { color: [1, 0.72, 0.4], intensity: 3, distance: 5, radius: 0.15 },
      },
    },
    {
      name: "lantern-right",
      components: {
        "og.Transform": { position: [2.3, 1.2, 1.1] },
        "og.PointLight": { color: [1, 0.72, 0.4], intensity: 3, distance: 5, radius: 0.15 },
      },
    },
    {
      name: "rim",
      components: {
        "og.Transform": { position: [1.5, 2.6, -3.2] },
        "og.PointLight": { color: [0.45, 0.6, 1.0], intensity: 5, distance: 10, radius: 0.5 },
      },
    },
  ],
});
