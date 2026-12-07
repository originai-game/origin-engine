import { file } from '@origingame/engine/author';
// Blade Slash: At the swing origin, +x forward.
export default file.vfx2d({
  "recipe": {
    "name": "Blade Slash",
    "w": 128,
    "h": 128,
    "frames": 10,
    "fps": 20,
    "loop": false,
    "seed": 103,
    "ramps": {
      "main": [
        "#4872c8",
        "#9cd8ff",
        "#ffffff"
      ],
      "spark": [
        "#ff7a2a",
        "#ffe054",
        "#ffffff"
      ]
    },
    "layers": [
      {
        "type": "slash",
        "ramp": "$main",
        "r": 0.76,
        "th": 0.22,
        "a0": -145,
        "a1": 45,
        "sweep": 0.28,
        "trail": 0.72,
        "erode": 0.55,
        "glow": 0.5
      },
      {
        "type": "streaks",
        "ramp": "$spark",
        "mode": "speed",
        "count": 5,
        "len": 0.65,
        "th": 0.05,
        "dir": 15,
        "speed": 2.2,
        "t0": 0.1,
        "t1": 0.65,
        "glow": 0.5
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "burst",
        "count": 6,
        "x": 0.5,
        "y": -0.2,
        "speed": [
          0.9,
          1.5
        ],
        "drag": 3.0,
        "life": [
          0.25,
          0.5
        ],
        "shape": "star",
        "size": 5,
        "t0": 0.14,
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
