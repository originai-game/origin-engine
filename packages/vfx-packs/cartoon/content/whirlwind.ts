import { file } from '@origingame/engine/author';
// Whirlwind: Loops on the ground under a whirlwind.
export default file.vfx2d({
 "recipe": {
  "name": "Whirlwind",
  "w": 136,
  "h": 200,
  "frames": 16,
  "fps": 12,
  "loop": true,
  "seed": 87,
  "ramps": {
   "main": [
    "#3482c8",
    "#7cc6ee",
    "#cdf2ff",
    "#ffffff"
   ],
   "alt": [
    "#4f8a26",
    "#86bf3a",
    "#c8e46a"
   ],
   "smoke": [
    "#d8cfc4",
    "#f4efe8",
    "#ffffff"
   ]
  },
  "layers": [
   {
    "type": "tornado",
    "ramp": "$main",
    "w0": 0.25,
    "w1": 0.8,
    "hgt": 2.32,
    "twist": 2,
    "spin": 2,
    "sway": 0.15,
    "rough": 0.3,
    "y": 1.3
   },
   {
    "type": "puffs",
    "ramp": "$smoke",
    "count": 9,
    "spread": 0.58,
    "flat": 0.35,
    "rise": 0.04,
    "r0": 0.24,
    "r1": 0.32,
    "life": [
     0.9,
     1
    ],
    "dir": 0,
    "cone": 360,
    "speed": 0.1,
    "decay": 0.15,
    "y": -0.97
   },
   {
    "type": "particles",
    "ramp": "$alt",
    "mode": "orbit",
    "count": 4,
    "y": 0.6,
    "orbitR": 0.6,
    "turns": 2,
    "squash": 0.3,
    "life": [
     1,
     1
    ],
    "shape": "leaf",
    "size": 8
   }
  ],
  "pivot": [
   0.5,
   0.878
  ],
  "scale": 0.823529,
  "supersample": 4,
  "cleanup": false,
  "outline": "outside",
  "outlineColor": "#3a2416",
  "line": 2,
  "innerLine": 1
 }
});
