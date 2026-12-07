import { file } from '@origingame/engine/author';
// Energy Beam: Loops from emitter along +x; scale x for length.
export default file.vfx2d({
  "recipe": {
    "name": "Energy Beam",
    "w": 64,
    "h": 24,
    "frames": 8,
    "fps": 14,
    "loop": true,
    "seed": 110,
    "ramps": {
      "main": [
        "#2a4c98",
        "#5cbcf8",
        "#e4faff"
      ],
      "spark": [
        "#c47c28",
        "#fcd84c",
        "#ffffff"
      ]
    },
    "layers": [
      {
        "type": "beam",
        "ramp": "$main",
        "x": -1.4,
        "len": 2.8,
        "th": 0.26,
        "cap": 0.25,
        "wob": 0.1,
        "speed": 2.4,
        "grow": 0
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "ambient",
        "count": 6,
        "area": 0.85,
        "spanX": 0.85,
        "spanY": 0.24,
        "speed": [
          0,
          0.1
        ],
        "life": [
          0.3,
          0.6
        ],
        "shape": "square",
        "size": 2,
        "twinkle": 2
      }
    ],
    "supersample": 1,
    "cleanup": true,
    "outline": "outside",
    "outlineColor": "$lookOutline",
    "line": 1,
    "dither": 0.35
  }
});
