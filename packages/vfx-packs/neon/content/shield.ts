import { file } from '@origingame/engine/author';
// Barrier Field: Loops around a guarded actor.
export default file.vfx2d({
  "recipe": {
    "name": "Barrier Field",
    "w": 128,
    "h": 128,
    "frames": 14,
    "fps": 14,
    "loop": true,
    "seed": 112,
    "ramps": {
      "main": [
        "#0068cc",
        "#20e8ff",
        "#d8ffff"
      ]
    },
    "layers": [
      {
        "type": "bubble",
        "ramp": "$main",
        "r": 0.82,
        "th": 0.09,
        "hex": 1,
        "fill": 0.15,
        "shimmer": 1,
        "glow": 1.4
      }
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "none"
  }
});
