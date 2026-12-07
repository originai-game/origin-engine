import { file } from '@origingame/engine/author';
// Energy Beam: Loops from emitter along +x; scale x for length.
export default file.vfx2d({
  "recipe": {
    "name": "Energy Beam",
    "w": 176,
    "h": 64,
    "frames": 8,
    "fps": 14,
    "loop": true,
    "seed": 110,
    "ramps": {
      "main": [
        "#1e3ec0",
        "#48b8ff",
        "#e8fbff"
      ],
      "spark": [
        "#ff7a2a",
        "#ffe054",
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
        "grow": 0,
        "glow": 0.5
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
        "shape": "star",
        "size": 4,
        "twinkle": 2,
        "glow": 0.5
      }
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "outside",
    "outlineColor": "$lookOutline",
    "line": 2,
    "innerLine": 1
  }
});
