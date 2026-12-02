import { file } from '@origingame/engine/author';
// Effekseer node 9 "Wave"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-andrewfm01/textures/Shock_wave_ring001_long"
    },
    "channel": "rgba",
    "uv": {
      "offset": [
        0.0,
        0.3828
      ],
      "scroll": [
        0.0,
        2.8125
      ]
    }
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
