import { file, ref } from '@origingame/engine/author';

// MIT Origin Engine (scripts/vfx-toy.ts). Pellet Trail: on the pellet, moved by the game.
export default file.vfx({
  "duration": 0.5,
  "looping": true,
  "elements": [
    {
      "life": 0.5,
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "model",
          "asset": ref("base/vfx/low-poly/models/puff")
        },
        "effect": ref("base/vfx/low-poly/solid"),
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0,
              0.14
            ],
            [
              1,
              0.14
            ]
          ]
        },
        "color": [
          1,
          0.644,
          0.042,
          1
        ],
        "look": {
          "kind": "emissive",
          "opacity": 1
        }
      }
    },
    {
      "life": 0.5,
      "node": {
        "kind": "trail",
        "lifetime": 0.16,
        "width": [
          0.1,
          0
        ],
        "effect": ref("base/vfx/low-poly/solid"),
        "color": [
          0.965,
          0.93,
          0.871,
          1
        ]
      }
    },
    {
      "node": {
        "kind": "emitter",
        "asset": ref("base/vfx/low-poly/emitters/bullet-puffs")
      }
    }
  ]
});
