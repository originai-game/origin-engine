import { file } from '@origingame/engine/author';
// Critical Impact: At a heavy strike; pair with hitStop.
export default file.vfx2d({
  "recipe": {
    "name": "Critical Impact",
    "w": 144,
    "h": 144,
    "frames": 12,
    "fps": 18,
    "loop": false,
    "seed": 102,
    "ramps": {
      "main": [
        "#9000ff",
        "#ff1e88",
        "#ff68c8",
        "#ffffff"
      ],
      "alt": [
        "#00a8ff",
        "#36f1ff",
        "#e8ffff"
      ],
      "spark": [
        "#0088ff",
        "#36f1ff",
        "#e0ffff"
      ]
    },
    "layers": [
      {
        "type": "rays",
        "ramp": "$alt",
        "count": 10,
        "r": 0.95,
        "width": 0.14,
        "gain": 0.85,
        "t1": 0.55,
        "glow": 1.4
      },
      {
        "type": "star",
        "ramp": "$main",
        "points": 10,
        "r": 0.88,
        "inner": 0.3,
        "sharp": 0.8,
        "pop": 0.2,
        "hollow": 0.85,
        "glow": 1.4
      },
      {
        "type": "ring",
        "ramp": "$spark",
        "r0": 0.25,
        "r1": 0.98,
        "th": 0.11,
        "breakup": 0.55,
        "t0": 0.06,
        "t1": 0.75,
        "glow": 1.4
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "burst",
        "count": 12,
        "speed": [
          1.8,
          2.8
        ],
        "drag": 2.2,
        "life": [
          0.35,
          0.68
        ],
        "shape": "diamond",
        "size": 7,
        "t0": 0.05,
        "glow": 1.4
      },
      {
        "type": "flash",
        "ramp": "$spark",
        "r": 0.55,
        "dur": 0.14,
        "glow": 1.4
      }
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "none"
  }
});
