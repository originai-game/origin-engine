<!-- Generated from crates/og-api/api/ and checked effect pack catalogues by og api gen. -->

<a id="vfx-realistic-starter"></a>
### `vfx:realistic-starter`

A starter set of realistic effects for 3D games: a muzzle flash, a bullet impact, an explosion, the dust of something breaking, a water splash, a torch's fire and dust in the air, built on the Kenney Particle Pack's textures Bundled pack. Install with `og add vfx realistic-starter`; list effects with `og api list --kind vfx`.

```json
{
  "manifest": {
    "kind": "vfx",
    "name": "realistic-starter",
    "version": "1.0.0",
    "description": "A starter set of realistic effects for 3D games: a muzzle flash, a bullet impact, an explosion, the dust of something breaking, a water splash, a torch's fire and dust in the air, built on the Kenney Particle Pack's textures",
    "minEngine": "0.8.0",
    "tags": {
      "style": "realistic",
      "dim": "3d",
      "category": [
        "ambient",
        "debris",
        "explosion",
        "fire",
        "gunfire",
        "hit-spark",
        "splash"
      ],
      "element": [
        "earth",
        "fire",
        "water"
      ]
    },
    "keywords": [
      "3d",
      "debris",
      "dust",
      "gunfire",
      "particles",
      "realistic",
      "shooter",
      "smoke",
      "starter"
    ]
  },
  "bundled": true,
  "effects": [
    {
      "category": "ambient",
      "durationSeconds": 8,
      "impact": false,
      "keywords": [
        "air",
        "ambient",
        "dust",
        "loop",
        "motes",
        "room",
        "sunbeam"
      ],
      "loop": true,
      "path": "content/ambient-dust.ts",
      "title": "Ambient Dust",
      "type": "vfx"
    },
    {
      "category": "hit-spark",
      "durationSeconds": 1.8,
      "impact": true,
      "keywords": [
        "bullet",
        "bullet hole",
        "chips",
        "dust",
        "hit",
        "impact",
        "ricochet",
        "sparks"
      ],
      "loop": false,
      "path": "content/bullet-impact.ts",
      "title": "Bullet Impact",
      "type": "vfx"
    },
    {
      "category": "debris",
      "durationSeconds": 3.6,
      "element": "earth",
      "impact": true,
      "keywords": [
        "break",
        "collapse",
        "crash",
        "debris",
        "destruction",
        "dust",
        "landing",
        "rubble"
      ],
      "loop": false,
      "path": "content/dust-burst.ts",
      "title": "Dust Burst",
      "type": "vfx"
    },
    {
      "category": "explosion",
      "durationSeconds": 4,
      "element": "fire",
      "impact": true,
      "keywords": [
        "blast",
        "debris",
        "explosion",
        "fireball",
        "grenade",
        "scorch",
        "shockwave",
        "smoke"
      ],
      "loop": false,
      "path": "content/explosion.ts",
      "title": "Explosion",
      "type": "vfx"
    },
    {
      "category": "gunfire",
      "durationSeconds": 1.2,
      "element": "fire",
      "impact": true,
      "keywords": [
        "flash",
        "gun",
        "gunshot",
        "muzzle",
        "pistol",
        "rifle",
        "shot",
        "smoke"
      ],
      "loop": false,
      "path": "content/muzzle-flash.ts",
      "title": "Muzzle Flash",
      "type": "vfx"
    },
    {
      "category": "fire",
      "durationSeconds": 4,
      "element": "fire",
      "impact": false,
      "keywords": [
        "brazier",
        "embers",
        "fire",
        "flame",
        "light",
        "loop",
        "smoke",
        "torch"
      ],
      "loop": true,
      "path": "content/torch-fire.ts",
      "title": "Torch Fire",
      "type": "vfx"
    },
    {
      "category": "splash",
      "durationSeconds": 1.6,
      "element": "water",
      "impact": true,
      "keywords": [
        "droplets",
        "mist",
        "ripple",
        "splash",
        "spray",
        "water"
      ],
      "loop": false,
      "path": "content/water-splash.ts",
      "title": "Water Splash",
      "type": "vfx"
    }
  ]
}
```

<a id="vfx-ambient-dust"></a>
### `base/vfx/realistic-starter/ambient-dust`

Ambient Dust: ambient effect in the realistic-starter pack (air, ambient, dust, loop, motes, room, sunbeam). Install with `og add vfx realistic-starter`, then preview with `og preview vfx base/vfx/realistic-starter/ambient-dust --no-cost`.

<a id="vfx-bullet-impact"></a>
### `base/vfx/realistic-starter/bullet-impact`

Bullet Impact: hit-spark effect in the realistic-starter pack (bullet, bullet hole, chips, dust, hit, impact, ricochet, sparks). Install with `og add vfx realistic-starter`, then preview with `og preview vfx base/vfx/realistic-starter/bullet-impact --no-cost`.

<a id="vfx-dust-burst"></a>
### `base/vfx/realistic-starter/dust-burst`

Dust Burst: debris effect in the realistic-starter pack (break, collapse, crash, debris, destruction, dust, landing, rubble). Install with `og add vfx realistic-starter`, then preview with `og preview vfx base/vfx/realistic-starter/dust-burst --no-cost`.

<a id="vfx-explosion"></a>
### `base/vfx/realistic-starter/explosion`

Explosion: explosion effect in the realistic-starter pack (blast, debris, explosion, fireball, grenade, scorch, shockwave, smoke). Install with `og add vfx realistic-starter`, then preview with `og preview vfx base/vfx/realistic-starter/explosion --no-cost`.

<a id="vfx-muzzle-flash"></a>
### `base/vfx/realistic-starter/muzzle-flash`

Muzzle Flash: gunfire effect in the realistic-starter pack (flash, gun, gunshot, muzzle, pistol, rifle, shot, smoke). Install with `og add vfx realistic-starter`, then preview with `og preview vfx base/vfx/realistic-starter/muzzle-flash --no-cost`.

<a id="vfx-torch-fire"></a>
### `base/vfx/realistic-starter/torch-fire`

Torch Fire: fire effect in the realistic-starter pack (brazier, embers, fire, flame, light, loop, smoke, torch). Install with `og add vfx realistic-starter`, then preview with `og preview vfx base/vfx/realistic-starter/torch-fire --no-cost`.

<a id="vfx-water-splash"></a>
### `base/vfx/realistic-starter/water-splash`

Water Splash: splash effect in the realistic-starter pack (droplets, mist, ripple, splash, spray, water). Install with `og add vfx realistic-starter`, then preview with `og preview vfx base/vfx/realistic-starter/water-splash --no-cost`.

