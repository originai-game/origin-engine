import { file } from '@origingame/engine/author';
// Blast: On the ground where the blast lands.
export default file.vfx2d({
  "recipe": {
    "name": "Blast",
    "w": 56,
    "h": 56,
    "frames": 16,
    "fps": 16,
    "loop": false,
    "seed": 104,
    "ramps": {
      "main": [
        "#6c1c2c",
        "#d84828",
        "#f89c34",
        "#fff4b8"
      ],
      "alt": [
        "#6c9cc0",
        "#b4e8fc",
        "#ffffff"
      ],
      "smoke": [
        "#2c2a3a",
        "#5c5a6c",
        "#9896a4"
      ],
      "spark": [
        "#c47c28",
        "#fcd84c",
        "#ffffff"
      ]
    },
    "layers": [
      {
        "type": "puffs",
        "ramp": "$smoke",
        "count": 8,
        "spread": 0.5,
        "rise": 0.35,
        "r0": 0.16,
        "r1": 0.34,
        "life": [
          0.5,
          0.92
        ],
        "emit": 0.12,
        "gain": 0.8,
        "decay": 0.5,
        "flat": 0.65,
        "t0": 0.18,
        "y": 0.12
      },
      {
        "type": "burst",
        "ramp": "$main",
        "r0": 0.14,
        "r1": 0.68,
        "grow": 0.32,
        "rough": 0.3,
        "cool": 0.5,
        "erode": 0.85,
        "erodeStart": 0.42,
        "t1": 0.78,
        "y": 0.16
      },
      {
        "type": "ring",
        "ramp": "$alt",
        "r0": 0.22,
        "r1": 0.94,
        "th": 0.09,
        "squash": 0.32,
        "breakup": 0.45,
        "y": 0.72,
        "t1": 0.55
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "burst",
        "count": 12,
        "speed": [
          1.6,
          2.6
        ],
        "drag": 2.0,
        "gravity": 1.1,
        "life": [
          0.38,
          0.7
        ],
        "shape": "square",
        "size": 3,
        "t0": 0.05,
        "y": 0.16
      },
      {
        "type": "flash",
        "ramp": "$spark",
        "r": 0.58,
        "dur": 0.1,
        "y": 0.16
      }
    ],
    "pivot": [
      0.5,
      0.84
    ],
    "supersample": 1,
    "cleanup": true,
    "outline": "outside",
    "outlineColor": "$lookOutline",
    "line": 1,
    "dither": 0.35
  }
});
