import { file, ref } from '@origingame/engine/author';

export default file.effect({
  look: { kind: "emissive" },
  doubleSided: true,
  alpha: { kind: "curve", keys: [[0, 0], [0.18, 1], [0.5, 0.95], [1, 0]] },
  mask: { texture: ref("base/vfx/cinematic-realism/textures/taper"), channel: "red", uv: { tile: [-1, 1], offset: [1, 0] } },
});
