import { file } from '@origingame/engine/author';
// Sparkle Cast: At the hand or wand casting.
export default file.vfx2d({
 "recipe": {
  "name": "Sparkle Cast",
  "w": 112,
  "h": 112,
  "frames": 14,
  "fps": 16,
  "loop": false,
  "seed": 81,
  "ramps": {
   "main": [
    "#5e34c0",
    "#9466ec",
    "#cfb0ff",
    "#f6eeff"
   ],
   "spark": [
    "#d8cfc4",
    "#f4efe8",
    "#ffffff"
   ]
  },
  "layers": [
   {
    "type": "star",
    "ramp": "$spark",
    "points": 4,
    "r": 0.55,
    "inner": 0.23,
    "sharp": 0.8,
    "pop": 0.18,
    "t1": 0.45
   },
   {
    "type": "ring",
    "ramp": "$main",
    "r0": 0.15,
    "r1": 0.85,
    "th": 0.14,
    "breakup": 0.4,
    "t1": 0.7
   },
   {
    "type": "particles",
    "ramp": "$main",
    "mode": "burst",
    "count": 9,
    "speed": [
     1.65,
     2.35
    ],
    "drag": 1.8,
    "life": [
     0.4,
     0.7
    ],
    "shape": "star",
    "size": [8, 4],
    "emit": 0.16
   },
   {
    "type": "particles",
    "ramp": "$spark",
    "mode": "burst",
    "count": 6,
    "speed": [
     0.6,
     1.2
    ],
    "drag": 2.4,
    "life": [
     0.3,
     0.6
    ],
    "shape": "circle",
    "size": 3,
    "t0": 0.1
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
