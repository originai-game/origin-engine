<!-- Generated from crates/og-api/api/ and checked effect pack catalogues by og api gen. -->

<a id="vfx-low-poly"></a>
### `vfx:low-poly`

Chunky low-poly effects: satin puffs, bevelled blocks, stars, coins and hearts in bright clean colour; smoke and dust pop up and shrink away instead of fading. Downloadable pack. Install with `og add vfx low-poly`; list effects with `og api list --kind vfx`.

```json
{
  "manifest": {
    "kind": "vfx",
    "name": "low-poly",
    "version": "1.0.0",
    "description": "Chunky low-poly effects: satin puffs, bevelled blocks, stars, coins and hearts in bright clean colour; smoke and dust pop up and shrink away instead of fading.",
    "minEngine": "0.9.0",
    "tags": {
      "style": "stylised",
      "dim": "3d",
      "category": [
        "ambient",
        "beam",
        "buff",
        "debuff",
        "destruction",
        "exhaust",
        "explosion",
        "fire",
        "gunfire",
        "heal",
        "hit-spark",
        "magic-impact",
        "movement",
        "pickup",
        "projectile",
        "smoke",
        "splash",
        "status",
        "ui"
      ],
      "element": [
        "arcane",
        "earth",
        "fire",
        "ice",
        "life",
        "light",
        "lightning",
        "nature",
        "poison",
        "shadow",
        "water",
        "wood"
      ]
    },
    "keywords": [
      "3d",
      "craft",
      "low-poly",
      "toy"
    ]
  },
  "bundled": false,
  "effects": [
    {
      "category": "exhaust",
      "durationSeconds": 1,
      "element": "fire",
      "impact": false,
      "keywords": [
        "afterburner",
        "exhaust",
        "toy"
      ],
      "loop": true,
      "path": "content/afterburner.ts",
      "title": "Toy Jet Flame",
      "type": "vfx"
    },
    {
      "category": "exhaust",
      "durationSeconds": 1,
      "element": "fire",
      "impact": true,
      "keywords": [
        "boost",
        "exhaust",
        "toy"
      ],
      "loop": false,
      "path": "content/boost.ts",
      "title": "Kart Boost",
      "type": "vfx"
    },
    {
      "category": "destruction",
      "durationSeconds": 1.6,
      "element": "earth",
      "impact": true,
      "keywords": [
        "block",
        "break",
        "destruction",
        "toy"
      ],
      "loop": false,
      "path": "content/break-block.ts",
      "title": "Block Break",
      "type": "vfx"
    },
    {
      "category": "destruction",
      "durationSeconds": 1.6,
      "element": "wood",
      "impact": true,
      "keywords": [
        "break",
        "crate",
        "destruction",
        "toy"
      ],
      "loop": false,
      "path": "content/break-crate.ts",
      "title": "Crate Break",
      "type": "vfx"
    },
    {
      "category": "destruction",
      "durationSeconds": 1.4,
      "element": "ice",
      "impact": true,
      "keywords": [
        "break",
        "destruction",
        "ice",
        "toy"
      ],
      "loop": false,
      "path": "content/break-ice.ts",
      "title": "Ice Break",
      "type": "vfx"
    },
    {
      "category": "destruction",
      "durationSeconds": 1.6,
      "element": "earth",
      "impact": true,
      "keywords": [
        "break",
        "destruction",
        "rock",
        "toy"
      ],
      "loop": false,
      "path": "content/break-rock.ts",
      "title": "Rock Break",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 1.5,
      "element": "water",
      "impact": false,
      "keywords": [
        "bubbles",
        "splash",
        "toy"
      ],
      "loop": true,
      "path": "content/bubbles.ts",
      "title": "Bubbles",
      "type": "vfx"
    },
    {
      "category": "buff",
      "durationSeconds": 1.4,
      "impact": true,
      "keywords": [
        "buff",
        "toy"
      ],
      "loop": false,
      "path": "content/buff.ts",
      "title": "Buff",
      "type": "vfx"
    },
    {
      "category": "destruction",
      "durationSeconds": 1,
      "element": "earth",
      "impact": true,
      "keywords": [
        "build",
        "destruction",
        "place",
        "toy"
      ],
      "loop": false,
      "path": "content/build-place.ts",
      "title": "Build Place",
      "type": "vfx"
    },
    {
      "category": "destruction",
      "durationSeconds": 1,
      "element": "earth",
      "impact": true,
      "keywords": [
        "build",
        "destruction",
        "remove",
        "toy"
      ],
      "loop": false,
      "path": "content/build-remove.ts",
      "title": "Build Remove",
      "type": "vfx"
    },
    {
      "category": "projectile",
      "durationSeconds": 0.5,
      "impact": false,
      "keywords": [
        "bullet",
        "projectile",
        "toy"
      ],
      "loop": true,
      "path": "content/bullet.ts",
      "title": "Pellet Trail",
      "type": "vfx"
    },
    {
      "category": "status",
      "durationSeconds": 1,
      "element": "fire",
      "impact": false,
      "keywords": [
        "burning",
        "status",
        "toy"
      ],
      "loop": true,
      "path": "content/burning.ts",
      "title": "Burning",
      "type": "vfx"
    },
    {
      "category": "fire",
      "durationSeconds": 1,
      "element": "fire",
      "impact": false,
      "keywords": [
        "campfire",
        "fire",
        "toy"
      ],
      "loop": true,
      "path": "content/campfire.ts",
      "title": "Campfire",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.2,
      "element": "arcane",
      "impact": false,
      "keywords": [
        "charge",
        "magic-impact",
        "toy"
      ],
      "loop": true,
      "path": "content/charge.ts",
      "title": "Charge",
      "type": "vfx"
    },
    {
      "category": "ui",
      "durationSeconds": 2,
      "element": "light",
      "impact": true,
      "keywords": [
        "checkpoint",
        "toy",
        "ui"
      ],
      "loop": false,
      "path": "content/checkpoint.ts",
      "title": "Checkpoint",
      "type": "vfx"
    },
    {
      "category": "pickup",
      "durationSeconds": 1.8,
      "element": "light",
      "impact": true,
      "keywords": [
        "chest",
        "open",
        "pickup",
        "toy"
      ],
      "loop": false,
      "path": "content/chest-open.ts",
      "title": "Chest Open",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 2,
      "impact": false,
      "keywords": [
        "chimney",
        "smoke",
        "toy"
      ],
      "loop": true,
      "path": "content/chimney-smoke.ts",
      "title": "Chimney Smoke",
      "type": "vfx"
    },
    {
      "category": "pickup",
      "durationSeconds": 1,
      "element": "light",
      "impact": true,
      "keywords": [
        "coin",
        "pickup",
        "toy"
      ],
      "loop": false,
      "path": "content/coin.ts",
      "title": "Coin Collect",
      "type": "vfx"
    },
    {
      "category": "ui",
      "durationSeconds": 2,
      "impact": false,
      "keywords": [
        "confetti",
        "rain",
        "toy",
        "ui"
      ],
      "loop": true,
      "path": "content/confetti-rain.ts",
      "title": "Confetti Rain",
      "type": "vfx"
    },
    {
      "category": "ui",
      "durationSeconds": 2.6,
      "impact": true,
      "keywords": [
        "confetti",
        "toy",
        "ui"
      ],
      "loop": false,
      "path": "content/confetti.ts",
      "title": "Confetti Pop",
      "type": "vfx"
    },
    {
      "category": "movement",
      "durationSeconds": 0.6,
      "impact": true,
      "keywords": [
        "dash",
        "movement",
        "toy"
      ],
      "loop": false,
      "path": "content/dash.ts",
      "title": "Dash",
      "type": "vfx"
    },
    {
      "category": "debuff",
      "durationSeconds": 1.4,
      "element": "shadow",
      "impact": true,
      "keywords": [
        "debuff",
        "toy"
      ],
      "loop": false,
      "path": "content/debuff.ts",
      "title": "Debuff",
      "type": "vfx"
    },
    {
      "category": "movement",
      "durationSeconds": 0.8,
      "impact": true,
      "keywords": [
        "double",
        "jump",
        "movement",
        "toy"
      ],
      "loop": false,
      "path": "content/double-jump.ts",
      "title": "Double Jump",
      "type": "vfx"
    },
    {
      "category": "exhaust",
      "durationSeconds": 0.5,
      "element": "lightning",
      "impact": false,
      "keywords": [
        "drift",
        "exhaust",
        "sparks",
        "toy"
      ],
      "loop": true,
      "path": "content/drift-sparks.ts",
      "title": "Drift Sparks",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 1.2,
      "element": "water",
      "impact": false,
      "keywords": [
        "drip",
        "splash",
        "toy"
      ],
      "loop": true,
      "path": "content/drip.ts",
      "title": "Drip",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 1.6,
      "element": "earth",
      "impact": true,
      "keywords": [
        "dust",
        "smoke",
        "toy"
      ],
      "loop": false,
      "path": "content/dust.ts",
      "title": "Dust Cloud",
      "type": "vfx"
    },
    {
      "category": "exhaust",
      "durationSeconds": 0.6,
      "impact": false,
      "keywords": [
        "exhaust",
        "toy"
      ],
      "loop": true,
      "path": "content/exhaust.ts",
      "title": "Kart Exhaust",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 1.4,
      "element": "fire",
      "impact": true,
      "keywords": [
        "explosion",
        "small",
        "toy"
      ],
      "loop": false,
      "path": "content/explosion-small.ts",
      "title": "Small Explosion",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 2,
      "element": "fire",
      "impact": true,
      "keywords": [
        "explosion",
        "toy"
      ],
      "loop": false,
      "path": "content/explosion.ts",
      "title": "Explosion",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 3,
      "element": "nature",
      "impact": false,
      "keywords": [
        "ambient",
        "fireflies",
        "toy"
      ],
      "loop": true,
      "path": "content/fireflies.ts",
      "title": "Fireflies",
      "type": "vfx"
    },
    {
      "category": "ui",
      "durationSeconds": 3,
      "element": "fire",
      "impact": true,
      "keywords": [
        "fireworks",
        "toy",
        "ui"
      ],
      "loop": false,
      "path": "content/fireworks.ts",
      "title": "Fireworks",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 1,
      "element": "water",
      "impact": false,
      "keywords": [
        "fountain",
        "splash",
        "toy"
      ],
      "loop": true,
      "path": "content/fountain.ts",
      "title": "Fountain",
      "type": "vfx"
    },
    {
      "category": "status",
      "durationSeconds": 1.5,
      "element": "ice",
      "impact": false,
      "keywords": [
        "frozen",
        "status",
        "toy"
      ],
      "loop": true,
      "path": "content/frozen.ts",
      "title": "Frozen",
      "type": "vfx"
    },
    {
      "category": "fire",
      "durationSeconds": 0.5,
      "element": "fire",
      "impact": false,
      "keywords": [
        "fire",
        "fuse",
        "toy"
      ],
      "loop": true,
      "path": "content/fuse.ts",
      "title": "Fuse",
      "type": "vfx"
    },
    {
      "category": "pickup",
      "durationSeconds": 1.1,
      "element": "light",
      "impact": true,
      "keywords": [
        "gem",
        "pickup",
        "toy"
      ],
      "loop": false,
      "path": "content/gem.ts",
      "title": "Gem Collect",
      "type": "vfx"
    },
    {
      "category": "ui",
      "durationSeconds": 0,
      "impact": false,
      "keywords": [
        "celebration",
        "geometric"
      ],
      "loop": false,
      "path": "content/geometric/celebration.ts",
      "title": "Coral Confetti",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 0,
      "element": "earth",
      "impact": false,
      "keywords": [
        "dust",
        "geometric"
      ],
      "loop": false,
      "path": "content/geometric/dust.ts",
      "title": "Slate Dust",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 0,
      "impact": false,
      "keywords": [
        "explosion",
        "geometric"
      ],
      "loop": false,
      "path": "content/geometric/explosion.ts",
      "title": "Facet Burst",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 0,
      "impact": false,
      "keywords": [
        "geometric",
        "impact"
      ],
      "loop": false,
      "path": "content/geometric/impact.ts",
      "title": "Angular Impact",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 0,
      "impact": false,
      "keywords": [
        "geometric",
        "magic"
      ],
      "loop": false,
      "path": "content/geometric/magic.ts",
      "title": "Open Triangles",
      "type": "vfx"
    },
    {
      "category": "gunfire",
      "durationSeconds": 0,
      "impact": false,
      "keywords": [
        "geometric",
        "muzzle"
      ],
      "loop": false,
      "path": "content/geometric/muzzle.ts",
      "title": "Geometric Pulse",
      "type": "vfx"
    },
    {
      "category": "buff",
      "durationSeconds": 0,
      "impact": false,
      "keywords": [
        "geometric",
        "pickup"
      ],
      "loop": false,
      "path": "content/geometric/pickup.ts",
      "title": "Rising Cubes",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 0,
      "element": "water",
      "impact": false,
      "keywords": [
        "geometric",
        "splash"
      ],
      "loop": false,
      "path": "content/geometric/splash.ts",
      "title": "Facet Splash",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 0,
      "impact": false,
      "keywords": [
        "geometric",
        "trail"
      ],
      "loop": false,
      "path": "content/geometric/trail.ts",
      "title": "Facet Trail",
      "type": "vfx"
    },
    {
      "category": "heal",
      "durationSeconds": 1.8,
      "element": "life",
      "impact": true,
      "keywords": [
        "heal",
        "toy"
      ],
      "loop": false,
      "path": "content/heal.ts",
      "title": "Heal",
      "type": "vfx"
    },
    {
      "category": "pickup",
      "durationSeconds": 1.2,
      "element": "life",
      "impact": true,
      "keywords": [
        "heart",
        "pickup",
        "toy"
      ],
      "loop": false,
      "path": "content/heart.ts",
      "title": "Heart Pickup",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 1,
      "impact": true,
      "keywords": [
        "heavy",
        "hit",
        "hit-spark",
        "toy"
      ],
      "loop": false,
      "path": "content/hit-heavy.ts",
      "title": "Heavy Hit",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 0.6,
      "impact": true,
      "keywords": [
        "hit",
        "hit-spark",
        "small",
        "toy"
      ],
      "loop": false,
      "path": "content/hit-small.ts",
      "title": "Small Hit",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 0.8,
      "impact": true,
      "keywords": [
        "hit",
        "hit-spark",
        "toy"
      ],
      "loop": false,
      "path": "content/hit.ts",
      "title": "Hit",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 0.8,
      "element": "earth",
      "impact": true,
      "keywords": [
        "dust",
        "jump",
        "smoke",
        "toy"
      ],
      "loop": false,
      "path": "content/jump-dust.ts",
      "title": "Jump Dust",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 1,
      "element": "earth",
      "impact": true,
      "keywords": [
        "dust",
        "land",
        "smoke",
        "toy"
      ],
      "loop": false,
      "path": "content/land-dust.ts",
      "title": "Land Dust",
      "type": "vfx"
    },
    {
      "category": "beam",
      "durationSeconds": 0.6,
      "element": "lightning",
      "impact": true,
      "keywords": [
        "beam",
        "laser",
        "toy"
      ],
      "loop": false,
      "path": "content/laser.ts",
      "title": "Toy Laser",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 3,
      "element": "nature",
      "impact": false,
      "keywords": [
        "ambient",
        "leaves",
        "toy"
      ],
      "loop": true,
      "path": "content/leaves.ts",
      "title": "Falling Leaves",
      "type": "vfx"
    },
    {
      "category": "buff",
      "durationSeconds": 2.2,
      "element": "light",
      "impact": true,
      "keywords": [
        "buff",
        "level",
        "toy",
        "up"
      ],
      "loop": false,
      "path": "content/level-up.ts",
      "title": "Level Up",
      "type": "vfx"
    },
    {
      "category": "projectile",
      "durationSeconds": 0.6,
      "element": "arcane",
      "impact": false,
      "keywords": [
        "bolt",
        "magic",
        "projectile",
        "toy"
      ],
      "loop": true,
      "path": "content/magic-bolt.ts",
      "title": "Magic Bolt",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 3,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "circle",
        "magic",
        "magic-impact",
        "toy"
      ],
      "loop": false,
      "path": "content/magic-circle.ts",
      "title": "Magic Circle",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.2,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "magic",
        "magic-impact",
        "toy"
      ],
      "loop": false,
      "path": "content/magic.ts",
      "title": "Magic Hit",
      "type": "vfx"
    },
    {
      "category": "gunfire",
      "durationSeconds": 0.7,
      "impact": true,
      "keywords": [
        "gunfire",
        "muzzle",
        "toy"
      ],
      "loop": false,
      "path": "content/muzzle.ts",
      "title": "Toy Blaster",
      "type": "vfx"
    },
    {
      "category": "status",
      "durationSeconds": 1.2,
      "element": "poison",
      "impact": false,
      "keywords": [
        "poison",
        "status",
        "toy"
      ],
      "loop": true,
      "path": "content/poison.ts",
      "title": "Poisoned",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 1.1,
      "impact": true,
      "keywords": [
        "poof",
        "smoke",
        "toy"
      ],
      "loop": false,
      "path": "content/poof.ts",
      "title": "Poof",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 2,
      "element": "arcane",
      "impact": false,
      "keywords": [
        "magic-impact",
        "portal",
        "toy"
      ],
      "loop": true,
      "path": "content/portal.ts",
      "title": "Portal",
      "type": "vfx"
    },
    {
      "category": "buff",
      "durationSeconds": 1.6,
      "element": "light",
      "impact": true,
      "keywords": [
        "buff",
        "powerup",
        "toy"
      ],
      "loop": false,
      "path": "content/powerup.ts",
      "title": "Power-up",
      "type": "vfx"
    },
    {
      "category": "ui",
      "durationSeconds": 1.6,
      "element": "light",
      "impact": true,
      "keywords": [
        "burst",
        "reward",
        "toy",
        "ui"
      ],
      "loop": false,
      "path": "content/reward-burst.ts",
      "title": "Reward Burst",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 1.8,
      "element": "water",
      "impact": false,
      "keywords": [
        "ripple",
        "splash",
        "toy"
      ],
      "loop": true,
      "path": "content/ripple.ts",
      "title": "Ripple",
      "type": "vfx"
    },
    {
      "category": "projectile",
      "durationSeconds": 1,
      "element": "fire",
      "impact": false,
      "keywords": [
        "projectile",
        "rocket",
        "toy"
      ],
      "loop": true,
      "path": "content/rocket.ts",
      "title": "Toy Rocket Trail",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 0.4,
      "element": "earth",
      "impact": false,
      "keywords": [
        "dust",
        "run",
        "smoke",
        "toy"
      ],
      "loop": true,
      "path": "content/run-dust.ts",
      "title": "Run Dust",
      "type": "vfx"
    },
    {
      "category": "buff",
      "durationSeconds": 2,
      "element": "light",
      "impact": false,
      "keywords": [
        "buff",
        "shield",
        "toy"
      ],
      "loop": true,
      "path": "content/shield.ts",
      "title": "Shield",
      "type": "vfx"
    },
    {
      "category": "status",
      "durationSeconds": 0.6,
      "element": "lightning",
      "impact": false,
      "keywords": [
        "shocked",
        "status",
        "toy"
      ],
      "loop": true,
      "path": "content/shocked.ts",
      "title": "Shocked",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 0.5,
      "element": "earth",
      "impact": false,
      "keywords": [
        "skid",
        "smoke",
        "toy"
      ],
      "loop": true,
      "path": "content/skid.ts",
      "title": "Skid",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 1,
      "element": "water",
      "impact": true,
      "keywords": [
        "small",
        "splash",
        "toy"
      ],
      "loop": false,
      "path": "content/splash-small.ts",
      "title": "Small Splash",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 1.4,
      "element": "water",
      "impact": true,
      "keywords": [
        "splash",
        "toy"
      ],
      "loop": false,
      "path": "content/splash.ts",
      "title": "Splash",
      "type": "vfx"
    },
    {
      "category": "pickup",
      "durationSeconds": 1.4,
      "element": "light",
      "impact": true,
      "keywords": [
        "collect",
        "pickup",
        "star",
        "toy"
      ],
      "loop": false,
      "path": "content/star-collect.ts",
      "title": "Star Collect",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 1,
      "element": "water",
      "impact": false,
      "keywords": [
        "smoke",
        "steam",
        "toy"
      ],
      "loop": true,
      "path": "content/steam.ts",
      "title": "Steam",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 1,
      "element": "earth",
      "impact": true,
      "keywords": [
        "hit-spark",
        "stomp",
        "toy"
      ],
      "loop": false,
      "path": "content/stomp.ts",
      "title": "Stomp",
      "type": "vfx"
    },
    {
      "category": "status",
      "durationSeconds": 1.2,
      "impact": false,
      "keywords": [
        "status",
        "stun",
        "toy"
      ],
      "loop": true,
      "path": "content/stun.ts",
      "title": "Stunned",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.4,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "magic-impact",
        "teleport",
        "toy"
      ],
      "loop": false,
      "path": "content/teleport.ts",
      "title": "Teleport",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 0.5,
      "impact": false,
      "keywords": [
        "smoke",
        "tire",
        "toy"
      ],
      "loop": true,
      "path": "content/tire-smoke.ts",
      "title": "Tyre Smoke",
      "type": "vfx"
    },
    {
      "category": "fire",
      "durationSeconds": 1,
      "element": "fire",
      "impact": false,
      "keywords": [
        "fire",
        "torch",
        "toy"
      ],
      "loop": true,
      "path": "content/torch.ts",
      "title": "Torch",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 1.6,
      "element": "light",
      "impact": false,
      "keywords": [
        "ambient",
        "toy",
        "twinkle"
      ],
      "loop": true,
      "path": "content/twinkle.ts",
      "title": "Twinkle",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 0.5,
      "element": "water",
      "impact": false,
      "keywords": [
        "splash",
        "toy",
        "wake"
      ],
      "loop": true,
      "path": "content/wake.ts",
      "title": "Boat Wake",
      "type": "vfx"
    },
    {
      "category": "smoke",
      "durationSeconds": 0.5,
      "element": "earth",
      "impact": false,
      "keywords": [
        "dust",
        "smoke",
        "toy",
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
### `base/vfx/low-poly/afterburner`

Toy Jet Flame: exhaust effect in the low-poly pack (afterburner, exhaust, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/afterburner --no-cost`.

<a id="vfx-boost"></a>
### `base/vfx/low-poly/boost`

Kart Boost: exhaust effect in the low-poly pack (boost, exhaust, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/boost --no-cost`.

<a id="vfx-break-block"></a>
### `base/vfx/low-poly/break-block`

Block Break: destruction effect in the low-poly pack (block, break, destruction, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/break-block --no-cost`.

<a id="vfx-break-crate"></a>
### `base/vfx/low-poly/break-crate`

Crate Break: destruction effect in the low-poly pack (break, crate, destruction, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/break-crate --no-cost`.

<a id="vfx-break-ice"></a>
### `base/vfx/low-poly/break-ice`

Ice Break: destruction effect in the low-poly pack (break, destruction, ice, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/break-ice --no-cost`.

<a id="vfx-break-rock"></a>
### `base/vfx/low-poly/break-rock`

Rock Break: destruction effect in the low-poly pack (break, destruction, rock, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/break-rock --no-cost`.

<a id="vfx-bubbles"></a>
### `base/vfx/low-poly/bubbles`

Bubbles: splash effect in the low-poly pack (bubbles, splash, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/bubbles --no-cost`.

<a id="vfx-buff"></a>
### `base/vfx/low-poly/buff`

Buff: buff effect in the low-poly pack (buff, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/buff --no-cost`.

<a id="vfx-build-place"></a>
### `base/vfx/low-poly/build-place`

Build Place: destruction effect in the low-poly pack (build, destruction, place, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/build-place --no-cost`.

<a id="vfx-build-remove"></a>
### `base/vfx/low-poly/build-remove`

Build Remove: destruction effect in the low-poly pack (build, destruction, remove, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/build-remove --no-cost`.

<a id="vfx-bullet"></a>
### `base/vfx/low-poly/bullet`

Pellet Trail: projectile effect in the low-poly pack (bullet, projectile, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/bullet --no-cost`.

<a id="vfx-burning"></a>
### `base/vfx/low-poly/burning`

Burning: status effect in the low-poly pack (burning, status, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/burning --no-cost`.

<a id="vfx-campfire"></a>
### `base/vfx/low-poly/campfire`

Campfire: fire effect in the low-poly pack (campfire, fire, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/campfire --no-cost`.

<a id="vfx-charge"></a>
### `base/vfx/low-poly/charge`

Charge: magic-impact effect in the low-poly pack (charge, magic-impact, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/charge --no-cost`.

<a id="vfx-checkpoint"></a>
### `base/vfx/low-poly/checkpoint`

Checkpoint: ui effect in the low-poly pack (checkpoint, toy, ui). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/checkpoint --no-cost`.

<a id="vfx-chest-open"></a>
### `base/vfx/low-poly/chest-open`

Chest Open: pickup effect in the low-poly pack (chest, open, pickup, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/chest-open --no-cost`.

<a id="vfx-chimney-smoke"></a>
### `base/vfx/low-poly/chimney-smoke`

Chimney Smoke: smoke effect in the low-poly pack (chimney, smoke, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/chimney-smoke --no-cost`.

<a id="vfx-coin"></a>
### `base/vfx/low-poly/coin`

Coin Collect: pickup effect in the low-poly pack (coin, pickup, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/coin --no-cost`.

<a id="vfx-confetti-rain"></a>
### `base/vfx/low-poly/confetti-rain`

Confetti Rain: ui effect in the low-poly pack (confetti, rain, toy, ui). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/confetti-rain --no-cost`.

<a id="vfx-confetti"></a>
### `base/vfx/low-poly/confetti`

Confetti Pop: ui effect in the low-poly pack (confetti, toy, ui). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/confetti --no-cost`.

<a id="vfx-dash"></a>
### `base/vfx/low-poly/dash`

Dash: movement effect in the low-poly pack (dash, movement, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/dash --no-cost`.

<a id="vfx-debuff"></a>
### `base/vfx/low-poly/debuff`

Debuff: debuff effect in the low-poly pack (debuff, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/debuff --no-cost`.

<a id="vfx-double-jump"></a>
### `base/vfx/low-poly/double-jump`

Double Jump: movement effect in the low-poly pack (double, jump, movement, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/double-jump --no-cost`.

<a id="vfx-drift-sparks"></a>
### `base/vfx/low-poly/drift-sparks`

Drift Sparks: exhaust effect in the low-poly pack (drift, exhaust, sparks, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/drift-sparks --no-cost`.

<a id="vfx-drip"></a>
### `base/vfx/low-poly/drip`

Drip: splash effect in the low-poly pack (drip, splash, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/drip --no-cost`.

<a id="vfx-dust"></a>
### `base/vfx/low-poly/dust`

Dust Cloud: smoke effect in the low-poly pack (dust, smoke, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/dust --no-cost`.

<a id="vfx-exhaust"></a>
### `base/vfx/low-poly/exhaust`

Kart Exhaust: exhaust effect in the low-poly pack (exhaust, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/exhaust --no-cost`.

<a id="vfx-explosion-small"></a>
### `base/vfx/low-poly/explosion-small`

Small Explosion: explosion effect in the low-poly pack (explosion, small, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/explosion-small --no-cost`.

<a id="vfx-explosion"></a>
### `base/vfx/low-poly/explosion`

Explosion: explosion effect in the low-poly pack (explosion, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/explosion --no-cost`.

<a id="vfx-fireflies"></a>
### `base/vfx/low-poly/fireflies`

Fireflies: ambient effect in the low-poly pack (ambient, fireflies, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/fireflies --no-cost`.

<a id="vfx-fireworks"></a>
### `base/vfx/low-poly/fireworks`

Fireworks: ui effect in the low-poly pack (fireworks, toy, ui). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/fireworks --no-cost`.

<a id="vfx-fountain"></a>
### `base/vfx/low-poly/fountain`

Fountain: splash effect in the low-poly pack (fountain, splash, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/fountain --no-cost`.

<a id="vfx-frozen"></a>
### `base/vfx/low-poly/frozen`

Frozen: status effect in the low-poly pack (frozen, status, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/frozen --no-cost`.

<a id="vfx-fuse"></a>
### `base/vfx/low-poly/fuse`

Fuse: fire effect in the low-poly pack (fire, fuse, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/fuse --no-cost`.

<a id="vfx-gem"></a>
### `base/vfx/low-poly/gem`

Gem Collect: pickup effect in the low-poly pack (gem, pickup, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/gem --no-cost`.

<a id="vfx-geometric-celebration"></a>
### `base/vfx/low-poly/geometric/celebration`

Coral Confetti: ui effect in the low-poly pack (celebration, geometric). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/geometric/celebration --no-cost`.

<a id="vfx-geometric-dust"></a>
### `base/vfx/low-poly/geometric/dust`

Slate Dust: smoke effect in the low-poly pack (dust, geometric). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/geometric/dust --no-cost`.

<a id="vfx-geometric-explosion"></a>
### `base/vfx/low-poly/geometric/explosion`

Facet Burst: explosion effect in the low-poly pack (explosion, geometric). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/geometric/explosion --no-cost`.

<a id="vfx-geometric-impact"></a>
### `base/vfx/low-poly/geometric/impact`

Angular Impact: hit-spark effect in the low-poly pack (geometric, impact). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/geometric/impact --no-cost`.

<a id="vfx-geometric-magic"></a>
### `base/vfx/low-poly/geometric/magic`

Open Triangles: magic-impact effect in the low-poly pack (geometric, magic). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/geometric/magic --no-cost`.

<a id="vfx-geometric-muzzle"></a>
### `base/vfx/low-poly/geometric/muzzle`

Geometric Pulse: gunfire effect in the low-poly pack (geometric, muzzle). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/geometric/muzzle --no-cost`.

<a id="vfx-geometric-pickup"></a>
### `base/vfx/low-poly/geometric/pickup`

Rising Cubes: buff effect in the low-poly pack (geometric, pickup). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/geometric/pickup --no-cost`.

<a id="vfx-geometric-splash"></a>
### `base/vfx/low-poly/geometric/splash`

Facet Splash: splash effect in the low-poly pack (geometric, splash). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/geometric/splash --no-cost`.

<a id="vfx-geometric-trail"></a>
### `base/vfx/low-poly/geometric/trail`

Facet Trail: ambient effect in the low-poly pack (geometric, trail). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/geometric/trail --no-cost`.

<a id="vfx-heal"></a>
### `base/vfx/low-poly/heal`

Heal: heal effect in the low-poly pack (heal, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/heal --no-cost`.

<a id="vfx-heart"></a>
### `base/vfx/low-poly/heart`

Heart Pickup: pickup effect in the low-poly pack (heart, pickup, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/heart --no-cost`.

<a id="vfx-hit-heavy"></a>
### `base/vfx/low-poly/hit-heavy`

Heavy Hit: hit-spark effect in the low-poly pack (heavy, hit, hit-spark, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/hit-heavy --no-cost`.

<a id="vfx-hit-small"></a>
### `base/vfx/low-poly/hit-small`

Small Hit: hit-spark effect in the low-poly pack (hit, hit-spark, small, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/hit-small --no-cost`.

<a id="vfx-hit"></a>
### `base/vfx/low-poly/hit`

Hit: hit-spark effect in the low-poly pack (hit, hit-spark, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/hit --no-cost`.

<a id="vfx-jump-dust"></a>
### `base/vfx/low-poly/jump-dust`

Jump Dust: smoke effect in the low-poly pack (dust, jump, smoke, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/jump-dust --no-cost`.

<a id="vfx-land-dust"></a>
### `base/vfx/low-poly/land-dust`

Land Dust: smoke effect in the low-poly pack (dust, land, smoke, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/land-dust --no-cost`.

<a id="vfx-laser"></a>
### `base/vfx/low-poly/laser`

Toy Laser: beam effect in the low-poly pack (beam, laser, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/laser --no-cost`.

<a id="vfx-leaves"></a>
### `base/vfx/low-poly/leaves`

Falling Leaves: ambient effect in the low-poly pack (ambient, leaves, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/leaves --no-cost`.

<a id="vfx-level-up"></a>
### `base/vfx/low-poly/level-up`

Level Up: buff effect in the low-poly pack (buff, level, toy, up). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/level-up --no-cost`.

<a id="vfx-magic-bolt"></a>
### `base/vfx/low-poly/magic-bolt`

Magic Bolt: projectile effect in the low-poly pack (bolt, magic, projectile, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/magic-bolt --no-cost`.

<a id="vfx-magic-circle"></a>
### `base/vfx/low-poly/magic-circle`

Magic Circle: magic-impact effect in the low-poly pack (circle, magic, magic-impact, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/magic-circle --no-cost`.

<a id="vfx-magic"></a>
### `base/vfx/low-poly/magic`

Magic Hit: magic-impact effect in the low-poly pack (magic, magic-impact, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/magic --no-cost`.

<a id="vfx-muzzle"></a>
### `base/vfx/low-poly/muzzle`

Toy Blaster: gunfire effect in the low-poly pack (gunfire, muzzle, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/muzzle --no-cost`.

<a id="vfx-poison"></a>
### `base/vfx/low-poly/poison`

Poisoned: status effect in the low-poly pack (poison, status, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/poison --no-cost`.

<a id="vfx-poof"></a>
### `base/vfx/low-poly/poof`

Poof: smoke effect in the low-poly pack (poof, smoke, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/poof --no-cost`.

<a id="vfx-portal"></a>
### `base/vfx/low-poly/portal`

Portal: magic-impact effect in the low-poly pack (magic-impact, portal, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/portal --no-cost`.

<a id="vfx-powerup"></a>
### `base/vfx/low-poly/powerup`

Power-up: buff effect in the low-poly pack (buff, powerup, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/powerup --no-cost`.

<a id="vfx-reward-burst"></a>
### `base/vfx/low-poly/reward-burst`

Reward Burst: ui effect in the low-poly pack (burst, reward, toy, ui). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/reward-burst --no-cost`.

<a id="vfx-ripple"></a>
### `base/vfx/low-poly/ripple`

Ripple: splash effect in the low-poly pack (ripple, splash, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/ripple --no-cost`.

<a id="vfx-rocket"></a>
### `base/vfx/low-poly/rocket`

Toy Rocket Trail: projectile effect in the low-poly pack (projectile, rocket, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/rocket --no-cost`.

<a id="vfx-run-dust"></a>
### `base/vfx/low-poly/run-dust`

Run Dust: smoke effect in the low-poly pack (dust, run, smoke, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/run-dust --no-cost`.

<a id="vfx-shield"></a>
### `base/vfx/low-poly/shield`

Shield: buff effect in the low-poly pack (buff, shield, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/shield --no-cost`.

<a id="vfx-shocked"></a>
### `base/vfx/low-poly/shocked`

Shocked: status effect in the low-poly pack (shocked, status, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/shocked --no-cost`.

<a id="vfx-skid"></a>
### `base/vfx/low-poly/skid`

Skid: smoke effect in the low-poly pack (skid, smoke, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/skid --no-cost`.

<a id="vfx-splash-small"></a>
### `base/vfx/low-poly/splash-small`

Small Splash: splash effect in the low-poly pack (small, splash, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/splash-small --no-cost`.

<a id="vfx-splash"></a>
### `base/vfx/low-poly/splash`

Splash: splash effect in the low-poly pack (splash, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/splash --no-cost`.

<a id="vfx-star-collect"></a>
### `base/vfx/low-poly/star-collect`

Star Collect: pickup effect in the low-poly pack (collect, pickup, star, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/star-collect --no-cost`.

<a id="vfx-steam"></a>
### `base/vfx/low-poly/steam`

Steam: smoke effect in the low-poly pack (smoke, steam, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/steam --no-cost`.

<a id="vfx-stomp"></a>
### `base/vfx/low-poly/stomp`

Stomp: hit-spark effect in the low-poly pack (hit-spark, stomp, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/stomp --no-cost`.

<a id="vfx-stun"></a>
### `base/vfx/low-poly/stun`

Stunned: status effect in the low-poly pack (status, stun, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/stun --no-cost`.

<a id="vfx-teleport"></a>
### `base/vfx/low-poly/teleport`

Teleport: magic-impact effect in the low-poly pack (magic-impact, teleport, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/teleport --no-cost`.

<a id="vfx-tire-smoke"></a>
### `base/vfx/low-poly/tire-smoke`

Tyre Smoke: smoke effect in the low-poly pack (smoke, tire, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/tire-smoke --no-cost`.

<a id="vfx-torch"></a>
### `base/vfx/low-poly/torch`

Torch: fire effect in the low-poly pack (fire, torch, toy). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/torch --no-cost`.

<a id="vfx-twinkle"></a>
### `base/vfx/low-poly/twinkle`

Twinkle: ambient effect in the low-poly pack (ambient, toy, twinkle). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/twinkle --no-cost`.

<a id="vfx-wake"></a>
### `base/vfx/low-poly/wake`

Boat Wake: splash effect in the low-poly pack (splash, toy, wake). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/wake --no-cost`.

<a id="vfx-wheel-dust"></a>
### `base/vfx/low-poly/wheel-dust`

Wheel Dust: smoke effect in the low-poly pack (dust, smoke, toy, wheel). Install with `og add vfx low-poly`, then preview with `og preview vfx base/vfx/low-poly/wheel-dust --no-cost`.

