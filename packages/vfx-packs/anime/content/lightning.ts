import { file } from '@origingame/engine/author';
// Arc Discharge: On a shocked target or strike point.
export default file.vfx2d({
  "recipe": {
    "name": "Arc Discharge",
    "w": 112,
    "h": 128,
    "frames": 10,
    "fps": 18,
    "loop": false,
    "seed": 111,
    "ramps": {
      "main": [
        "#1e3ec0",
        "#48b8ff",
        "#e8fbff"
      ],
      "spark": [
        "#4872c8",
        "#9cd8ff",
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
        "thick": 3,
        "flicker": 0.12,
        "hold": 2,
        "fadeStart": 0.68,
        "glow": 0.5
      },
      {
        "type": "flash",
        "ramp": "$spark",
        "r": 0.45,
        "dur": 0.1,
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
