import { file } from '@origingame/engine/author';
// Arc Discharge: On a shocked target or strike point.
export default file.vfx2d({
  "recipe": {
    "name": "Arc Discharge",
    "w": 40,
    "h": 48,
    "frames": 10,
    "fps": 18,
    "loop": false,
    "seed": 111,
    "ramps": {
      "main": [
        "#2a4c98",
        "#5cbcf8",
        "#e4faff"
      ],
      "spark": [
        "#6c9cc0",
        "#b4e8fc",
        "#ffffff"
      ]
    },
    "layers": [
      {
        "type": "bolt",
        "ramp": "$main",
        "mode": "radial",
        "count": 5,
        "len": 0.92,
        "jag": 0.42,
        "depth": 4,
        "branch": 0.25,
        "thick": 1.5,
        "flicker": 0.12,
        "hold": 2,
        "fadeStart": 0.68
      },
      {
        "type": "flash",
        "ramp": "$spark",
        "r": 0.45,
        "dur": 0.1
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
