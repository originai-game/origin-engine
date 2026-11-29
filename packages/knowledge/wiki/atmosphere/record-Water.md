<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-Water"></a>

### `og.Water` (component)

A planar water surface on the entity's xz plane (centred on it, turned with it): colour by the water's depth over what is below, foam where it meets geometry, animated waves, refraction and reflections (screen-space, the sky's cubemap where that misses, or a planar reflection), the sun's shadows, caustics below it and an underwater view. With an og.WaterSurface on the same entity its wave heights displace the surface (centred on the entity, unrotated). Bodies crossing it are og.Splash events, og.physics.waterHeight answers its surface and an og.Buoyancy hull floats on it.

Token `og.Water`, registered under the schema name `og.Water`; its value type is `Water`.

#### Shape

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `size` | `Vector2` | `{ x: 16, y: 16 }` | — | `m` | tunable | The extent along the entity's x and z. |
| `depth` | `number` | `10` | ≥ 0 | `m` | tunable | Vertical depth below the water surface for physics queries and buoyancy. Zero disables the volume; with `seabed` (or a `terrain` with a sea level), the seabed bounds the floor inside the terrain. |
| `geometry` | `Geometry` | `0` | — | — | — | Draw the water over this mesh (its vertices in the entity's frame) instead of the size × size grid: a stream, channel or pool of any outline. Still water, with no wave heights. 0: the grid. |
| `river` | `Path` | `0` | — | — | — | A river along this path (og.path; its heights the water's level): a ribbon riverWidth across in place of the grid, its current riverSpeed mid-stream, slowing to nothing at the banks; og.Buoyancy bodies drift with it in the tick. Where it drops steeper than 45 degrees it falls. 0: none. |
| `terrain` | `Entity` | `0` | — | — | — | An og.Terrain entity whose generated rivers, lakes (`water` stage) and sea (`sea` level, using that terrain as seabed) this water draws and floats bodies on, sharing this water's look. 0: none. |
| `riverWidth` | `number` | `6` | ≥ 0 | `m` | tunable | The river's width across. |
| `riverSpeed` | `number` | `1.5` | ≥ 0 | `mps` | tunable | The river's current mid-stream; it slows to nothing at the banks. |
| `segments` | `number` | `64` | 1 … 256 | — | — | Grid cells per side (the height field's detail). |

#### Colour and body

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shallow` | `Color` | `{ r: 0.55, g: 0.85, b: 0.82 }` | — | — | — | Shallow water's colour (tints what is seen through it). |
| `deep` | `Color` | `{ r: 0.02, g: 0.09, b: 0.14 }` | — | — | — | Deep water's colour. |
| `depthFade` | `number` | `2.5` | ≥ 0.01 | `m` | tunable | The depth over which water turns from shallow to deep. |
| `absorption` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | How much of each colour the water absorbs per metre of light's path (1/m; sea water about 0.45 0.07 0.03). With it or scattering set the body is physical: what lies below dims along the path down and up, and sun and sky scatter back out; shallow, deep, depthFade and opacity are then unused. |
| `scattering` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | How much of each colour the water scatters per metre (1/m; clear ocean about 0.002 0.004 0.008, a silty coast ten times that). See absorption. |
| `opacity` | `number` | `0.92` | 0 … 1 | `ratio` | tunable | How opaque deep water gets. |

#### Foam

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `foam` | `Color` | `{ r: 0.95, g: 0.97, b: 1 }` | — | — | — | The foam's colour. |
| `foamWidth` | `number` | `0` | ≥ 0 | `m` | tunable | The water depth over which moving water foams against geometry: waves, ripples, wakes and a current, none on still water and none at the contact line (0: none). |

#### Detail waves

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `waveScale` | `number` | `0.6` | ≥ 0 | — | tunable | Detail waves per metre. |
| `waveSpeed` | `number` | `1` | — | — | tunable | How fast the detail waves travel. |
| `waveStrength` | `number` | `0.35` | 0 … 4 | — | tunable | How strongly they bend the surface (0: a mirror). |

#### Reflection and refraction

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `refraction` | `number` | `1` | ≥ 0 | — | tunable | How far refraction shifts what is seen through the water. |
| `reflectivity` | `number` | `1` | 0 … 2 | — | tunable | How much it reflects. |
| `planarReflection` | `number` | `0` | 0 … 1 | `ratio` | tunable | Reflect the scene by drawing it again from the camera mirrored in the surface, at this fraction of the screen's resolution (0: off, the screen-space and sky reflections). As many surfaces a frame as RenderOptions.planarReflections allows. |
| `shadows` | `number` | `0` | 0 … 1 | `ratio` | tunable | How much the sun's shadows darken the surface: its highlight, foam and colour (0: none). |
| `f0` | `number` | `0.02` | 0 … 1 | `ratio` | tunable | The reflectance looking straight down (Schlick's F0): 0.02 for clean water; three.js Water.js reflects at least 0.3. |
| `reflectionBias` | `number` | `0` | 0 … 1 | `ratio` | tunable | A floor under the reflected colour: bias + (1 - bias) times the reflection (three.js Water.js: 0.1). |

#### Underwater

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `underwaterColor` | `Color` | `{ r: 0.03, g: 0.16, b: 0.2 }` | — | — | — | With the camera below the surface: the water's fog colour. |
| `underwaterDensity` | `number` | `0.09` | 0 … 2 | — | tunable | Its fog per metre (0: no underwater view). Below the surface the frame's fog becomes the water's, darker with depth, the sun in shafts as strong as `caustics`; the surface from below shows the sky inside Snell's window and mirrors the water outside it. |

#### Caustics

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `caustics` | `number` | `0` | 0 … 4 | — | tunable | Caustics of the sunlight on everything below the surface (0: none): the bright net the surface's waves focus, a sea's by its own waves, a lake's by its ripples, its cells growing with depth. One surface a frame, the first that has them. |
| `causticsScale` | `number` | `0.6` | 0.01 … 10 | — | tunable | How fine the caustics are: the short waves that focus them, in cells per metre (on a sea, bent and moved by its longer waves). |

#### Normal maps and flow

three.js Water and Water2 ripples in place of the travelling waves.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `normalMap` | `Texture` | `0` | — | — | — | Ripples from a tangent-space normal map (linear; red +x, green +z, blue up) in place of the waves: with flow 0, four layers drifting over the world's xz times normalScale (three.js Water); with a flow, two layers sliding along it, cross-faded (three.js Water2). waveStrength scales slopes. 0: waves. |
| `normalScale` | `number` | `1` | ≥ 0 | — | tunable | The normal map's repeats per metre (the lake) or per uv unit (a flow). |
| `glint` | `number` | `0` | ≥ 0 | — | tunable | three.js Water's sun glint: pow(eye · reflect(-sun, normal), 100) times the sun's light times this, through the Fresnel term. With glint it is shaded as three.js Water.js throughout (deep is its waterColor, sunColor the light × glint / 2). 0: the default half-vector highlight and depth colour. |
| `flow` | `Vector2` | `{ x: 0, y: 0 }` | — | — | tunable | Water2's flow: its direction in the mesh's uv (or the grid's x, z) and, as its length, the uv it slides per second. 0 0: the lake's four drifting layers. Without a normalMap a flow carries the travelling waves, in metres a second: a river. |
| `flowMap` | `Texture` | `0` | — | — | — | three.js Water2's flowMap: the flow's direction per point as rg * 2 - 1 (linear; image top at v 1), over the mesh's uv or the grid from its -x -z corner; with it flow's length is the speed (0 0: 0.03) and the map the direction, for the normal map's layers or the travelling waves. 0: the flow alone. |

#### Sea

A wind-driven ocean on the grid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `wind` | `Vector2` | `{ x: 0, y: 0 }` | — | `mps` | tunable | The wind over an open sea, direction in xz, speed (m/s) as length: the water rises in Gerstner waves of a fully developed sea (Pierson–Moskowitz), drawn as a clipmap about the camera; og.physics.waterHeight and og.Buoyancy read the same waves. Within size unless endless; a mesh has none. |
| `swell` | `number` | `1` | 0 … 4 | `ratio` | tunable | The sea's height, as a fraction of a fully developed sea's for the wind. |
| `choppiness` | `number` | `0.6` | 0 … 1 | `ratio` | tunable | How far the sea's crests lean and sharpen (Gerstner steepness): 0 round swell, 1 the most that never folds over. Whitecaps foam where the crests bunch, by as much. |
| `endless` | `boolean` | `false` | — | — | — | A sea (wind) to the horizon all round the camera, wherever it goes, not only within size: its waves stay where they are in the world. false: the sea ends at the size rectangle (a bay, a lake in a gale). |
| `seabed` | `Entity` | `0` | — | — | — | The og.Terrain whose heights are the sea's floor (0: none): a wave fades in water shallower than half its length, the sea held under its breaking height (significant height 0.78 × depth); shore trains break into surf. og.physics.waterHeight and og.Buoyancy read the same sea. |

#### Shore

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shore` | `number` | `1` | 0 … 4 | `ratio` | tunable | How high the trains rolling in on the seabed's shores are, times a quarter of the sea's significant height (0: none; the waves still shoal). |
| `shoreWaveLength` | `number` | `0` | 0 … 400 | `m` | tunable | The trains' length from crest to crest (0: 40 m). |
| `shoreFoam` | `number` | `1` | 0 … 2 | `ratio` | tunable | How much surf foams where the trains break and the water runs shallow over the seabed (0: none). |

#### Sea details

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `foamStreaks` | `number` | `1` | 0 … 4 | `ratio` | tunable | How strongly a sea's ageing foam is drawn into streaks along the wind (0: none): the lace a whitecap leaves, gathered into windrows by the surface's Langmuir circulation. Rendering only. |
| `meniscus` | `number` | `2` | -1 … 16 | — | tunable | Where the camera's near plane crosses the surface, the width in pixels of the meniscus along the waterline between the air and the water's fog, each pixel under or above as the waves put it; 0: the line alone; below 0: no waterline, the frame above or under as the eye is. Needs underwaterDensity. |
| `dynamicWaves` | `number` | `1` | 0 … 4 | `ratio` | tunable | How high the waves bodies raise in the water are drawn (0: none): each presses the water down and, moving, throws a bow wave and a Kelvin wake that foams, within some 64 m of the camera. A sea's surface rises with them; a lake or a river shows them in its reflections and foam. Rendering only. |
| `spray` | `number` | `1` | 0 … 4 | `ratio` | tunable | How much spray a sea's breaking crests throw (0: none): droplets torn off where the foam is freshest and the crests steepest, carried by the wind and falling back, more of them as the wind rises past a moderate breeze. Rendering only; the tick never sees them. |

```rust
/// A planar water surface on the entity's xz plane (centred on it, turned with it): colour by the water's depth over what is below, foam where it meets geometry, animated waves, refraction and reflections (screen-space, the sky's cubemap where that misses, or a planar reflection), the sun's shadows, caustics below it and an underwater view. With an og.WaterSurface on the same entity its wave heights displace the surface (centred on the entity, unrotated). Bodies crossing it are og.Splash events, og.physics.waterHeight answers its surface and an og.Buoyancy hull floats on it.
#[og::component]
#[og::split(world3d)]
pub struct Water {
    #[og::group("Shape")]
    /// The extent along the entity's x and z.
    #[og::default(16, 16)]
    #[og::unit(m)]
    #[og::tunable]
    pub size: Vector2,
    /// Vertical depth below the water surface for physics queries and buoyancy. Zero disables the volume; with `seabed` (or a `terrain` with a sea level), the seabed bounds the floor inside the terrain.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub depth: f32,
    /// Draw the water over this mesh (its vertices in the entity's frame) instead of the size × size grid: a stream, channel or pool of any outline. Still water, with no wave heights. 0: the grid.
    pub geometry: Geometry,
    /// A river along this path (og.path; its heights the water's level): a ribbon riverWidth across in place of the grid, its current riverSpeed mid-stream, slowing to nothing at the banks; og.Buoyancy bodies drift with it in the tick. Where it drops steeper than 45 degrees it falls. 0: none.
    pub river: Path,
    /// An og.Terrain entity whose generated rivers, lakes (`water` stage) and sea (`sea` level, using that terrain as seabed) this water draws and floats bodies on, sharing this water's look. 0: none.
    pub terrain: Entity,
    /// The river's width across.
    #[og::default(6)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub riverWidth: f32,
    /// The river's current mid-stream; it slows to nothing at the banks.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub riverSpeed: f32,
    /// Grid cells per side (the height field's detail).
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(256)]
    pub segments: u32,
    #[og::group("Colour and body")]
    /// Shallow water's colour (tints what is seen through it).
    #[og::default(0.55, 0.85, 0.82)]
    pub shallow: Color,
    /// Deep water's colour.
    #[og::default(0.02, 0.09, 0.14)]
    pub deep: Color,
    /// The depth over which water turns from shallow to deep.
    #[og::default(2.5)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub depthFade: f32,
    /// How much of each colour the water absorbs per metre of light's path (1/m; sea water about 0.45 0.07 0.03). With it or scattering set the body is physical: what lies below dims along the path down and up, and sun and sky scatter back out; shallow, deep, depthFade and opacity are then unused.
    #[og::default(0, 0, 0)]
    pub absorption: Color,
    /// How much of each colour the water scatters per metre (1/m; clear ocean about 0.002 0.004 0.008, a silty coast ten times that). See absorption.
    #[og::default(0, 0, 0)]
    pub scattering: Color,
    /// How opaque deep water gets.
    #[og::default(0.92)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub opacity: f32,
    #[og::group("Foam")]
    /// The foam's colour.
    #[og::default(0.95, 0.97, 1)]
    pub foam: Color,
    /// The water depth over which moving water foams against geometry: waves, ripples, wakes and a current, none on still water and none at the contact line (0: none).
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub foamWidth: f32,
    #[og::group("Detail waves")]
    /// Detail waves per metre.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::tunable]
    pub waveScale: f32,
    /// How fast the detail waves travel.
    #[og::default(1)]
    #[og::tunable]
    pub waveSpeed: f32,
    /// How strongly they bend the surface (0: a mirror).
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub waveStrength: f32,
    #[og::group("Reflection and refraction")]
    /// How far refraction shifts what is seen through the water.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub refraction: f32,
    /// How much it reflects.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub reflectivity: f32,
    /// Reflect the scene by drawing it again from the camera mirrored in the surface, at this fraction of the screen's resolution (0: off, the screen-space and sky reflections). As many surfaces a frame as RenderOptions.planarReflections allows.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub planarReflection: f32,
    /// How much the sun's shadows darken the surface: its highlight, foam and colour (0: none).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub shadows: f32,
    /// The reflectance looking straight down (Schlick's F0): 0.02 for clean water; three.js Water.js reflects at least 0.3.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub f0: f32,
    /// A floor under the reflected colour: bias + (1 - bias) times the reflection (three.js Water.js: 0.1).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub reflectionBias: f32,
    #[og::group("Underwater")]
    /// With the camera below the surface: the water's fog colour.
    #[og::default(0.03, 0.16, 0.2)]
    pub underwaterColor: Color,
    /// Its fog per metre (0: no underwater view). Below the surface the frame's fog becomes the water's, darker with depth, the sun in shafts as strong as `caustics`; the surface from below shows the sky inside Snell's window and mirrors the water outside it.
    #[og::default(0.09)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub underwaterDensity: f32,
    #[og::group("Caustics")]
    /// Caustics of the sunlight on everything below the surface (0: none): the bright net the surface's waves focus, a sea's by its own waves, a lake's by its ripples, its cells growing with depth. One surface a frame, the first that has them.
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub caustics: f32,
    /// How fine the caustics are: the short waves that focus them, in cells per metre (on a sea, bent and moved by its longer waves).
    #[og::default(0.6)]
    #[og::min(0.01)]
    #[og::max(10)]
    #[og::tunable]
    pub causticsScale: f32,
    #[og::group(
        "Normal maps and flow",
        "three.js Water and Water2 ripples in place of the travelling waves."
    )]
    /// Ripples from a tangent-space normal map (linear; red +x, green +z, blue up) in place of the waves: with flow 0, four layers drifting over the world's xz times normalScale (three.js Water); with a flow, two layers sliding along it, cross-faded (three.js Water2). waveStrength scales slopes. 0: waves.
    pub normalMap: Texture,
    /// The normal map's repeats per metre (the lake) or per uv unit (a flow).
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub normalScale: f32,
    /// three.js Water's sun glint: pow(eye · reflect(-sun, normal), 100) times the sun's light times this, through the Fresnel term. With glint it is shaded as three.js Water.js throughout (deep is its waterColor, sunColor the light × glint / 2). 0: the default half-vector highlight and depth colour.
    #[og::min(0)]
    #[og::tunable]
    pub glint: f32,
    /// Water2's flow: its direction in the mesh's uv (or the grid's x, z) and, as its length, the uv it slides per second. 0 0: the lake's four drifting layers. Without a normalMap a flow carries the travelling waves, in metres a second: a river.
    #[og::default(0, 0)]
    #[og::tunable]
    pub flow: Vector2,
    /// three.js Water2's flowMap: the flow's direction per point as rg * 2 - 1 (linear; image top at v 1), over the mesh's uv or the grid from its -x -z corner; with it flow's length is the speed (0 0: 0.03) and the map the direction, for the normal map's layers or the travelling waves. 0: the flow alone.
    pub flowMap: Texture,
    #[og::group("Sea", "A wind-driven ocean on the grid.")]
    /// The wind over an open sea, direction in xz, speed (m/s) as length: the water rises in Gerstner waves of a fully developed sea (Pierson–Moskowitz), drawn as a clipmap about the camera; og.physics.waterHeight and og.Buoyancy read the same waves. Within size unless endless; a mesh has none.
    #[og::default(0, 0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub wind: Vector2,
    /// The sea's height, as a fraction of a fully developed sea's for the wind.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub swell: f32,
    /// How far the sea's crests lean and sharpen (Gerstner steepness): 0 round swell, 1 the most that never folds over. Whitecaps foam where the crests bunch, by as much.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub choppiness: f32,
    /// A sea (wind) to the horizon all round the camera, wherever it goes, not only within size: its waves stay where they are in the world. false: the sea ends at the size rectangle (a bay, a lake in a gale).
    pub endless: bool,
    /// The og.Terrain whose heights are the sea's floor (0: none): a wave fades in water shallower than half its length, the sea held under its breaking height (significant height 0.78 × depth); shore trains break into surf. og.physics.waterHeight and og.Buoyancy read the same sea.
    pub seabed: Entity,
    #[og::group("Shore")]
    /// How high the trains rolling in on the seabed's shores are, times a quarter of the sea's significant height (0: none; the waves still shoal).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub shore: f32,
    /// The trains' length from crest to crest (0: 40 m).
    #[og::min(0)]
    #[og::max(400)]
    #[og::unit(m)]
    #[og::tunable]
    pub shoreWaveLength: f32,
    /// How much surf foams where the trains break and the water runs shallow over the seabed (0: none).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub shoreFoam: f32,
    #[og::group("Sea details")]
    /// How strongly a sea's ageing foam is drawn into streaks along the wind (0: none): the lace a whitecap leaves, gathered into windrows by the surface's Langmuir circulation. Rendering only.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub foamStreaks: f32,
    /// Where the camera's near plane crosses the surface, the width in pixels of the meniscus along the waterline between the air and the water's fog, each pixel under or above as the waves put it; 0: the line alone; below 0: no waterline, the frame above or under as the eye is. Needs underwaterDensity.
    #[og::default(2)]
    #[og::min(-1)]
    #[og::max(16)]
    #[og::tunable]
    pub meniscus: f32,
    /// How high the waves bodies raise in the water are drawn (0: none): each presses the water down and, moving, throws a bow wave and a Kelvin wake that foams, within some 64 m of the camera. A sea's surface rises with them; a lake or a river shows them in its reflections and foam. Rendering only.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub dynamicWaves: f32,
    /// How much spray a sea's breaking crests throw (0: none): droplets torn off where the foam is freshest and the crests steepest, carried by the wind and falling back, more of them as the wind rises past a moderate breeze. Rendering only; the tick never sees them.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub spray: f32,
}
```

<sub>Module `atmosphere` line 855</sub>
