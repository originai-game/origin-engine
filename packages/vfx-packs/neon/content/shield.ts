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
        "th": 0.03,
        "hex": 0.36,
        "cell": 0.22,
        "fill": 0,
        "shimmer": 1,
        "glow": 0.72
      },
      {
        "type": "particles",
        "ramp": "$main",
        "mode": "orbit",
        "orbitR": 0.83,
        "count": 14,
        "life": [0.34, 0.7],
        "shape": "diamond",
        "size": [6, 1],
        "glow": 1.3
      }
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "none"
  }
});
