<!-- Generated from crates/og-api/api/ and checked effect pack catalogues by og api gen. -->

<a id="vfx-cartoon"></a>
### `vfx:cartoon`

Flat cartoon effects: clean shapes in two to four flat tones with a 2 px dark warm contour, drawn smooth. Downloadable pack. Install with `og add vfx cartoon`; list effects with `og api list --kind vfx`.

```json
{
  "manifest": {
    "kind": "vfx",
    "name": "cartoon",
    "version": "1.0.0",
    "description": "Flat cartoon effects: clean shapes in two to four flat tones with a 2 px dark warm contour, drawn smooth.",
    "minEngine": "0.9.0",
    "tags": {
      "style": "stylised",
      "dim": "2d",
      "category": [
        "ambient",
        "beam",
        "buff",
        "destruction",
        "explosion",
        "fire",
        "gunfire",
        "heal",
        "hit-spark",
        "magic-impact",
        "magic-projectile",
        "marker",
        "movement",
        "pickup",
        "projectile",
        "shield",
        "slash",
        "smoke",
        "splash",
        "status",
        "ui"
      ],
      "element": [
        "arcane",
        "dark",
        "earth",
        "fire",
        "ice",
        "lightning",
        "nature",
        "poison",
        "water",
        "wind"
      ]
    },
    "keywords": [
      "2d",
      "cartoon",
      "flat"
    ]
  },
  "bundled": false,
  "effects": [
    {
      "category": "shield",
      "durationSeconds": 0.556,
      "impact": true,
      "keywords": [
        "cartoon",
        "shield"
      ],
      "loop": false,
      "path": "content/block.ts",
      "title": "Block",
      "type": "vfx2d"
    },
    {
      "category": "destruction",
      "durationSeconds": 1,
      "element": "nature",
      "impact": true,
      "keywords": [
        "cartoon",
        "destruction"
      ],
      "loop": false,
      "path": "content/break-crate.ts",
      "title": "Crate Break",
      "type": "vfx2d"
    },
    {
      "category": "destruction",
      "durationSeconds": 0.875,
      "element": "ice",
      "impact": true,
      "keywords": [
        "cartoon",
        "destruction"
      ],
      "loop": false,
      "path": "content/break-ice.ts",
      "title": "Ice Shatter",
      "type": "vfx2d"
    },
    {
      "category": "destruction",
      "durationSeconds": 1,
      "element": "earth",
      "impact": true,
      "keywords": [
        "cartoon",
        "destruction"
      ],
      "loop": false,
      "path": "content/break-rock.ts",
      "title": "Rock Break",
      "type": "vfx2d"
    },
    {
      "category": "ambient",
      "durationSeconds": 1.333,
      "element": "water",
      "impact": true,
      "keywords": [
        "ambient",
        "cartoon"
      ],
      "loop": true,
      "path": "content/bubbles.ts",
      "title": "Bubbles",
      "type": "vfx2d"
    },
    {
      "category": "buff",
      "durationSeconds": 1.067,
      "impact": true,
      "keywords": [
        "buff",
        "cartoon"
      ],
      "loop": false,
      "path": "content/buff.ts",
      "title": "Buff",
      "type": "vfx2d"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 0.444,
      "impact": true,
      "keywords": [
        "cartoon",
        "hit-spark"
      ],
      "loop": false,
      "path": "content/bullet-hit.ts",
      "title": "Pellet Pop",
      "type": "vfx2d"
    },
    {
      "category": "projectile",
      "durationSeconds": 0.5,
      "impact": true,
      "keywords": [
        "cartoon",
        "projectile"
      ],
      "loop": true,
      "path": "content/bullet.ts",
      "title": "Pellet",
      "type": "vfx2d"
    },
    {
      "category": "status",
      "durationSeconds": 1.333,
      "element": "fire",
      "impact": true,
      "keywords": [
        "cartoon",
        "status"
      ],
      "loop": true,
      "path": "content/burning.ts",
      "title": "On Fire",
      "type": "vfx2d"
    },
    {
      "category": "fire",
      "durationSeconds": 1.333,
      "element": "fire",
      "impact": true,
      "keywords": [
        "cartoon",
        "fire"
      ],
      "loop": true,
      "path": "content/campfire.ts",
      "title": "Campfire",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1,
      "element": "lightning",
      "impact": true,
      "keywords": [
        "cartoon",
        "magic-impact"
      ],
      "loop": true,
      "path": "content/charge.ts",
      "title": "Charge Ball",
      "type": "vfx2d"
    },
    {
      "category": "marker",
      "durationSeconds": 1.067,
      "impact": true,
      "keywords": [
        "cartoon",
        "marker"
      ],
      "loop": false,
      "path": "content/checkpoint.ts",
      "title": "Checkpoint",
      "type": "vfx2d"
    },
    {
      "category": "pickup",
      "durationSeconds": 1.2,
      "impact": true,
      "keywords": [
        "cartoon",
        "pickup"
      ],
      "loop": false,
      "path": "content/chest-open.ts",
      "title": "Treasure",
      "type": "vfx2d"
    },
    {
      "category": "smoke",
      "durationSeconds": 2,
      "impact": true,
      "keywords": [
        "cartoon",
        "smoke"
      ],
      "loop": true,
      "path": "content/chimney-smoke.ts",
      "title": "Chimney Smoke",
      "type": "vfx2d"
    },
    {
      "category": "pickup",
      "durationSeconds": 0.667,
      "impact": true,
      "keywords": [
        "cartoon",
        "pickup"
      ],
      "loop": false,
      "path": "content/coin.ts",
      "title": "Coin Grab",
      "type": "vfx2d"
    },
    {
      "category": "ui",
      "durationSeconds": 2,
      "impact": true,
      "keywords": [
        "cartoon",
        "ui"
      ],
      "loop": true,
      "path": "content/confetti-rain.ts",
      "title": "Confetti Rain",
      "type": "vfx2d"
    },
    {
      "category": "ui",
      "durationSeconds": 1.333,
      "impact": true,
      "keywords": [
        "cartoon",
        "ui"
      ],
      "loop": false,
      "path": "content/confetti.ts",
      "title": "Confetti Pop",
      "type": "vfx2d"
    },
    {
      "category": "movement",
      "durationSeconds": 0.556,
      "element": "wind",
      "impact": true,
      "keywords": [
        "cartoon",
        "movement"
      ],
      "loop": false,
      "path": "content/dash.ts",
      "title": "Dash Lines",
      "type": "vfx2d"
    },
    {
      "category": "status",
      "durationSeconds": 1.067,
      "element": "dark",
      "impact": true,
      "keywords": [
        "cartoon",
        "status"
      ],
      "loop": false,
      "path": "content/debuff.ts",
      "title": "Debuff",
      "type": "vfx2d"
    },
    {
      "category": "movement",
      "durationSeconds": 0.556,
      "element": "wind",
      "impact": true,
      "keywords": [
        "cartoon",
        "movement"
      ],
      "loop": false,
      "path": "content/double-jump.ts",
      "title": "Air Jump",
      "type": "vfx2d"
    },
    {
      "category": "explosion",
      "durationSeconds": 0.875,
      "element": "fire",
      "impact": true,
      "keywords": [
        "cartoon",
        "explosion"
      ],
      "loop": false,
      "path": "content/explosion-small.ts",
      "title": "Pop Boom",
      "type": "vfx2d"
    },
    {
      "category": "explosion",
      "durationSeconds": 1.2,
      "element": "fire",
      "impact": true,
      "keywords": [
        "cartoon",
        "explosion"
      ],
      "loop": false,
      "path": "content/explosion.ts",
      "title": "Boom",
      "type": "vfx2d"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "element": "nature",
      "impact": true,
      "keywords": [
        "ambient",
        "cartoon"
      ],
      "loop": true,
      "path": "content/fireflies.ts",
      "title": "Fireflies",
      "type": "vfx2d"
    },
    {
      "category": "ui",
      "durationSeconds": 1.467,
      "element": "fire",
      "impact": true,
      "keywords": [
        "cartoon",
        "ui"
      ],
      "loop": false,
      "path": "content/fireworks.ts",
      "title": "Firework",
      "type": "vfx2d"
    },
    {
      "category": "status",
      "durationSeconds": 0.933,
      "element": "ice",
      "impact": true,
      "keywords": [
        "cartoon",
        "status"
      ],
      "loop": false,
      "path": "content/frozen.ts",
      "title": "Frozen",
      "type": "vfx2d"
    },
    {
      "category": "fire",
      "durationSeconds": 1,
      "element": "fire",
      "impact": true,
      "keywords": [
        "cartoon",
        "fire"
      ],
      "loop": true,
      "path": "content/fuse.ts",
      "title": "Fuse Sparks",
      "type": "vfx2d"
    },
    {
      "category": "pickup",
      "durationSeconds": 0.667,
      "impact": true,
      "keywords": [
        "cartoon",
        "pickup"
      ],
      "loop": false,
      "path": "content/gem.ts",
      "title": "Gem Grab",
      "type": "vfx2d"
    },
    {
      "category": "heal",
      "durationSeconds": 1.2,
      "element": "nature",
      "impact": true,
      "keywords": [
        "cartoon",
        "heal"
      ],
      "loop": false,
      "path": "content/heal.ts",
      "title": "Heal",
      "type": "vfx2d"
    },
    {
      "category": "pickup",
      "durationSeconds": 0.667,
      "impact": true,
      "keywords": [
        "cartoon",
        "pickup"
      ],
      "loop": false,
      "path": "content/heart.ts",
      "title": "Heart Grab",
      "type": "vfx2d"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 0.667,
      "impact": true,
      "keywords": [
        "cartoon",
        "hit-spark"
      ],
      "loop": false,
      "path": "content/hit-heavy.ts",
      "title": "Smash Hit",
      "type": "vfx2d"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 0.444,
      "impact": true,
      "keywords": [
        "cartoon",
        "hit-spark"
      ],
      "loop": false,
      "path": "content/hit-small.ts",
      "title": "Tap Hit",
      "type": "vfx2d"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 0.556,
      "impact": true,
      "keywords": [
        "cartoon",
        "hit-spark"
      ],
      "loop": false,
      "path": "content/hit.ts",
      "title": "Pow Hit",
      "type": "vfx2d"
    },
    {
      "category": "movement",
      "durationSeconds": 0.556,
      "element": "earth",
      "impact": true,
      "keywords": [
        "cartoon",
        "movement"
      ],
      "loop": false,
      "path": "content/jump-dust.ts",
      "title": "Jump Dust",
      "type": "vfx2d"
    },
    {
      "category": "movement",
      "durationSeconds": 0.667,
      "element": "earth",
      "impact": true,
      "keywords": [
        "cartoon",
        "movement"
      ],
      "loop": false,
      "path": "content/land-dust.ts",
      "title": "Land Dust",
      "type": "vfx2d"
    },
    {
      "category": "beam",
      "durationSeconds": 0.667,
      "element": "lightning",
      "impact": true,
      "keywords": [
        "beam",
        "cartoon"
      ],
      "loop": true,
      "path": "content/laser.ts",
      "title": "Ray Beam",
      "type": "vfx2d"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "element": "nature",
      "impact": true,
      "keywords": [
        "ambient",
        "cartoon"
      ],
      "loop": true,
      "path": "content/leaves.ts",
      "title": "Falling Leaves",
      "type": "vfx2d"
    },
    {
      "category": "magic-projectile",
      "durationSeconds": 0.667,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "cartoon",
        "magic-projectile"
      ],
      "loop": true,
      "path": "content/magic-bolt.ts",
      "title": "Magic Bolt",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.333,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "cartoon",
        "magic-impact"
      ],
      "loop": true,
      "path": "content/magic-circle.ts",
      "title": "Spell Circle",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 0.875,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "cartoon",
        "magic-impact"
      ],
      "loop": false,
      "path": "content/magic.ts",
      "title": "Sparkle Cast",
      "type": "vfx2d"
    },
    {
      "category": "gunfire",
      "durationSeconds": 0.3,
      "element": "fire",
      "impact": true,
      "keywords": [
        "cartoon",
        "gunfire"
      ],
      "loop": false,
      "path": "content/muzzle.ts",
      "title": "Pop Muzzle",
      "type": "vfx2d"
    },
    {
      "category": "status",
      "durationSeconds": 1.333,
      "element": "poison",
      "impact": true,
      "keywords": [
        "cartoon",
        "status"
      ],
      "loop": true,
      "path": "content/poison.ts",
      "title": "Poisoned",
      "type": "vfx2d"
    },
    {
      "category": "smoke",
      "durationSeconds": 0.875,
      "impact": true,
      "keywords": [
        "cartoon",
        "smoke"
      ],
      "loop": false,
      "path": "content/poof.ts",
      "title": "Poof",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.333,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "cartoon",
        "magic-impact"
      ],
      "loop": true,
      "path": "content/portal.ts",
      "title": "Portal",
      "type": "vfx2d"
    },
    {
      "category": "buff",
      "durationSeconds": 1.067,
      "impact": true,
      "keywords": [
        "buff",
        "cartoon"
      ],
      "loop": false,
      "path": "content/powerup.ts",
      "title": "Power Up",
      "type": "vfx2d"
    },
    {
      "category": "splash",
      "durationSeconds": 1.333,
      "element": "water",
      "impact": true,
      "keywords": [
        "cartoon",
        "splash"
      ],
      "loop": true,
      "path": "content/ripple.ts",
      "title": "Ripples",
      "type": "vfx2d"
    },
    {
      "category": "movement",
      "durationSeconds": 1,
      "element": "earth",
      "impact": true,
      "keywords": [
        "cartoon",
        "movement"
      ],
      "loop": true,
      "path": "content/run-dust.ts",
      "title": "Run Dust",
      "type": "vfx2d"
    },
    {
      "category": "shield",
      "durationSeconds": 1.333,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "cartoon",
        "shield"
      ],
      "loop": true,
      "path": "content/shield.ts",
      "title": "Shield Bubble",
      "type": "vfx2d"
    },
    {
      "category": "status",
      "durationSeconds": 0.667,
      "element": "lightning",
      "impact": true,
      "keywords": [
        "cartoon",
        "status"
      ],
      "loop": false,
      "path": "content/shocked.ts",
      "title": "Zapped",
      "type": "vfx2d"
    },
    {
      "category": "movement",
      "durationSeconds": 1,
      "element": "earth",
      "impact": true,
      "keywords": [
        "cartoon",
        "movement"
      ],
      "loop": true,
      "path": "content/skid.ts",
      "title": "Skid Dust",
      "type": "vfx2d"
    },
    {
      "category": "slash",
      "durationSeconds": 0.667,
      "impact": true,
      "keywords": [
        "cartoon",
        "slash"
      ],
      "loop": false,
      "path": "content/slash.ts",
      "title": "Swoosh Slash",
      "type": "vfx2d"
    },
    {
      "category": "splash",
      "durationSeconds": 0.75,
      "element": "water",
      "impact": true,
      "keywords": [
        "cartoon",
        "splash"
      ],
      "loop": false,
      "path": "content/splash-small.ts",
      "title": "Plop",
      "type": "vfx2d"
    },
    {
      "category": "splash",
      "durationSeconds": 0.875,
      "element": "water",
      "impact": true,
      "keywords": [
        "cartoon",
        "splash"
      ],
      "loop": false,
      "path": "content/splash.ts",
      "title": "Splash",
      "type": "vfx2d"
    },
    {
      "category": "pickup",
      "durationSeconds": 1.067,
      "impact": true,
      "keywords": [
        "cartoon",
        "pickup"
      ],
      "loop": false,
      "path": "content/star-collect.ts",
      "title": "Star Grab",
      "type": "vfx2d"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 0.667,
      "element": "earth",
      "impact": true,
      "keywords": [
        "cartoon",
        "hit-spark"
      ],
      "loop": false,
      "path": "content/stomp.ts",
      "title": "Stomp",
      "type": "vfx2d"
    },
    {
      "category": "status",
      "durationSeconds": 1.333,
      "impact": true,
      "keywords": [
        "cartoon",
        "status"
      ],
      "loop": true,
      "path": "content/stun.ts",
      "title": "Dizzy Stars",
      "type": "vfx2d"
    },
    {
      "category": "movement",
      "durationSeconds": 1.2,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "cartoon",
        "movement"
      ],
      "loop": false,
      "path": "content/teleport.ts",
      "title": "Teleport",
      "type": "vfx2d"
    },
    {
      "category": "fire",
      "durationSeconds": 1.333,
      "element": "fire",
      "impact": true,
      "keywords": [
        "cartoon",
        "fire"
      ],
      "loop": true,
      "path": "content/torch.ts",
      "title": "Torch Flame",
      "type": "vfx2d"
    },
    {
      "category": "ambient",
      "durationSeconds": 1.333,
      "impact": true,
      "keywords": [
        "ambient",
        "cartoon"
      ],
      "loop": true,
      "path": "content/twinkle.ts",
      "title": "Twinkle",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.333,
      "element": "wind",
      "impact": true,
      "keywords": [
        "cartoon",
        "magic-impact"
      ],
      "loop": true,
      "path": "content/whirlwind.ts",
      "title": "Whirlwind",
      "type": "vfx2d"
    }
  ]
}
```

<a id="vfx-block"></a>
### `base/vfx/cartoon/block`

Block: shield effect in the cartoon pack (cartoon, shield). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/block --no-cost`.

<a id="vfx-break-crate"></a>
### `base/vfx/cartoon/break-crate`

Crate Break: destruction effect in the cartoon pack (cartoon, destruction). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/break-crate --no-cost`.

<a id="vfx-break-ice"></a>
### `base/vfx/cartoon/break-ice`

Ice Shatter: destruction effect in the cartoon pack (cartoon, destruction). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/break-ice --no-cost`.

<a id="vfx-break-rock"></a>
### `base/vfx/cartoon/break-rock`

Rock Break: destruction effect in the cartoon pack (cartoon, destruction). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/break-rock --no-cost`.

<a id="vfx-bubbles"></a>
### `base/vfx/cartoon/bubbles`

Bubbles: ambient effect in the cartoon pack (ambient, cartoon). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/bubbles --no-cost`.

<a id="vfx-buff"></a>
### `base/vfx/cartoon/buff`

Buff: buff effect in the cartoon pack (buff, cartoon). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/buff --no-cost`.

<a id="vfx-bullet-hit"></a>
### `base/vfx/cartoon/bullet-hit`

Pellet Pop: hit-spark effect in the cartoon pack (cartoon, hit-spark). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/bullet-hit --no-cost`.

<a id="vfx-bullet"></a>
### `base/vfx/cartoon/bullet`

Pellet: projectile effect in the cartoon pack (cartoon, projectile). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/bullet --no-cost`.

<a id="vfx-burning"></a>
### `base/vfx/cartoon/burning`

On Fire: status effect in the cartoon pack (cartoon, status). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/burning --no-cost`.

<a id="vfx-campfire"></a>
### `base/vfx/cartoon/campfire`

Campfire: fire effect in the cartoon pack (cartoon, fire). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/campfire --no-cost`.

<a id="vfx-charge"></a>
### `base/vfx/cartoon/charge`

Charge Ball: magic-impact effect in the cartoon pack (cartoon, magic-impact). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/charge --no-cost`.

<a id="vfx-checkpoint"></a>
### `base/vfx/cartoon/checkpoint`

Checkpoint: marker effect in the cartoon pack (cartoon, marker). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/checkpoint --no-cost`.

<a id="vfx-chest-open"></a>
### `base/vfx/cartoon/chest-open`

Treasure: pickup effect in the cartoon pack (cartoon, pickup). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/chest-open --no-cost`.

<a id="vfx-chimney-smoke"></a>
### `base/vfx/cartoon/chimney-smoke`

Chimney Smoke: smoke effect in the cartoon pack (cartoon, smoke). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/chimney-smoke --no-cost`.

<a id="vfx-coin"></a>
### `base/vfx/cartoon/coin`

Coin Grab: pickup effect in the cartoon pack (cartoon, pickup). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/coin --no-cost`.

<a id="vfx-confetti-rain"></a>
### `base/vfx/cartoon/confetti-rain`

Confetti Rain: ui effect in the cartoon pack (cartoon, ui). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/confetti-rain --no-cost`.

<a id="vfx-confetti"></a>
### `base/vfx/cartoon/confetti`

Confetti Pop: ui effect in the cartoon pack (cartoon, ui). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/confetti --no-cost`.

<a id="vfx-dash"></a>
### `base/vfx/cartoon/dash`

Dash Lines: movement effect in the cartoon pack (cartoon, movement). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/dash --no-cost`.

<a id="vfx-debuff"></a>
### `base/vfx/cartoon/debuff`

Debuff: status effect in the cartoon pack (cartoon, status). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/debuff --no-cost`.

<a id="vfx-double-jump"></a>
### `base/vfx/cartoon/double-jump`

Air Jump: movement effect in the cartoon pack (cartoon, movement). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/double-jump --no-cost`.

<a id="vfx-explosion-small"></a>
### `base/vfx/cartoon/explosion-small`

Pop Boom: explosion effect in the cartoon pack (cartoon, explosion). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/explosion-small --no-cost`.

<a id="vfx-explosion"></a>
### `base/vfx/cartoon/explosion`

Boom: explosion effect in the cartoon pack (cartoon, explosion). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/explosion --no-cost`.

<a id="vfx-fireflies"></a>
### `base/vfx/cartoon/fireflies`

Fireflies: ambient effect in the cartoon pack (ambient, cartoon). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/fireflies --no-cost`.

<a id="vfx-fireworks"></a>
### `base/vfx/cartoon/fireworks`

Firework: ui effect in the cartoon pack (cartoon, ui). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/fireworks --no-cost`.

<a id="vfx-frozen"></a>
### `base/vfx/cartoon/frozen`

Frozen: status effect in the cartoon pack (cartoon, status). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/frozen --no-cost`.

<a id="vfx-fuse"></a>
### `base/vfx/cartoon/fuse`

Fuse Sparks: fire effect in the cartoon pack (cartoon, fire). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/fuse --no-cost`.

<a id="vfx-gem"></a>
### `base/vfx/cartoon/gem`

Gem Grab: pickup effect in the cartoon pack (cartoon, pickup). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/gem --no-cost`.

<a id="vfx-heal"></a>
### `base/vfx/cartoon/heal`

Heal: heal effect in the cartoon pack (cartoon, heal). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/heal --no-cost`.

<a id="vfx-heart"></a>
### `base/vfx/cartoon/heart`

Heart Grab: pickup effect in the cartoon pack (cartoon, pickup). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/heart --no-cost`.

<a id="vfx-hit-heavy"></a>
### `base/vfx/cartoon/hit-heavy`

Smash Hit: hit-spark effect in the cartoon pack (cartoon, hit-spark). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/hit-heavy --no-cost`.

<a id="vfx-hit-small"></a>
### `base/vfx/cartoon/hit-small`

Tap Hit: hit-spark effect in the cartoon pack (cartoon, hit-spark). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/hit-small --no-cost`.

<a id="vfx-hit"></a>
### `base/vfx/cartoon/hit`

Pow Hit: hit-spark effect in the cartoon pack (cartoon, hit-spark). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/hit --no-cost`.

<a id="vfx-jump-dust"></a>
### `base/vfx/cartoon/jump-dust`

Jump Dust: movement effect in the cartoon pack (cartoon, movement). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/jump-dust --no-cost`.

<a id="vfx-land-dust"></a>
### `base/vfx/cartoon/land-dust`

Land Dust: movement effect in the cartoon pack (cartoon, movement). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/land-dust --no-cost`.

<a id="vfx-laser"></a>
### `base/vfx/cartoon/laser`

Ray Beam: beam effect in the cartoon pack (beam, cartoon). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/laser --no-cost`.

<a id="vfx-leaves"></a>
### `base/vfx/cartoon/leaves`

Falling Leaves: ambient effect in the cartoon pack (ambient, cartoon). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/leaves --no-cost`.

<a id="vfx-magic-bolt"></a>
### `base/vfx/cartoon/magic-bolt`

Magic Bolt: magic-projectile effect in the cartoon pack (cartoon, magic-projectile). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/magic-bolt --no-cost`.

<a id="vfx-magic-circle"></a>
### `base/vfx/cartoon/magic-circle`

Spell Circle: magic-impact effect in the cartoon pack (cartoon, magic-impact). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/magic-circle --no-cost`.

<a id="vfx-magic"></a>
### `base/vfx/cartoon/magic`

Sparkle Cast: magic-impact effect in the cartoon pack (cartoon, magic-impact). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/magic --no-cost`.

<a id="vfx-muzzle"></a>
### `base/vfx/cartoon/muzzle`

Pop Muzzle: gunfire effect in the cartoon pack (cartoon, gunfire). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/muzzle --no-cost`.

<a id="vfx-poison"></a>
### `base/vfx/cartoon/poison`

Poisoned: status effect in the cartoon pack (cartoon, status). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/poison --no-cost`.

<a id="vfx-poof"></a>
### `base/vfx/cartoon/poof`

Poof: smoke effect in the cartoon pack (cartoon, smoke). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/poof --no-cost`.

<a id="vfx-portal"></a>
### `base/vfx/cartoon/portal`

Portal: magic-impact effect in the cartoon pack (cartoon, magic-impact). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/portal --no-cost`.

<a id="vfx-powerup"></a>
### `base/vfx/cartoon/powerup`

Power Up: buff effect in the cartoon pack (buff, cartoon). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/powerup --no-cost`.

<a id="vfx-ripple"></a>
### `base/vfx/cartoon/ripple`

Ripples: splash effect in the cartoon pack (cartoon, splash). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/ripple --no-cost`.

<a id="vfx-run-dust"></a>
### `base/vfx/cartoon/run-dust`

Run Dust: movement effect in the cartoon pack (cartoon, movement). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/run-dust --no-cost`.

<a id="vfx-shield"></a>
### `base/vfx/cartoon/shield`

Shield Bubble: shield effect in the cartoon pack (cartoon, shield). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/shield --no-cost`.

<a id="vfx-shocked"></a>
### `base/vfx/cartoon/shocked`

Zapped: status effect in the cartoon pack (cartoon, status). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/shocked --no-cost`.

<a id="vfx-skid"></a>
### `base/vfx/cartoon/skid`

Skid Dust: movement effect in the cartoon pack (cartoon, movement). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/skid --no-cost`.

<a id="vfx-slash"></a>
### `base/vfx/cartoon/slash`

Swoosh Slash: slash effect in the cartoon pack (cartoon, slash). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/slash --no-cost`.

<a id="vfx-splash-small"></a>
### `base/vfx/cartoon/splash-small`

Plop: splash effect in the cartoon pack (cartoon, splash). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/splash-small --no-cost`.

<a id="vfx-splash"></a>
### `base/vfx/cartoon/splash`

Splash: splash effect in the cartoon pack (cartoon, splash). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/splash --no-cost`.

<a id="vfx-star-collect"></a>
### `base/vfx/cartoon/star-collect`

Star Grab: pickup effect in the cartoon pack (cartoon, pickup). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/star-collect --no-cost`.

<a id="vfx-stomp"></a>
### `base/vfx/cartoon/stomp`

Stomp: hit-spark effect in the cartoon pack (cartoon, hit-spark). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/stomp --no-cost`.

<a id="vfx-stun"></a>
### `base/vfx/cartoon/stun`

Dizzy Stars: status effect in the cartoon pack (cartoon, status). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/stun --no-cost`.

<a id="vfx-teleport"></a>
### `base/vfx/cartoon/teleport`

Teleport: movement effect in the cartoon pack (cartoon, movement). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/teleport --no-cost`.

<a id="vfx-torch"></a>
### `base/vfx/cartoon/torch`

Torch Flame: fire effect in the cartoon pack (cartoon, fire). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/torch --no-cost`.

<a id="vfx-twinkle"></a>
### `base/vfx/cartoon/twinkle`

Twinkle: ambient effect in the cartoon pack (ambient, cartoon). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/twinkle --no-cost`.

<a id="vfx-whirlwind"></a>
### `base/vfx/cartoon/whirlwind`

Whirlwind: magic-impact effect in the cartoon pack (cartoon, magic-impact). Install with `og add vfx cartoon`, then preview with `og preview vfx base/vfx/cartoon/whirlwind --no-cost`.

