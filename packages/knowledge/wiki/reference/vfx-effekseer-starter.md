<!-- Generated from crates/og-api/api/ and checked effect pack catalogues by og api gen. -->

<a id="vfx-effekseer-starter"></a>
### `vfx:effekseer-starter`

A starter set of Effekseer sample effects from nine contributors (fire, explosions, hits, slashes, heals, buffs, level-ups, projectiles, impacts, portals, weather, ambient), converted to type vfx Bundled pack. Install with `og add vfx effekseer-starter`; list effects with `og api list --kind vfx`.

```json
{
  "manifest": {
    "kind": "vfx",
    "name": "effekseer-starter",
    "version": "1.0.0",
    "description": "A starter set of Effekseer sample effects from nine contributors (fire, explosions, hits, slashes, heals, buffs, level-ups, projectiles, impacts, portals, weather, ambient), converted to type vfx",
    "minEngine": "0.8.0",
    "tags": {
      "style": "stylised",
      "dim": "3d",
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
        "weather"
      ],
      "element": [
        "dark",
        "earth",
        "fire",
        "holy",
        "ice",
        "lightning",
        "nature",
        "water"
      ]
    },
    "keywords": [
      "3d",
      "anime",
      "combat",
      "effekseer",
      "magic",
      "particles",
      "starter"
    ]
  },
  "bundled": true,
  "effects": [
    {
      "category": "hit-spark",
      "durationSeconds": 0.567,
      "impact": true,
      "keywords": [
        "effekseer",
        "hit",
        "hit-spark",
        "impact",
        "magicalxspiral"
      ],
      "loop": false,
      "path": "content/Attack_Impact.ts",
      "title": "Attack Impact",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 0.533,
      "impact": true,
      "keywords": [
        "effekseer",
        "hit",
        "hit-spark",
        "punch",
        "sparks",
        "tktk01"
      ],
      "loop": false,
      "path": "content/Blow2.ts",
      "title": "Spark Hit",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 0.845,
      "impact": true,
      "keywords": [
        "blast",
        "effekseer",
        "explosion",
        "flash",
        "tktk01"
      ],
      "loop": false,
      "path": "content/Blow4.ts",
      "title": "Bright Explosion",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 3.017,
      "impact": true,
      "keywords": [
        "effekseer",
        "flash",
        "hit",
        "hit-spark",
        "punch",
        "tktk01"
      ],
      "loop": false,
      "path": "content/Blow8.ts",
      "title": "Star Hit",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 0.517,
      "impact": true,
      "keywords": [
        "burst",
        "effekseer",
        "explosion",
        "magicalxspiral",
        "petals"
      ],
      "loop": false,
      "path": "content/Breakdown.ts",
      "title": "Breakdown Burst",
      "type": "vfx"
    },
    {
      "category": "slash",
      "durationSeconds": 2.733,
      "impact": true,
      "keywords": [
        "beast",
        "claw",
        "effekseer",
        "scratch",
        "slash",
        "tktk02"
      ],
      "loop": false,
      "path": "content/Claw3.ts",
      "title": "Claw",
      "type": "vfx"
    },
    {
      "category": "heal",
      "durationSeconds": 1.275,
      "element": "holy",
      "impact": true,
      "keywords": [
        "cure",
        "effekseer",
        "heal",
        "holy",
        "recover",
        "stars",
        "tktk01"
      ],
      "loop": false,
      "path": "content/Cure1.ts",
      "title": "Star Cure",
      "type": "vfx"
    },
    {
      "category": "heal",
      "durationSeconds": 2.6,
      "element": "holy",
      "impact": true,
      "keywords": [
        "cure",
        "effekseer",
        "heal",
        "holy",
        "recover",
        "tktk01"
      ],
      "loop": false,
      "path": "content/Cure7.ts",
      "title": "Light Cure",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 13.006,
      "impact": true,
      "keywords": [
        "bomb",
        "burst",
        "effekseer",
        "explosion",
        "pierre02",
        "smoke"
      ],
      "loop": false,
      "path": "content/FeatherBomb.ts",
      "title": "Smoke Bomb",
      "type": "vfx"
    },
    {
      "category": "fire",
      "durationSeconds": 2.998,
      "element": "fire",
      "impact": true,
      "keywords": [
        "burn",
        "effekseer",
        "fire",
        "flame",
        "pillar",
        "tktk02"
      ],
      "loop": false,
      "path": "content/Fire7.ts",
      "title": "Fire Pillar",
      "type": "vfx"
    },
    {
      "category": "magic-projectile",
      "durationSeconds": 5.517,
      "element": "fire",
      "impact": true,
      "keywords": [
        "effekseer",
        "fire",
        "fireball",
        "magic-projectile",
        "pierre02",
        "projectile",
        "spell"
      ],
      "loop": false,
      "path": "content/FireBall.ts",
      "title": "Fireball",
      "type": "vfx"
    },
    {
      "category": "heal",
      "durationSeconds": 1.63,
      "impact": true,
      "keywords": [
        "effekseer",
        "heal",
        "item",
        "nextsoft01",
        "potion"
      ],
      "loop": false,
      "path": "content/HealPotion2.ts",
      "title": "Potion",
      "type": "vfx"
    },
    {
      "category": "weather",
      "durationSeconds": 6.733,
      "element": "earth",
      "impact": true,
      "keywords": [
        "earth",
        "effekseer",
        "pierre01",
        "sand",
        "storm",
        "weather",
        "wind"
      ],
      "loop": false,
      "path": "content/HolySandstorm.ts",
      "title": "Sandstorm",
      "type": "vfx"
    },
    {
      "category": "magic-projectile",
      "durationSeconds": 0.167,
      "element": "ice",
      "impact": true,
      "keywords": [
        "effekseer",
        "ice",
        "icicle",
        "magic-projectile",
        "magicalxspiral",
        "shards"
      ],
      "loop": false,
      "path": "content/Icicle2.ts",
      "title": "Icicles",
      "type": "vfx"
    },
    {
      "category": "magic-projectile",
      "durationSeconds": 10,
      "impact": false,
      "keywords": [
        "beam",
        "effekseer",
        "effekseer01",
        "laser",
        "magic-projectile",
        "projectile"
      ],
      "loop": true,
      "path": "content/Laser03.ts",
      "title": "Green Laser",
      "type": "vfx"
    },
    {
      "category": "level-up",
      "durationSeconds": 2.092,
      "element": "holy",
      "impact": true,
      "keywords": [
        "arrows",
        "effekseer",
        "holy",
        "level up",
        "level-up",
        "promote",
        "rise",
        "tktk01"
      ],
      "loop": false,
      "path": "content/Light4.ts",
      "title": "Level Up Arrows",
      "type": "vfx"
    },
    {
      "category": "portal",
      "durationSeconds": 0.483,
      "element": "fire",
      "impact": true,
      "keywords": [
        "circle",
        "effekseer",
        "fire",
        "magicalxspiral",
        "pentagram",
        "portal",
        "summon"
      ],
      "loop": false,
      "path": "content/Magic2_fire.ts",
      "title": "Fire Pentagram",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 2.15,
      "element": "ice",
      "impact": true,
      "keywords": [
        "effekseer",
        "frost",
        "ice",
        "magic-impact",
        "nextsoft01",
        "snowflake",
        "spell"
      ],
      "loop": false,
      "path": "content/MagicCold.ts",
      "title": "Frost",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 2.05,
      "element": "dark",
      "impact": true,
      "keywords": [
        "curse",
        "dark",
        "effekseer",
        "magic-impact",
        "nextsoft01",
        "spell"
      ],
      "loop": false,
      "path": "content/MagicDark.ts",
      "title": "Dark Curse",
      "type": "vfx"
    },
    {
      "category": "fire",
      "durationSeconds": 1.91,
      "element": "fire",
      "impact": true,
      "keywords": [
        "breath",
        "effekseer",
        "fire",
        "flame",
        "nextsoft01",
        "spell"
      ],
      "loop": false,
      "path": "content/MagicFire2.ts",
      "title": "Fire Breath",
      "type": "vfx"
    },
    {
      "category": "heal",
      "durationSeconds": 4,
      "element": "holy",
      "impact": true,
      "keywords": [
        "circle",
        "effekseer",
        "heal",
        "holy",
        "nextsoft01",
        "recover"
      ],
      "loop": false,
      "path": "content/MagicHeal2.ts",
      "title": "Healing Circle",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 2.09,
      "element": "water",
      "impact": true,
      "keywords": [
        "bubbles",
        "effekseer",
        "magic-impact",
        "nextsoft01",
        "spell",
        "water"
      ],
      "loop": false,
      "path": "content/MagicWater.ts",
      "title": "Bubble Burst",
      "type": "vfx"
    },
    {
      "category": "buff",
      "durationSeconds": 1.75,
      "impact": true,
      "keywords": [
        "boost",
        "buff",
        "effekseer",
        "nextsoft01",
        "power"
      ],
      "loop": false,
      "path": "content/PowerUp.ts",
      "title": "Power Up",
      "type": "vfx"
    },
    {
      "category": "magic-projectile",
      "durationSeconds": 0.983,
      "impact": true,
      "keywords": [
        "effekseer",
        "magic-projectile",
        "nextsoft01",
        "projectile",
        "spear"
      ],
      "loop": false,
      "path": "content/Spear2.ts",
      "title": "Light Spear",
      "type": "vfx"
    },
    {
      "category": "slash",
      "durationSeconds": 0.6,
      "impact": true,
      "keywords": [
        "arc",
        "effekseer",
        "slash",
        "sword",
        "tktk01"
      ],
      "loop": false,
      "path": "content/Sword5.ts",
      "title": "Blue Slash",
      "type": "vfx"
    },
    {
      "category": "slash",
      "durationSeconds": 0.583,
      "impact": true,
      "keywords": [
        "cross",
        "effekseer",
        "slash",
        "sword",
        "tktk01"
      ],
      "loop": false,
      "path": "content/Sword7.ts",
      "title": "Cyan Cross Slash",
      "type": "vfx"
    },
    {
      "category": "slash",
      "durationSeconds": 1.417,
      "impact": true,
      "keywords": [
        "arc",
        "effekseer",
        "slash",
        "sword",
        "tktk01"
      ],
      "loop": false,
      "path": "content/Sword8.ts",
      "title": "Red Arc Slash",
      "type": "vfx"
    },
    {
      "category": "level-up",
      "durationSeconds": 2.15,
      "element": "lightning",
      "impact": true,
      "keywords": [
        "effekseer",
        "gold",
        "level up",
        "level-up",
        "lightning",
        "magicalxspiral",
        "rise"
      ],
      "loop": false,
      "path": "content/Thunder1.ts",
      "title": "Golden Rise",
      "type": "vfx"
    },
    {
      "category": "magic-impact",
      "durationSeconds": 1.667,
      "element": "water",
      "impact": true,
      "keywords": [
        "effekseer",
        "impact",
        "magic-impact",
        "magicalxspiral",
        "splash",
        "water"
      ],
      "loop": false,
      "path": "content/Undine4.ts",
      "title": "Water Burst",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 7.917,
      "impact": false,
      "keywords": [
        "andrewfm01",
        "boss",
        "burst",
        "death",
        "effekseer",
        "explosion"
      ],
      "loop": true,
      "path": "content/boss_death.ts",
      "title": "Boss Death",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 3.4,
      "element": "lightning",
      "impact": true,
      "keywords": [
        "ambient",
        "andrewfm01",
        "dust",
        "effekseer",
        "lightning",
        "motes",
        "sparkle"
      ],
      "loop": false,
      "path": "content/electric_dust.ts",
      "title": "Floating Motes",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 0.622,
      "impact": true,
      "keywords": [
        "andrewfm01",
        "damage",
        "effekseer",
        "hit",
        "hit-spark",
        "impact"
      ],
      "loop": false,
      "path": "content/hit_eff.ts",
      "title": "Hit Flash",
      "type": "vfx"
    },
    {
      "category": "buff",
      "durationSeconds": 1.217,
      "impact": true,
      "keywords": [
        "boost",
        "buff",
        "effekseer",
        "rings",
        "tktk01"
      ],
      "loop": false,
      "path": "content/hozyo2.ts",
      "title": "Power Rings",
      "type": "vfx"
    },
    {
      "category": "buff",
      "durationSeconds": 2.412,
      "element": "fire",
      "impact": false,
      "keywords": [
        "attack",
        "boost",
        "buff",
        "effekseer",
        "fire",
        "tktk01"
      ],
      "loop": true,
      "path": "content/hozyo4.ts",
      "title": "Attack Up",
      "type": "vfx"
    },
    {
      "category": "portal",
      "durationSeconds": 16.683,
      "impact": true,
      "keywords": [
        "andrewfm01",
        "effekseer",
        "magic circle",
        "portal",
        "summon"
      ],
      "loop": false,
      "path": "content/magic_circle.ts",
      "title": "Magic Circle",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 0.858,
      "element": "fire",
      "impact": true,
      "keywords": [
        "blast",
        "effekseer",
        "explosion",
        "fire",
        "impact",
        "magicalxspiral",
        "meteor"
      ],
      "loop": false,
      "path": "content/meteo1.ts",
      "title": "Meteor Strike",
      "type": "vfx"
    },
    {
      "category": "ambient",
      "durationSeconds": 13.8,
      "element": "nature",
      "impact": true,
      "keywords": [
        "ambient",
        "blossom",
        "effekseer",
        "hato01",
        "nature",
        "petals",
        "sakura",
        "spring"
      ],
      "loop": false,
      "path": "content/sakura1.ts",
      "title": "Sakura Petals",
      "type": "vfx"
    },
    {
      "category": "portal",
      "durationSeconds": 66.667,
      "impact": true,
      "keywords": [
        "andrewfm01",
        "effekseer",
        "orbit",
        "portal",
        "ring",
        "summon"
      ],
      "loop": false,
      "path": "content/smallTexturesSquareWave_orbital.ts",
      "title": "Arcane Ring",
      "type": "vfx"
    }
  ]
}
```

<a id="vfx-Attack_Impact"></a>
### `base/vfx/effekseer-starter/Attack_Impact`

Attack Impact: hit-spark effect in the effekseer-starter pack (effekseer, hit, hit-spark, impact, magicalxspiral). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Attack_Impact --no-cost`.

<a id="vfx-Blow2"></a>
### `base/vfx/effekseer-starter/Blow2`

Spark Hit: hit-spark effect in the effekseer-starter pack (effekseer, hit, hit-spark, punch, sparks, tktk01). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Blow2 --no-cost`.

<a id="vfx-Blow4"></a>
### `base/vfx/effekseer-starter/Blow4`

Bright Explosion: explosion effect in the effekseer-starter pack (blast, effekseer, explosion, flash, tktk01). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Blow4 --no-cost`.

<a id="vfx-Blow8"></a>
### `base/vfx/effekseer-starter/Blow8`

Star Hit: hit-spark effect in the effekseer-starter pack (effekseer, flash, hit, hit-spark, punch, tktk01). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Blow8 --no-cost`.

<a id="vfx-Breakdown"></a>
### `base/vfx/effekseer-starter/Breakdown`

Breakdown Burst: explosion effect in the effekseer-starter pack (burst, effekseer, explosion, magicalxspiral, petals). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Breakdown --no-cost`.

<a id="vfx-Claw3"></a>
### `base/vfx/effekseer-starter/Claw3`

Claw: slash effect in the effekseer-starter pack (beast, claw, effekseer, scratch, slash, tktk02). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Claw3 --no-cost`.

<a id="vfx-Cure1"></a>
### `base/vfx/effekseer-starter/Cure1`

Star Cure: heal effect in the effekseer-starter pack (cure, effekseer, heal, holy, recover, stars, tktk01). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Cure1 --no-cost`.

<a id="vfx-Cure7"></a>
### `base/vfx/effekseer-starter/Cure7`

Light Cure: heal effect in the effekseer-starter pack (cure, effekseer, heal, holy, recover, tktk01). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Cure7 --no-cost`.

<a id="vfx-FeatherBomb"></a>
### `base/vfx/effekseer-starter/FeatherBomb`

Smoke Bomb: explosion effect in the effekseer-starter pack (bomb, burst, effekseer, explosion, pierre02, smoke). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/FeatherBomb --no-cost`.

<a id="vfx-Fire7"></a>
### `base/vfx/effekseer-starter/Fire7`

Fire Pillar: fire effect in the effekseer-starter pack (burn, effekseer, fire, flame, pillar, tktk02). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Fire7 --no-cost`.

<a id="vfx-FireBall"></a>
### `base/vfx/effekseer-starter/FireBall`

Fireball: magic-projectile effect in the effekseer-starter pack (effekseer, fire, fireball, magic-projectile, pierre02, projectile, spell). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/FireBall --no-cost`.

<a id="vfx-HealPotion2"></a>
### `base/vfx/effekseer-starter/HealPotion2`

Potion: heal effect in the effekseer-starter pack (effekseer, heal, item, nextsoft01, potion). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/HealPotion2 --no-cost`.

<a id="vfx-HolySandstorm"></a>
### `base/vfx/effekseer-starter/HolySandstorm`

Sandstorm: weather effect in the effekseer-starter pack (earth, effekseer, pierre01, sand, storm, weather, wind). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/HolySandstorm --no-cost`.

<a id="vfx-Icicle2"></a>
### `base/vfx/effekseer-starter/Icicle2`

Icicles: magic-projectile effect in the effekseer-starter pack (effekseer, ice, icicle, magic-projectile, magicalxspiral, shards). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Icicle2 --no-cost`.

<a id="vfx-Laser03"></a>
### `base/vfx/effekseer-starter/Laser03`

Green Laser: magic-projectile effect in the effekseer-starter pack (beam, effekseer, effekseer01, laser, magic-projectile, projectile). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Laser03 --no-cost`.

<a id="vfx-Light4"></a>
### `base/vfx/effekseer-starter/Light4`

Level Up Arrows: level-up effect in the effekseer-starter pack (arrows, effekseer, holy, level up, level-up, promote, rise, tktk01). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Light4 --no-cost`.

<a id="vfx-Magic2_fire"></a>
### `base/vfx/effekseer-starter/Magic2_fire`

Fire Pentagram: portal effect in the effekseer-starter pack (circle, effekseer, fire, magicalxspiral, pentagram, portal, summon). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Magic2_fire --no-cost`.

<a id="vfx-MagicCold"></a>
### `base/vfx/effekseer-starter/MagicCold`

Frost: magic-impact effect in the effekseer-starter pack (effekseer, frost, ice, magic-impact, nextsoft01, snowflake, spell). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/MagicCold --no-cost`.

<a id="vfx-MagicDark"></a>
### `base/vfx/effekseer-starter/MagicDark`

Dark Curse: magic-impact effect in the effekseer-starter pack (curse, dark, effekseer, magic-impact, nextsoft01, spell). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/MagicDark --no-cost`.

<a id="vfx-MagicFire2"></a>
### `base/vfx/effekseer-starter/MagicFire2`

Fire Breath: fire effect in the effekseer-starter pack (breath, effekseer, fire, flame, nextsoft01, spell). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/MagicFire2 --no-cost`.

<a id="vfx-MagicHeal2"></a>
### `base/vfx/effekseer-starter/MagicHeal2`

Healing Circle: heal effect in the effekseer-starter pack (circle, effekseer, heal, holy, nextsoft01, recover). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/MagicHeal2 --no-cost`.

<a id="vfx-MagicWater"></a>
### `base/vfx/effekseer-starter/MagicWater`

Bubble Burst: magic-impact effect in the effekseer-starter pack (bubbles, effekseer, magic-impact, nextsoft01, spell, water). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/MagicWater --no-cost`.

<a id="vfx-PowerUp"></a>
### `base/vfx/effekseer-starter/PowerUp`

Power Up: buff effect in the effekseer-starter pack (boost, buff, effekseer, nextsoft01, power). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/PowerUp --no-cost`.

<a id="vfx-Spear2"></a>
### `base/vfx/effekseer-starter/Spear2`

Light Spear: magic-projectile effect in the effekseer-starter pack (effekseer, magic-projectile, nextsoft01, projectile, spear). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Spear2 --no-cost`.

<a id="vfx-Sword5"></a>
### `base/vfx/effekseer-starter/Sword5`

Blue Slash: slash effect in the effekseer-starter pack (arc, effekseer, slash, sword, tktk01). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Sword5 --no-cost`.

<a id="vfx-Sword7"></a>
### `base/vfx/effekseer-starter/Sword7`

Cyan Cross Slash: slash effect in the effekseer-starter pack (cross, effekseer, slash, sword, tktk01). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Sword7 --no-cost`.

<a id="vfx-Sword8"></a>
### `base/vfx/effekseer-starter/Sword8`

Red Arc Slash: slash effect in the effekseer-starter pack (arc, effekseer, slash, sword, tktk01). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Sword8 --no-cost`.

<a id="vfx-Thunder1"></a>
### `base/vfx/effekseer-starter/Thunder1`

Golden Rise: level-up effect in the effekseer-starter pack (effekseer, gold, level up, level-up, lightning, magicalxspiral, rise). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Thunder1 --no-cost`.

<a id="vfx-Undine4"></a>
### `base/vfx/effekseer-starter/Undine4`

Water Burst: magic-impact effect in the effekseer-starter pack (effekseer, impact, magic-impact, magicalxspiral, splash, water). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/Undine4 --no-cost`.

<a id="vfx-boss_death"></a>
### `base/vfx/effekseer-starter/boss_death`

Boss Death: explosion effect in the effekseer-starter pack (andrewfm01, boss, burst, death, effekseer, explosion). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/boss_death --no-cost`.

<a id="vfx-electric_dust"></a>
### `base/vfx/effekseer-starter/electric_dust`

Floating Motes: ambient effect in the effekseer-starter pack (ambient, andrewfm01, dust, effekseer, lightning, motes, sparkle). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/electric_dust --no-cost`.

<a id="vfx-hit_eff"></a>
### `base/vfx/effekseer-starter/hit_eff`

Hit Flash: hit-spark effect in the effekseer-starter pack (andrewfm01, damage, effekseer, hit, hit-spark, impact). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/hit_eff --no-cost`.

<a id="vfx-hozyo2"></a>
### `base/vfx/effekseer-starter/hozyo2`

Power Rings: buff effect in the effekseer-starter pack (boost, buff, effekseer, rings, tktk01). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/hozyo2 --no-cost`.

<a id="vfx-hozyo4"></a>
### `base/vfx/effekseer-starter/hozyo4`

Attack Up: buff effect in the effekseer-starter pack (attack, boost, buff, effekseer, fire, tktk01). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/hozyo4 --no-cost`.

<a id="vfx-magic_circle"></a>
### `base/vfx/effekseer-starter/magic_circle`

Magic Circle: portal effect in the effekseer-starter pack (andrewfm01, effekseer, magic circle, portal, summon). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/magic_circle --no-cost`.

<a id="vfx-meteo1"></a>
### `base/vfx/effekseer-starter/meteo1`

Meteor Strike: explosion effect in the effekseer-starter pack (blast, effekseer, explosion, fire, impact, magicalxspiral, meteor). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/meteo1 --no-cost`.

<a id="vfx-sakura1"></a>
### `base/vfx/effekseer-starter/sakura1`

Sakura Petals: ambient effect in the effekseer-starter pack (ambient, blossom, effekseer, hato01, nature, petals, sakura, spring). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/sakura1 --no-cost`.

<a id="vfx-smallTexturesSquareWave_orbital"></a>
### `base/vfx/effekseer-starter/smallTexturesSquareWave_orbital`

Arcane Ring: portal effect in the effekseer-starter pack (andrewfm01, effekseer, orbit, portal, ring, summon). Install with `og add vfx effekseer-starter`, then preview with `og preview vfx base/vfx/effekseer-starter/smallTexturesSquareWave_orbital --no-cost`.

