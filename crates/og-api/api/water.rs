//! Water: a body of water's common part (og.Water: what it is made of, its foam, caustics, reflections, its view from below and how what moves in it disturbs it) and its form beside it on the same entity: an open sea (og.Sea), a lake (og.Lake), a river (og.River) or a terrain's generated waters (og.TerrainWater). og.Water alone is a 16 m lake. The renderer draws every form with the same shading, waves and foam; og.physics.waterHeight, og.physics.water, og.Buoyancy and og.Splash read the same surface the frame draws. Under og.MaterialStyle's toon every form is drawn as a brush would: two flat tones of blue-green (a thick medium's own hue), a white line along its shore, a few strokes down its current and falls in broad bands that froth where they land, with nothing mirrored or bent and no foam left behind. og.Water2D draws a 2D og.WaterLine.
#![og::module(water, core(Water, Sea, Lake, River, Water2D, WaterStir))]

/// What a body of water is made of: how much of each colour it absorbs and scatters per metre, which sets its colour by depth, how far one sees into it and its fog from below.
pub enum WaterMedium {
    /// By its form: ocean for an og.Sea, lake for an og.Lake (and og.Water alone), river for an og.River.
    auto,
    /// The open ocean: the clearest water, deep blue (pure water's absorption with a little plankton).
    ocean,
    /// Water near a coast: green with algae and dissolved matter, a little silt.
    coastal,
    /// A temperate lake: clear, its dissolved matter turning the deep green-brown.
    lake,
    /// A river: sediment and humus, opaque within a couple of metres.
    river,
    /// Glacial melt: rock flour scatters it a milky turquoise.
    glacial,
    /// A swamp: dark, green with algae and dissolved matter.
    murky,
    /// A puddle or a rut that wheels and feet churn: brown with silt and clay, opaque within a few centimetres.
    muddy,
}

/// A WaterMedium field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = WaterMedium)]
pub struct WaterMedium;

/// How a body of water mirrors the scene.
pub enum WaterReflection {
    /// The renderer's choice by RenderSettings.waterQuality: screen-space reflections over the reflection probes and the sky, and on the high preset the scene drawn again mirrored in the largest calm body in view.
    auto,
    /// Always the scene drawn again mirrored in its surface (as many surfaces a frame as RenderOptions.planarReflections allows).
    planar,
}

/// A WaterReflection field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = WaterReflection)]
pub struct WaterReflection;

/// A body of water at the entity's rest level (its surface on the entity's xz plane): what it is made of, its foam, caustics, reflections, its view from below and how what moves in it disturbs it. Its form is the og.TerrainWater, og.Sea, og.Lake or og.River on the same entity (with several, the first of those in that order: beside an og.TerrainWater the others set its bodies' parameters); alone it is the default og.Lake, 16 m square. Every form is shaded alike: light through the water by its medium (absorbed along the path, and sending back the light of the sun, the sky and the lamps, scattered once and more), Fresnel reflection of the scene, the probes and the sky over its waves' slopes, the sun's highlight, the sun's and the clouds' shadows, foam where waves break, currents churn, water meets geometry and bodies stir it, and the air's aerial perspective. Bodies crossing it are og.Splash events, og.physics.waterHeight answers its surface and an og.Buoyancy hull floats on it. With an og.WaterSurface on the same entity its wave heights displace a rectangular lake (centred on the entity, unrotated). Its surface is drawn wherever nothing stands before it, inside a hull too: give a boat a deck or a floor over the waterline, for no field keeps water out of a hold.
#[og::aliases("water, pond, pool, ocean surface, water body, water inside a boat, dry hold, keep water out of a hull, splash, water entry, thing falls in the sea")]
#[og::component]
#[og::split(world3d)]
pub struct Water {
    /// What it is made of (auto: by its form).
    pub medium: WaterMedium,
    /// How much of each colour it absorbs per metre of light's path (1/m), in place of the medium's (0 0 0: the medium's; sea water about 0.25 0.065 0.022).
    #[og::default(0, 0, 0)]
    pub absorption: Color,
    /// How much of each colour it scatters per metre (1/m), in place of the medium's (0 0 0: the medium's; clear ocean about 0.003 0.004 0.006, a lake about 0.3, a silty river 2.3 2.4 2.7).
    #[og::default(0, 0, 0)]
    pub scattering: Color,
    /// The colour of its foam and of the drops and spray thrown up from it: muddy water's brown.
    #[og::default(0.95, 0.97, 1)]
    pub foam: Color,
    /// How much foam every source lays down on the water: whitecaps, surf, white water, wakes, falls and where the water meets geometry (0: none, 1: as nature does).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub foamAmount: f32,
    /// How deep the water reaches under its surface for og.Buoyancy, og.physics.water and the view from below, where nothing below says (a sea's seabed and a terrain's lake and river beds do). Zero disables the water volume.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub depth: f32,
    /// How strongly its waves focus the sun into caustics on what lies under it (0: none). The frame's caustics follow the nearest body with them.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub caustics: f32,
    /// How it mirrors the scene.
    pub reflection: WaterReflection,
    /// With the camera under its surface the frame shows the view from below: the water's fog by its medium, the sun's shafts, Snell's window and the waterline where the camera's near plane crosses the surface. false: the surface's underside is seen as from above.
    #[og::default(true)]
    pub underwater: bool,
    /// How high the waves things raise on it, and how much foam and spray is drawn with them; 0: none. What moves in the water, falls in, blasts it (og.destruction.explode) or stirs it (og.WaterStir) raises them in the tick: og.Buoyancy, og.Vehicle and og.physics.waterHeight feel them, so a wake rocks the next boat. Foam and spray are drawn within some 64 m of the camera.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub disturbance: f32,
    /// How high what falls in throws the water up: 1 as nature does, 0 not at all. A body that comes down into the water faster than 1.5 m/s drives it out all along the edge of its footprint in one curtain, a mist with drops at its rim, uneven along that edge, that falls back into it as foam, and a column rises where the hole it leaves closes: as fast as it goes under, as much as the water it pushes aside, more where it was in first and to the side it moves, tick by tick, so a heavy thing that goes deep throws more than a light one that stops. It is thrown from the surface as the waves have it then. Drawn within 140 m of the camera, not with `disturbance` 0; nothing floats on it.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub splash: f32,
}

/// An og.Water's form: an open sea, drawn to the horizon about the camera. Its waves are a wind sea of the wind over it (JONSWAP, limited by fetch) and an optional swell from elsewhere; og.physics.waterHeight, og.Buoyancy and og.Splash read the same waves the frame draws (the renderer adds finer waves of the same spectrum, at most 0.25 m high, that the tick does not feel). Over a seabed the waves slow, steepen and break, trains roll in on the shore and run up it. Needs an og.Water on the same entity.
#[og::aliases("ocean, sea waves, open sea, coast, surf, swell")]
#[og::component]
#[og::split(world3d)]
pub struct Sea {
    /// The wind 10 m over the sea: its direction in xz and its speed (m/s) as its length. 0 0: og.Wind's.
    #[og::default(0, 0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub wind: Vector2,
    /// How far the wind has blown over open water: a short fetch raises a younger, lower, shorter sea (0: far enough that the sea is fully developed).
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub fetch: f32,
    /// The significant height of a swell from a distant storm, long regular waves beside the wind's (0: none).
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub swellHeight: f32,
    /// The swell's peak period.
    #[og::default(11)]
    #[og::min(1)]
    #[og::max(30)]
    #[og::unit(s)]
    #[og::tunable]
    pub swellPeriod: f32,
    /// Where the swell travels, in xz (0 0: with the wind).
    #[og::default(0, 0)]
    #[og::tunable]
    pub swellDirection: Vector2,
    /// How far the wind sea's crests lean and sharpen: 0 round, 1 the most that never folds over. The swell stays round.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub choppiness: f32,
    /// To the horizon all round the camera, wherever it goes; false: within size, about the entity.
    #[og::default(true)]
    pub endless: bool,
    /// The sea's extent along the entity's x and z when not endless.
    #[og::default(2000, 2000)]
    #[og::unit(m)]
    #[og::tunable]
    pub size: Vector2,
    /// The og.Terrain whose heights are the sea's floor: the waves shoal and break over it, trains roll in on its shores and run up them, and the surf foams. 0: the terrain the sea lies on, of those whose ground reaches under it the one with the most ground there; a system asking og.physics of such a sea reads og.Terrain.
    pub seabed: Entity,
    /// Whether it has a floor at all. false: the open sea, whatever terrain lies under it.
    #[og::default(true)]
    pub shoals: bool,
    /// How high the trains rolling in on the seabed's shores are, times a quarter of the sea's significant height (0: none; the waves still shoal).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub shoreWaves: f32,
    /// How much spray and spindrift its breaking crests throw (0: none, 1: as the wind and the crests' steepness ask), whatever og.Water's foamAmount.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub mist: f32,
}

/// An og.Water's form: still water within an outline, a lake, a pond or a pool. Its surface is one level sheet, and its edge is where the ground rises through it: give it a hollow deeper than the ground's own bumps and its waves (a basin, a rut, a pothole). A film of water on paving or a floor is no lake, since every stone higher than the film stands out of it: rain leaves such puddles by og.WeatherState, and a wet floor indoors is the floor's own material with a low roughness, over an og.Mirror where it must mirror the room. Its ripples and waves are og.Wind's, as far as the water lies open to it; they are drawn only, so og.physics.waterHeight and og.Buoyancy see its rest level (and an og.WaterSurface's heights). Needs an og.Water on the same entity; og.Water alone is this form at its defaults.
#[og::aliases("pond, pool, still water, lake surface, reservoir")]
#[og::component]
#[og::split(world3d)]
pub struct Lake {
    /// Its extent along the entity's x and z, about the entity.
    #[og::default(16, 16)]
    #[og::unit(m)]
    #[og::tunable]
    pub size: Vector2,
    /// Its outline as this mesh (its vertices in the entity's frame) in place of the size rectangle: a pool, a channel, a pond of any shape. 0: the rectangle.
    pub geometry: Geometry,
    /// How open it lies to the wind (0: a sheltered pond, a mirror; 1: an open lake).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub exposure: f32,
    /// How far over its level the ground round it draws its water up: dark to there, and glossy with it in the lowest tenth. Rock and gravel 0, sand 0.05, mud, clay and peat 0.1 to 0.4. Drawn only.
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(m)]
    #[og::tunable]
    pub seep: f32,
}

/// An og.Water's form: a river along a path (og.path; its heights the water's level), width across, its current speed mid-stream slowing to nothing at the banks; og.Buoyancy bodies drift with it in the tick. Where the path drops steeper than 45 degrees, and farther than the water is deep (1/10 of the width), the water falls: the renderer draws the curtain, the plunge pool, the mist and the spray. A dam or a sill in its bed holds it back wherever it is thicker than 1/32 of the width there (down to 1/128 where the river is short enough to be solved finer); a thinner one may leak. Needs an og.Water on the same entity.
#[og::aliases("stream, creek, waterfall, rapids, canal")]
#[og::component]
#[og::split(world3d)]
pub struct River {
    /// The river's course (0: none, no water).
    pub path: Path,
    /// Its width across.
    #[og::default(6)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// Its current mid-stream.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub speed: f32,
    /// How much mist and spray its falls throw (0: none). The world's wind takes them along, and drives them onto an og.LensRain in their way.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub mist: f32,
}

/// An og.Water's form: an og.Terrain's generated waters, each lake (its file's `water` stage), each river and its sea (its `sea` level, over the terrain as seabed) a body of its own form and of the medium below (not og.Water's medium; its absorption and scattering, where set, replace all of theirs), sharing the og.Water's foam, caustics, reflection, view from below and disturbance. The sea takes an og.Sea on the same entity (its defaults without one; the terrain is its seabed and, unless endless, its extent), the lakes an og.Lake's exposure and the rivers an og.River's mist; a wall in a river holds as og.River says.
#[og::component]
#[og::split(world3d)]
pub struct TerrainWater {
    /// The og.Terrain (0: none).
    pub terrain: Entity,
    /// The lakes' medium (auto: lake).
    pub lakeMedium: WaterMedium,
    /// The rivers' medium (auto: river).
    pub riverMedium: WaterMedium,
    /// The sea's medium (auto: ocean).
    pub seaMedium: WaterMedium,
}

/// The footprint of an og.WaterStir on the water.
pub enum WaterStirKind {
    /// All of a circle: a hit, a landing, an eruption from below.
    disc,
    /// The circle's outer `band`: grow `radius` for a shock wave running out over the water.
    ring,
    /// `length` along the entity's -Z, `radius` either side of it: a slash, a beam, a dash's path.
    strip,
}

/// A WaterStirKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = WaterStirKind)]
pub struct WaterStirKind;

/// Stirs the water at the entity's position without a body in it: a blast, a shot, a dash, a spell. Every og.Water (sea, lake, river) under its footprint and within `radius` of its height (0.5 m at least) is pressed down or raised, sends out waves and throws drops and foam; where there is no water it does nothing. It bears for as long as it is there: remove it, or bring `strength` to 0, and the water springs back. A blow is a few ticks of it; move it for a wake. Its waves are the tick's, as those of a body in the water: what floats rides them, og.physics.waterHeight tells them and og.Water.disturbance scales them. They run in 0.5 m cells, so a footprint under that is a faint ring and mostly drops; they are drawn some 64 m from the camera on the high preset, and not on the low one.
#[og::aliases("water ripple, water impact, splash effect, shockwave on water, bullet hitting water, stir water, disturb water, wake")]
#[og::component]
#[og::split(world3d)]
pub struct WaterStir {
    /// Its footprint.
    pub kind: WaterStirKind,
    /// The circle's radius, or half a strip's width.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// A strip's length, the entity in its middle.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub length: f32,
    /// A ring's thickness.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub band: f32,
    /// How hard it bears, as the head of water that weighs as much: held still, 1 presses a wide footprint 1 m down. Below 0 it pulls: the water rises. Its effect stops growing at 2.
    #[og::default(1)]
    #[og::min(-2)]
    #[og::max(2)]
    #[og::unit(m)]
    #[og::tunable]
    pub strength: f32,
    /// Which way it bears, in the entity's space (it turns with the entity); its length does not matter. Down presses; along the water it drives a wave that way; between the two does both.
    #[og::default(0, -1, 0)]
    pub direction: Vector3,
    /// How much of the water it throws up as drops and churns to foam (0: waves alone). Drops fly higher the greater `strength`.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub splash: f32,
}

/// Draws the og.WaterLine on the same entity in the sprite order: the body from its surface down, a gradient from the top colour to the bottom one, and a bright lip along the surface.
#[og::component]
pub struct Water2D {
    /// The body's colour at the surface.
    #[og::default(0.16, 0.5, 0.72)]
    pub top: Color,
    /// Its opacity there.
    #[og::default(0.72)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub topOpacity: f32,
    /// The colour at the bottom.
    #[og::default(0.02, 0.1, 0.25)]
    pub bottom: Color,
    /// Its opacity there.
    #[og::default(0.92)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub bottomOpacity: f32,
    /// The lip along the surface.
    #[og::default(0.8, 0.95, 1)]
    pub lip: Color,
    /// How thick the lip is (0: none).
    #[og::default(0.06)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub lipWidth: f32,
    /// The sprite layer it is drawn in.
    pub layer: i32,
}
