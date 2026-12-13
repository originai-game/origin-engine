import { file } from '@origingame/engine/author';
// Spell Circle: Loops on the ground under a caster.
export default file.vfx2d({
 "recipe": {
  "name": "Spell Circle",
  "w": 160,
  "h": 80,
  "frames": 16,
  "fps": 12,
  "loop": true,
  "seed": 83,
  "ramps": {
   "main": [
    "#5e34c0",
    "#9466ec",
    "#cfb0ff",
    "#f6eeff"
   ]
  },
  "layers": [
   {
    "type": "glyph",
    "ramp": "$main",
    "r": 1.52,
    "squash": 0.35,
    "rings": [
     1,
     0.82,
     0.55
    ],
    "star": 6,
    "step": 2,
    "ticks": 12,
    "runes": 6,
    "spin": 1,
    "glow": 0.4
   },
   {
    "type": "particles",
    "ramp": "$main",
    "mode": "orbit",
    "count": 10,
    "orbitR": 1.6,
    "squash": 0.35,
    "life": [0.45, 0.82],
    "shape": "star",
    "size": [6, 2]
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
