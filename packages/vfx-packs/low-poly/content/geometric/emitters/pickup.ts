import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "angularVelocity": [
    60,
    60
  ],
  "look": {
    "kind": "emissive",
    "opacity": 1
  },
  "bursts": [
    {
      "count": 6,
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
  "duration": 0.05000000074505806,
  "gravity": [
    0,
    0.800000011920929,
    0
  ],
  "lifetime": [
    0.5,
    0.8999999761581421
  ],
  "looping": false,
  "maxParticles": 8,
  "rate": 0,
  "render": {
    "kind": "mesh",
    "mesh": "box"
  },
  "rotation": [
    0,
    90
  ],
  "shape": {
    "kind": "sphere",
    "radius": 0.11999999731779099,
    "surface": false
  },
  "size": [
    0.03500000014901161,
    0.06499999761581421
  ],
  "sizeOverLife": [
    [
      0,
      0
    ],
    [
      0.15000000596046448,
      1
    ],
    [
      0.6499999761581421,
      1
    ],
    [
      1,
      0
    ]
  ],
  "speed": [
    0.10000000149011612,
    0.25
  ]
});
