<!-- Generated from crates/og-api/api/ and checked effect pack catalogues by og api gen. -->

<a id="vfx-cinematic-realism"></a>
### `vfx:cinematic-realism`

Realistic cinematic effects: explosions, fire and smoke, muzzle flashes, impacts and marks, ballistic sparks, steam, dust, fog, spray, motes and exhaust. Independent of any look. Downloadable pack. Install with `og add vfx cinematic-realism`; list effects with `og api list --kind vfx`.

```json
{
  "manifest": {
    "kind": "vfx",
    "name": "cinematic-realism",
    "version": "1.0.0",
    "description": "Realistic cinematic effects: explosions, fire and smoke, muzzle flashes, impacts and marks, ballistic sparks, steam, dust, fog, spray, motes and exhaust. Independent of any look.",
    "minEngine": "0.9.0",
    "tags": {
      "style": "realistic",
      "dim": "3d",
      "category": [
        "ambient",
        "beam",
        "buff",
        "decal",
        "destruction",
        "explosion",
        "fire",
        "gunfire",
        "heal",
        "hit-spark",
        "level-up",
        "magic-impact",
        "magic-projectile",
        "marker",
        "movement",
        "portal",
        "projectile",
        "shield",
        "slash",
        "smoke",
        "splash",
        "status",
        "ui",
        "vehicle"
      ],
      "element": [
        "arcane",
        "dark",
        "earth",
        "fire",
        "ice",
        "lightning",
        "nature",
        "water",
        "wind"
      ]
    },
    "keywords": [
      "ballistics",
      "cinematic-realism",
      "decals",
      "exhaust",
      "muted",
      "particles",
      "realistic",
      "smoke",
      "sound",
      "vehicles"
    ]
  },
  "bundled": false,
  "effects": [
    {
      "category": "vehicle",
      "durationSeconds": 2,
      "element": "fire",
      "impact": false,
      "keywords": [
        "afterburner",
        "engine",
        "jet",
        "thrust"
      ],
      "loop": true,
      "path": "content/afterburner.ts",
      "title": "Afterburner",
      "type": "vfx"
    },
    {
      "category": "shield",
      "durationSeconds": 2,
      "element": "arcane",
      "impact": false,
      "keywords": [
        "barrier",
        "dome",
        "shield"
      ],
      "loop": true,
      "path": "content/barrier.ts",
      "title": "Barrier Dome",
      "type": "vfx"
    },
    {
      "category": "marker",
      "durationSeconds": 2,
      "impact": false,
      "keywords": [
        "beacon",
        "objective",
        "pillar",
        "quest"
      ],
      "loop": true,
      "path": "content/beacon.ts",
      "title": "Marker Beacon",
      "type": "vfx"
    },
    {
      "category": "projectile",
      "durationSeconds": 1,
      "element": "lightning",
      "impact": false,
      "keywords": [
        "blaster",
        "bolt",
        "energy",
        "plasma"
      ],
      "loop": true,
      "path": "content/bolt.ts",
      "title": "Energy Bolt",
      "type": "vfx"
    },
    {
      "category": "vehicle",
      "durationSeconds": 1.2,
      "element": "fire",
      "impact": true,
      "keywords": [
        "boost",
        "burst",
        "nitro"
      ],
      "loop": false,
      "path": "content/boost.ts",
      "title": "Booster Burst",
      "type": "vfx"
    },
    {
      "category": "destruction",
      "durationSeconds": 2.5,
      "impact": true,
      "keywords": [
        "break",
        "glass",
        "shards",
        "window"
      ],
      "loop": false,
      "path": "content/break-glass.ts",
      "title": "Pane Break",
      "type": "vfx"
    },
    {
      "category": "destruction",
      "durationSeconds": 3.5,
      "element": "earth",
      "impact": true,
      "keywords": [
        "break",
        "rubble",
        "stone",
        "wall"
      ],
      "loop": false,
      "path": "content/break-stone.ts",
      "title": "Masonry Break",
      "type": "vfx"
    },
    {
      "category": "destruction",
      "durationSeconds": 3,
      "element": "nature",
      "impact": true,
      "keywords": [
        "break",
        "crate",
        "planks",
        "wood"
      ],
      "loop": false,
      "path": "content/break-wood.ts",
      "title": "Crate Break",
      "type": "vfx"
    },
    {
      "category": "buff",
      "durationSeconds": 1.6,
      "impact": true,
      "keywords": [
        "buff",
        "empower"
      ],
      "loop": false,
      "path": "content/buff.ts",
      "title": "Rising Strands",
      "type": "vfx"
    },
    {
      "category": "status",
      "durationSeconds": 2,
      "element": "fire",
      "impact": false,
      "keywords": [
        "burn",
        "fire",
        "status"
      ],
      "loop": true,
      "path": "content/burning.ts",
      "title": "Burning",
      "type": "vfx"
    },
    {
      "category": "fire",
      "durationSeconds": 2,
      "element": "fire",
      "impact": false,
      "keywords": [
        "campfire",
        "embers",
        "flames"
      ],
      "loop": true,
      "path": "content/campfire.ts",
      "title": "Campfire",
      "type": "vfx"
    },
    {
      "category": "vehicle",
      "durationSeconds": 2,
      "impact": false,
      "keywords": [
        "car",
        "exhaust",
        "fumes"
      ],
      "loop": true,
      "path": "content/car-exhaust.ts",
      "title": "Road Exhaust",
      "type": "vfx"
    },
    {
      "category": "ui",
      "durationSeconds": 3,
      "impact": true,
      "keywords": [
        "celebration",
        "confetti"
      ],
      "loop": false,
      "path": "content/celebration.ts",
      "title": "Satin Confetti",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.5,
      "element": "arcane",
      "impact": false,
      "keywords": [
        "cast",
        "charge",
        "gather"
      ],
      "loop": true,
      "path": "content/charge.ts",
      "title": "Gathering Charge",
      "type": "vfx"
    },
    {
      "category": "marker",
      "durationSeconds": 1.8,
      "impact": true,
      "keywords": [
        "chest",
        "open",
        "treasure"
      ],
      "loop": false,
      "path": "content/chest-open.ts",
      "title": "Opened Chest",
      "type": "vfx"
    },
    {
      "category": "vehicle",
      "durationSeconds": 2,
      "element": "fire",
      "impact": false,
      "keywords": [
        "damage",
        "engine",
        "fire",
        "smoke",
        "wreck"
      ],
      "loop": true,
      "path": "content/damage-smoke.ts",
      "title": "Damage Smoke",
      "type": "vfx"
    },
    {
      "category": "movement",
      "durationSeconds": 1,
      "impact": true,
      "keywords": [
        "air",
        "dash",
        "dodge",
        "sprint"
      ],
      "loop": false,
      "path": "content/dash.ts",
      "title": "Dash",
      "type": "vfx"
    },
    {
      "category": "status",
      "durationSeconds": 1.6,
      "element": "dark",
      "impact": true,
      "keywords": [
        "curse",
        "debuff",
        "weaken"
      ],
      "loop": false,
      "path": "content/debuff.ts",
      "title": "Sinking Strands",
      "type": "vfx"
    },
    {
      "category": "status",
      "durationSeconds": 3.2,
      "impact": false,
      "keywords": [
        "ash",
        "death",
        "dissolve"
      ],
      "loop": false,
      "path": "content/dissolve.ts",
      "title": "Ash Dissolve",
      "type": "vfx"
    },
    {
      "category": "vehicle",
      "durationSeconds": 2,
      "element": "wind",
      "impact": false,
      "keywords": [
        "dust",
        "helicopter",
        "landing",
        "rotor"
      ],
      "loop": true,
      "path": "content/downwash.ts",
      "title": "Rotor Downwash",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 1.5,
      "element": "water",
      "impact": false,
      "keywords": [
        "drip",
        "drop",
        "leak"
      ],
      "loop": true,
      "path": "content/drip.ts",
      "title": "Drip",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 2.6,
      "element": "earth",
      "impact": true,
      "keywords": [
        "dust"
      ],
      "loop": false,
      "path": "content/dust.ts",
      "title": "Rolling Dust",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "element": "lightning",
      "impact": false,
      "keywords": [
        "arc",
        "electric",
        "short",
        "sparks"
      ],
      "loop": true,
      "path": "content/electric-sparks.ts",
      "title": "Arcing Fault",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "element": "fire",
      "impact": false,
      "keywords": [
        "air",
        "ash",
        "embers"
      ],
      "loop": true,
      "path": "content/embers.ts",
      "title": "Drifting Embers",
      "type": "vfx"
    },
    {
      "category": "vehicle",
      "durationSeconds": 2,
      "impact": false,
      "keywords": [
        "engine",
        "exhaust",
        "trail"
      ],
      "loop": true,
      "path": "content/exhaust.ts",
      "title": "Ion Exhaust",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 5,
      "element": "fire",
      "impact": true,
      "keywords": [
        "airburst",
        "flak",
        "fragments"
      ],
      "loop": false,
      "path": "content/explosion-air.ts",
      "title": "Airburst",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 6,
      "element": "lightning",
      "impact": true,
      "keywords": [
        "energy",
        "plasma",
        "shell"
      ],
      "loop": false,
      "path": "content/explosion-energy.ts",
      "title": "Energy Blast",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 18,
      "element": "fire",
      "impact": true,
      "keywords": [
        "bomb",
        "decal",
        "large",
        "scorch",
        "shockwave"
      ],
      "loop": false,
      "path": "content/explosion-large.ts",
      "title": "Large Blast",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 12,
      "element": "fire",
      "impact": true,
      "keywords": [
        "decal",
        "grenade",
        "scorch",
        "small"
      ],
      "loop": false,
      "path": "content/explosion-small.ts",
      "title": "Grenade Blast",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 5,
      "element": "water",
      "impact": true,
      "keywords": [
        "column",
        "depth-charge",
        "spray",
        "water"
      ],
      "loop": false,
      "path": "content/explosion-water.ts",
      "title": "Depth Blast",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 14,
      "element": "fire",
      "impact": true,
      "keywords": [
        "decal",
        "fireball",
        "scorch",
        "smoke"
      ],
      "loop": false,
      "path": "content/explosion.ts",
      "title": "Cinematic Explosion",
      "type": "vfx"
    },
    {
      "category": "fire",
      "durationSeconds": 2,
      "element": "fire",
      "impact": false,
      "keywords": [
        "blaze",
        "bonfire",
        "flames",
        "smoke"
      ],
      "loop": true,
      "path": "content/fire-large.ts",
      "title": "Large Fire",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "element": "nature",
      "impact": false,
      "keywords": [
        "fireflies",
        "insects",
        "night"
      ],
      "loop": true,
      "path": "content/fireflies.ts",
      "title": "Fireflies",
      "type": "vfx"
    },
    {
      "category": "ui",
      "durationSeconds": 3.2,
      "element": "fire",
      "impact": true,
      "keywords": [
        "burst",
        "celebration",
        "fireworks"
      ],
      "loop": false,
      "path": "content/fireworks.ts",
      "title": "Firework",
      "type": "vfx"
    },
    {
      "category": "fire",
      "durationSeconds": 2,
      "element": "fire",
      "impact": false,
      "keywords": [
        "flamethrower",
        "jet",
        "stream"
      ],
      "loop": true,
      "path": "content/flamethrower.ts",
      "title": "Flame Stream",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 2.5,
      "impact": true,
      "keywords": [
        "flash",
        "flashbang",
        "stun"
      ],
      "loop": false,
      "path": "content/flashbang.ts",
      "title": "Flash Charge",
      "type": "vfx"
    },
    {
      "category": "movement",
      "durationSeconds": 1,
      "element": "earth",
      "impact": true,
      "keywords": [
        "dust",
        "footstep",
        "step"
      ],
      "loop": false,
      "path": "content/footstep-dust.ts",
      "title": "Footstep Dust",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 1,
      "element": "water",
      "impact": true,
      "keywords": [
        "footstep",
        "wade",
        "water"
      ],
      "loop": false,
      "path": "content/footstep-water.ts",
      "title": "Wading Step",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 2,
      "element": "water",
      "impact": false,
      "keywords": [
        "fountain",
        "jet"
      ],
      "loop": true,
      "path": "content/fountain.ts",
      "title": "Fountain Jet",
      "type": "vfx"
    },
    {
      "category": "status",
      "durationSeconds": 2,
      "element": "ice",
      "impact": false,
      "keywords": [
        "freeze",
        "frost",
        "ice",
        "status"
      ],
      "loop": true,
      "path": "content/frozen.ts",
      "title": "Frozen",
      "type": "vfx"
    },
    {
      "category": "projectile",
      "durationSeconds": 2,
      "impact": false,
      "keywords": [
        "grenade",
        "smoke",
        "trail"
      ],
      "loop": true,
      "path": "content/grenade-trail.ts",
      "title": "Grenade Smoke Thread",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "impact": false,
      "keywords": [
        "fog",
        "low",
        "mist"
      ],
      "loop": true,
      "path": "content/ground-fog.ts",
      "title": "Ground Fog",
      "type": "vfx"
    },
    {
      "category": "heal",
      "durationSeconds": 2,
      "element": "nature",
      "impact": true,
      "keywords": [
        "heal",
        "restore"
      ],
      "loop": false,
      "path": "content/heal.ts",
      "title": "Mending Light",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 10,
      "element": "earth",
      "impact": true,
      "keywords": [
        "bullet-hole",
        "chips",
        "decal",
        "impact",
        "masonry",
        "stone"
      ],
      "loop": false,
      "path": "content/impact-concrete.ts",
      "title": "Concrete Impact",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 10,
      "element": "earth",
      "impact": true,
      "keywords": [
        "decal",
        "dirt",
        "impact",
        "sand",
        "soil"
      ],
      "loop": false,
      "path": "content/impact-dirt.ts",
      "title": "Earth Impact",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 1.2,
      "impact": true,
      "keywords": [
        "body",
        "cloth",
        "dust",
        "impact"
      ],
      "loop": false,
      "path": "content/impact-flesh.ts",
      "title": "Cloth Impact",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 10,
      "impact": true,
      "keywords": [
        "decal",
        "fracture",
        "glass",
        "impact",
        "shards"
      ],
      "loop": false,
      "path": "content/impact-glass.ts",
      "title": "Glass Impact",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 1.2,
      "element": "water",
      "impact": true,
      "keywords": [
        "impact",
        "plip",
        "ripple",
        "water"
      ],
      "loop": false,
      "path": "content/impact-water.ts",
      "title": "Water Impact",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 10,
      "element": "nature",
      "impact": true,
      "keywords": [
        "decal",
        "gouge",
        "impact",
        "splinters",
        "wood"
      ],
      "loop": false,
      "path": "content/impact-wood.ts",
      "title": "Timber Impact",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 10,
      "impact": true,
      "keywords": [
        "bullet-hole",
        "decal",
        "impact",
        "sparks"
      ],
      "loop": false,
      "path": "content/impact.ts",
      "title": "Steel Impact",
      "type": "vfx"
    },
    {
      "category": "movement",
      "durationSeconds": 1.4,
      "element": "earth",
      "impact": true,
      "keywords": [
        "dust",
        "impact",
        "jump",
        "landing"
      ],
      "loop": false,
      "path": "content/landing.ts",
      "title": "Landing Dust",
      "type": "vfx"
    },
    {
      "category": "beam",
      "durationSeconds": 1,
      "element": "lightning",
      "impact": false,
      "keywords": [
        "beam",
        "laser",
        "length"
      ],
      "loop": true,
      "path": "content/laser.ts",
      "title": "Laser Beam",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "element": "nature",
      "impact": false,
      "keywords": [
        "autumn",
        "leaves"
      ],
      "loop": true,
      "path": "content/leaves.ts",
      "title": "Falling Leaves",
      "type": "vfx"
    },
    {
      "category": "level-up",
      "durationSeconds": 2.2,
      "impact": true,
      "keywords": [
        "level-up",
        "rank"
      ],
      "loop": false,
      "path": "content/level-up.ts",
      "title": "Level Up",
      "type": "vfx"
    },
    {
      "category": "marker",
      "durationSeconds": 2,
      "impact": false,
      "keywords": [
        "drop",
        "glow",
        "loot",
        "rare"
      ],
      "loop": true,
      "path": "content/loot-glow.ts",
      "title": "Rare Drop Glow",
      "type": "vfx"
    },
    {
      "category": "magic-projectile",
      "durationSeconds": 1,
      "element": "arcane",
      "impact": false,
      "keywords": [
        "bolt",
        "missile",
        "projectile"
      ],
      "loop": true,
      "path": "content/magic-bolt.ts",
      "title": "Arcane Bolt",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 4,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "circle",
        "decal",
        "rune",
        "sigil"
      ],
      "loop": false,
      "path": "content/magic-circle.ts",
      "title": "Drawn Circle",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.8,
      "impact": true,
      "keywords": [
        "magic",
        "wisps"
      ],
      "loop": false,
      "path": "content/magic.ts",
      "title": "Aether Wisps",
      "type": "vfx"
    },
    {
      "category": "decal",
      "durationSeconds": 30,
      "impact": false,
      "keywords": [
        "bullet-hole",
        "decal",
        "mark"
      ],
      "loop": false,
      "path": "content/mark-bullet.ts",
      "title": "Bullet Hole",
      "type": "vfx"
    },
    {
      "category": "decal",
      "durationSeconds": 30,
      "element": "fire",
      "impact": false,
      "keywords": [
        "burn",
        "decal",
        "embers",
        "mark",
        "scorch"
      ],
      "loop": false,
      "path": "content/mark-burn.ts",
      "title": "Burn Mark",
      "type": "vfx"
    },
    {
      "category": "decal",
      "durationSeconds": 30,
      "element": "water",
      "impact": false,
      "keywords": [
        "decal",
        "mark",
        "puddle",
        "wet"
      ],
      "loop": false,
      "path": "content/mark-wet.ts",
      "title": "Wet Patch",
      "type": "vfx"
    },
    {
      "category": "gunfire",
      "durationSeconds": 0.1,
      "element": "fire",
      "impact": true,
      "keywords": [
        "burst",
        "loop",
        "machine-gun",
        "muzzle"
      ],
      "loop": true,
      "path": "content/muzzle-auto.ts",
      "title": "Automatic Fire",
      "type": "vfx"
    },
    {
      "category": "gunfire",
      "durationSeconds": 2.2,
      "element": "fire",
      "impact": true,
      "keywords": [
        "cannon",
        "muzzle",
        "shotgun",
        "sniper"
      ],
      "loop": false,
      "path": "content/muzzle-heavy.ts",
      "title": "Heavy Muzzle Blast",
      "type": "vfx"
    },
    {
      "category": "gunfire",
      "durationSeconds": 1.2,
      "impact": true,
      "keywords": [
        "gas",
        "muzzle",
        "silencer"
      ],
      "loop": false,
      "path": "content/muzzle-suppressed.ts",
      "title": "Suppressed Shot",
      "type": "vfx"
    },
    {
      "category": "gunfire",
      "durationSeconds": 1.4,
      "element": "fire",
      "impact": true,
      "keywords": [
        "muzzle"
      ],
      "loop": false,
      "path": "content/muzzle.ts",
      "title": "Powder Flash",
      "type": "vfx"
    },
    {
      "category": "buff",
      "durationSeconds": 1.2,
      "impact": true,
      "keywords": [
        "pickup"
      ],
      "loop": false,
      "path": "content/pickup.ts",
      "title": "Amber Motes",
      "type": "vfx"
    },
    {
      "category": "status",
      "durationSeconds": 2,
      "element": "nature",
      "impact": false,
      "keywords": [
        "poison",
        "status",
        "toxic"
      ],
      "loop": true,
      "path": "content/poison.ts",
      "title": "Poisoned",
      "type": "vfx"
    },
    {
      "category": "portal",
      "durationSeconds": 2,
      "element": "arcane",
      "impact": false,
      "keywords": [
        "gate",
        "portal",
        "rift"
      ],
      "loop": true,
      "path": "content/portal.ts",
      "title": "Portal",
      "type": "vfx"
    },
    {
      "category": "ui",
      "durationSeconds": 2.2,
      "impact": true,
      "keywords": [
        "burst",
        "coins",
        "reward"
      ],
      "loop": false,
      "path": "content/reward-burst.ts",
      "title": "Reward Fountain",
      "type": "vfx"
    },
    {
      "category": "projectile",
      "durationSeconds": 2,
      "element": "fire",
      "impact": false,
      "keywords": [
        "missile",
        "rocket",
        "smoke-trail"
      ],
      "loop": true,
      "path": "content/rocket.ts",
      "title": "Rocket Motor",
      "type": "vfx"
    },
    {
      "category": "gunfire",
      "durationSeconds": 2.2,
      "impact": false,
      "keywords": [
        "brass",
        "casing",
        "eject",
        "shell"
      ],
      "loop": false,
      "path": "content/shell.ts",
      "title": "Spent Casing",
      "type": "vfx"
    },
    {
      "category": "shield",
      "durationSeconds": 0.8,
      "element": "lightning",
      "impact": true,
      "keywords": [
        "energy",
        "hit",
        "ripple",
        "shield"
      ],
      "loop": false,
      "path": "content/shield-hit.ts",
      "title": "Shield Ripple",
      "type": "vfx"
    },
    {
      "category": "status",
      "durationSeconds": 0.6,
      "element": "lightning",
      "impact": false,
      "keywords": [
        "electric",
        "shock",
        "status",
        "stun"
      ],
      "loop": true,
      "path": "content/shocked.ts",
      "title": "Shocked",
      "type": "vfx"
    },
    {
      "category": "decal",
      "durationSeconds": 20,
      "impact": false,
      "keywords": [
        "brake",
        "decal",
        "mark",
        "skid",
        "tire"
      ],
      "loop": false,
      "path": "content/skid.ts",
      "title": "Skid Mark",
      "type": "vfx"
    },
    {
      "category": "slash",
      "durationSeconds": 0.4,
      "impact": true,
      "keywords": [
        "arc",
        "melee",
        "swing"
      ],
      "loop": false,
      "path": "content/slash.ts",
      "title": "Blade Arc",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 18,
      "impact": false,
      "keywords": [
        "cover",
        "screen",
        "smoke-grenade"
      ],
      "loop": false,
      "path": "content/smoke-grenade.ts",
      "title": "Smoke Screen",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 2,
      "impact": false,
      "keywords": [
        "column",
        "plume",
        "smoke",
        "wreck"
      ],
      "loop": true,
      "path": "content/smoke-plume.ts",
      "title": "Wreck Smoke Column",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 1.2,
      "element": "water",
      "impact": true,
      "keywords": [
        "small",
        "splash",
        "stone"
      ],
      "loop": false,
      "path": "content/splash-small.ts",
      "title": "Small Splash",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 1.6,
      "element": "water",
      "impact": true,
      "keywords": [
        "splash",
        "spray"
      ],
      "loop": false,
      "path": "content/splash.ts",
      "title": "Ballistic Spray",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 2,
      "element": "water",
      "impact": false,
      "keywords": [
        "jet",
        "leak",
        "pipe",
        "steam"
      ],
      "loop": true,
      "path": "content/steam.ts",
      "title": "Steam Leak",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "impact": false,
      "keywords": [
        "dust",
        "motes",
        "shaft",
        "sunbeam"
      ],
      "loop": true,
      "path": "content/sunbeam-dust.ts",
      "title": "Lit Dust",
      "type": "vfx"
    },
    {
      "category": "portal",
      "durationSeconds": 1.4,
      "impact": true,
      "keywords": [
        "appear",
        "spawn",
        "teleport"
      ],
      "loop": false,
      "path": "content/teleport.ts",
      "title": "Arrival Flash",
      "type": "vfx"
    },
    {
      "category": "vehicle",
      "durationSeconds": 0.6,
      "impact": false,
      "keywords": [
        "puff",
        "rcs",
        "spacecraft",
        "thruster"
      ],
      "loop": false,
      "path": "content/thruster.ts",
      "title": "Attitude Jet",
      "type": "vfx"
    },
    {
      "category": "vehicle",
      "durationSeconds": 2,
      "impact": false,
      "keywords": [
        "burnout",
        "drift",
        "smoke",
        "tire"
      ],
      "loop": true,
      "path": "content/tire-smoke.ts",
      "title": "Tyre Smoke",
      "type": "vfx"
    },
    {
      "category": "projectile",
      "durationSeconds": 1,
      "element": "fire",
      "impact": false,
      "keywords": [
        "bullet",
        "streak",
        "tracer"
      ],
      "loop": true,
      "path": "content/tracer.ts",
      "title": "Tracer Round",
      "type": "vfx"
    },
    {
      "category": "vehicle",
      "durationSeconds": 2,
      "element": "water",
      "impact": false,
      "keywords": [
        "boat",
        "foam",
        "spray",
        "wake"
      ],
      "loop": true,
      "path": "content/wake.ts",
      "title": "Hull Wake",
      "type": "vfx"
    },
    {
      "category": "vehicle",
      "durationSeconds": 1.6,
      "impact": true,
      "keywords": [
        "hyperspace",
        "jump",
        "warp"
      ],
      "loop": false,
      "path": "content/warp.ts",
      "title": "Jump Flash",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 2,
      "element": "water",
      "impact": false,
      "keywords": [
        "foam",
        "mist",
        "spray",
        "waterfall"
      ],
      "loop": true,
      "path": "content/waterfall-mist.ts",
      "title": "Waterfall Mist",
      "type": "vfx"
    },
    {
      "category": "vehicle",
      "durationSeconds": 2,
      "element": "earth",
      "impact": false,
      "keywords": [
        "dust",
        "gravel",
        "offroad",
        "wheel"
      ],
      "loop": true,
      "path": "content/wheel-dust.ts",
      "title": "Wheel Dust",
      "type": "vfx"
    }
  ]
}
```

<a id="vfx-afterburner"></a>
### `base/vfx/cinematic-realism/afterburner`

Afterburner: vehicle effect in the cinematic-realism pack (afterburner, engine, jet, thrust). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/afterburner --no-cost`.

<a id="vfx-barrier"></a>
### `base/vfx/cinematic-realism/barrier`

Barrier Dome: shield effect in the cinematic-realism pack (barrier, dome, shield). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/barrier --no-cost`.

<a id="vfx-beacon"></a>
### `base/vfx/cinematic-realism/beacon`

Marker Beacon: marker effect in the cinematic-realism pack (beacon, objective, pillar, quest). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/beacon --no-cost`.

<a id="vfx-bolt"></a>
### `base/vfx/cinematic-realism/bolt`

Energy Bolt: projectile effect in the cinematic-realism pack (blaster, bolt, energy, plasma). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/bolt --no-cost`.

<a id="vfx-boost"></a>
### `base/vfx/cinematic-realism/boost`

Booster Burst: vehicle effect in the cinematic-realism pack (boost, burst, nitro). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/boost --no-cost`.

<a id="vfx-break-glass"></a>
### `base/vfx/cinematic-realism/break-glass`

Pane Break: destruction effect in the cinematic-realism pack (break, glass, shards, window). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/break-glass --no-cost`.

<a id="vfx-break-stone"></a>
### `base/vfx/cinematic-realism/break-stone`

Masonry Break: destruction effect in the cinematic-realism pack (break, rubble, stone, wall). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/break-stone --no-cost`.

<a id="vfx-break-wood"></a>
### `base/vfx/cinematic-realism/break-wood`

Crate Break: destruction effect in the cinematic-realism pack (break, crate, planks, wood). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/break-wood --no-cost`.

<a id="vfx-buff"></a>
### `base/vfx/cinematic-realism/buff`

Rising Strands: buff effect in the cinematic-realism pack (buff, empower). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/buff --no-cost`.

<a id="vfx-burning"></a>
### `base/vfx/cinematic-realism/burning`

Burning: status effect in the cinematic-realism pack (burn, fire, status). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/burning --no-cost`.

<a id="vfx-campfire"></a>
### `base/vfx/cinematic-realism/campfire`

Campfire: fire effect in the cinematic-realism pack (campfire, embers, flames). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/campfire --no-cost`.

<a id="vfx-car-exhaust"></a>
### `base/vfx/cinematic-realism/car-exhaust`

Road Exhaust: vehicle effect in the cinematic-realism pack (car, exhaust, fumes). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/car-exhaust --no-cost`.

<a id="vfx-celebration"></a>
### `base/vfx/cinematic-realism/celebration`

Satin Confetti: ui effect in the cinematic-realism pack (celebration, confetti). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/celebration --no-cost`.

<a id="vfx-charge"></a>
### `base/vfx/cinematic-realism/charge`

Gathering Charge: magic-impact effect in the cinematic-realism pack (cast, charge, gather). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/charge --no-cost`.

<a id="vfx-chest-open"></a>
### `base/vfx/cinematic-realism/chest-open`

Opened Chest: marker effect in the cinematic-realism pack (chest, open, treasure). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/chest-open --no-cost`.

<a id="vfx-damage-smoke"></a>
### `base/vfx/cinematic-realism/damage-smoke`

Damage Smoke: vehicle effect in the cinematic-realism pack (damage, engine, fire, smoke, wreck). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/damage-smoke --no-cost`.

<a id="vfx-dash"></a>
### `base/vfx/cinematic-realism/dash`

Dash: movement effect in the cinematic-realism pack (air, dash, dodge, sprint). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/dash --no-cost`.

<a id="vfx-debuff"></a>
### `base/vfx/cinematic-realism/debuff`

Sinking Strands: status effect in the cinematic-realism pack (curse, debuff, weaken). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/debuff --no-cost`.

<a id="vfx-dissolve"></a>
### `base/vfx/cinematic-realism/dissolve`

Ash Dissolve: status effect in the cinematic-realism pack (ash, death, dissolve). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/dissolve --no-cost`.

<a id="vfx-downwash"></a>
### `base/vfx/cinematic-realism/downwash`

Rotor Downwash: vehicle effect in the cinematic-realism pack (dust, helicopter, landing, rotor). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/downwash --no-cost`.

<a id="vfx-drip"></a>
### `base/vfx/cinematic-realism/drip`

Drip: splash effect in the cinematic-realism pack (drip, drop, leak). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/drip --no-cost`.

<a id="vfx-dust"></a>
### `base/vfx/cinematic-realism/dust`

Rolling Dust: smoke effect in the cinematic-realism pack (dust). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/dust --no-cost`.

<a id="vfx-electric-sparks"></a>
### `base/vfx/cinematic-realism/electric-sparks`

Arcing Fault: ambient effect in the cinematic-realism pack (arc, electric, short, sparks). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/electric-sparks --no-cost`.

<a id="vfx-embers"></a>
### `base/vfx/cinematic-realism/embers`

Drifting Embers: ambient effect in the cinematic-realism pack (air, ash, embers). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/embers --no-cost`.

<a id="vfx-exhaust"></a>
### `base/vfx/cinematic-realism/exhaust`

Ion Exhaust: vehicle effect in the cinematic-realism pack (engine, exhaust, trail). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/exhaust --no-cost`.

<a id="vfx-explosion-air"></a>
### `base/vfx/cinematic-realism/explosion-air`

Airburst: explosion effect in the cinematic-realism pack (airburst, flak, fragments). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/explosion-air --no-cost`.

<a id="vfx-explosion-energy"></a>
### `base/vfx/cinematic-realism/explosion-energy`

Energy Blast: explosion effect in the cinematic-realism pack (energy, plasma, shell). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/explosion-energy --no-cost`.

<a id="vfx-explosion-large"></a>
### `base/vfx/cinematic-realism/explosion-large`

Large Blast: explosion effect in the cinematic-realism pack (bomb, decal, large, scorch, shockwave). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/explosion-large --no-cost`.

<a id="vfx-explosion-small"></a>
### `base/vfx/cinematic-realism/explosion-small`

Grenade Blast: explosion effect in the cinematic-realism pack (decal, grenade, scorch, small). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/explosion-small --no-cost`.

<a id="vfx-explosion-water"></a>
### `base/vfx/cinematic-realism/explosion-water`

Depth Blast: explosion effect in the cinematic-realism pack (column, depth-charge, spray, water). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/explosion-water --no-cost`.

<a id="vfx-explosion"></a>
### `base/vfx/cinematic-realism/explosion`

Cinematic Explosion: explosion effect in the cinematic-realism pack (decal, fireball, scorch, smoke). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/explosion --no-cost`.

<a id="vfx-fire-large"></a>
### `base/vfx/cinematic-realism/fire-large`

Large Fire: fire effect in the cinematic-realism pack (blaze, bonfire, flames, smoke). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/fire-large --no-cost`.

<a id="vfx-fireflies"></a>
### `base/vfx/cinematic-realism/fireflies`

Fireflies: ambient effect in the cinematic-realism pack (fireflies, insects, night). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/fireflies --no-cost`.

<a id="vfx-fireworks"></a>
### `base/vfx/cinematic-realism/fireworks`

Firework: ui effect in the cinematic-realism pack (burst, celebration, fireworks). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/fireworks --no-cost`.

<a id="vfx-flamethrower"></a>
### `base/vfx/cinematic-realism/flamethrower`

Flame Stream: fire effect in the cinematic-realism pack (flamethrower, jet, stream). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/flamethrower --no-cost`.

<a id="vfx-flashbang"></a>
### `base/vfx/cinematic-realism/flashbang`

Flash Charge: explosion effect in the cinematic-realism pack (flash, flashbang, stun). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/flashbang --no-cost`.

<a id="vfx-footstep-dust"></a>
### `base/vfx/cinematic-realism/footstep-dust`

Footstep Dust: movement effect in the cinematic-realism pack (dust, footstep, step). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/footstep-dust --no-cost`.

<a id="vfx-footstep-water"></a>
### `base/vfx/cinematic-realism/footstep-water`

Wading Step: splash effect in the cinematic-realism pack (footstep, wade, water). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/footstep-water --no-cost`.

<a id="vfx-fountain"></a>
### `base/vfx/cinematic-realism/fountain`

Fountain Jet: splash effect in the cinematic-realism pack (fountain, jet). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/fountain --no-cost`.

<a id="vfx-frozen"></a>
### `base/vfx/cinematic-realism/frozen`

Frozen: status effect in the cinematic-realism pack (freeze, frost, ice, status). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/frozen --no-cost`.

<a id="vfx-grenade-trail"></a>
### `base/vfx/cinematic-realism/grenade-trail`

Grenade Smoke Thread: projectile effect in the cinematic-realism pack (grenade, smoke, trail). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/grenade-trail --no-cost`.

<a id="vfx-ground-fog"></a>
### `base/vfx/cinematic-realism/ground-fog`

Ground Fog: ambient effect in the cinematic-realism pack (fog, low, mist). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/ground-fog --no-cost`.

<a id="vfx-heal"></a>
### `base/vfx/cinematic-realism/heal`

Mending Light: heal effect in the cinematic-realism pack (heal, restore). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/heal --no-cost`.

<a id="vfx-impact-concrete"></a>
### `base/vfx/cinematic-realism/impact-concrete`

Concrete Impact: hit-spark effect in the cinematic-realism pack (bullet-hole, chips, decal, impact, masonry, stone). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/impact-concrete --no-cost`.

<a id="vfx-impact-dirt"></a>
### `base/vfx/cinematic-realism/impact-dirt`

Earth Impact: hit-spark effect in the cinematic-realism pack (decal, dirt, impact, sand, soil). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/impact-dirt --no-cost`.

<a id="vfx-impact-flesh"></a>
### `base/vfx/cinematic-realism/impact-flesh`

Cloth Impact: hit-spark effect in the cinematic-realism pack (body, cloth, dust, impact). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/impact-flesh --no-cost`.

<a id="vfx-impact-glass"></a>
### `base/vfx/cinematic-realism/impact-glass`

Glass Impact: hit-spark effect in the cinematic-realism pack (decal, fracture, glass, impact, shards). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/impact-glass --no-cost`.

<a id="vfx-impact-water"></a>
### `base/vfx/cinematic-realism/impact-water`

Water Impact: hit-spark effect in the cinematic-realism pack (impact, plip, ripple, water). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/impact-water --no-cost`.

<a id="vfx-impact-wood"></a>
### `base/vfx/cinematic-realism/impact-wood`

Timber Impact: hit-spark effect in the cinematic-realism pack (decal, gouge, impact, splinters, wood). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/impact-wood --no-cost`.

<a id="vfx-impact"></a>
### `base/vfx/cinematic-realism/impact`

Steel Impact: hit-spark effect in the cinematic-realism pack (bullet-hole, decal, impact, sparks). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/impact --no-cost`.

<a id="vfx-landing"></a>
### `base/vfx/cinematic-realism/landing`

Landing Dust: movement effect in the cinematic-realism pack (dust, impact, jump, landing). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/landing --no-cost`.

<a id="vfx-laser"></a>
### `base/vfx/cinematic-realism/laser`

Laser Beam: beam effect in the cinematic-realism pack (beam, laser, length). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/laser --no-cost`.

<a id="vfx-leaves"></a>
### `base/vfx/cinematic-realism/leaves`

Falling Leaves: ambient effect in the cinematic-realism pack (autumn, leaves). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/leaves --no-cost`.

<a id="vfx-level-up"></a>
### `base/vfx/cinematic-realism/level-up`

Level Up: level-up effect in the cinematic-realism pack (level-up, rank). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/level-up --no-cost`.

<a id="vfx-loot-glow"></a>
### `base/vfx/cinematic-realism/loot-glow`

Rare Drop Glow: marker effect in the cinematic-realism pack (drop, glow, loot, rare). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/loot-glow --no-cost`.

<a id="vfx-magic-bolt"></a>
### `base/vfx/cinematic-realism/magic-bolt`

Arcane Bolt: magic-projectile effect in the cinematic-realism pack (bolt, missile, projectile). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/magic-bolt --no-cost`.

<a id="vfx-magic-circle"></a>
### `base/vfx/cinematic-realism/magic-circle`

Drawn Circle: magic-impact effect in the cinematic-realism pack (circle, decal, rune, sigil). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/magic-circle --no-cost`.

<a id="vfx-magic"></a>
### `base/vfx/cinematic-realism/magic`

Aether Wisps: magic-impact effect in the cinematic-realism pack (magic, wisps). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/magic --no-cost`.

<a id="vfx-mark-bullet"></a>
### `base/vfx/cinematic-realism/mark-bullet`

Bullet Hole: decal effect in the cinematic-realism pack (bullet-hole, decal, mark). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/mark-bullet --no-cost`.

<a id="vfx-mark-burn"></a>
### `base/vfx/cinematic-realism/mark-burn`

Burn Mark: decal effect in the cinematic-realism pack (burn, decal, embers, mark, scorch). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/mark-burn --no-cost`.

<a id="vfx-mark-wet"></a>
### `base/vfx/cinematic-realism/mark-wet`

Wet Patch: decal effect in the cinematic-realism pack (decal, mark, puddle, wet). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/mark-wet --no-cost`.

<a id="vfx-muzzle-auto"></a>
### `base/vfx/cinematic-realism/muzzle-auto`

Automatic Fire: gunfire effect in the cinematic-realism pack (burst, loop, machine-gun, muzzle). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/muzzle-auto --no-cost`.

<a id="vfx-muzzle-heavy"></a>
### `base/vfx/cinematic-realism/muzzle-heavy`

Heavy Muzzle Blast: gunfire effect in the cinematic-realism pack (cannon, muzzle, shotgun, sniper). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/muzzle-heavy --no-cost`.

<a id="vfx-muzzle-suppressed"></a>
### `base/vfx/cinematic-realism/muzzle-suppressed`

Suppressed Shot: gunfire effect in the cinematic-realism pack (gas, muzzle, silencer). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/muzzle-suppressed --no-cost`.

<a id="vfx-muzzle"></a>
### `base/vfx/cinematic-realism/muzzle`

Powder Flash: gunfire effect in the cinematic-realism pack (muzzle). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/muzzle --no-cost`.

<a id="vfx-pickup"></a>
### `base/vfx/cinematic-realism/pickup`

Amber Motes: buff effect in the cinematic-realism pack (pickup). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/pickup --no-cost`.

<a id="vfx-poison"></a>
### `base/vfx/cinematic-realism/poison`

Poisoned: status effect in the cinematic-realism pack (poison, status, toxic). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/poison --no-cost`.

<a id="vfx-portal"></a>
### `base/vfx/cinematic-realism/portal`

Portal: portal effect in the cinematic-realism pack (gate, portal, rift). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/portal --no-cost`.

<a id="vfx-reward-burst"></a>
### `base/vfx/cinematic-realism/reward-burst`

Reward Fountain: ui effect in the cinematic-realism pack (burst, coins, reward). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/reward-burst --no-cost`.

<a id="vfx-rocket"></a>
### `base/vfx/cinematic-realism/rocket`

Rocket Motor: projectile effect in the cinematic-realism pack (missile, rocket, smoke-trail). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/rocket --no-cost`.

<a id="vfx-shell"></a>
### `base/vfx/cinematic-realism/shell`

Spent Casing: gunfire effect in the cinematic-realism pack (brass, casing, eject, shell). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/shell --no-cost`.

<a id="vfx-shield-hit"></a>
### `base/vfx/cinematic-realism/shield-hit`

Shield Ripple: shield effect in the cinematic-realism pack (energy, hit, ripple, shield). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/shield-hit --no-cost`.

<a id="vfx-shocked"></a>
### `base/vfx/cinematic-realism/shocked`

Shocked: status effect in the cinematic-realism pack (electric, shock, status, stun). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/shocked --no-cost`.

<a id="vfx-skid"></a>
### `base/vfx/cinematic-realism/skid`

Skid Mark: decal effect in the cinematic-realism pack (brake, decal, mark, skid, tire). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/skid --no-cost`.

<a id="vfx-slash"></a>
### `base/vfx/cinematic-realism/slash`

Blade Arc: slash effect in the cinematic-realism pack (arc, melee, swing). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/slash --no-cost`.

<a id="vfx-smoke-grenade"></a>
### `base/vfx/cinematic-realism/smoke-grenade`

Smoke Screen: smoke effect in the cinematic-realism pack (cover, screen, smoke-grenade). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/smoke-grenade --no-cost`.

<a id="vfx-smoke-plume"></a>
### `base/vfx/cinematic-realism/smoke-plume`

Wreck Smoke Column: smoke effect in the cinematic-realism pack (column, plume, smoke, wreck). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/smoke-plume --no-cost`.

<a id="vfx-splash-small"></a>
### `base/vfx/cinematic-realism/splash-small`

Small Splash: splash effect in the cinematic-realism pack (small, splash, stone). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/splash-small --no-cost`.

<a id="vfx-splash"></a>
### `base/vfx/cinematic-realism/splash`

Ballistic Spray: splash effect in the cinematic-realism pack (splash, spray). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/splash --no-cost`.

<a id="vfx-steam"></a>
### `base/vfx/cinematic-realism/steam`

Steam Leak: smoke effect in the cinematic-realism pack (jet, leak, pipe, steam). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/steam --no-cost`.

<a id="vfx-sunbeam-dust"></a>
### `base/vfx/cinematic-realism/sunbeam-dust`

Lit Dust: ambient effect in the cinematic-realism pack (dust, motes, shaft, sunbeam). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/sunbeam-dust --no-cost`.

<a id="vfx-teleport"></a>
### `base/vfx/cinematic-realism/teleport`

Arrival Flash: portal effect in the cinematic-realism pack (appear, spawn, teleport). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/teleport --no-cost`.

<a id="vfx-thruster"></a>
### `base/vfx/cinematic-realism/thruster`

Attitude Jet: vehicle effect in the cinematic-realism pack (puff, rcs, spacecraft, thruster). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/thruster --no-cost`.

<a id="vfx-tire-smoke"></a>
### `base/vfx/cinematic-realism/tire-smoke`

Tyre Smoke: vehicle effect in the cinematic-realism pack (burnout, drift, smoke, tire). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/tire-smoke --no-cost`.

<a id="vfx-tracer"></a>
### `base/vfx/cinematic-realism/tracer`

Tracer Round: projectile effect in the cinematic-realism pack (bullet, streak, tracer). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/tracer --no-cost`.

<a id="vfx-wake"></a>
### `base/vfx/cinematic-realism/wake`

Hull Wake: vehicle effect in the cinematic-realism pack (boat, foam, spray, wake). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/wake --no-cost`.

<a id="vfx-warp"></a>
### `base/vfx/cinematic-realism/warp`

Jump Flash: vehicle effect in the cinematic-realism pack (hyperspace, jump, warp). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/warp --no-cost`.

<a id="vfx-waterfall-mist"></a>
### `base/vfx/cinematic-realism/waterfall-mist`

Waterfall Mist: splash effect in the cinematic-realism pack (foam, mist, spray, waterfall). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/waterfall-mist --no-cost`.

<a id="vfx-wheel-dust"></a>
### `base/vfx/cinematic-realism/wheel-dust`

Wheel Dust: vehicle effect in the cinematic-realism pack (dust, gravel, offroad, wheel). Install with `og add vfx cinematic-realism`, then preview with `og preview vfx base/vfx/cinematic-realism/wheel-dust --no-cost`.

