import { file } from '@origingame/engine/author';
// Flame Loop: Loops at a brazier or torch base.
export default file.vfx2d({
  "recipe": {
    "name": "Flame Loop",
    "w": 96,
    "h": 128,
    "frames": 14,
    "fps": 14,
    "loop": true,
    "seed": 105,
    "ramps": {
      "main": [
        "#9000ff",
        "#ff1e88",
        "#ff68c8",
        "#ffffff"
      ],
      "spark": [
        "#00a8ff",
        "#36f1ff",
        "#e8ffff"
      ]
    },
    "layers": [
      {
        "type": "flame",
        "ramp": "$main",
        "w": 0.74,
        "hgt": 1.65,
        "taper": 0.46,
        "freq": 2,
        "rough": 0.34,
        "speed": 1.2,
        "flick": 0.28,
        "y": 0.82,
        "glow": 1.4
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "rise",
        "count": 6,
        "y": 0.25,
        "area": 0.32,
        "speed": [
          0.8,
          1.4
        ],
        "life": [
          0.4,
          0.8
        ],
        "wiggle": 0.25,
        "shape": "diamond",
        "size": 4,
        "glow": 1.4
      }
    ],
    "pivot": [
      0.5,
      0.86
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "none"
  }
});
