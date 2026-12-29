#![og::part(render)]

/// A colour lookup table for PostEffects.lut, from og.load.lut (a `.cube` file).
#[og::handle]
pub struct Lut;

/// A prefiltered environment map for Environment.map, from og.load.environment (a TS file.environment declaration naming an equirectangular HDR/EXR or sRGB image, a KTX2 cube map, or six faces). LDR sources keep authored background colours apart from linear lighting; hemisphere: 'upper' fills the ground, and og.load.environmentSun reports the extracted sun for a DirectionalLight.
#[og::handle]
pub struct EnvironmentMap;

/// A particle emitter asset for ParticleSystem.emitter, from og.load.emitter (a `file.particles` declaration).
#[og::handle]
pub struct ParticleEmitter;

/// An effect material for og.Trail.effect and og.Beam.effect, from og.load.effect (a `file.effect` declaration).
#[og::handle]
pub struct EffectMaterial;

/// A Texture handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = Texture)]
pub struct Texture;

/// A Lut handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = Lut)]
pub struct Lut;

/// An EnvironmentMap handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = EnvironmentMap)]
pub struct EnvironmentMap;

/// Image-based light from a cooked HDR or sRGB LDR environment map, as three.js scene.environment, and optionally its background. Load with og.load.environment: GGX reflection levels and diffuse harmonics are cooked ahead of time. og.Clouds composite over the map, lit by the DirectionalLight (aim from og.load.environmentSun) and the map's SH ambient. Without a map, og.Sky, DayNight or the built-in sky lights the scene. Read after ticks; never affects simulation.
#[og::resource]
pub struct Environment {
    /// The map from og.load.environment; 0 lights by the sky.
    pub map: EnvironmentMap,
    /// The strength of the sky's light on every surface (the map's, or without one the drawn sky's), as three.js scene.environmentIntensity: 1 is the light the sky gives, which the scene's own surfaces occlude and bounce (GlobalIllumination). The sky and its clouds are drawn as they are whatever it is.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Turns the map about +Y, as three.js scene.environmentRotation.y: positive turns what was at +X towards -Z. The light and the background turn together.
    #[og::unit(rad)]
    #[og::tunable]
    pub rotation: f32,
    /// Draw the map behind the scene, as three.js scene.background = the environment (Camera.background and RenderSettings.sky give way): the map is the sky, its light the scene's; og.Sky's air is not drawn in front of the scene under it, og.DayNight turns its sun alone, og.Clouds and og.Weather's cover draw over it; false leaves the background as they set it.
    pub background: bool,
    /// Multiplies the map where it is drawn behind the scene, as three.js scene.backgroundIntensity; the light is not changed.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub backgroundIntensity: f32,
    /// Blurs only the background, as three.js scene.backgroundBlurriness: 0 sharp to 1 the coarsest mip. HDR and physical skies use GGX levels; authored LDR skies use their own source-resolution box mips. The light is not changed.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub backgroundBlurriness: f32,
    /// Draws the sky on a dome with a flat ground under it, as three.js GroundedSkybox: how far above the ground the map was photographed (metres). Objects stand on the map's ground, and the environment's reflections show it too. 0 (the default) draws the sky at infinity.
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub groundHeight: f32,
    /// The grounded dome's radius (metres, larger than groundHeight), as GroundedSkybox's radius: the ground looks flat out to about this distance.
    #[og::default(100)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub groundRadius: f32,
    /// The ground point under where the map was photographed: the dome's centre is groundHeight above it.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub groundCenter: Vector3,
    /// How dark the grounded ground (groundHeight above 0) takes the shadows of what stands on it, the sun's (a DirectionalLight with castShadow) and the map's light they hide, so props sit on it: 1 as dark as a real floor, 0 none (the ground as photographed).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub groundShadows: f32,
    /// A second map from og.load.environment that the light and the background blend towards (indoor to outdoor); 0 is none. Both maps turn by rotation and the background is scaled by backgroundIntensity.
    pub blendTo: EnvironmentMap,
    /// How far the blend has gone: 0 the map, 1 blendTo, in between a mix of both maps' light (every GGX level and the harmonics) and background. Drive it from the tick (a tween or a system), never from a clock, so a replay blends alike; it is drawn in 128 steps, each regenerating the light once.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub blendWeight: f32,
}

/// A ParticleEmitter handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = ParticleEmitter)]
pub struct ParticleEmitter;

/// An EffectMaterial handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = EffectMaterial)]
pub struct EffectMaterial;

/// Which ambient occlusion algorithm runs.
pub enum AoMethod {
    /// GTAO.
    auto,
    /// Ground-truth ambient occlusion (3 slices): the better looking one.
    gtao,
    /// Hemisphere SSAO with 8 samples: the cheaper one.
    ssao,
    /// Depth-only disc AO in screen units (14 taps, radius clamp(1.6 / depth, 0.004, 0.06) of the screen width, fading out from 120 to 300 m, squared), the post-process SSAO of three.js-era games. It ignores normals; aoRadius and aoRadiusScale do not apply, and aoIntensity scales the occlusion.
    screen,
}

/// An AoMethod field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = AoMethod)]
pub struct AoMethod;

/// The resolution ambient occlusion is searched at.
pub enum AoResolution {
    /// Every pixel searched, then a 4x4 depth-aware blur.
    full,
    /// Every second pixel in x and y searched (a quarter of the work) and blurred at that resolution, then brought to full resolution by a depth-aware upsample: softer contacts and thin creases, a fraction of the GPU time.
    half,
}

/// An AoResolution field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = AoResolution)]
pub struct AoResolution;

/// How many taps depth of field gathers per pixel.
pub enum DofQuality {
    /// 16 taps at half resolution, their pattern filled by a 3x3 post-filter: softer bokeh for a third of the taps.
    low,
    /// 48 taps at half resolution and the same post-filter: rounder, crisper-edged bokeh.
    high,
}

/// A DofQuality field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = DofQuality)]
pub struct DofQuality;

/// Which way PostEffects.screenBlur smears the whole frame.
pub enum ScreenBlur {
    /// Off.
    none,
    /// Along the line to screenBlurCenter, each way by screenBlurStrength's fraction of the distance to it (0.1 a light dash, 0.3 a hard impact): a dash forwards, a hit, a warp.
    zoom,
    /// Round screenBlurCenter, each way by screenBlurStrength radians (0.05 is about 3 degrees), on circles in pixels whatever the frame's aspect: a spin, a vortex, a dizzy spell.
    spin,
    /// Along screenBlurAngle across the whole frame, each way by screenBlurStrength pixels at 720 lines (scaled with the frame's height): a fast pan, a sideways dash.
    directional,
}

/// A ScreenBlur field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ScreenBlur)]
pub struct ScreenBlur;

/// How a sprite is blended over what is below it (a sprite's default is alpha).
pub enum Blend {
    /// Ordinary alpha blending: smoke, dust, tyre marks, solid shapes.
    alpha,
    /// Added (light, fire, magic, glowing streaks, lasers): order-independent within a layer.
    additive,
}

/// A Blend field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = Blend)]
pub struct Blend;

/// How a trail, beam, ribbon or effect mesh draws. Every look but multiply and subtract is composited in depth order with the other blended surfaces (smoke in front of a glow dims it).
pub enum FxLook {
    /// Light it gives off, added over what lies behind (fire trails, lasers, magic, slashes of light), as bright at night as by day: auto exposure does not scale it. A colour above 1 blooms. For light that belongs to the scene (a lit wire, a lamp's filament) give it an effect material whose look has `exposureWeight: 1` (file:effect).
    emissive,
    /// Its colour as it is, unlit, hiding what lies behind (flat stylised shapes), as bright at night as by day.
    solid,
    /// A medium lit by the scene's light, hiding what lies behind by its opacity: smoke trails, dust ribbons, tyre marks.
    medium,
    /// What lies behind multiplied by its colour (scorch, a shadow under a spell).
    multiply,
    /// Its colour taken away from what lies behind (a void, ink).
    subtract,
}

/// A FxLook field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = FxLook)]
pub struct FxLook;

/// How a world sprite turns towards the camera that draws it: a billboard (three.js Sprite), a mode of og.Sprite and SpriteDesc. The turn is computed on the GPU from each drawing camera's own axes, so it never feeds back into the simulation. It turns about its anchor (a nine-slice as one panel), `rotation` (an entity's roll, whichever way it faces) still turns it in its plane, and its drop shadow is cast by the quad stood upright facing the sun. Without sortY, and tone mapped, it sorts back to front among the transparent meshes by its anchor's view depth; otherwise it keeps the sprite order. World text takes the same modes.
pub enum SpriteFacing {
    /// In the world's xy plane facing +z. Turned half round y (a character facing left), it is mirrored.
    none,
    /// In the camera's view plane: its x along the camera's right, its y along its up, as particle billboards (smoke, glints, impostors seen from any side).
    camera,
    /// Upright, turned about the world's y axis towards the camera: its y stays +y, its x the camera's right laid level. Trees, characters and props that must stand while the camera looks down on them.
    cameraY,
    /// Its width runs along the entity's own +X in the world, and it turns about that to show its face to the camera: a drawn jet, a slash, a laser, a speed line. A SpriteDesc's or a text's runs along its `rotation` in the xy plane.
    along,
}

/// A SpriteFacing field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SpriteFacing)]
pub struct SpriteFacing;

/// The post stack beyond RenderSettings, and camera shake. Half-resolution GTAO and screen-space reflections are on by default, initially off in 2D; low quality disables them. Motion blur is on by default behind a fast og.Vehicle alone (motionBlurShutter). Other effects default off and record no pass. Read after each tick; never feeds back into simulation.
/// AO, outlines, depth of field and motion blur turn on the depth-normal prepass. Grading, the colour adjustments, vignette, aberration, grain and the flash apply to the display colour after tone mapping, lens distortion bends the result, and the overlay comes after all of it.
#[og::resource]
pub struct PostEffects {
    #[og::group("Ambient occlusion")]
    /// Screen-space ambient occlusion: darkens the ambient light in creases and contact areas. Initially false in a 2D project.
    #[og::default(true)]
    pub ao: bool,
    /// The world-space radius searched for occluders.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub aoRadius: f32,
    /// 0 none, 1 full; above 1 exaggerates.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub aoIntensity: f32,
    /// The algorithm.
    pub aoMethod: AoMethod,
    /// Half (the default) searches and blurs at half resolution with a normal- and depth-aware upsample; full searches every pixel. Every preset but low draws this; og.GlobalIllumination's near-field bounce (RenderSettings.screenSpaceGi) is searched at it too.
    #[og::default(half)]
    pub aoResolution: AoResolution,
    /// How much the occlusion also darkens direct and local light (0 only the ambient light, 1 a fully occluded pixel keeps 35 % of it). Above 0 the AO sees and darkens water surfaces too; at 0 water is outside it.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub aoDirect: f32,
    /// Above 0 the radius grows with the distance, min(aoRadius, aoRadiusScale × distance), a fixed share of the screen up close as three.js SSAO passes size theirs; 0 keeps aoRadius everywhere.
    #[og::min(0)]
    #[og::tunable]
    pub aoRadiusScale: f32,
    #[og::group("Outlines")]
    /// Outlines every opaque surface from depth and normal edges, creases between the faces of one object included (materials with outlineWidth get their own hull outline instead).
    pub outline: bool,
    /// The line colour, linear, the same by day and at night: auto exposure does not scale it.
    #[og::default(0.02, 0.02, 0.03)]
    pub outlineColor: Color,
    /// Line width in pixels, drawn inside the silhouette.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(31)]
    #[og::tunable]
    pub outlineWidth: f32,
    /// The relative depth step that counts as a silhouette (0.04 is 4 %).
    #[og::default(0.04)]
    #[og::min(0)]
    pub outlineDepthThreshold: f32,
    /// The normal change that counts as a crease (1 - cos of the angle; 0.4 is about 53 degrees).
    #[og::default(0.4)]
    #[og::min(0)]
    pub outlineNormalThreshold: f32,
    #[og::group("Depth of field")]
    /// Bokeh depth of field: pixels away from the focus distance blur into discs.
    pub depthOfField: bool,
    /// The distance from the camera that is sharp.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub dofFocusDistance: f32,
    /// The half-width of the sharp band around it.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub dofFocusRange: f32,
    /// The largest blur radius, as a fraction of the image height (0.012 is about 9 px at 720p).
    #[og::default(0.012)]
    #[og::min(0)]
    #[og::max(0.1)]
    pub dofMaxBlur: f32,
    /// How quickly blur grows outside the band: full blur focusRange times (1 + falloff) away.
    #[og::default(4)]
    #[og::min(0)]
    pub dofFalloff: f32,
    /// Tilt-shift: above 0 the sharp band is a strip across the image's middle, this fraction of its height either side of the centre line, at any camera distance; blur grows above it as far and below it as near, full at dofTiltShift times (1 + dofFalloff) past it. 0 focuses by depth.
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::tunable]
    pub dofTiltShift: f32,
    /// Taps per pixel.
    pub dofQuality: DofQuality,
    #[og::group("Motion blur")]
    /// Motion blur along the screen-space velocity, the camera's and each object's, for as long as motionBlurShutter says. False draws none, behind a vehicle either.
    #[og::default(true)]
    pub motionBlur: bool,
    /// The shutter as a fraction of the frame, held open all the time: 0.5 is a 180 degree shutter, 0.2 a light blur. -1, the default, blurs only while the camera travels with a fast og.Vehicle, by whatever moves it: from 12 m/s up to 0.25 at 35 m/s, so the road draws out and the car, which keeps its place in the frame, stays sharp. That is for a lifelike 3D world alone: none in 2D, under og.Stylise or og.MaterialStyle, or where RenderSettings.effectsQuality is low.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub motionBlurShutter: f32,
    /// Taps along the velocity.
    #[og::default(12)]
    #[og::min(4)]
    #[og::max(32)]
    pub motionBlurSamples: u32,
    /// The longest blur in pixels.
    #[og::default(40)]
    #[og::min(1)]
    pub motionBlurMaxPixels: f32,
    #[og::group("Screen blur")]
    /// A zoom, spin or directional blur of the whole frame (RedGPU's zoom, radial and directional blurs), weighted to the middle of its reach: one pass after motion blur and before bloom and the tone curve, so highlights streak and glow; the UI is not blurred. Off at none or at screenBlurStrength 0.
    pub screenBlur: ScreenBlur,
    /// How far it reaches each way: for zoom the fraction of the way to the centre, for spin radians, for directional pixels at 720 lines; 0 is off.
    #[og::min(0)]
    #[og::tunable]
    pub screenBlurStrength: f32,
    /// Zoom's and spin's centre, in fractions of the frame from the top left.
    #[og::default(0.5, 0.5)]
    #[og::worldspace(none)]
    #[og::tunable]
    pub screenBlurCenter: Vector2,
    /// Directional's direction, counter-clockwise from the right (90 is vertical).
    #[og::unit(deg)]
    #[og::tunable]
    pub screenBlurAngle: f32,
    /// Taps per pixel for spin and directional. Zoom exceeds this quality floor with three eight-tap stages (512 effective positions), or direct adaptive sampling when strength >= 1 crosses the centre. Both use stable per-pixel jitter.
    #[og::default(16)]
    #[og::min(4)]
    #[og::max(64)]
    pub screenBlurSamples: u32,
    #[og::group("2D glow")]
    /// Order-independent 2D glow: sprites with SpriteDesc.glow (and 2D particles with a glow) are blurred and added back, with or without bloom.
    pub glow: bool,
    /// How much of the blurred glow is added back.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub glowIntensity: f32,
    #[og::group("Grading")]
    /// Colour grading by a lookup table from og.load.lut; 0 is none (and so is a LUT whose streaming group is not resident).
    pub lut: Lut,
    /// 0 leaves the image as tone mapped, 1 applies the table fully.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub lutIntensity: f32,
    #[og::group(
        "Colour adjustments",
        "Applied in field order to the display colour after the tone curve and the LUT (white balance in linear light, the rest on the sRGB-encoded colour), baked with the LUT into one 32³ table. Those that move hue or chroma (a colour balance keeping luminosity, hue, saturation, vibrance) bring a colour they push out of 0..1 back by its chroma, keeping luminance and hue; the rest clamp each channel to 0..1."
    )]
    /// White balance: towards warm orange (positive) or cool blue (negative), Unity's Temperature divided by 100 (a von Kries scaling in LMS from a white point moved along the daylight locus); 0 is off.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub temperature: f32,
    /// White balance: towards magenta (positive) or green (negative), as Lightroom's and Unity's Tint divided by 100; 0 is off.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub tint: f32,
    /// Added to every channel of the display colour; 0 is off.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub brightness: f32,
    /// Contrast around mid grey: positive spreads the tones by 1 / (1 - contrast), negative pulls them in by 1 + contrast (-1 is flat grey); 0 is off.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub contrast: f32,
    /// The colour balance of the shadows (luminance below 0.5, fading out towards it): x shifts from cyan to red, y from magenta to green, z from yellow to blue, each -1 to 1 added to its channel; zero is off.
    #[og::tunable]
    pub balanceShadows: Vector3,
    /// The colour balance of the mid-tones (what the shadows and highlights leave), as balanceShadows.
    #[og::tunable]
    pub balanceMidtones: Vector3,
    /// The colour balance of the highlights (luminance above 0.5, fading in from it), as balanceShadows.
    #[og::tunable]
    pub balanceHighlights: Vector3,
    /// The colour balance keeps each pixel's luminance, so it moves only the hue (Photoshop's Preserve Luminosity), as far as the gamut allows at that luminance (black and white stay); off, the shift is added as it is (a shadow shift lifts black).
    #[og::default(true)]
    pub preserveLuminosity: bool,
    /// Turns every hue about the grey axis (red towards green at 120); 0 is off.
    #[og::min(-180)]
    #[og::max(180)]
    #[og::unit(deg)]
    #[og::tunable]
    pub hue: f32,
    /// -1 grey, 0 unchanged, 1 twice the colour (the chroma around the luminance scaled by 1 + saturation).
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub saturation: f32,
    /// Saturation that spares colours already saturated and skin tones: positive livens dull colours, negative mutes them; 0 is off.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub vibrance: f32,
    /// How far each colour goes towards its luminance (grey); 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub grayscale: f32,
    /// How far each colour goes towards its complement; 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub invert: f32,
    /// Above 0, each pixel white where its luminance reaches this level and black below it (the table's 32 steps soften the edge over about 1/31 of the range); 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub threshold: f32,
    #[og::group("Vignette")]
    /// Darkened (or tinted) edges of the frame.
    pub vignette: bool,
    /// 0 none, 1 black corners.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub vignetteIntensity: f32,
    /// Where darkening starts, as a fraction of the half-diagonal.
    #[og::default(0.55)]
    #[og::min(0)]
    #[og::max(1)]
    pub vignetteRadius: f32,
    /// The width of the fade.
    #[og::default(0.45)]
    #[og::min(0)]
    #[og::max(1)]
    pub vignetteSmoothness: f32,
    /// The linear colour the edges move towards.
    pub vignetteColor: Color,
    #[og::group("Lens")]
    /// Red and blue split towards the edges, in pixels at the corners at 720p; 0 is off.
    #[og::min(0)]
    #[og::max(20)]
    #[og::tunable]
    pub chromaticAberration: f32,
    /// Barrel (positive: lines bow out) or pincushion (negative: in) distortion; 0 is off. Radius in pixels at any aspect; a barrel keeps its farthest corner on the image. After the depth-reading Stylise passes, before palette quantisation; the UI is not bent, pointer raycasts see the undistorted frame.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub lensDistortion: f32,
    /// The lens's centre, in fractions of the frame from the top left.
    #[og::default(0.5, 0.5)]
    #[og::worldspace(none)]
    #[og::tunable]
    pub lensDistortionCenter: Vector2,
    #[og::group("Grain and sharpening")]
    /// Luminance-weighted noise amplitude in display units, a new pattern every tick (0.04 is subtle); 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub filmGrain: f32,
    /// The grain size in pixels.
    #[og::default(1.5)]
    #[og::min(0.5)]
    pub filmGrainSize: f32,
    /// Contrast-adaptive sharpening (CAS) of the final image, as a three.js CAS pass after the output pass: each pixel pushed away from its four neighbours by a weight that falls where the neighbourhood is already near black or white. 0 is the mildest, 1 the strongest; below 0 is off.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub sharpen: f32,
    #[og::group("Flash")]
    /// A full-screen flash: the display colour mixed towards flashColor by this much (animate it per tick); 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub flash: f32,
    /// The flash's linear display colour.
    #[og::default(1, 1, 1)]
    pub flashColor: Color,
    #[og::group("Screen-space reflections")]
    /// Denoised stochastic SSR (FidelityFX SSSR/Frostbite): GGX rays up to ssrMaxRoughness reflect the previous lit frame; misses keep probes and environment. Opaque perspective 3D; needs the prepass. On by default; false turns it off. Initially false in a 2D project.
    #[og::default(true)]
    pub ssr: bool,
    /// How far a reflected ray marches, in world units; the last fifth fades into the probes'. The march's cost is set by ssrSteps, not by the distance.
    #[og::default(1000)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub ssrMaxDistance: f32,
    /// How far behind the depth buffer a surface is taken to extend: a ray passing behind a surface by less than this, and 2 % of the surface's depth on top, hits it.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub ssrThickness: f32,
    /// The hierarchical march's iterations along each ray, each crossing a cell of the min-max depth pyramid's current level; a ray out of steps keeps the probes' reflection. Only the rays that need the steps pay for them.
    #[og::default(64)]
    #[og::min(4)]
    #[og::max(128)]
    pub ssrSteps: u32,
    /// The fraction of the screen's edge over which a reflection fades into the probes' (the last fifth of ssrMaxDistance fades too).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub ssrFade: f32,
    /// How much of the reflection replaces the probes' and the environment's where it resolved; 1 is physical (weighted by the surface's Fresnel and lobe as the probes' are).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub ssrIntensity: f32,
    /// The roughest surface traced: rougher ones keep the probes' reflection, and the last quarter below it fades into them.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub ssrMaxRoughness: f32,
    /// Half (the default): one ray per 2x2 block, a different pixel of the block each frame, denoised on the blocks and upsampled to the pixels by their depth, normal and roughness. Full: one ray per pixel, denoised at full resolution.
    #[og::default(half)]
    pub ssrResolution: AoResolution,
    #[og::group("Custom passes")]
    /// Custom post passes in order (og.load.post), at most RenderCapabilities.maxCustomPosts (8), each over the one before, after depth of field and motion blur, before exposure and bloom, reading depth and normals (the prepass). A 0 is skipped, as is one failing to compile (og.render.postErrors).
    pub custom: List<Post, 8>,
}

/// Rain on the camera's lens: where the weather's rain reaches the camera, its drops land on the front glass, sit until they are too heavy, join and run down it, each showing the scene upside down as the small lens it is. None land under a roof, few on a lens turned from the rain; they dry in minutes, and a cut of the camera (og.render.snapCamera) is to a dry lens. Where the wind blows the mist of an og.River's fall at the camera, that wets it too, under a clear sky as in rain. A perspective 3D camera's, on a full renderer.
/// On by default: a 3D world that never names it draws it at these defaults, unless og.Stylise or og.MaterialStyle restyles its frame, with no world or save state; `enabled: false` turns it off. A dry lens costs nothing. Initially off in a 2D project. Read after each tick; it never feeds back into the simulation.
#[og::resource]
pub struct LensRain {
    /// Let the rain wet the lens. Turning it off dries the glass at once. Initially false in a 2D project.
    #[og::default(true)]
    pub enabled: bool,
    /// How much of the rain falling at the lens lands on it: 1 a bare lens, less one under a hood.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub amount: f32,
}

/// Lens flare, as Filament's screen-space flare (after John Chapman): ghosts and a halo of the bright parts of the bloom chain's first level mirrored through the frame's centre, plus ghosts of the sun and up to seven point and spot lights weighted by how much of each the depth shows, added before the tone curve in exposed light, after bloom and TAA, at a quarter of the frame.
/// Off by default. Read after each tick; it never feeds back into the simulation, and a world that never names this resource keeps the type table, saves and hash it had without it.
#[og::resource]
pub struct LensFlare {
    /// Draw the lens flare.
    pub enabled: bool,
    /// How much of the flare is added (Filament adds its flare at its bloom strength, 0.1).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Ghosts per bright spot, along the line through the centre of the frame; 0 is none.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(16)]
    pub ghosts: u32,
    /// How far apart the ghosts are, as a fraction of the way to the centre.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub ghostSpacing: f32,
    /// The exposed brightness above which a spot casts ghosts (each screen-space tap clamps at 1, display white; a source's own ghosts stay in proportion to its light).
    #[og::default(10)]
    #[og::min(0)]
    #[og::tunable]
    pub ghostThreshold: f32,
    /// The halo ring's radius, as a fraction of the frame's height.
    #[og::default(0.28)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::tunable]
    pub haloRadius: f32,
    /// The halo ring's thickness, as a fraction of the frame's height; 0 is no halo.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::tunable]
    pub haloThickness: f32,
    /// The exposed brightness above which a spot feeds the halo.
    #[og::default(10)]
    #[og::min(0)]
    #[og::tunable]
    pub haloThreshold: f32,
    /// How far the screen-space ghosts' red and blue split along the line to the centre, as a fraction of the frame (Filament's default is 0.005). Each ghost also takes one coating tint, amber, teal and violet in turn.
    #[og::default(0.001)]
    #[og::min(0)]
    #[og::tunable]
    pub chromaticAberration: f32,
    /// Filament's starburst: the halo streaked by an angular pattern round the centre of the frame that turns as the camera turns (Filament streaks the whole flare; here the ghosts stay smooth discs).
    #[og::default(true)]
    pub starburst: bool,
    /// The sun's own flare: a disc of the sun's size in the sky (0.27 degrees without a drawn disc), weighted by the share of it the depth shows as sky; the sky round it is kept out of the screen-space ghosts. 0 is none (no ghosts of the sun at all); 1 lets its ghosts reach full strength.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub sun: f32,
    /// The point and spot lights' own flares: each a 0.2 m disc of the light's radiance at its position (a spot only seen from inside its cone), hidden where the depth lies more than 0.2 m in front of it; its bulb is kept out of the screen-space ghosts. 0 is none.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub lights: f32,
}

/// Bounced diffuse light: a grid of probes ahead of the camera in cascades (RenderSettings.giCascades, each twice as coarse and far as the one before), each casting rays (RenderSettings.giRays) through a simplified copy of the scene (meshes and terrains) every few frames, gathers light from every side, the sky included, so every lit surface takes the light the scene around it sends and the sky it sees, its shadowed sides and rooms dark. Where RenderSettings.screenSpaceGi draws (by default and in the high preset), screen-space rays add the near detail the probes are too coarse for. An IrradianceRegion's probes win inside its box. Read after each tick; never affects simulation.
/// On by default: a 3D world that never names it draws it at these defaults, with no world or save state; `enabled: false` turns it off. Initially off in a 2D project. Past the cascades, without it, and where the quality or the device draws none, surfaces take the sky's light occluded by ambient occlusion alone.
#[og::resource]
#[og::split(render3d)]
pub struct GlobalIllumination {
    /// Bounce the light. Initially false in a 2D project.
    #[og::default(true)]
    pub enabled: bool,
    /// Scales the bounced light; 1 is physical. The sky's light and emission are not scaled, only what surfaces bounce.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// The distance between neighbouring probes of the finest cascade (16 × 8 × 16 probes ahead of the camera); each next cascade's probes are twice as far apart, reaching twice as far. About a third of a room's size indoors, a few metres outdoors.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::unit(m)]
    pub spacing: f32,
    /// The graphics quality's switch: false traces none (IrradianceRegion's bakes still draw) and enabled keeps the game's choice. og.render.applyQuality writes it (true in every preset: the low one traces one cascade of 32 rays) on a world that has this resource; a game that names the resource after applying a preset applies the preset again.
    #[og::default(true)]
    pub allowed: bool,
}
