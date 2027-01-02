//! Fog, the sky, the day-night cycle, weather, the wind that sways vegetation and water, declared as resources and components (the E5 round). Everything is off by default: a world that sets none of them draws exactly as before.
//! The day-night clock is a function of the tick (DayNight.start plus the simulated time times speed), so it is the same on every run and after a restore; rendering reads the world and never writes it.
#![og::module(atmosphere, core(Fog, Sky, DayNight, Season))]

/// og.Season.start: the northern spring equinox, about 20 March (the autumn equinox south of the equator).
pub const SEASON_SPRING: u32 = 79;

/// og.Season.start: the northern summer solstice, about 21 June (the winter solstice south of the equator).
pub const SEASON_SUMMER: u32 = 172;

/// og.Season.start: the northern autumn equinox, about 23 September (the spring equinox south of the equator).
pub const SEASON_AUTUMN: u32 = 265;

/// og.Season.start: the northern winter solstice, about 21 December (the summer solstice south of the equator).
pub const SEASON_WINTER: u32 = 355;

/// Distance and height fog over the 3D scene and world sprites: a scattering medium lit by the scene's light (the sun through its shadows and the clouds, the sky, and where the device draws volumetric fog the point, spot and rect lights), in front of og.PhysicalSky's air when there is one (the air has its own aerial perspective: fog is for what the sky's air is not, mist, smoke, a storm's murk). Its colour is an albedo, so it is as bright as the light it stands in: pale grey under an overcast, dark at night, glowing round a street lamp. Distance fog, measured from the camera, thickens exponentially by density per metre past start and, when end > start, also by a linear ramp from start to full fog at end; the two apply together, and density defaults to 0.02, so setting only end still adds exponential fog (set density 0 for the ramp alone). Height fog is densest below height and thins by falloff per metre above it. og.Weather's fog adds to it as one medium. Where the device draws volumetric fog (RenderSettings.quality), the fog shows light shafts and the local lights as far as the sun casts shadows (DirectionalLight.shadowDistance; 48 m under a sun without shadows); past that it is lit in closed form by the unshadowed sun and the sky. The overlay is never fogged.
#[og::resource]
pub struct Fog {
    /// Draw the fog.
    pub enabled: bool,
    /// Its scattering albedo (linear): what share of the light it takes it sends on, per colour (0.9: mist of water droplets; a smoke's lower).
    #[og::default(0.9, 0.92, 0.95)]
    pub color: Color,
    /// Exponential distance fog per metre past start, with or without end's ramp (0: none). 3 / density is the distance a dark object fades to 5% of its contrast.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub density: f32,
    /// The distance from the camera where distance fog starts. Height fog and FogVolume are independent of start.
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
    /// The most the global distance and height fog together hide. Does not limit independent FogVolume media.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub maxOpacity: f32,
    /// How much fog covers the sky and clouds high up (0: a clear sky; 1: as much as land 5 km away). -1: as much as a fog lying 150 m deep does, so haze over a far view leaves the sky blue (density 0.0007: 10%) and a thick fog hides it (0.02: 95%). Towards the horizon the share closes to all of the fog, as over the farthest land and sea, unless it is 0. Below a cumulus base, or without cumulus, the lower sky stands for distant land and takes land fog. Above a cumulus base it is cloud sea and keeps this share.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub sky: f32,
    /// A multiplier on color: 0 only absorbs, 1 scatters by its albedo, above 1 brightens for effect.
    #[og::default(1)]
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
    /// How unevenly it lies: 0 an even fog, 1 banks several times as dense as the clear air between them, the same fog on the whole. The wind carries them: og.Wind along its way, its gusts and eddies and every og.WindMotor off it (a blast opens a hole, a rotor stirs them). Where the device draws volumetric fog, as far as it draws it.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub patches: f32,
    /// How large the patches are.
    #[og::default(40)]
    #[og::min(1)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub patchSize: f32,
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

/// The sky: Earth's air by default, sunlight and moonlight scattered by it (Rayleigh) and its haze (Mie), with ozone, in a spherical atmosphere with multiple scattering (Hillaire 2020), the sun, the moon by its phase and the stars behind it. It is the 3D world's sky whatever the game sets (a world that never names it has these defaults): drawn behind the scene where nothing else is (RenderSettings.sky; an og.Environment with background is the sky instead, and a Camera.background colour hides it), lighting it through the image-based light, and between a perspective camera and everything it draws (aerial perspective: far land and sea dim and take the sky's light, bluer by day, redder towards a low sun, dark at night, under clouds as grey as the sky under them). The sun is the og.DirectionalLight drawn (its direction, its intensity a multiplier on the real sun's light, its colour a tint above the air): its colour and strength on the land are the sky's, after crossing the air, and so is the disc the sky draws, as wide as its angularRadius. The moon stands opposite it (or towards moonDirection) and takes over the light once the sun has set. og.DayNight moves the sun with the clock. A stylised sky changes the air, not a gradient: airColor tints its scattering (a green or a violet sky), haze whitens it, airDensity 0 leaves a black sky with the sun alone. RenderSettings.airStepScale sets its cost. Visual only: drawn from the tick.
#[og::resource]
pub struct Sky {
    /// How much haze the air holds, a multiplier on Earth's aerosols (1: a clear day; 0: pure air; 5 to 10: a hazy or smoggy day, a whiter sky and a wider glow round the sun).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(40)]
    #[og::tunable]
    pub haze: f32,
    /// A multiplier on the air's scattering (1: Earth; above 1 a deeper blue and redder sunsets, below 1 a thinner, darker sky; 0 none: a black sky).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub airDensity: f32,
    /// The air's scattering per colour relative to Earth's (white): a planet's sky of another colour, scattered as the air's blue is (its sunsets the colour it lets through).
    #[og::default(1, 1, 1)]
    pub airColor: Color,
    /// A multiplier on ozone's absorption, which keeps the sky blue overhead at twilight (0: none, the twilight sky turns grey and yellow).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub ozone: f32,
    /// The land's albedo far off, as the air sees it from below: the ground the sky draws under the horizon (in patches of field and wood about it) and the light it sends back up into the haze.
    #[og::default(0.2, 0.2, 0.17)]
    pub groundAlbedo: Color,
    /// The height above sea level of the world's y 0 (the camera's height is added): from high up the sky darkens overhead and the sun stays up longer.
    #[og::min(0)]
    #[og::max(100000)]
    #[og::unit(m)]
    #[og::tunable]
    pub altitude: f32,
    /// The moon disc's angular radius (0: no moon, and no moonlight). 0.26 is the real moon's.
    #[og::default(0.26)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(deg)]
    #[og::tunable]
    pub moonSize: f32,
    /// How much of the moon is lit: 0 new, 0.25 the first quarter (its right half), 0.5 full, 0.75 the last quarter (its left half). The moonlight follows it: a quarter moon gives about 0.38 of the full moon's light, a new moon none (Jensen et al. 2001).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub moonPhase: f32,
    /// Towards the moon; zero puts it opposite the sun, so it rises as the sun sets.
    pub moonDirection: Vector3,
    /// The stars' brightness where the sky is dark (0: none, 1: a clear night's).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub stars: f32,
}

/// A day-night cycle: the clock moves og.Sky's sun (the og.DirectionalLight drawn, or the renderer's default sun) along its path, and the sky, its light and the moon opposite follow it: the sun's colour and strength through the air, the twilight, the moon and the stars, all og.Sky's. The clock is start plus the simulated seconds times speed, wrapped to 24 hours; the sky, its LUT and the light share that frame's time. The drive happens as the frame is drawn and never writes the world: the DirectionalLight keeps the transform it was given; the probe's `get` answers what is drawn. Under an og.Environment drawn as the background (a photographed sky) the clock turns its sun alone: blend to an evening map with og.Environment.blendTo for the day's colours.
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
}

/// The lights in the windows at night: every building of a file.buildings, file.district or file.place (cooked since this exists) has a light on in some of its rooms while the sun is down, warm or cool by room, some behind drawn curtains. A world that never names it has these defaults; `enabled` false keeps every window dark. A building og.Residents live or work in (the Spot.building of their home and work, its entity's name) is lit while somebody is in and awake, and dark once they are all out or in bed. One nobody is registered in is lit until its people would sleep. The hour is og.DayNight's, and 21 where none runs; the sun is og.DayNight's, else the og.DirectionalLight drawn, whose windows are dark while it stands above the horizon. They are drawn on the glass and light nothing round them: put an og.PointLight where one should. They look alike under any auto exposure, and no moonlight on the glass pales them. A model of the game's own has them by `windowRooms` in its glass (`og api ogMaterial`). Visual only: drawn from the world, never written to it.
#[og::aliases("lit windows at night, window glow, house lights, city lights, night town, emissive windows, lights go out at bedtime, abandoned village dark windows, room lights, window lights on when home")]
#[og::resource]
pub struct WindowLight {
    /// Light them.
    #[og::default(true)]
    pub enabled: bool,
    /// The lamps' colour (linear); a room is a little warmer or cooler.
    #[og::default(1, 0.49, 0.15)]
    pub color: Color,
    /// How bright a pane is, the same on the screen at any exposure.
    #[og::default(1.4)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::tunable]
    pub brightness: f32,
    /// The share of a building's rooms with a light on. 0: a building no og.Resident lives or works in stays dark, as in an abandoned village, and one with somebody in has their own rooms lit alone.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub share: f32,
    /// The hour people go to bed around, each up to an hour earlier or later.
    #[og::default(23)]
    #[og::min(0)]
    #[og::max(24)]
    #[og::tunable]
    pub sleep: f32,
    /// The hour they get up around, each up to 45 minutes earlier or later.
    #[og::default(6.5)]
    #[og::min(0)]
    #[og::max(24)]
    #[og::tunable]
    pub wake: f32,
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

/// A kind of cloud for one of og.Clouds' volumetric layers (low, middle): the shape its clouds take, whatever their cover. Each is a preset of og.CloudForm's numbers (og.atmosphere.cloudForm reads them); a layer takes an og.CloudForm entity in a kind's place. Any kind stands in either layer; the low ones belong low and the alto- kinds in the middle.
pub enum CloudKind {
    /// Fair-weather heaps on a level, billowed base, their tops domes of billows, standing apart at a low cover; each lives some minutes (og.Clouds.lifetime).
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

/// A kind of cloud for og.Clouds' high sheet: a preset of og.CirrusForm's numbers (og.atmosphere.cirrusForm reads them); the sheet takes an og.CirrusForm entity in a kind's place.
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

/// The form of the clouds in one of og.Clouds' volumetric layers, in numbers, on an entity of its own: the shape its clouds take, whatever their cover. og.Clouds.lowForm, lowMixForm, middleForm and middleMixForm take the entity in place of a CloudKind, and og.WeatherForm's deckForm, veilForm and towersForm likewise. Its defaults are cumulus; og.atmosphere.cloudForm gives any kind's numbers to start from. Change a field and the sky follows. Read by the renderer alone. Registered the first time a game names it: a world that never does keeps its type table and hash.
#[og::aliases("custom cloud type, cloud shape parameters, retune a cloud, new kind of cloud")]
#[og::component]
pub struct CloudForm {
    #[og::group("Profile", "How a cloud of it stands over the layer's base.")]
    /// Its base over the layer's.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub lift: f32,
    /// The tallest its clouds stand, never past the layer's top (cumulus 1200, congestus 4000, stratus 450, nimbostratus 3000, cumulonimbus 11000).
    #[og::default(1200)]
    #[og::min(1)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// How much a heap's vigour sets its height: 0 all as tall, 1 from a quarter of `height` to all of it.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub vigour: f32,
    /// The share of its height over which its base becomes whole: a cumulus's 0.25, a tower's 0.07, a sheet's ragged one 0.4.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub foot: f32,
    /// The power its top rounds off by: 2 a dome, more a tower with a flat top, 1 a sheet.
    #[og::default(1.8)]
    #[og::min(0.25)]
    #[og::max(8)]
    #[og::tunable]
    pub crown: f32,
    /// The share of its height where it is widest.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub girth: f32,
    /// How much it narrows from there down to its base.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub taper: f32,
    /// How far a tower spreads into an anvil under the layer's top, in halves of og.Clouds.scale (0: none; cumulonimbus 1.4). A form with an anvil stands its towers on the storm cells, some 12 km apart.
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub anvil: f32,
    #[og::group("Placing", "The weights of the fields that place it over the sky; their sum's share is each one's.")]
    /// The broad decks: sheets tens of kilometres across (stratus, nimbostratus).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub decks: f32,
    /// The heaps, a fifteenth of og.Clouds.scale to a sixth across (cumulus).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub heaps: f32,
    /// The rolls and patches with gaps between them (stratocumulus).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub rolls: f32,
    /// The great heaps, half of og.Clouds.scale across (congestus; with an anvil, the storm cells).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub towers: f32,
    #[og::group("Surface")]
    /// How much of the field its side takes from its edge to its core: low a hard-sided heap, high a soft one.
    #[og::default(0.8)]
    #[og::min(0.01)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub edge: f32,
    /// How deep the billows erode it (og.Clouds.detail scales it).
    #[og::default(0.9)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub billows: f32,
    /// Its density, a multiplier on the layer's (a storm tower's 1.4, a veil's 0.45).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub density: f32,
    /// The billows' frequency, a multiplier on og.Clouds.scale's: a power of two (0.5, 1, 2), so the noise repeats with the field.
    #[og::default(2)]
    #[og::min(0.25)]
    #[og::max(8)]
    pub billowFrequency: f32,
    /// How wispy its base is.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub wisps: f32,
    /// How much its billows are drawn into bands across the wind.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub waves: f32,
    /// The weight of the small cells: altocumulus' cloudlets.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub cloudlets: f32,
    /// How much its heaps live and die over og.Clouds.lifetime.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub life: f32,
}

/// The form of the cloud in og.Clouds' high sheet, in numbers, on an entity of its own: og.Clouds.highForm and highMixForm take the entity in place of a CirrusKind. Its defaults are cirrus; og.atmosphere.cirrusForm gives any kind's numbers. Read by the renderer alone. Registered the first time a game names it: a world that never does keeps its type table and hash.
#[og::component]
pub struct CirrusForm {
    /// The weight of fibres drawn out along the wind (cirrus).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub fibres: f32,
    /// The weight of an even veil (cirrostratus).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub veil: f32,
    /// The weight of small grains in rows across the wind (cirrocumulus).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub ripples: f32,
    /// How bright its ice's halo stands round the sun, 22 degrees out (0: none, 1: cirrostratus').
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub halo: f32,
}

/// Volumetric clouds in layers over any background, including an authored LDR or HDR Environment: a low layer and a middle layer, each of a kind of cloud with a second kind taking a share of it in patches (cumulus towering here and there, a sheet closing in), and a high sheet of cirrus, cirrostratus (its 22-degree halo) or cirrocumulus. A kind is a preset: each takes a form of the game's own in its place (an og.CloudForm or og.CirrusForm entity). Each layer has its own cover, heights, wind and shear; they shade and shadow one another and the world. Heaps grow, stand and dissolve over lifetime; rain falls from a layer in shafts. The same march works above, inside or below them. Lit by og.Sky's sun and moon (under an environment map, the DirectionalLight: aim it with og.load.environmentSun) and the clear sky's light. og.Wind carries them, faster the higher they are, and og.Weather closes the low layer into nimbostratus and rain. Cover dims scene lighting. RenderSettings.cloudStepScale, cloudLayers, cloudDetail and cloudTexel set their cost. Over a plain colour background (RenderSettings.sky off) they bring og.Sky with them. A 3D world that never names og.Clouds has fair-weather ones at these defaults wherever og.Sky is drawn: in the sky alone, neither shading nor dimming the world until og.Weather closes them, and dissolving as the sun sets, gone at 6 degrees under the horizon. An environment map, a plain colour background, a 2D world and one og.Stylise or og.MaterialStyle restyles have none until a game names them; og.MaterialStyle.toon has fewer, broader and softer ones. Visual only: the clock, the seed and these fields decide them.
#[og::resource]
pub struct Clouds {
    /// Draw the clouds. False: a clear sky, but for what og.Weather closes over it.
    #[og::default(true)]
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
    /// How dark their shadows fall on the world, drifting with the clouds: 1 the shadows they cast, 0 none (the sun a little dimmer everywhere instead). They fall where the sun casts shadows, as dark as the cloud over them is thick, on a sun that dims as the cover closes into an overcast. Under og.Sky they fall on the air too: the air in their shadows is dark and the air in their gaps lit, shafts fanning from the sun (RenderSettings.skyQuality).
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
    /// An entity with an og.CloudForm: its form of cloud in place of lowKind (0: lowKind's).
    pub lowForm: Entity,
    /// A second kind that takes lowMix of the layer, in patches some kilometres across.
    #[og::default(congestus)]
    pub lowMixKind: CloudKind,
    /// An entity with an og.CloudForm: its form of cloud in place of lowMixKind (0: lowMixKind's).
    pub lowMixForm: Entity,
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
    /// The low layer's base, world y in metres; negative places it below the game's origin. og.Sky's altitude is the sea-level height of world y 0 for the clouds too.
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
    /// An entity with an og.CloudForm: its form of cloud in place of middleKind (0: middleKind's).
    pub middleForm: Entity,
    /// A second kind that takes middleMix of the layer, in patches.
    #[og::default(altostratus)]
    pub middleMixKind: CloudKind,
    /// An entity with an og.CloudForm: its form of cloud in place of middleMixKind (0: middleMixKind's).
    pub middleMixForm: Entity,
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
    /// An entity with an og.CirrusForm: its form of cloud in place of highKind (0: highKind's).
    pub highForm: Entity,
    /// A second kind that takes highMix of the sheet, in patches.
    #[og::default(cirrostratus)]
    pub highMixKind: CirrusKind,
    /// An entity with an og.CirrusForm: its form of cloud in place of highMixKind (0: highMixKind's).
    pub highMixForm: Entity,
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

/// The aurora: curtains of light in the upper atmosphere raymarched in og.Sky (after Lawlor and Genetti 2011), each a sheet of falling electrons along the auroral oval, folded by travelling waves and curled by a Kelvin-Helmholtz instability, glowing by height as the electrons' energy deposits (green oxygen near 114 km, a nitrogen border below, red oxygen above 200 km; Whiter et al. 2023). Emission only, under the clouds; invisible against a daylight sky. It follows the tick's clock. Drawn in og.Sky, not over an environment map. Visual only.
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

/// The weather's effect on the world, simulated in the tick from og.Weather's drawn weather so gameplay can read it: how wet the ground is, how much standing water, snow and dust lie on it (each rate here for a moderate rain of 4 mm an hour, a snowfall of 1 mm of water an hour and dust a kilometre thick, and scaled by how hard it rains, snows and blows), and where og.Weather's lightning strikes, drawn from a stream forked from og.Rng (`fork("og.weather")`) and kept here, so replays, restores and every host strike alike. A 3D world has it from the first tick its weather rains, snows, blows dust or strikes, at these defaults (og.Weather.settles false: only once a game names it; a 2D world and one that og.Stylise or og.MaterialStyle restyles too), and any world from when a game names it; until then a world keeps its type table and hash. The renderer draws the same values on every lit surface (StandardMaterialDesc.weathering opts a material out); rendering never writes it.
#[og::resource]
pub struct WeatherState {
    #[og::group("Wetness")]
    /// Seconds of a moderate rain (4 mm an hour) to soak dry ground (wetness 0 to 1).
    #[og::default(60)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub soakTime: f32,
    /// Seconds for soaked ground to dry once the rain stops, and for the banks and shores that water stood on to dry once it has fallen.
    #[og::default(300)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub dryTime: f32,
    /// Seconds of a moderate rain on soaked ground to fill the puddles (puddles 0 to 1).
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
    /// How much snow settles per minute of a snowfall of 1 mm of water an hour.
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
    /// Seconds of blowing dust a kilometre thick (og.Weather dust at 2 km settles half as fast, a sandstorm at 200 m four times) to cover what faces up with dust and sand (dust 0 to 1). It stays when the storm ends; rain washes it off.
    #[og::default(600)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub dustTime: f32,
    /// Seconds of a moderate rain to wash full dust off.
    #[og::default(90)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub washTime: f32,
    /// The colour of the settled dust and sand, and of what wheels raise off dry ground (linear): pale ochre by default; a red desert's or a grey quarry's.
    #[og::default(0.62, 0.5, 0.36)]
    pub dustColor: Color,
    #[og::group("Lightning")]
    /// The centre of the area og.Weather's lightning lands in (its y is the ground's height there).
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
    /// The side of the detailed shelter square around the camera. Roofs, overhangs and canopies still shelter rain and surface deposits in a coarser square four times as wide, fading to open sky at its edge. Rain sways about its mean fall, the more the stronger the wind, so the ground past a signboard or a pole is wet and the ground under an eave deeper than the rain sways is dry, with an edge the softer the higher the eave. 0: nothing shelters. A world without og.WeatherState shelters rain and snow at the default while they fall. Drawn only: the tick's wetness, puddles and snowDepth are the open ground's, and og.atmosphere.exposureAt answers how far one point is.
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

/// What the weather and the water leave on this entity, a character or a thing that moves, and it carries away with it: wet, snow, dust and mud. Written each tick by og.weathered, drawn on its model and on its children's, and there for gameplay to read (a soaked coat is cold, a snowed-on hat drips indoors). What falls reaches it as far as it stands open to it (og.atmosphere.exposureAt, its own colliders left out, asked once a second while anything falls). Rain soaks all of it, and washes off dust and snow; water it stands in soaks it up to the line it reached, and washes it (asked four times a second). Snow lies on what faces up, melts by the air's temperature (og.Season's; without one 0 °C while it snows, 10 °C otherwise) and its own `warmth`, wetting it, and is shaken off as it runs. Dust settles while it blows, less under a roof. Mud is thrown up from the ground `mudTag` names, dries paler and stays until water or rain washes it off, three times as slowly as dust. On an og.Vehicle what its wheels throw, mud, dust and powder alike, lies where they throw it: thickest over and behind the wheel arches, on the sills and low on the tail, thin on the nose, the roof and the upper flanks; dust and snow that fall from the sky lie on what faces up. Skin, clothes (og.Garment too), rigid parts, coats of hair (og.groom) and an og.Cloth show it; a crowd's copies and a static mesh do not. Wet hair hangs heavier and gathers into locks, each hair as wet as where it grows, and a soaked og.Cloth weighs twice its density: the same wind lifts it less. A model without it, or a parent with it, shows og.WeatherState's ground wherever the sky reaches it. What carries it draws one by one, off the cluster path: give it to characters, vehicles and props that move, not to a forest. Registered with og.SurfaceContact the first time a game names it: a world that never does keeps its type table, hash and picture.
#[og::aliases("wet character, wet hair, wet fur, wet flag, muddy boots, mud splatter, dirty car, muddy clothes, soaked clothes, drenched in rain, drying off, out of the water dripping, wet skin, wet car, snow on shoulders, snow on a hat, snow on a car, dusty clothes, dirt from a sandstorm, melting snow, shake off snow")]
#[og::component]
pub struct Weathered {
    /// Seconds of a moderate rain (4 mm an hour) to soak it.
    #[og::default(60)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub soakTime: f32,
    /// Seconds for it to dry once soaked.
    #[og::default(300)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub dryTime: f32,
    /// Seconds of a snowfall of 1 mm of water an hour to cover what faces up.
    #[og::default(180)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub snowTime: f32,
    /// Seconds for a full cover of snow to melt where its surface is 10 °C above freezing.
    #[og::default(120)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub meltTime: f32,
    /// Seconds of running at 5 m/s to shake a full cover of snow off; walking (2 m/s) shakes off none. By the speed physics moves its body at (a dynamic one, og.CharacterController, a kinematic one's og.Velocity): one placed by writing its og.Transform has none.
    #[og::default(20)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub shakeTime: f32,
    /// Seconds to be covered in dust a kilometre thick, as og.WeatherState.dustTime.
    #[og::default(600)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub dustTime: f32,
    /// Seconds of a moderate rain to wash a full cover of dust off; standing in water to its top is ten times as fast.
    #[og::default(90)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub washTime: f32,
    /// How much warmer than the air its surface is, in °C: a dressed person's 5, a thing's 0.
    #[og::default(5)]
    #[og::tunable]
    pub warmth: f32,
    /// How far above the entity's position its lowest point is: 0 for a model whose origin is at its feet, below 0 for a body placed by its middle.
    #[og::default(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub base: f32,
    /// How tall it is from `base` up: what falls is looked for from its top.
    #[og::default(1.8)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// The surface tag (Collider.surfaceTag, TerrainLayerDesc.surfaceTag) of ground that is mud when it is wet: earth, clay, a rutted track. 0: none is. It is as soft as og.WeatherState.wetness says, always soft in a world without og.WeatherState, and under water. Every og.SurfaceContact with such ground throws some up (each step of an og.Gait or an og.CharacterController with a stepLength, a landing, a fall), and so do an og.Vehicle's wheels as they roll.
    pub mudTag: u32,
    /// Metres of walking or driving over soaked mud to be covered in it, as high as feet and wheels throw it: about 0.3 m at a walk, 0.75 m at a run of 5 m/s. The dust and the powder snow an og.Vehicle's wheels raise (TerrainLayerDesc's soft.dust) settle on it too: powder in two and a half times as far, dust in fifteen.
    #[og::default(40)]
    #[og::min(0.1)]
    #[og::unit(m)]
    #[og::tunable]
    pub mudDistance: f32,
    #[og::group("State", "Written by og.weathered; read them, or write them to wet, cover or clean it at once.")]
    /// How wet it is over its whole height, 0 dry to 1 soaked (written by og.weathered from the fields below).
    #[og::unit(ratio)]
    #[og::readonly]
    pub wetness: f32,
    /// How wet the rain and the snow that melted have left all of it, 0 to 1.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub rain: f32,
    /// How wet the water has left what is under `line`, 0 to 1.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub dipped: f32,
    /// How far above the entity's position the water reached.
    #[og::unit(m)]
    pub line: f32,
    /// How much snow lies on what faces up, 0 to 1 (white shoulders).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub snow: f32,
    /// How much dust lies on it, 0 to 1 (og.WeatherState.dustColor).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub dust: f32,
    /// How much mud lies on what is under `mudLine`, thickest at the bottom, 0 to 1: a film first, then splashes that grow together. Its colour is og.WeatherState.dustColor, a little darker and deeper, darker still while wet. Like dust and snow it hides a material's clear coat and what shows through its transmission.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub mud: f32,
    /// How far above the entity's position the highest of the mud lies.
    #[og::unit(m)]
    pub mudLine: f32,
    /// How wet the mud still is, 0 dried pale to 1 fresh; it dries in `dryTime`.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub mudWet: f32,
    /// How open it was to what falls when last asked, 0 covered to 1 (written by og.weathered).
    #[og::unit(ratio)]
    #[og::readonly]
    pub open: f32,
}

/// Lightning struck, in the tick og.weather drew it (og.Weather's drawn lightning): read in the systems after og.weather that tick, or the next tick's first.
#[og::event]
pub struct LightningStrike {
    /// Where it landed: in the disc of og.WeatherState.lightningRadius around lightningCenter, at its height.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub position: Vector3,
    /// Which strike it is, counting from 1 (og.WeatherState.strikes after it).
    pub strike: u32,
    /// How far it landed from og.Camera's position, the listener (from the world's origin without an og.Camera).
    #[og::unit(m)]
    pub distance: f32,
    /// How long its thunder takes to reach the listener: distance over the speed of sound, 343 m/s. Play the clap that much later.
    #[og::unit(s)]
    pub thunderDelay: f32,
}

/// A kind of weather (og.Weather.kind): each is a set of physical facts (og.Weather's drawn fields) and the look they make, a preset of og.WeatherForm's numbers (og.atmosphere.weatherForm reads them). og.Weather.form takes a weather of the game's own in a kind's place.
pub enum WeatherKind {
    /// Clear air: no cloud of its own (og.Clouds as declared), some 40 km to see.
    clear,
    /// Fair-weather cumulus over a third of the sky, a light breeze, 30 km to see.
    fair,
    /// Broken stratocumulus over most of the sky, 20 km to see.
    cloudy,
    /// A closed grey deck of stratus: flat light, 10 km to see.
    overcast,
    /// Fog lying in the lowest tens of metres under low stratus, 150 m to see in it (75 m at intensity 2).
    fog,
    /// Fine drops a fifth of a millimetre across, drifting more than falling, under a low deck: 0.3 mm an hour, a misty 2 km to see. Not a light rain: that is rain at intensity 0.5.
    drizzle,
    /// Rain from nimbostratus: 4 mm an hour at intensity 1 (1 at 0.5, 16 at 2), some 2 km to see, rain shafts under the deck.
    rain,
    /// A thunderstorm: 12 mm an hour under cumulonimbus towers, a gale in gusts, 1 km to see and lightning six times a minute.
    storm,
    /// Snowfall from nimbostratus: 1 mm of water an hour (about a centimetre of snow), some 900 m to see.
    snow,
    /// Snow driven on a gale, fine flakes flying level: 200 m to see.
    blizzard,
    /// Dust blowing near the ground on a fresh wind, 2 km to see.
    dust,
    /// A wall of sand on a gale: 200 m to see, the sun dim and brown through it.
    sandstorm,
}

/// A WeatherKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = WeatherKind)]
pub struct WeatherKind;

/// A weather in numbers, on an entity of its own: og.Weather.form takes the entity in place of a WeatherKind. What the weather is at intensity 1: its physical facts and how they grow with og.Weather.intensity, the deck its clouds close into, the stuff of its air, and what falls or blows in it as particles. Its defaults are clear air; og.atmosphere.weatherForm gives any kind's numbers to start from (hail is rain with fewer, larger, faster, round stones; ash a dust that falls). Change a field and the weather drawn follows. Registered the first time a game names it: a world that never does keeps its type table and hash.
#[og::aliases("custom weather, new weather type, hail, ash fall, acid rain, coloured haze, define a weather")]
#[og::component]
pub struct WeatherForm {
    #[og::group("Facts", "What it is at og.Weather.intensity 1; og.Weather's overrides stand in their place.")]
    /// The share of the sky its low clouds cover; it closes over the first half of the intensity.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub cover: f32,
    /// How much its air hides per kilometre at any intensity, over clear air's 0.075: one sees 3 km over the sum (an overcast's 0.225: 10 km).
    #[og::min(0)]
    #[og::max(100)]
    #[og::tunable]
    pub haze: f32,
    /// How much more its air hides per kilometre for each unit of intensity (a fog's 20: 150 m to see; blown sand's 14.6).
    #[og::min(0)]
    #[og::max(100)]
    #[og::tunable]
    pub murk: f32,
    /// What falls, in millimetres of water an hour.
    #[og::min(0)]
    #[og::max(200)]
    #[og::tunable]
    pub precipitation: f32,
    /// The power of the intensity the precipitation grows by: 1, or rain's 2 (a quarter of the rate at intensity 0.5, four times at 2).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub precipitationGrowth: f32,
    /// The wind it brings, growing with the intensity.
    #[og::min(0)]
    #[og::max(50)]
    #[og::unit(mps)]
    #[og::tunable]
    pub wind: f32,
    /// How gusty its wind is.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub gust: f32,
    /// Lightning strikes a minute, growing with the intensity.
    #[og::min(0)]
    #[og::max(600)]
    #[og::tunable]
    pub lightning: f32,
    #[og::group("Deck", "The clouds it closes og.Clouds' low layer into as its cover builds (a deck of its own where the game declares no og.Clouds).")]
    /// The room the deck stands in: the low layer's thickness is at least this. 0: no deck, for what hangs in the air under any sky (dust, sand, smoke).
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub deckThickness: f32,
    /// The deck's kind of cloud.
    #[og::default(stratus)]
    pub deckKind: CloudKind,
    /// An entity with an og.CloudForm: the deck's form in place of deckKind (0: deckKind's).
    pub deckForm: Entity,
    /// The deck's base, world y in metres: the low layer's lowers to it.
    #[og::default(600)]
    #[og::unit(m)]
    #[og::tunable]
    pub deckBase: f32,
    /// The deck's clouds' density per metre, at least (as og.Clouds.lowDensity; a stratus deck's 0.08 hides the sun in a few hundred metres).
    #[og::default(0.04)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::tunable]
    pub deckDensity: f32,
    /// The middle layer thickens into a veil over the deck, over four fifths of the cover (rain's and snow's altostratus).
    pub veil: bool,
    /// The veil's kind of cloud.
    #[og::default(altostratus)]
    pub veilKind: CloudKind,
    /// An entity with an og.CloudForm: the veil's form in place of veilKind (0: veilKind's).
    pub veilForm: Entity,
    /// The kind of cloud its lightning builds into the low layer, in towers, the layer given the room they stand in.
    #[og::default(cumulonimbus)]
    pub towersKind: CloudKind,
    /// An entity with an og.CloudForm: the towers' form in place of towersKind (0: towersKind's).
    pub towersForm: Entity,
    #[og::group("Air", "The stuff of its air: what the fog it adds is made of.")]
    /// Its scattering albedo (linear): water droplets and ice send on nearly all they take, dust and sand take some of the blue, smoke and ash most of it.
    #[og::default(0.9, 0.92, 0.95)]
    pub airColor: Color,
    /// Which way it scatters (Henyey–Greenstein g, as og.Fog.anisotropy): forward the more the larger its droplets.
    #[og::default(0.6)]
    #[og::min(-0.95)]
    #[og::max(0.95)]
    #[og::tunable]
    pub airAnisotropy: f32,
    /// The share of what its air hides that lies low, thinning upwards over airDepth (a fog's 0.85, blown sand's 0.6); the rest fills the air evenly.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub airLow: f32,
    /// The depth the low share thins over.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub airDepth: f32,
    /// How much of the sky its air covers (as og.Fog.sky).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub airSky: f32,
    /// How unevenly its air lies (as og.Fog.patches): banks of mist, and for what falls curtains along its slant.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub airPatches: f32,
    /// How large those patches are (as og.Fog.patchSize).
    #[og::default(40)]
    #[og::min(1)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub airPatchSize: f32,
    #[og::group("Fall", "What falls or blows in it as particles round the camera, as they are at intensity 1. Each Growth is the power of the amount drawn (over the amount at intensity 1) its number multiplies by; the amount is the precipitation, or for a weather with no precipitation how thick its air is.")]
    /// Particles a cubic metre. 0: nothing falls, its look is its clouds and its air.
    #[og::min(0)]
    #[og::max(1000)]
    #[og::tunable]
    pub fallCount: f32,
    /// The power of the amount the count grows by (1: twice the rain, twice the drops; rain's 0.7, larger drops carrying the rest).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub fallCountGrowth: f32,
    /// How far from the camera they are drawn at most: farther, they are thinner than a pixel and the weather's fog draws them (rain 10, drizzle 4). 0: as far as og.Weather.radius.
    #[og::min(0)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub fallReach: f32,
    /// How fast they fall. 0: they blow level, in a slab over the ground fallSlab thick either way.
    #[og::min(0)]
    #[og::max(60)]
    #[og::unit(mps)]
    #[og::tunable]
    pub fallSpeed: f32,
    /// The power of the amount the fall speed grows by (rain's 0.16: larger drops fall faster).
    #[og::min(0)]
    #[og::max(4)]
    pub fallSpeedGrowth: f32,
    /// The half height of the slab what does not fall blows in (dust 1.5, a sandstorm's wall 5).
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub fallSlab: f32,
    /// How soon they take the wind's speed (1 a raindrop, 0.6 a puff of dust).
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::max(10)]
    #[og::tunable]
    pub fallDrag: f32,
    /// Their width, from x to y (a raindrop's streak 0.0008 to 0.0015, a snowflake 0.07 to 0.11, a puff of sand 0.4 to 1.2).
    #[og::default(0.001, 0.002)]
    #[og::unit(m)]
    pub fallSize: Vector2,
    /// The power of the amount their width grows by (rain's 0.21, snow's 0.3).
    #[og::min(0)]
    #[og::max(4)]
    pub fallSizeGrowth: f32,
    /// Their colour (linear). They are lit where they fall, as the fog is: grey under the deck, dark at night, lamplit by a lamp.
    #[og::default(0.85, 0.88, 0.95)]
    pub fallColor: Color,
    /// How opaque each is.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub fallOpacity: f32,
    /// The share of its life a particle fades in over.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fallFadeIn: f32,
    /// The share of its life after which it fades out.
    #[og::default(0.85)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fallFadeOut: f32,
    /// How hard the air's eddies carry them (0: none; drizzle 0.6, snow 1.4, a blizzard 3).
    #[og::min(0)]
    #[og::max(20)]
    #[og::tunable]
    pub fallTurbulence: f32,
    /// The eddies' frequency per metre.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub fallTurbulenceFrequency: f32,
    /// How fast the eddies drift.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub fallTurbulenceScroll: f32,
    /// Which way they scatter the light they stand in (Henyey–Greenstein g: a drop's 0.8, a flake's 0.3).
    #[og::default(0.3)]
    #[og::min(-0.95)]
    #[og::max(0.95)]
    #[og::tunable]
    pub fallAnisotropy: f32,
    /// The streak a camera's exposure draws of each along its fall (a film camera's 1/48 s). 0: a round particle, turning as it falls.
    #[og::min(0)]
    #[og::max(0.2)]
    #[og::unit(s)]
    #[og::tunable]
    pub fallStreak: f32,
    /// How long one lives at most (it lives no longer than it takes to fall through the region or to blow across it).
    #[og::default(4)]
    #[og::min(0.3)]
    #[og::max(60)]
    #[og::unit(s)]
    #[og::tunable]
    pub fallLife: f32,
    /// How much what falls hides per kilometre at 1 mm an hour, added to the air's (rain 0.4, snow 3: many times rain's for the same water).
    #[og::min(0)]
    #[og::max(100)]
    #[og::tunable]
    pub fallVeil: f32,
    /// The power of the rate that grows by (rain's 0.7, snow's 1).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub fallVeilGrowth: f32,
    /// The share of what falls that wets the ground and fills og.WeatherState's puddles (rain, drizzle, hail that melts: 1); it falls from the clouds in shafts.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub fallWet: f32,
    /// The share of it that lies as og.WeatherState's snow.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub fallSnow: f32,
    /// The share of it that settles as og.WeatherState's dust, as fast as the air is thick (dust, sand, ash: og.WeatherState.dustColor colours it).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub fallDust: f32,
}

/// The weather around the camera: a kind (or a weather of the game's own, `form`) at an intensity, which sets the clouds (og.Clouds' low layer closed to its cover and turned towards its kind of cloud, its base lowered, rain shafts under it, cumulonimbus towers where it has lightning; or a deck of the weather's own, over og.Sky or an environment map alike), how far one sees (a fog added to og.Fog as one lit medium, lying low in fog, dust and sand), the wind (added to og.Wind's: vegetation, clouds, the sea, ropes and bodies all take it), what falls (drizzle, rain, snow and blown dust as particles, as dense, as large and as fast as the precipitation makes them; roofs keep the rain and snow off, og.WeatherState.shelterSize) and the lightning. The light under it dims only through its clouds and its air. Each fact can be overridden; the weather drawn follows the game's over `change`, every fact on its own, and gameplay and audio read it from the drawn fields. Particles are simulated by the renderer from the tick, so they look the same on every run; they never touch the simulation.
#[og::resource]
pub struct Weather {
    /// The kind of weather.
    #[og::label("Kind")]
    pub kind: WeatherKind,
    /// An entity with an og.WeatherForm: the weather it declares in place of kind (0: kind's).
    pub form: Entity,
    /// How heavy, 0 clear air to 2: 1 is the kind as named. Rain's rate grows as its square, cover closes over the first half.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub intensity: f32,
    /// How long the weather takes to follow a change: the drawn intensity moves by 1 in this many seconds, a new kind building as the one before thins out, and each drawn fact moves at least a moderate swing of itself (all the cover, 4 mm an hour, 5 m/s, six strikes a minute, visibility down to 2 km) in this many seconds. The first tick takes the weather as it is; 0 switches at once.
    #[og::default(20)]
    #[og::min(0)]
    #[og::max(600)]
    #[og::unit(s)]
    #[og::tunable]
    pub change: f32,
    #[og::group("Overrides", "Each in place of the weather's own at its intensity; 0 takes the weather's.")]
    /// The share of the sky the low clouds cover. A storm's or rain's own is 1; from 0.97 up the deck closes, and under it gaps show the sky behind, lighter by day and at dusk.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub cover: f32,
    /// How far one sees, in metres (where a dark object keeps 5 % of its contrast).
    #[og::min(0)]
    #[og::max(100000)]
    #[og::unit(m)]
    #[og::tunable]
    pub visibility: f32,
    /// What falls, in millimetres of water an hour (drizzle 0.1 to 1, rain 1 to 50, snow 0.5 to 3).
    #[og::min(0)]
    #[og::max(200)]
    #[og::tunable]
    pub precipitation: f32,
    /// The wind it brings, added to og.Wind's speed along og.Wind's direction (+x without one).
    #[og::min(0)]
    #[og::max(50)]
    #[og::unit(mps)]
    #[og::tunable]
    pub wind: f32,
    /// How gusty its wind is: og.Wind.gust is raised to it.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub gust: f32,
    /// Lightning strikes a minute on average, at random ticks, over og.WeatherState's lightning area (strikes need an og.WeatherState: settles).
    #[og::min(0)]
    #[og::max(600)]
    #[og::tunable]
    pub lightning: f32,
    #[og::group("Region")]
    /// The size of the region around the camera the particles fill. Rain's streaks fill at most its nearest 12 m, drizzle's 4 m and a blizzard's 10 m: farther drops are thinner than a pixel, and the weather's fog draws them.
    #[og::default(18)]
    #[og::min(1)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// With an orthographic camera (2D), the sprite layer the particles draw in.
    #[og::default(50)]
    pub layer: i32,
    #[og::group("Ground")]
    /// Whether the weather brings og.WeatherState into a 3D world that has none, so its rain wets the ground and fills puddles, its snow and dust lie and its lightning strikes. False: none of it, unless a game names og.WeatherState itself. A 2D world, and one og.Stylise or og.MaterialStyle restyles, has it only when a game names it.
    #[og::default(true)]
    pub settles: bool,
    #[og::group("Drawn", "Written by og.weather each tick; read them, never write them.")]
    /// The kind drawn now, which follows `kind` (clear while an og.WeatherForm is drawn: drawnForm).
    #[og::readonly]
    pub drawnKind: WeatherKind,
    /// The og.WeatherForm entity drawn now, which follows `form` (0: drawnKind is drawn).
    #[og::readonly]
    #[og::weak]
    pub drawnForm: Entity,
    /// The intensity drawn now, which follows `intensity` over `change`; -1 before the first tick.
    #[og::default(-1)]
    #[og::readonly]
    pub drawnIntensity: f32,
    /// The kind thinning out after a switch, clear when none is (or an og.WeatherForm is: fadingForm).
    #[og::readonly]
    pub fadingKind: WeatherKind,
    /// The og.WeatherForm entity thinning out after a switch (0: fadingKind is).
    #[og::readonly]
    #[og::weak]
    pub fadingForm: Entity,
    /// How much of fadingKind is still drawn.
    #[og::readonly]
    pub fadingIntensity: f32,
    /// Seconds the faded kind's last particles still fall once fadingIntensity reaches 0.
    #[og::unit(s)]
    #[og::readonly]
    pub settling: f32,
    /// The share of the sky its clouds cover now.
    #[og::unit(ratio)]
    #[og::readonly]
    pub drawnCover: f32,
    /// How far one sees in it now, in metres.
    #[og::default(40000)]
    #[og::unit(m)]
    #[og::readonly]
    pub drawnVisibility: f32,
    /// What falls now, in millimetres of water an hour: rain's patter, drizzle's hush, snow's silence.
    #[og::readonly]
    pub drawnPrecipitation: f32,
    /// The wind it adds to og.Wind's now (m/s): its howl.
    #[og::unit(mps)]
    #[og::readonly]
    pub drawnWind: f32,
    /// How gusty its wind is now.
    #[og::unit(ratio)]
    #[og::readonly]
    pub drawnGust: f32,
    /// Lightning strikes a minute now.
    #[og::readonly]
    pub drawnLightning: f32,
}

/// The world's wind: where the air moves and how fast. og.Weather adds its own wind and gusts to it (og.Weather.drawnWind). Everything in the air moves in it, in the same gusts at the same place, and adds its own `wind`: vegetation leans downwind and sways (og.GroundCover, trees, og.Model with a sway: 0.05 of its height per m/s), og.Clouds drift, og.Weather's particles slant, the tick pushes og.Rope, og.Cloth, og.Garment and bodies with RigidBody.airDrag, and coats og.groom.step moves on an entity blow in it. Material shader hooks read it as `h.wind` (xyz where it blows, w the lean). Where RenderCapabilities.compute allows, vegetation reads one simulated field that carries og.WindMotor pushes. An og.Sea whose wind is 0 0 is raised by it, and an og.Lake's and og.River's ripples follow it.
#[og::resource]
#[og::split(render3d)]
pub struct Wind {
    /// Where the wind blows: its horizontal part, normalised.
    #[og::default(1, 0, 0)]
    #[og::tunable]
    pub direction: Vector3,
    /// How fast the air moves, and the gusts travel downwind (3: a light breeze, 8: fresh, branches move; 20: a gale); 0 is still. A 3D world that names no og.Wind has this breeze too, unless og.Stylise or og.MaterialStyle restyles it without og.MaterialStyle.toon; a 2D world's is 0.
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(50)]
    #[og::unit(mps)]
    #[og::tunable]
    pub speed: f32,
    /// How much the wind varies in the gusts that travel with it: 0 a steady wind, 1 from still to twice the mean. What fills a flag lays the grass under it over; 0.6 at 8 m/s pushes a cloth by 3 to 13 m/s.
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

/// How far the wind has carried the air since the world began, along x and z: where its gusts are (og.Wind.gust), for cloth, ropes, bodies, vegetation and drifting fog alike. World state, so replays, restores and every host blow alike. Write 0 to x and z to blow its gusts from the start again, as og.resetWorld does. Registered the first tick a wind blows: a world in still air keeps its type table and hash.
#[og::resource]
#[og::split(render3d)]
pub struct WindState {
    /// How far along x.
    #[og::unit(m)]
    pub x: f64,
    /// How far along z.
    #[og::unit(m)]
    pub z: f64,
    /// How much of x came in the last tick.
    #[og::unit(m)]
    #[og::readonly]
    pub stepX: f64,
    /// How much of z came in the last tick.
    #[og::unit(m)]
    #[og::readonly]
    pub stepZ: f64,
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
    /// Peak wind speed. Negative reverses the push: inward for omni, clockwise for vortex. Move the entity for a wake in the vegetation field.
    #[og::default(10)]
    #[og::min(-100)]
    #[og::max(100)]
    #[og::unit(mps)]
    #[og::tunable]
    pub strength: f32,
    /// Width of the outer shell to push, capped at radius. Peak halfway through the shell, zero on both edges. Grow radius for a travelling shock wave. Zero keeps the full ball with quadratic falloff.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub bandWidth: f32,
}

/// Where the air moves at a world point now, and how fast (m/s): og.Wind with og.Weather's, in the gust passing there, plus every og.WindMotor in reach. It is what pushes a cloth or a rope hanging there. For the howl a listener hears rise and fall, a sail's pull, an arrow's drift, a flame that leans. Inside a system, declare what the world has of og.Wind, og.WindState, og.Weather, og.WindMotor, og.Transform and og.Parent among its reads.
#[og::aliases("wind at point, sample wind, gust strength, wind speed here, Unreal GetWindParameters")]
#[og::returns("0 0 0 in still air. Refused inside a system that did not declare a record it needs, by its name.")]
pub fn windAt(
    /// The world.
    world: World,
    /// The point, in world space, in metres (a 2D world's gusts cross x and y).
    point: Vector3,
) -> Result<Vector3> {
}

/// How open a world point is to what falls, from 0 (covered) to 1 (open to the sky): the share of five rays against the fall, one along it and four fanned about it by a fifteenth of their length (0.2 m at a roof 3 m up), that meet no collider within 100 m, so it steps by 0.2 across a drip line. Multiply og.Weather.drawnPrecipitation by it for the rain landing there: a cloak soaking, a fire going out, a crop watered, a patter under a tin roof. The fall is the one the drawn shelter looks along: og.Weather's rain or snow at its speed, slanted by the mean wind and not by the passing gust, at most 45 degrees however flat it flies (a gale carries drops round a roof, not far under it), so a roof keeps dry no farther downwind than it is high; straight down where nothing falls. It is that one way alone: the ground is drawn wet past a small cover, which the rain's sway gets round (og.WeatherState.shelterSize), where this answers 0. Colliders are cover, the same view of them as og.physics.castRay: terrain, buildings, instanced trunks and rocks, and what moves (a cart, a platform), but no sensors unless the filter includes them. What is only drawn is no cover, though the drawn rain stops at it: a tree's crown grown by og.CoverModel, a model without a collider, a place not streamed in yet. Cover farther than 100 m along the fall, as a high cliff's upwind, does not count either. A point inside a solid collider is covered, 0: for a character name it in `exclude`, which leaves out its whole body with the colliders on its children (a helmet, a hood), or ask above its head; a point on a floor or the ground is not inside it. Inside a system, declare what the world has of og.Wind, og.Weather and og.WeatherForm among its reads.
#[og::aliases(
    "is it raining on me, rain shelter, under a roof, sheltered from rain, indoors, wet in the rain, rain occlusion"
)]
#[og::returns(
    "0, 0.2, 0.4, 0.6, 0.8 or 1. Refused inside a system that did not declare a record it needs, by its name."
)]
pub fn exposureAt(
    /// The world.
    world: World,
    /// The point, in world space, in metres.
    point: Vector3,
    /// Which colliders are cover; left out, every solid one. `exclude` a character that asks about itself, `mask` out invisible walls.
    filter: QueryFilter,
) -> Result<f32> {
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

/// A kind of cloud's numbers: the og.CloudForm that draws as og.Clouds draws `kind`. Put them on an entity (`world.spawn(og.CloudForm, og.atmosphere.cloudForm("stratus"))`), change what should differ, and give the entity to og.Clouds.lowForm or an og.WeatherForm's deckForm.
#[og::aliases("cloud preset values, cloud kind parameters")]
pub fn cloudForm(
    /// The kind.
    kind: CloudKind,
) -> CloudForm {
}

/// A kind of high cloud's numbers: the og.CirrusForm that draws as og.Clouds draws `kind` in its high sheet.
pub fn cirrusForm(
    /// The kind.
    kind: CirrusKind,
) -> CirrusForm {
}

/// A kind of weather's numbers: the og.WeatherForm that draws and simulates as og.Weather does `kind`. Put them on an entity, change what should differ (hail: rain's with fallCount 6, fallSize 0.008 to 0.016, fallSpeed 11 and fallStreak 0.004), and give the entity to og.Weather.form.
#[og::aliases("weather preset values, weather kind parameters, start a custom weather from rain")]
pub fn weatherForm(
    /// The kind.
    kind: WeatherKind,
) -> WeatherForm {
}
