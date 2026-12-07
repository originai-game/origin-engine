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
        "#0078ff",
        "#36f1ff",
        "#ffffff"
      ],
      "spark": [
        "#0088ff",
        "#36f1ff",
        "#e0ffff"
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
        "glow": 1.4
      },
      {
        "type": "flash",
        "ramp": "$spark",
        "r": 0.45,
        "dur": 0.1,
        "glow": 1.4
      }
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "none"
  }
});
