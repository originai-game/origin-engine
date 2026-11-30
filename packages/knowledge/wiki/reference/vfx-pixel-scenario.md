<!-- Generated from crates/og-api/api/ and checked effect pack catalogues by og api gen. -->

<a id="vfx-pixel-scenario"></a>
### `vfx:pixel-scenario`

The Pixel VFX Forge library: 42 pixel-art effects (combat, magic, elements, feedback, ambient) as type vfx2d recipes Bundled pack. Install with `og add vfx pixel-scenario`; list effects with `og api list --kind vfx`.

```json
{
  "manifest": {
    "kind": "vfx",
    "name": "pixel-scenario",
    "version": "1.0.0",
    "description": "The Pixel VFX Forge library: 42 pixel-art effects (combat, magic, elements, feedback, ambient) as type vfx2d recipes",
    "minEngine": "0.8.0",
    "tags": {
      "style": "pixel",
      "dim": "2d",
      "category": [
        "ambient",
        "buff",
        "explosion",
        "fire",
        "heal",
        "hit-spark",
        "level-up",
        "magic-impact",
        "magic-projectile",
        "portal",
        "slash",
        "smoke",
        "ui",
        "weather"
      ],
      "element": [
        "arcane",
        "dark",
        "earth",
        "fire",
        "holy",
        "ice",
        "lightning",
        "nature",
        "water",
        "wind"
      ]
    },
    "keywords": [
      "2d",
      "flipbook",
      "forge",
      "pixel",
      "pixel art",
      "scenario",
      "sprite"
    ]
  },
  "bundled": true,
  "effects": [
    {
      "category": "magic-impact",
      "durationSeconds": 2,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "2d",
        "arcane",
        "circle",
        "magic",
        "pixel"
      ],
      "loop": true,
      "path": "content/arcane-magic-circle.ts",
      "title": "Eldritch Magic Circle",
      "type": "vfx2d"
    },
    {
      "category": "explosion",
      "durationSeconds": 1.2,
      "element": "fire",
      "impact": true,
      "keywords": [
        "2d",
        "big",
        "combat",
        "explosion",
        "fire",
        "pixel"
      ],
      "loop": false,
      "path": "content/big-fire-explosion.ts",
      "title": "Cinder Explosion",
      "type": "vfx2d"
    },
    {
      "category": "magic-projectile",
      "durationSeconds": 1.067,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "2d",
        "beam",
        "blue",
        "energy",
        "magic",
        "pixel"
      ],
      "loop": true,
      "path": "content/blue-energy-beam.ts",
      "title": "Aether Beam",
      "type": "vfx2d"
    },
    {
      "category": "fire",
      "durationSeconds": 1,
      "element": "fire",
      "impact": true,
      "keywords": [
        "2d",
        "campfire",
        "elements",
        "pixel"
      ],
      "loop": true,
      "path": "content/campfire.ts",
      "title": "Ember Flame",
      "type": "vfx2d"
    },
    {
      "category": "buff",
      "durationSeconds": 1.067,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "2d",
        "charge",
        "energy",
        "magic",
        "pixel",
        "up"
      ],
      "loop": true,
      "path": "content/charge-up-energy.ts",
      "title": "Pulse Charge",
      "type": "vfx2d"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "element": "nature",
      "impact": true,
      "keywords": [
        "2d",
        "ambient",
        "blossom",
        "cherry",
        "petals",
        "pixel"
      ],
      "loop": true,
      "path": "content/cherry-blossom-petals.ts",
      "title": "Thorn Ambient",
      "type": "vfx2d"
    },
    {
      "category": "slash",
      "durationSeconds": 0.667,
      "impact": true,
      "keywords": [
        "2d",
        "combat",
        "crescent",
        "pixel",
        "slash",
        "sword"
      ],
      "loop": false,
      "path": "content/crescent-sword-slash.ts",
      "title": "Razor Slash",
      "type": "vfx2d"
    },
    {
      "category": "ui",
      "durationSeconds": 1.067,
      "impact": true,
      "keywords": [
        "2d",
        "999",
        "combat",
        "critical",
        "damage",
        "hit",
        "pixel"
      ],
      "loop": false,
      "path": "content/critical-hit-damage-999.ts",
      "title": "Ember Damage Number",
      "type": "vfx2d"
    },
    {
      "category": "buff",
      "durationSeconds": 1.333,
      "element": "dark",
      "impact": true,
      "keywords": [
        "2d",
        "aura",
        "dark",
        "magic",
        "pixel",
        "shadow"
      ],
      "loop": true,
      "path": "content/dark-shadow-aura.ts",
      "title": "Night Aura",
      "type": "vfx2d"
    },
    {
      "category": "slash",
      "durationSeconds": 0.556,
      "element": "wind",
      "impact": true,
      "keywords": [
        "2d",
        "combat",
        "dash",
        "lines",
        "pixel",
        "speed"
      ],
      "loop": false,
      "path": "content/dash-speed-lines.ts",
      "title": "Cyclone Dash",
      "type": "vfx2d"
    },
    {
      "category": "portal",
      "durationSeconds": 1.333,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "2d",
        "dimensional",
        "magic",
        "pixel",
        "portal"
      ],
      "loop": true,
      "path": "content/dimensional-portal.ts",
      "title": "Astral Portal",
      "type": "vfx2d"
    },
    {
      "category": "fire",
      "durationSeconds": 1.067,
      "element": "fire",
      "impact": true,
      "keywords": [
        "2d",
        "breath",
        "dragon",
        "elements",
        "fire",
        "pixel"
      ],
      "loop": true,
      "path": "content/dragon-fire-breath.ts",
      "title": "Cinder Breath",
      "type": "vfx2d"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 0.556,
      "element": "lightning",
      "impact": true,
      "keywords": [
        "2d",
        "combat",
        "electric",
        "hit",
        "impact",
        "pixel"
      ],
      "loop": false,
      "path": "content/electric-impact-hit.ts",
      "title": "Static Impact",
      "type": "vfx2d"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "element": "fire",
      "impact": true,
      "keywords": [
        "2d",
        "ambient",
        "embers",
        "pixel",
        "rising"
      ],
      "loop": true,
      "path": "content/embers-rising.ts",
      "title": "Blaze Ambient",
      "type": "vfx2d"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "element": "nature",
      "impact": true,
      "keywords": [
        "2d",
        "ambient",
        "falling",
        "leaves",
        "pixel"
      ],
      "loop": true,
      "path": "content/falling-leaves.ts",
      "title": "Bloom Ambient",
      "type": "vfx2d"
    },
    {
      "category": "slash",
      "durationSeconds": 0.667,
      "impact": true,
      "keywords": [
        "2d",
        "blood",
        "claw",
        "combat",
        "feral",
        "pixel",
        "scratch"
      ],
      "loop": false,
      "path": "content/feral-claw-scratch-blood.ts",
      "title": "Sanguine Claw",
      "type": "vfx2d"
    },
    {
      "category": "fire",
      "durationSeconds": 1.333,
      "element": "fire",
      "impact": true,
      "keywords": [
        "2d",
        "elements",
        "fire",
        "pixel",
        "tornado"
      ],
      "loop": true,
      "path": "content/fire-tornado.ts",
      "title": "Blaze Tornado",
      "type": "vfx2d"
    },
    {
      "category": "magic-projectile",
      "durationSeconds": 0.667,
      "element": "fire",
      "impact": true,
      "keywords": [
        "2d",
        "elements",
        "fireball",
        "pixel",
        "projectile"
      ],
      "loop": true,
      "path": "content/fireball-projectile.ts",
      "title": "Ember Projectile",
      "type": "vfx2d"
    },
    {
      "category": "ambient",
      "durationSeconds": 2,
      "element": "fire",
      "impact": true,
      "keywords": [
        "2d",
        "ambient",
        "fireflies",
        "pixel"
      ],
      "loop": true,
      "path": "content/fireflies.ts",
      "title": "Mystic Ambient",
      "type": "vfx2d"
    },
    {
      "category": "ui",
      "durationSeconds": 2.133,
      "element": "fire",
      "impact": true,
      "keywords": [
        "2d",
        "celebration",
        "feedback",
        "fireworks",
        "pixel"
      ],
      "loop": false,
      "path": "content/fireworks-celebration.ts",
      "title": "Arcane Fireworks",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.067,
      "element": "ice",
      "impact": true,
      "keywords": [
        "2d",
        "elements",
        "frost",
        "nova",
        "pixel"
      ],
      "loop": false,
      "path": "content/frost-nova.ts",
      "title": "Frost Nova",
      "type": "vfx2d"
    },
    {
      "category": "ui",
      "durationSeconds": 1.6,
      "impact": true,
      "keywords": [
        "2d",
        "coins",
        "drop",
        "feedback",
        "gold",
        "loot",
        "pixel"
      ],
      "loop": false,
      "path": "content/gold-coins-loot-drop.ts",
      "title": "Lucky Loot",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.2,
      "element": "earth",
      "impact": true,
      "keywords": [
        "2d",
        "combat",
        "ground",
        "pixel",
        "quake",
        "slam"
      ],
      "loop": false,
      "path": "content/ground-slam-quake.ts",
      "title": "Stone Ground Slam",
      "type": "vfx2d"
    },
    {
      "category": "heal",
      "durationSeconds": 1.333,
      "element": "holy",
      "impact": true,
      "keywords": [
        "2d",
        "crosses",
        "feedback",
        "healing",
        "pixel",
        "rising",
        "with"
      ],
      "loop": false,
      "path": "content/healing-with-rising-crosses.ts",
      "title": "Bloom Heal",
      "type": "vfx2d"
    },
    {
      "category": "buff",
      "durationSeconds": 1.333,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "2d",
        "barrier",
        "hex",
        "magic",
        "pixel",
        "shield"
      ],
      "loop": true,
      "path": "content/hex-shield-barrier.ts",
      "title": "Flux Shield",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.333,
      "element": "holy",
      "impact": true,
      "keywords": [
        "2d",
        "holy",
        "light",
        "magic",
        "of",
        "pillar",
        "pixel"
      ],
      "loop": false,
      "path": "content/holy-pillar-of-light.ts",
      "title": "Divine Pillar",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.2,
      "element": "ice",
      "impact": true,
      "keywords": [
        "2d",
        "elements",
        "erupting",
        "ice",
        "pixel",
        "spikes"
      ],
      "loop": false,
      "path": "content/ice-spikes-erupting.ts",
      "title": "Frozen Spikes",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.333,
      "element": "fire",
      "impact": true,
      "keywords": [
        "2d",
        "elements",
        "eruption",
        "lava",
        "pillar",
        "pixel"
      ],
      "loop": false,
      "path": "content/lava-eruption-pillar.ts",
      "title": "Volcanic Pillar",
      "type": "vfx2d"
    },
    {
      "category": "level-up",
      "durationSeconds": 1.6,
      "impact": true,
      "keywords": [
        "2d",
        "feedback",
        "level",
        "pixel",
        "up"
      ],
      "loop": false,
      "path": "content/level-up.ts",
      "title": "Gilded Level Up",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 0.889,
      "element": "lightning",
      "impact": true,
      "keywords": [
        "2d",
        "elements",
        "from",
        "lightning",
        "pixel",
        "sky",
        "strike",
        "the"
      ],
      "loop": false,
      "path": "content/lightning-strike-from-the-sky.ts",
      "title": "Storm Strike",
      "type": "vfx2d"
    },
    {
      "category": "explosion",
      "durationSeconds": 1.733,
      "element": "fire",
      "impact": true,
      "keywords": [
        "2d",
        "combat",
        "meteor",
        "pixel",
        "strike"
      ],
      "loop": false,
      "path": "content/meteor-strike.ts",
      "title": "Ember Meteor",
      "type": "vfx2d"
    },
    {
      "category": "magic-projectile",
      "durationSeconds": 1,
      "element": "lightning",
      "impact": true,
      "keywords": [
        "2d",
        "magic",
        "orb",
        "pixel",
        "plasma"
      ],
      "loop": true,
      "path": "content/plasma-orb.ts",
      "title": "Ion Orb",
      "type": "vfx2d"
    },
    {
      "category": "smoke",
      "durationSeconds": 1.333,
      "element": "nature",
      "impact": true,
      "keywords": [
        "2d",
        "cloud",
        "elements",
        "gas",
        "pixel",
        "poison"
      ],
      "loop": true,
      "path": "content/poison-gas-cloud.ts",
      "title": "Blight Cloud",
      "type": "vfx2d"
    },
    {
      "category": "portal",
      "durationSeconds": 1.333,
      "element": "dark",
      "impact": true,
      "keywords": [
        "2d",
        "black",
        "hole",
        "magic",
        "pixel",
        "purple",
        "vortex"
      ],
      "loop": true,
      "path": "content/purple-black-hole-vortex.ts",
      "title": "Shadow Vortex",
      "type": "vfx2d"
    },
    {
      "category": "weather",
      "durationSeconds": 2,
      "element": "water",
      "impact": true,
      "keywords": [
        "2d",
        "ambient",
        "pixel",
        "rain"
      ],
      "loop": true,
      "path": "content/rain.ts",
      "title": "Aqua Ambient",
      "type": "vfx2d"
    },
    {
      "category": "smoke",
      "durationSeconds": 0.933,
      "impact": true,
      "keywords": [
        "2d",
        "feedback",
        "pixel",
        "poof",
        "smoke"
      ],
      "loop": false,
      "path": "content/smoke-poof.ts",
      "title": "Ashen Poof",
      "type": "vfx2d"
    },
    {
      "category": "weather",
      "durationSeconds": 2,
      "element": "ice",
      "impact": true,
      "keywords": [
        "2d",
        "ambient",
        "falling",
        "pixel",
        "snow"
      ],
      "loop": true,
      "path": "content/snow-falling.ts",
      "title": "Glacial Ambient",
      "type": "vfx2d"
    },
    {
      "category": "ui",
      "durationSeconds": 1,
      "impact": true,
      "keywords": [
        "2d",
        "feedback",
        "pixel",
        "sparkle",
        "twinkle"
      ],
      "loop": true,
      "path": "content/sparkle-twinkle.ts",
      "title": "Sacred Sparkle",
      "type": "vfx2d"
    },
    {
      "category": "slash",
      "durationSeconds": 0.667,
      "element": "wind",
      "impact": true,
      "keywords": [
        "2d",
        "combat",
        "pixel",
        "slash",
        "spinning",
        "wind"
      ],
      "loop": false,
      "path": "content/spinning-wind-slash.ts",
      "title": "Cyclone Slash",
      "type": "vfx2d"
    },
    {
      "category": "portal",
      "durationSeconds": 1.333,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "2d",
        "blink",
        "magic",
        "pixel",
        "teleport"
      ],
      "loop": false,
      "path": "content/teleport-blink.ts",
      "title": "Mystic Teleport",
      "type": "vfx2d"
    },
    {
      "category": "slash",
      "durationSeconds": 1.167,
      "element": "arcane",
      "impact": true,
      "keywords": [
        "2d",
        "blue",
        "combat",
        "combo",
        "energy",
        "pixel",
        "slash",
        "triple",
        "with"
      ],
      "loop": false,
      "path": "content/triple-slash-combo-with-blue-energy.ts",
      "title": "Flux Slash",
      "type": "vfx2d"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.067,
      "element": "water",
      "impact": true,
      "keywords": [
        "2d",
        "elements",
        "pixel",
        "splash",
        "water"
      ],
      "loop": false,
      "path": "content/water-splash.ts",
      "title": "Aqua Splash",
      "type": "vfx2d"
    }
  ]
}
```

<a id="vfx-arcane-magic-circle"></a>
### `base/vfx/pixel-scenario/arcane-magic-circle`

Eldritch Magic Circle: magic-impact effect in the pixel-scenario pack (2d, arcane, circle, magic, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/arcane-magic-circle --no-cost`.

<a id="vfx-big-fire-explosion"></a>
### `base/vfx/pixel-scenario/big-fire-explosion`

Cinder Explosion: explosion effect in the pixel-scenario pack (2d, big, combat, explosion, fire, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/big-fire-explosion --no-cost`.

<a id="vfx-blue-energy-beam"></a>
### `base/vfx/pixel-scenario/blue-energy-beam`

Aether Beam: magic-projectile effect in the pixel-scenario pack (2d, beam, blue, energy, magic, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/blue-energy-beam --no-cost`.

<a id="vfx-campfire"></a>
### `base/vfx/pixel-scenario/campfire`

Ember Flame: fire effect in the pixel-scenario pack (2d, campfire, elements, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/campfire --no-cost`.

<a id="vfx-charge-up-energy"></a>
### `base/vfx/pixel-scenario/charge-up-energy`

Pulse Charge: buff effect in the pixel-scenario pack (2d, charge, energy, magic, pixel, up). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/charge-up-energy --no-cost`.

<a id="vfx-cherry-blossom-petals"></a>
### `base/vfx/pixel-scenario/cherry-blossom-petals`

Thorn Ambient: ambient effect in the pixel-scenario pack (2d, ambient, blossom, cherry, petals, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/cherry-blossom-petals --no-cost`.

<a id="vfx-crescent-sword-slash"></a>
### `base/vfx/pixel-scenario/crescent-sword-slash`

Razor Slash: slash effect in the pixel-scenario pack (2d, combat, crescent, pixel, slash, sword). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/crescent-sword-slash --no-cost`.

<a id="vfx-critical-hit-damage-999"></a>
### `base/vfx/pixel-scenario/critical-hit-damage-999`

Ember Damage Number: ui effect in the pixel-scenario pack (2d, 999, combat, critical, damage, hit, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/critical-hit-damage-999 --no-cost`.

<a id="vfx-dark-shadow-aura"></a>
### `base/vfx/pixel-scenario/dark-shadow-aura`

Night Aura: buff effect in the pixel-scenario pack (2d, aura, dark, magic, pixel, shadow). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/dark-shadow-aura --no-cost`.

<a id="vfx-dash-speed-lines"></a>
### `base/vfx/pixel-scenario/dash-speed-lines`

Cyclone Dash: slash effect in the pixel-scenario pack (2d, combat, dash, lines, pixel, speed). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/dash-speed-lines --no-cost`.

<a id="vfx-dimensional-portal"></a>
### `base/vfx/pixel-scenario/dimensional-portal`

Astral Portal: portal effect in the pixel-scenario pack (2d, dimensional, magic, pixel, portal). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/dimensional-portal --no-cost`.

<a id="vfx-dragon-fire-breath"></a>
### `base/vfx/pixel-scenario/dragon-fire-breath`

Cinder Breath: fire effect in the pixel-scenario pack (2d, breath, dragon, elements, fire, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/dragon-fire-breath --no-cost`.

<a id="vfx-electric-impact-hit"></a>
### `base/vfx/pixel-scenario/electric-impact-hit`

Static Impact: hit-spark effect in the pixel-scenario pack (2d, combat, electric, hit, impact, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/electric-impact-hit --no-cost`.

<a id="vfx-embers-rising"></a>
### `base/vfx/pixel-scenario/embers-rising`

Blaze Ambient: ambient effect in the pixel-scenario pack (2d, ambient, embers, pixel, rising). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/embers-rising --no-cost`.

<a id="vfx-falling-leaves"></a>
### `base/vfx/pixel-scenario/falling-leaves`

Bloom Ambient: ambient effect in the pixel-scenario pack (2d, ambient, falling, leaves, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/falling-leaves --no-cost`.

<a id="vfx-feral-claw-scratch-blood"></a>
### `base/vfx/pixel-scenario/feral-claw-scratch-blood`

Sanguine Claw: slash effect in the pixel-scenario pack (2d, blood, claw, combat, feral, pixel, scratch). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/feral-claw-scratch-blood --no-cost`.

<a id="vfx-fire-tornado"></a>
### `base/vfx/pixel-scenario/fire-tornado`

Blaze Tornado: fire effect in the pixel-scenario pack (2d, elements, fire, pixel, tornado). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/fire-tornado --no-cost`.

<a id="vfx-fireball-projectile"></a>
### `base/vfx/pixel-scenario/fireball-projectile`

Ember Projectile: magic-projectile effect in the pixel-scenario pack (2d, elements, fireball, pixel, projectile). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/fireball-projectile --no-cost`.

<a id="vfx-fireflies"></a>
### `base/vfx/pixel-scenario/fireflies`

Mystic Ambient: ambient effect in the pixel-scenario pack (2d, ambient, fireflies, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/fireflies --no-cost`.

<a id="vfx-fireworks-celebration"></a>
### `base/vfx/pixel-scenario/fireworks-celebration`

Arcane Fireworks: ui effect in the pixel-scenario pack (2d, celebration, feedback, fireworks, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/fireworks-celebration --no-cost`.

<a id="vfx-frost-nova"></a>
### `base/vfx/pixel-scenario/frost-nova`

Frost Nova: magic-impact effect in the pixel-scenario pack (2d, elements, frost, nova, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/frost-nova --no-cost`.

<a id="vfx-gold-coins-loot-drop"></a>
### `base/vfx/pixel-scenario/gold-coins-loot-drop`

Lucky Loot: ui effect in the pixel-scenario pack (2d, coins, drop, feedback, gold, loot, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/gold-coins-loot-drop --no-cost`.

<a id="vfx-ground-slam-quake"></a>
### `base/vfx/pixel-scenario/ground-slam-quake`

Stone Ground Slam: magic-impact effect in the pixel-scenario pack (2d, combat, ground, pixel, quake, slam). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/ground-slam-quake --no-cost`.

<a id="vfx-healing-with-rising-crosses"></a>
### `base/vfx/pixel-scenario/healing-with-rising-crosses`

Bloom Heal: heal effect in the pixel-scenario pack (2d, crosses, feedback, healing, pixel, rising, with). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/healing-with-rising-crosses --no-cost`.

<a id="vfx-hex-shield-barrier"></a>
### `base/vfx/pixel-scenario/hex-shield-barrier`

Flux Shield: buff effect in the pixel-scenario pack (2d, barrier, hex, magic, pixel, shield). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/hex-shield-barrier --no-cost`.

<a id="vfx-holy-pillar-of-light"></a>
### `base/vfx/pixel-scenario/holy-pillar-of-light`

Divine Pillar: magic-impact effect in the pixel-scenario pack (2d, holy, light, magic, of, pillar, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/holy-pillar-of-light --no-cost`.

<a id="vfx-ice-spikes-erupting"></a>
### `base/vfx/pixel-scenario/ice-spikes-erupting`

Frozen Spikes: magic-impact effect in the pixel-scenario pack (2d, elements, erupting, ice, pixel, spikes). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/ice-spikes-erupting --no-cost`.

<a id="vfx-lava-eruption-pillar"></a>
### `base/vfx/pixel-scenario/lava-eruption-pillar`

Volcanic Pillar: magic-impact effect in the pixel-scenario pack (2d, elements, eruption, lava, pillar, pixel). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/lava-eruption-pillar --no-cost`.

<a id="vfx-level-up"></a>
### `base/vfx/pixel-scenario/level-up`

Gilded Level Up: level-up effect in the pixel-scenario pack (2d, feedback, level, pixel, up). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/level-up --no-cost`.

<a id="vfx-lightning-strike-from-the-sky"></a>
### `base/vfx/pixel-scenario/lightning-strike-from-the-sky`

Storm Strike: magic-impact effect in the pixel-scenario pack (2d, elements, from, lightning, pixel, sky, strike, the). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/lightning-strike-from-the-sky --no-cost`.

<a id="vfx-meteor-strike"></a>
### `base/vfx/pixel-scenario/meteor-strike`

Ember Meteor: explosion effect in the pixel-scenario pack (2d, combat, meteor, pixel, strike). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/meteor-strike --no-cost`.

<a id="vfx-plasma-orb"></a>
### `base/vfx/pixel-scenario/plasma-orb`

Ion Orb: magic-projectile effect in the pixel-scenario pack (2d, magic, orb, pixel, plasma). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/plasma-orb --no-cost`.

<a id="vfx-poison-gas-cloud"></a>
### `base/vfx/pixel-scenario/poison-gas-cloud`

Blight Cloud: smoke effect in the pixel-scenario pack (2d, cloud, elements, gas, pixel, poison). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/poison-gas-cloud --no-cost`.

<a id="vfx-purple-black-hole-vortex"></a>
### `base/vfx/pixel-scenario/purple-black-hole-vortex`

Shadow Vortex: portal effect in the pixel-scenario pack (2d, black, hole, magic, pixel, purple, vortex). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/purple-black-hole-vortex --no-cost`.

<a id="vfx-rain"></a>
### `base/vfx/pixel-scenario/rain`

Aqua Ambient: weather effect in the pixel-scenario pack (2d, ambient, pixel, rain). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/rain --no-cost`.

<a id="vfx-smoke-poof"></a>
### `base/vfx/pixel-scenario/smoke-poof`

Ashen Poof: smoke effect in the pixel-scenario pack (2d, feedback, pixel, poof, smoke). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/smoke-poof --no-cost`.

<a id="vfx-snow-falling"></a>
### `base/vfx/pixel-scenario/snow-falling`

Glacial Ambient: weather effect in the pixel-scenario pack (2d, ambient, falling, pixel, snow). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/snow-falling --no-cost`.

<a id="vfx-sparkle-twinkle"></a>
### `base/vfx/pixel-scenario/sparkle-twinkle`

Sacred Sparkle: ui effect in the pixel-scenario pack (2d, feedback, pixel, sparkle, twinkle). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/sparkle-twinkle --no-cost`.

<a id="vfx-spinning-wind-slash"></a>
### `base/vfx/pixel-scenario/spinning-wind-slash`

Cyclone Slash: slash effect in the pixel-scenario pack (2d, combat, pixel, slash, spinning, wind). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/spinning-wind-slash --no-cost`.

<a id="vfx-teleport-blink"></a>
### `base/vfx/pixel-scenario/teleport-blink`

Mystic Teleport: portal effect in the pixel-scenario pack (2d, blink, magic, pixel, teleport). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/teleport-blink --no-cost`.

<a id="vfx-triple-slash-combo-with-blue-energy"></a>
### `base/vfx/pixel-scenario/triple-slash-combo-with-blue-energy`

Flux Slash: slash effect in the pixel-scenario pack (2d, blue, combat, combo, energy, pixel, slash, triple, with). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/triple-slash-combo-with-blue-energy --no-cost`.

<a id="vfx-water-splash"></a>
### `base/vfx/pixel-scenario/water-splash`

Aqua Splash: magic-impact effect in the pixel-scenario pack (2d, elements, pixel, splash, water). Install with `og add vfx pixel-scenario`, then preview with `og preview vfx base/vfx/pixel-scenario/water-splash --no-cost`.

