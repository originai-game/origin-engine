import { file } from '@origingame/engine/author';
// Debuff: Over a weakened character's head.
export default file.vfx2d({
 "recipe": {
  "name": "Debuff",
  "w": 112,
  "h": 144,
  "frames": 16,
  "fps": 15,
  "loop": false,
  "seed": 73,
  "ramps": {
   "main": [
    "#663796",
    "#c873e5",
    "#ffe2ff"
   ]
  },
  "layers": [
   {
    "type": "puffs",
    "ramp": "$main",
    "count": 5,
    "spread": 0.4,
    "rise": -0.2,
    "r0": 0.14,
    "r1": 0.26,
    "life": [
     0.5,
     0.9
    ],
    "gain": 0.92,
    "emit": 0.2,
    "decay": 0.5,
    "flat": 0.8,
    "y": -0.4
   },
   {
    "type": "particles",
    "ramp": "$main",
    "mode": "burst",
    "count": 10,
    "area": 0.48,
    "areaY": 0.22,
    "y": -0.4,
    "dir": 90,
    "spread": 50,
    "speed": [
     0.4,
     0.8
    ],
    "gravity": 2.5,
    "life": [
     0.5,
     0.8
    ],
    "emit": 0.34,
    "shape": "drop",
    "size": [9, 4]
   }
  ],
  "supersample": 4,
  "cleanup": false,
  "outline": "outside",
  "outlineColor": "#3a2416",
  "line": 2,
  "innerLine": 1
 }
});
