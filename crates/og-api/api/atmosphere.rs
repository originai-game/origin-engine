//! Fog, a procedural sky, the day-night cycle, weather, the wind that sways vegetation and water, declared as resources and components (the E5 round). Everything is off by default: a world that sets none of them draws exactly as before.
//! The day-night clock is a function of the tick (DayNight.start plus the simulated time times speed), so it is the same on every run and after a restore; rendering reads the world and never writes it.
#![og::module(atmosphere)]

/// Weather.kind: clear.
pub const WEATHER_NONE: u32 = 0;

/// Weather.kind: rain streaks falling with the wind, the light dimmed and a grey distance fog.
pub const WEATHER_RAIN: u32 = 1;

/// Weather.kind: flakes drifting down on gusts, a pale fog.
pub const WEATHER_SNOW: u32 = 2;

/// Weather.kind: dust blowing along the wind near the ground, a warm thick fog.
pub const WEATHER_DUST: u32 = 3;

/// Weather.kind: no particles, a dense low height fog.
pub const WEATHER_MIST: u32 = 4;

/// og.Season.start: the northern spring equinox, about 20 March (the autumn equinox south of the equator).
pub const SEASON_SPRING: u32 = 79;

/// og.Season.start: the northern summer solstice, about 21 June (the winter solstice south of the equator).
pub const SEASON_SUMMER: u32 = 172;

/// og.Season.start: the northern autumn equinox, about 23 September (the spring equinox south of the equator).
pub const SEASON_AUTUMN: u32 = 265;

/// og.Season.start: the northern winter solstice, about 21 December (the summer solstice south of the equator).
pub const SEASON_WINTER: u32 = 355;

/// Distance and height fog over the 3D scene and world sprites, in front of og.PhysicalSky's air when there is one (the air has its own aerial perspective: fog is for what the sky's air is not, mist, smoke, a storm's murk): distance fog, measured from the camera, thickens exponentially by density per metre past start and, when end > start, also by a linear ramp from start to full fog at end; the two apply together, and density defaults to 0.02, so setting only end still adds exponential fog (set density 0 for the ramp alone). Height fog is densest below height and thins by falloff per metre above it. Plain fog turns towards sunColor looking into the sun; volumetric fog scatters the actual lights with anisotropy's phase. The overlay is never fogged.
#[og::resource]
pub struct Fog {
    /// Draw the fog.
    pub enabled: bool,
    /// Plain fog's target colour; lit fog's scattering albedo, illuminated by the environment, sun and local lights (linear, before exposure).
    #[og::default(0.62, 0.68, 0.76)]
    pub color: Color,
    /// Exponential distance fog per metre past start, with or without end's ramp (0: none).
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub density: f32,
    /// The distance from the camera where distance fog starts, also with volumetric on. Height fog and FogVolume are independent of start.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub start: f32,
    /// The distance from the camera where fog is full: with end > start, a linear ramp from start to end applied together with density's exponential fog (0: no ramp).
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub end: f32,
    /// Height fog at and below height (0: none).
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub heightDensity: f32,
    /// The world height below which height fog is densest.
    #[og::unit(m)]
    #[og::worldspace(world, y)]
    #[og::tunable]
    pub height: f32,
    /// How fast height fog thins above height, per metre.
    #[og::default(0.5)]
    #[og::min(0.0001)]
    #[og::max(20)]
    #[og::tunable]
    pub falloff: f32,
    /// Plain fog's colour looking into the sun. Ignored by volumetric fog, which scatters the actual lights' colours; anisotropy controls its angular spread.
    #[og::default(1, 0.86, 0.62)]
    pub sunColor: Color,
    /// How tight plain fog's sun-colour glow is (higher: smaller). Ignored by volumetric fog: use anisotropy for its Henyey-Greenstein angular spread.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(256)]
    #[og::tunable]
    pub sunPower: f32,
    /// The most the global distance and height fog together hide, also with volumetric on. Does not limit independent FogVolume media.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub maxOpacity: f32,
    /// How much fog covers the sky and clouds (0: clear). Below a cumulus base, or without cumulus, the lower sky stands for distant land and takes land fog. Above a cumulus base it is cloud sea and keeps this share.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub sky: f32,
    /// Light the fog as a medium: color is scattering albedo for environment/probe light, the sun through its cascades and point, spot and rect lights (up to RenderCapabilities.volumetricLights a sample). Unlit fog does not emit light. Blended surfaces and sprites take the plain fog.
    #[og::default(true)]
    pub volumetric: bool,
    /// How much environment, sun and lamp light the lit fog scatters (albedo tinted by color): 0 only absorbs, 1 scatters all incoming light, above 1 brightens for effect. Plain fog ignores this.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub scattering: f32,
    /// Which way the fog scatters (Henyey–Greenstein g): 0 evenly, towards 1 forward (bright looking into the light: shafts against the sun), below 0 back towards the light.
    #[og::default(0.6)]
    #[og::min(-0.95)]
    #[og::max(0.95)]
    #[og::tunable]
    pub anisotropy: f32,
    /// How far from the camera the fog shows shafts and the local lights; past it the fog goes on in its colour, with the sun's light in it unshadowed.
    #[og::default(48)]
    #[og::min(4)]
    #[og::max(400)]
    #[og::unit(m)]
    pub volumetricDistance: f32,
}

/// Fog inside the og.Volume on its entity (none: everywhere), lit by the sun through its shadows, by the point, spot and rect lights and by the sky's light: mist in a hollow, smoke in a room, the haze a light shaft shows in. It needs no og.Fog and adds to one. Drawn for a perspective camera where the device draws volumetric fog; the 16 nearest the camera.
#[og::aliases(
    "local fog, fog in an area, ground mist in a hollow, smoke filling a room, fog bank, haze in a cave, steam, volumetric fog zone"
)]
#[og::component]
#[og::split(world3d)]
pub struct FogVolume {
    /// The fog's colour: what it tints the light it scatters.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// How much light a metre of it takes (its extinction), inside the volume, fading with the volume's `fade` past it. 0.05 is a haze, 0.3 thick smoke.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub density: f32,
    /// How much of the light it takes it sends on: 0 is black smoke that only dims, 1 a white mist, above 1 brightens its shafts for effect.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub scattering: f32,
}

/// A procedural sky of chosen colours, drawn behind the scene per pixel and lighting it: the image-based light and the reflections' sky (where a surface reflects no probe and SSR misses) follow it as drawn, clouds and all, captured from the camera a slice a frame, eight frames to a whole capture. Without it, RenderSettings.sky draws the built-in sky. A DayNight that is enabled sets the sky itself.
#[og::resource]
pub struct Sky {
    /// Draw and light by this sky.
    pub enabled: bool,
    /// Overhead.
    #[og::default(0.18, 0.36, 0.78)]
    pub zenith: Color,
    /// At the horizon.
    #[og::default(0.78, 0.84, 0.92)]
    pub horizon: Color,
    /// Below the horizon.
    #[og::default(0.16, 0.14, 0.12)]
    pub ground: Color,
    /// Towards the sun: the opposite of the way its light shines. Zero (the default) follows the frame's light: towards the DirectionalLight drawn (its entity's +Z; it shines down -Z; the brightest of several), or the built-in sun's (0.45, 0.8, 0.35) with none. A non-zero direction is used as given.
    pub sunDirection: Vector3,
    /// The sun's colour.
    #[og::default(1, 0.95, 0.88)]
    pub sunColor: Color,
    /// The sun disc's angular radius (0: no disc).
    #[og::default(1.8)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(deg)]
    #[og::tunable]
    pub sunSize: f32,
    /// The disc's brightness.
    #[og::default(40)]
    #[og::min(0)]
    #[og::tunable]
    pub sunIntensity: f32,
    /// The glow around the sun.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::tunable]
    pub glow: f32,
    /// How tight the glow is.
    #[og::default(24)]
    #[og::min(1)]
    #[og::tunable]
    pub glowPower: f32,
    /// Stars where the sky is dark: 0 none, 1 a full night sky.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub stars: f32,
    /// A multiplier on the whole sky.
    #[og::default(1.1)]
    #[og::min(0)]
    #[og::tunable]
    pub brightness: f32,
    /// The moon disc's angular radius (0: no moon). It sets below the horizon and hides the stars behind it.
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(deg)]
    #[og::tunable]
    pub moonSize: f32,
    /// How much of the moon is lit: 0 new, 0.25 the first quarter (its right half), 0.5 full, 0.75 the last quarter (its left half).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub moonPhase: f32,
    /// The lit moon's brightness.
    #[og::default(1.4)]
    #[og::min(0)]
    #[og::tunable]
    pub moonIntensity: f32,
    /// The moon's colour.
    #[og::default(0.9, 0.92, 1)]
    pub moonColor: Color,
    /// Towards the moon; zero puts it opposite sunDirection.
    pub moonDirection: Vector3,
}

/// A day-night cycle: the time of day drives the sun's direction, the sky's colours, stars and moon, the DirectionalLight drawn (the sun by day, a dim moon opposite it by night), the ambient light and the fog's colour. The clock is start plus the simulated seconds times speed, wrapped to 24 hours; the sky, its LUT and the light share that frame's time. The drive happens as the frame is drawn and never writes the world: the DirectionalLight keeps the colour, intensity and transform it was given; the probe's `get` answers what is drawn.
#[og::resource]
pub struct DayNight {
    /// Run the cycle.
    pub enabled: bool,
    /// The time of day at tick 0, in hours (6 sunrise, 12 noon, 18 sunset). An f64, as og.atmosphere.timeOfDay answers, so an hour written here reads back as written.
    #[og::default(9)]
    #[og::min(0)]
    #[og::max(24)]
    #[og::tunable]
    pub start: f64,
    /// Game hours per simulated second (0.05: a day in 8 minutes; 0 holds the time).
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(24)]
    #[og::tunable]
    pub speed: f64,
    /// How far the sun's path leans from overhead. Not used while an enabled og.Season sets the sun's path.
    #[og::default(25)]
    #[og::min(0)]
    #[og::max(89)]
    #[og::unit(deg)]
    #[og::tunable]
    pub tilt: f32,
    /// The heading the sun rises at: about +Y from +Z towards +X, so 0 rises in +Z and 90 in +X. Its path leans by tilt towards the heading azimuth + 90.
    #[og::default(90)]
    #[og::unit(deg)]
    #[og::tunable]
    pub azimuth: f32,
    /// A multiplier on the sun and moon light.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub lightIntensity: f32,
    /// Turn the og.Fog colour towards the horizon's.
    #[og::default(true)]
    pub tintFog: bool,
    /// The moon disc's angular radius, opposite the sun so it rises as the sun sets (0: no moon).
    #[og::default(1.6)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(deg)]
    #[og::tunable]
    pub moonSize: f32,
    /// How much of the moon is lit: 0 new, 0.25 the first quarter, 0.5 full, 0.75 the last quarter. The moonlight follows it: a quarter moon gives about 0.38 of the full moon's light, a new moon none (Jensen et al. 2001).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub moonPhase: f32,
}

/// The time of year: a calendar date, a latitude and a climate. With og.DayNight it sets where the sun rises, how high it climbs and how long the day is; og.atmosphere.season gives the date, the season, the temperature and how far the leaves and the grass are through their year. The date is start plus the simulated seconds times speed, wrapped to 365 days, the same on every run and after a restore. Registered the first time a game names it: a world that never does keeps its type table and hash.
#[og::resource]
pub struct Season {
    /// Run the year.
    pub enabled: bool,
    #[og::group("Calendar")]
    /// The day of the year at tick 0, counted from New Year's midnight: SEASON_SPRING 79, SEASON_SUMMER 172, SEASON_AUTUMN 265 and SEASON_WINTER 355 are the northern equinoxes and solstices.
    #[og::default(172)]
    #[og::min(0)]
    #[og::max(365)]
    #[og::tunable]
    pub start: f32,
    /// Days per simulated second (0 holds the date; 0.05: a season in half an hour).
    #[og::min(0)]
    #[og::max(365)]
    #[og::tunable]
    pub speed: f32,
    /// Degrees north of the equator. South of it (negative) the same date is the opposite season and the noon sun stands in the north.
    #[og::default(45)]
    #[og::min(-90)]
    #[og::max(90)]
    #[og::unit(deg)]
    #[og::tunable]
    pub latitude: f32,
    /// Seconds a jump of one season (a quarter of the year) takes to play when start or speed changes: the date drawn and read runs forward through the days between, or back for a jump of under 30 days. 0 cuts to the new date.
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub change: f32,
    #[og::group("Sun")]
    /// With og.DayNight enabled, the sun rises, climbs and sets where and when it does on this date at this latitude: DayNight.tilt is not used, its azimuth stays the heading of due east, and its hours are solar time (12 the sun's highest). False keeps DayNight's own path.
    #[og::default(true)]
    pub sun: bool,
    #[og::group("Climate")]
    /// The year's mean air temperature, in °C.
    #[og::default(10)]
    #[og::min(-60)]
    #[og::max(60)]
    #[og::tunable]
    pub temperature: f32,
    /// The warmest month's mean temperature less the coldest's, in °C; the warmest day comes 30 days after the summer solstice. 0: the same all year.
    #[og::default(20)]
    #[og::min(0)]
    #[og::max(80)]
    #[og::tunable]
    pub temperatureRange: f32,
    /// The afternoon's temperature (at 15 h) less the dawn's, in °C.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(40)]
    #[og::tunable]
    pub dayRange: f32,
    #[og::group("State", "Written by og.season; read them, never write them.")]
    /// The calendar's date as og.season last followed it, 0 to 365: on its way there while a jump plays over `change`; negative before the first tick and while the year is off. og.atmosphere.season's `day` is the date drawn and read (written by og.season).
    #[og::default(-1)]
    #[og::readonly]
    pub day: f32,
}

/// A physical sky: sunlight, and by night moonlight by its phase, scattered by the air (Rayleigh) and haze (Mie), with ozone, in a spherical atmosphere of Earth's proportions with multiple scattering (Hillaire 2020). It replaces og.Sky's and og.DayNight's gradient, and the image-based light follows it. The same air lies between a perspective camera and everything it draws (aerial perspective): far land and sea dim and take the sky's light, bluer by day, redder towards a low sun, dark at night, under clouds as grey as the sky under them, so they fade into the horizon behind them; haze and airDensity thicken it. og.Fog, when enabled, is drawn in front of it as a medium of its own. Without og.PhysicalSky (a gradient, a colour or an environment map behind the scene) there is no air: og.Fog is the haze. RenderSettings.airStepScale sets its cost. With og.DayNight it also gives the cycle its sun colour, ambient light and fog colour; with og.Sky, og.Sky's sun, disc, stars, moon and brightness are drawn through the air; alone it draws towards the DirectionalLight drawn. Visual only: drawn from the tick.
#[og::resource]
pub struct PhysicalSky {
    /// Draw the sky by scattering.
    pub enabled: bool,
    /// How much haze the air holds, a multiplier on Earth's aerosols (1: a clear day; 0: pure air; 5 to 10: a hazy or smoggy day, a whiter sky and a wider glow round the sun).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(40)]
    #[og::tunable]
    pub haze: f32,
    /// A multiplier on the air's scattering (1: Earth; above 1 a deeper blue and redder sunsets, below 1 a thinner, darker sky).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub airDensity: f32,
    /// A multiplier on ozone's absorption, which keeps the sky blue overhead at twilight (0: none, the twilight sky turns grey and yellow).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub ozone: f32,
    /// The ground's colour as the air sees it from below: it lights the haze and the sky below the horizon.
    #[og::default(0.3, 0.3, 0.3)]
    pub groundAlbedo: Color,
    /// The height above sea level of the world's y 0 (the camera's height is added): from high up the sky darkens overhead and the sun stays up longer.
    #[og::min(0)]
    #[og::max(100000)]
    #[og::unit(m)]
    #[og::tunable]
    pub altitude: f32,
    /// The sky's light with the sun far below the horizon (airglow and starlight), so a night is dark blue rather than black and the land under it keeps a deep blue-grey ambient.
    #[og::default(0.0022, 0.0032, 0.0075)]
    pub night: Color,
}

/// The kind of cloud in one of og.Clouds' volumetric layers (low, middle): the shape its clouds take, whatever their cover. Any kind stands in either layer; the low ones belong low and the alto- kinds in the middle.
pub enum CloudKind {
    /// Fair-weather heaps on a flat base, their tops domes of billows, standing apart at a low cover; each lives some minutes (og.Clouds.lifetime).
    cumulus,
    /// Towering heaps kilometres tall, in turrets that rise and fall.
    congestus,
    /// A low sheet of rolls and patches with gaps between them: dark cores and light seams from below.
    stratocumulus,
    /// A flat, even sheet: a grey overcast, or a sea of cloud seen from above.
    stratus,
    /// A thick, dark, ragged deck that rain falls from, kilometres deep.
    nimbostratus,
    /// Storm towers through the whole layer, the strongest spreading into an anvil under its top, blown downwind: give the layer 8 to 12 km of thickness.
    cumulonimbus,
    /// Small cloudlets in rows and waves across the wind (a mackerel sky).
    altocumulus,
    /// A grey veil about a kilometre deep, the sun dim through it.
    altostratus,
}

/// A CloudKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = CloudKind)]
pub struct CloudKind;

/// The kind of cloud in og.Clouds' high sheet.
pub enum CirrusKind {
    /// Fibres drawn out along the wind.
    cirrus,
    /// An even veil, a halo round the sun 22 degrees out.
    cirrostratus,
    /// Small grains in rows across the wind.
    cirrocumulus,
}

/// A CirrusKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = CirrusKind)]
pub struct CirrusKind;

/// Volumetric clouds in layers over any background, including an authored LDR or HDR Environment: a low layer and a middle layer, each of a kind of cloud with a second kind taking a share of it in patches (cumulus towering here and there, a sheet closing in), and a high sheet of cirrus, cirrostratus (its 22-degree halo) or cirrocumulus. Each layer has its own cover, heights, wind and shear; they shade and shadow one another and the world. Heaps grow, stand and dissolve over lifetime; rain falls from a layer in shafts. The same march works above, inside or below them. Lit by the DirectionalLight (aim from og.load.environmentSun for an authored sky) and the environment's SH ambient; procedural skies keep their clear-sky lighting. og.Wind carries them, faster the higher they are, and og.Weather closes the low layer into nimbostratus and rain. Cover dims scene lighting. RenderSettings.cloudStepScale, cloudLayers and cloudDetail set their cost. Alone clouds bring the built-in sky. Visual only: the clock, the seed and these fields decide them.
#[og::resource]
pub struct Clouds {
    /// Draw the clouds.
    pub enabled: bool,
    /// The size of the largest cloud shapes: the cloud field repeats every four of it, a cumulus is a fifteenth of it to a sixth across and a storm's tower half of it.
    #[og::default(9000)]
    #[og::min(500)]
    #[og::max(200000)]
    #[og::unit(m)]
    #[og::tunable]
    pub scale: f32,
    /// Their albedo: white for fair-weather clouds, a grey for rain clouds.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// How deep fine noise erodes their surface (0: smooth lumps, 0.35: billows, 1: wispy).
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub detail: f32,
    /// How dark their shadows fall on the world, drifting with the clouds: 1 the shadows they cast, 0 none (the sun a little dimmer everywhere instead). They fall where the sun casts shadows, as dark as the cloud over them is thick, on a sun that dims as the cover closes into an overcast.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub shadows: f32,
    /// How long a heap lives, from forming to gone: each grows up, stands and dissolves at its own time, so the sky changes while its cover holds. 0: the clouds never change.
    #[og::default(900)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub lifetime: f32,
    /// Seed for the procedural cloud map, 3D billows and detail noise: changing it generates a distinct deterministic sky layout.
    #[og::default(1)]
    pub seed: u32,
    #[og::group("Low", "The low volumetric layer: cumulus, stratocumulus, stratus, rain and storm clouds.")]
    /// The low layer's kind of cloud.
    pub lowKind: CloudKind,
    /// A second kind that takes lowMix of the layer, in patches some kilometres across.
    #[og::default(congestus)]
    pub lowMixKind: CloudKind,
    /// How much of the layer lowMixKind takes (0: none, 1: all of it).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub lowMix: f32,
    /// How much of the sky the low layer covers: 0 none, 0.3 fair weather, 0.6 broken, 1 overcast.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub lowCoverage: f32,
    /// How thick a cloud's body is per metre, reached some tens of metres inside its surface (0.04: cumulus; 0.01: thin and translucent; 0.08: dense); each kind scales it.
    #[og::default(0.04)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::tunable]
    pub lowDensity: f32,
    /// The low layer's base, world y in metres; negative places it below the game's origin. With og.PhysicalSky, its altitude is the sea-level height of world y 0 for the clouds too.
    #[og::default(1500)]
    #[og::unit(m)]
    #[og::tunable]
    pub lowBase: f32,
    /// How tall the low layer's clouds may grow over its base: each kind stands as tall as it does (cumulus some 1.3 km, congestus 4, cumulonimbus 11), never past this, where a storm's tower spreads into its anvil. 0: no low layer.
    #[og::default(8000)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub lowThickness: f32,
    /// The low layer's own drift, x and z, added to og.Wind's (which carries it at twice its speed at the ground).
    #[og::unit(mps)]
    #[og::tunable]
    pub lowWind: Vector2,
    /// How far its clouds lean downwind per metre they rise: towers tilt and an anvil streams out ahead (0: upright).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub lowShear: f32,
    /// How much rain falls from its thickest clouds, in shafts slanted by its wind: a light rain evaporates on its way down (virga), a heavy one reaches the ground. og.Weather's rain and snow raise it.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub lowRain: f32,
    #[og::group("Middle", "The middle volumetric layer, standing over the low one's tops: altocumulus and altostratus.")]
    /// The middle layer's kind of cloud.
    #[og::default(altocumulus)]
    pub middleKind: CloudKind,
    /// A second kind that takes middleMix of the layer, in patches.
    #[og::default(altostratus)]
    pub middleMixKind: CloudKind,
    /// How much of the layer middleMixKind takes.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub middleMix: f32,
    /// How much of the sky the middle layer covers (0: no middle layer).
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub middleCoverage: f32,
    /// A cloud's density per metre, as lowDensity.
    #[og::default(0.03)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::tunable]
    pub middleDensity: f32,
    /// The middle layer's base, world y in metres (kept over the low layer's tallest tops).
    #[og::default(4500)]
    #[og::unit(m)]
    #[og::tunable]
    pub middleBase: f32,
    /// How tall the middle layer's clouds may grow over its base.
    #[og::default(1500)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub middleThickness: f32,
    /// The middle layer's own drift, x and z, added to og.Wind's (which carries it at three times its speed at the ground).
    #[og::unit(mps)]
    #[og::tunable]
    pub middleWind: Vector2,
    /// How far its clouds lean downwind per metre they rise.
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub middleShear: f32,
    /// How much rain falls from it where it is the lowest layer drawn.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub middleRain: f32,
    #[og::group("High", "The high sheet of ice cloud.")]
    /// The high sheet's kind of cloud.
    pub highKind: CirrusKind,
    /// A second kind that takes highMix of the sheet, in patches.
    #[og::default(cirrostratus)]
    pub highMixKind: CirrusKind,
    /// How much of the sheet highMixKind takes.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub highMix: f32,
    /// How much of the sky the high sheet covers (0: none).
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub highCoverage: f32,
    /// How opaque its thickest parts are (0 to 1).
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub highOpacity: f32,
    /// The high sheet's height, world y in metres (kept over the volumetric layers).
    #[og::default(9000)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub highAltitude: f32,
    /// The high sheet's own drift, x and z, added to og.Wind's (which carries it at five times its speed at the ground): its fibres run along it.
    #[og::unit(mps)]
    #[og::tunable]
    pub highWind: Vector2,
}

/// The aurora: curtains of light in the upper atmosphere raymarched in the procedural sky (after Lawlor and Genetti 2011), each a sheet of falling electrons along the auroral oval, folded by travelling waves and curled by a Kelvin-Helmholtz instability, glowing by height as the electrons' energy deposits (green oxygen near 114 km, a nitrogen border below, red oxygen above 200 km; Whiter et al. 2023). Emission only, under the clouds; invisible against a daylight sky. It follows the tick's clock. Drawn over the procedural sky. Visual only.
#[og::resource]
pub struct Aurora {
    /// Draw the aurora.
    pub enabled: bool,
    /// How bright the display is: 1 a bright display against a night sky, 0.3 a faint one.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::tunable]
    pub intensity: f32,
    /// 0 quiet, smooth arcs; 0.5 folding, rayed curtains; 1 a substorm's breakup, curled and fragmented, moving fast.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub activity: f32,
    /// How many arcs, one behind another.
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(6)]
    pub curtains: u32,
    /// The heading the arcs lie at from the world's origin: about +Y from +Z towards +X (as og.DayNight's azimuth), so 180 puts them towards -Z.
    #[og::default(180)]
    #[og::unit(deg)]
    #[og::tunable]
    pub direction: f32,
    /// How far the first arc is from the world's origin over the ground (0: overhead).
    #[og::default(150000)]
    #[og::min(0)]
    #[og::max(1500000)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The distance between successive arcs.
    #[og::default(70000)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub spread: f32,
    /// The falling electrons' characteristic energy in keV: about 2 for a typical display; under 1 a high, red-topped aurora; over 5 a low one with a pink-violet lower border.
    #[og::default(2)]
    #[og::min(0.3)]
    #[og::max(20)]
    #[og::tunable]
    pub energy: f32,
    /// How fast the folds travel and the rays drift (1: as observed).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::tunable]
    pub speed: f32,
    /// The display's seed: its curtains' shapes and their curls.
    pub seed: u32,
    /// The oxygen green line's colour (557.7 nm): by default its spectral colour, a yellow-green; a camera's photograph renders it bluer (0.1 1 0.55).
    #[og::default(0.29, 1, 0)]
    pub greenColor: Color,
    /// The oxygen red line's colour (630.0 nm), of the high tops.
    #[og::default(1, 0, 0.06)]
    pub redColor: Color,
    /// The nitrogen bands' colour (427.8 nm and the red first positive band), of the lower border: violet to pink.
    #[og::default(0.57, 0, 1)]
    pub nitrogenColor: Color,
}

/// The weather's effect on the world, simulated in the tick from og.Weather so gameplay can read it: how wet the ground is, how much standing water, snow and dust lie on it, and the lightning strikes, drawn from a stream forked from og.Rng (`fork("og.weather")`) and kept here, so replays, restores and every host strike alike. Registered the first time a game names it: a world that never does keeps its type table and hash. The renderer draws the same values on every lit surface (StandardMaterialDesc.weathering opts a material out); rendering never writes it.
#[og::resource]
pub struct WeatherState {
    #[og::group("Wetness")]
    /// Seconds of rain at intensity 1 to soak dry ground (wetness 0 to 1).
    #[og::default(60)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub soakTime: f32,
    /// Seconds for soaked ground to dry once the rain stops.
    #[og::default(300)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub dryTime: f32,
    /// Seconds of rain at intensity 1 on soaked ground to fill the puddles (puddles 0 to 1).
    #[og::default(120)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub puddleTime: f32,
    /// Seconds for full puddles to drain once the rain stops.
    #[og::default(600)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub drainTime: f32,
    /// The most the puddles fill: steady rain fills them to here and no further, the ground draining what more falls (a street holds water in its joints and hollows, never one sheet). Set below the fill, they drain down to it at drainTime's rate. 1: until full.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub puddleLimit: f32,
    #[og::group("Snow")]
    /// How much snow settles per minute of snowfall at intensity 1.
    #[og::default(0.01)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub snowfall: f32,
    /// How much snow melts per minute when none falls (three times as fast in rain).
    #[og::default(0.004)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub melt: f32,
    /// The snow depth at which it covers everything that can hold it (the renderer's full cover).
    #[og::default(0.08)]
    #[og::min(0.001)]
    #[og::unit(m)]
    #[og::tunable]
    pub snowCover: f32,
    #[og::group("Dust")]
    /// Seconds of a dust storm at intensity 1 to cover what faces up with dust and sand (dust 0 to 1). It stays when the storm ends; rain washes it off.
    #[og::default(600)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub dustTime: f32,
    /// Seconds of rain at intensity 1 to wash full dust off.
    #[og::default(90)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub washTime: f32,
    /// The colour of the settled dust and sand (linear): pale ochre by default; a red desert's or a grey quarry's.
    #[og::default(0.62, 0.5, 0.36)]
    pub dustColor: Color,
    #[og::group("Lightning")]
    /// Lightning strikes per minute on average, at random ticks (0: none), whatever the kind of weather.
    #[og::min(0)]
    #[og::max(600)]
    #[og::tunable]
    pub lightning: f32,
    /// The centre of the area strikes land in (its y is the ground's height there).
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub lightningCenter: Vector3,
    /// The radius of that area: strikes land evenly over the disc.
    #[og::default(300)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub lightningRadius: f32,
    #[og::group("Shelter")]
    /// The side of the square around the camera in which roofs, overhangs and canopies keep what is under them dry and free of snow, with a soft edge at the drip line; past it every surface is open to the sky. 0: nothing shelters. Drawn only: the tick's wetness, puddles and snowDepth are the open ground's.
    #[og::default(64)]
    #[og::min(0)]
    #[og::max(1024)]
    #[og::unit(m)]
    #[og::tunable]
    pub shelterSize: f32,
    #[og::group("State", "Written by og.weather; read them, never write them.")]
    /// How wet the ground is, 0 dry to 1 soaked (written by og.weather).
    #[og::unit(ratio)]
    #[og::readonly]
    pub wetness: f32,
    /// How far standing water has spread, 0 none to 1 (written by og.weather).
    #[og::unit(ratio)]
    #[og::readonly]
    pub puddles: f32,
    /// How much dust and sand has settled, 0 none to 1 covering what faces up (written by og.weather).
    #[og::unit(ratio)]
    #[og::readonly]
    pub dust: f32,
    /// The depth of lying snow (written by og.weather). The drawn terrain rises by it on level ground, up to 10 cm, once the cover has built up; only drawn: collision, og.terrain.sample, picking and what stands on the ground keep the terrain's own height.
    #[og::unit(m)]
    #[og::readonly]
    pub snowDepth: f32,
    /// Lightning strikes so far (written by og.weather).
    #[og::readonly]
    pub strikes: u32,
    /// The tick of the latest strike (0 before the first; written by og.weather).
    #[og::readonly]
    pub lastStrike: u32,
    /// Where the latest strike landed (written by og.weather).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub strikePosition: Vector3,
    /// The lightning's random state, forked from og.Rng the first tick (written by og.weather).
    #[og::readonly]
    pub stream: u32,
}

/// Lightning struck, in the tick og.weather drew it (og.WeatherState.lightning): read in the systems after og.weather that tick, or the next tick's first.
#[og::event]
pub struct LightningStrike {
    /// Where it landed: in the disc of og.WeatherState.lightningRadius around lightningCenter, at its height.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub position: Vector3,
    /// Which strike it is, counting from 1 (og.WeatherState.strikes after it).
    pub strike: u32,
}

/// A weather preset around the camera: particles (rain, snow, dust), its fog (unless og.Fog is enabled, which takes precedence), the cloud cover rain and snow fall from (og.Clouds' low layer closed to it and turned towards dark nimbostratus with its base lowered and rain shafts under it, the middle layer to altostratus; or a deck of the weather's own under a procedural sky) and the light under it, dimmed once. og.WeatherState.lightning builds cumulonimbus towers into the low layer. Particles are simulated by the renderer from the tick, so they look the same on every run; they never touch the simulation.
#[og::resource]
pub struct Weather {
    /// WEATHER_NONE 0, WEATHER_RAIN 1, WEATHER_SNOW 2, WEATHER_DUST 3, WEATHER_MIST 4.
    #[og::min(0)]
    #[og::max(4)]
    #[og::label("Kind")]
    pub kind: u32,
    /// How heavy: the share of the particles born, the fog, the cover and the dimming. The weather drawn follows it over `change`, keeping the particles in the air.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub intensity: f32,
    /// How long the weather takes to follow a change of kind or intensity: the drawn intensity moves by 1 in this many seconds, a new kind building as the one before thins out. The first tick takes the weather as it is; 0 switches at once.
    #[og::default(20)]
    #[og::min(0)]
    #[og::max(600)]
    #[og::unit(s)]
    #[og::tunable]
    pub change: f32,
    /// The kind drawn now, which follows `kind` (written by the tick).
    #[og::readonly]
    pub drawnKind: u32,
    /// The intensity drawn now, which follows `intensity` over `change`; -1 before the first tick (written by the tick).
    #[og::default(-1)]
    #[og::readonly]
    pub drawnIntensity: f32,
    /// The kind thinning out after a switch, 0 when none is (written by the tick).
    #[og::readonly]
    pub fadingKind: u32,
    /// How much of fadingKind is still drawn (written by the tick).
    #[og::readonly]
    pub fadingIntensity: f32,
    /// Seconds the faded kind's last particles still fall once fadingIntensity reaches 0 (written by the tick).
    #[og::unit(s)]
    #[og::readonly]
    pub settling: f32,
    /// A wind of the weather's own on the particles, added to og.Wind's.
    #[og::unit(mps)]
    #[og::tunable]
    pub wind: Vector3,
    /// The size of the region around the camera the particles fill. Rain's streaks fill at most its nearest 10 m: farther drops are thinner than a pixel, and its fog draws them.
    #[og::default(18)]
    #[og::min(1)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// Multiplies the particles' colour.
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// How much of the preset's cloud cover and dimming of the sunlight applies.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub dim: f32,
    /// With an orthographic camera (2D), the sprite layer the particles draw in.
    #[og::default(50)]
    pub layer: i32,
}

/// The world's wind: where the air moves and how fast. Everything in the air moves in it and adds its own `wind`: vegetation leans downwind and sways in gusts (og.GroundCover, trees, og.Model with a sway: 0.05 of its height per m/s), og.Clouds drift, og.Weather slants, and the tick pushes og.Rope, og.Cloth, og.Garment and bodies with RigidBody.airDrag. Material shader hooks read it as `h.wind` (xyz where it blows, w the lean). Where RenderCapabilities.compute allows, vegetation reads one simulated field that carries og.WindMotor pushes. An og.Sea whose wind is 0 0 is raised by it, and an og.Lake's and og.River's ripples follow it.
#[og::resource]
#[og::split(render3d)]
pub struct Wind {
    /// Where the wind blows: its horizontal part, normalised.
    #[og::default(1, 0, 0)]
    #[og::tunable]
    pub direction: Vector3,
    /// How fast the air moves, and the gusts travel downwind (3: a light breeze, 8: fresh, branches move; 20: a gale); 0 is still.
    #[og::min(0)]
    #[og::max(50)]
    #[og::unit(mps)]
    #[og::tunable]
    pub speed: f32,
    /// How much the lean varies in the gusts: 0 a steady lean, 1 from upright to twice the mean.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub gust: f32,
    /// How much the wind swirls on its own between the gusts, where the renderer simulates it (RenderCapabilities.compute): 0 the gusts alone, 1 eddies as strong as the wind.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub turbulence: f32,
    /// How large the gust patches are.
    #[og::default(14)]
    #[og::min(1)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub gustSize: f32,
}

/// How an og.WindMotor pushes the wind.
pub enum WindMotorKind {
    /// Outward from its centre: a blast, a landing, a horse's hooves.
    omni,
    /// Along the entity's -Z, as a light shines (vegetation takes the horizontal part): a fan, an updraft, a rotor's downwash leaning the grass one way.
    directional,
    /// Around its centre, counter-clockwise seen from above (in 2D, about z): a whirlwind, a spell.
    vortex,
}

/// A WindMotorKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = WindMotorKind)]
pub struct WindMotorKind;

/// A local push on the air at the entity's position, away from it (omni), along it (directional) or around it (vortex), fading to nothing at `radius`. Needs no og.Wind. In the tick it blows every og.Rope, og.Cloth and og.Garment hanging in its reach and carries a body with RigidBody.airDrag, the same on every run. Vegetation leans in it where the renderer simulates the wind (RenderCapabilities.compute; the 16 nearest the camera act), and the field carries the push on after the motor stops.
#[og::component]
#[og::split(render3d)]
pub struct WindMotor {
    /// How it pushes.
    pub kind: WindMotorKind,
    /// How far it reaches.
    #[og::default(6)]
    #[og::min(0)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// Its push at its centre, as a wind speed: vegetation leans by 0.05 of its height per m/s of it, as in og.Wind.
    #[og::default(10)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(mps)]
    #[og::tunable]
    pub strength: f32,
}

/// The DayNight clock at the current tick, in hours from 0 to 24 (its start when the cycle is off): start plus og.Time.elapsed times speed, in f64, so it compares exactly with an hour a game keeps in a JavaScript number. For lamps that light at dusk and shops that close at night. Inside a system, declare og.DayNight among its reads: undeclared, the read is refused, logged once, and answers NaN.
pub fn timeOfDay(
    /// The world.
    world: World,
) -> f64 {
}

/// The time of year now (og.atmosphere.season): the date, the sun's day and the climate's facts for it, each a function of og.Season's fields and the tick.
pub struct SeasonInfo {
    /// The date drawn and read: days from New Year's midnight, 0 to 365 (og.Season.day: the calendar's date, or on its way there after a jump).
    pub day: f32,
    /// The local season, from 0 up to 4 and never 4: its whole part is the season (0 spring, 1 summer, 2 autumn, 3 winter, each from its equinox or solstice, in either hemisphere), its fraction how far through it.
    pub season: f32,
    /// How far north of the equator the sun stands overhead: +23.4 at the northern summer solstice, 0 at the equinoxes.
    #[og::unit(deg)]
    pub declination: f32,
    /// The hour of solar time the sun rises, as og.atmosphere.timeOfDay counts hours (0 where it does not set that day, 12 where it does not rise).
    pub sunrise: f32,
    /// The hour of solar time the sun sets (24 where it does not set that day, 12 where it does not rise).
    pub sunset: f32,
    /// Hours from sunrise to sunset, 0 to 24.
    pub dayLength: f32,
    /// The air's temperature now, in °C: the season's with the day's swing at og.DayNight's hour (the day's mean without an enabled og.DayNight).
    pub temperature: f32,
    /// How far deciduous leaves have opened: 0 at the bud, 1 in full leaf and through autumn until the next bud.
    #[og::unit(ratio)]
    pub leafOut: f32,
    /// How far they have turned to their autumn colour.
    #[og::unit(ratio)]
    pub leafTurn: f32,
    /// The share of them that has fallen: a tree carries leafOut times (1 - leafFall) of its leaves.
    #[og::unit(ratio)]
    pub leafFall: f32,
    /// How far the grass has grown, 0 dormant in the cold to 1 full grown.
    #[og::unit(ratio)]
    pub grassGrowth: f32,
}

/// The time of year at the current tick, from og.Season: its defaults in a world that has none, the date at its start while it is disabled. For lamps that light at sunset, snow that should fall instead of rain, crops and festivals. Inside a system, declare og.Season among its reads, and og.DayNight for the hour's temperature: an undeclared one is refused and logged once, and the answer is then og.Season's defaults, or the day's mean temperature.
pub fn season(
    /// The world.
    world: World,
) -> SeasonInfo {
}
