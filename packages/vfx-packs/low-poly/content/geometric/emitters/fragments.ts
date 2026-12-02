import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "angularVelocity": [
    -160,
    160
  ],
  "look": {
    "kind": "emissive",
    "opacity": 1
  },
  "bursts": [
    {
      "count": 28,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "color": [
    0.8999999761581421,
    0.2199999988079071,
    0.11999999731779099,
    1
  ],
  "drag": 1,
  "duration": 0.05000000074505806,
  "gravity": [
    0,
    -1.5,
    0
  ],
  "lifetime": [
    0.4000000059604645,
    1
  ],
  "looping": false,
  "maxParticles": 32,
  "rate": 0,
  "render": {
    "kind": "mesh",
    "mesh": "tetrahedron"
  },
  "rotation": [
    0,
    360
  ],
  "shape": {
    "kind": "sphere",
    "radius": 0.14000000059604645,
    "surface": false
  },
  "size": [
    0.10000000149011612,
    0.23999999463558197
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      0.6000000238418579,
      1
    ],
    [
      1,
      0
    ]
  ],
  "speed": [
    1.2000000476837158,
    3
  ],
  "spread": 180
});
