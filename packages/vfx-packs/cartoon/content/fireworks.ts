import { file } from '@origingame/engine/author';
// Firework: In the sky over a win.
export default file.vfx2d({
 "recipe": {
  "name": "Firework",
  "w": 216,
  "h": 216,
  "frames": 22,
  "fps": 15,
  "loop": false,
  "seed": 69,
  "ramps": {
   "main": [
    "#c23a8e",
    "#ee6ac0",
    "#ffb6e6"
   ],
   "spark": [
    "#e09a14",
    "#ffd23c",
    "#fff3a8"
   ]
  },
  "layers": [
   {
    "type": "particles",
    "ramp": "$spark",
    "mode": "burst",
    "count": 7,
    "y": 0.92,
    "emit": 0.08,
    "drag": 0,
    "dir": -90,
    "spread": 0,
    "speed": [
     3.4,
     4.15
    ],
    "life": [
     0.25,
     0.25
    ],
    "shape": "streak",
    "size": 9
   },
   {
    "type": "particles",
    "ramp": "$main",
    "mode": "burst",
    "count": 24,
    "speed": [
     1.6,
     2
    ],
    "drag": 1.6,
    "gravity": 0.8,
    "life": [
     0.5,
     0.75
    ],
    "shape": "star",
    "size": [10, 4],
    "t0": 0.25,
    "y": -0.1
   },
   {
    "type": "particles",
    "ramp": "$spark",
    "mode": "burst",
    "count": 26,
    "speed": [1.1, 1.7],
    "drag": 1.45,
    "gravity": 0.58,
    "life": [0.52, 0.84],
    "shape": "diamond",
    "size": [6, 2],
    "twinkle": 2,
    "t0": 0.31,
    "y": -0.1
   },
   {
    "type": "ring",
    "ramp": "$main",
    "r0": 0.1,
    "r1": 0.6,
    "th": 0.06,
    "breakup": 0.8,
    "t0": 0.25,
    "t1": 0.5,
    "y": -0.1
   },
   {
    "type": "flash",
    "ramp": "$spark",
    "r": 0.35,
    "dur": 0.08,
    "t0": 0.25,
    "y": -0.1
   }
  ],
  "scale": 0.888889,
  "supersample": 4,
  "cleanup": false,
  "outline": "outside",
  "outlineColor": "#3a2416",
  "line": 2,
  "innerLine": 1
 }
});
