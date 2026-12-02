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
    /// The strength of the map's light on every surface, as three.js scene.environmentIntensity; while a map is set it replaces RenderSettings.environmentIntensity.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Turns the map about +Y, as three.js scene.environmentRotation.y: positive turns what was at +X towards -Z. The light and the background turn together.
    #[og::unit(rad)]
    #[og::tunable]
    pub rotation: f32,
    /// Draw the map behind the scene, as three.js scene.background = the environment (Camera.background, og.Sky and RenderSettings.sky give way); false leaves the background as they set it.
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
    /// A hemisphere light's sky colour (linear), as three.js HemisphereLight.color: diffuse-only ambient light mix(hemiGround, hemiSky, 0.5 n.y + 0.5) * hemiIntensity, darkened by ambient occlusion like the map's light. Unlike light baked into the map it adds no reflection.
    #[og::default(1, 1, 1)]
    pub hemiSky: Color,
    /// The hemisphere light's ground colour (linear), as three.js HemisphereLight.groundColor.
    #[og::default(0, 0, 0)]
    pub hemiGround: Color,
    /// The hemisphere light's intensity, as three.js HemisphereLight.intensity; 0 (the default) is off.
    #[og::default(0)]
    #[og::min(0)]
    #[og::tunable]
    pub hemiIntensity: f32,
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

/// How a sprite, trail, ribbon or beam is blended over what is below it. Sprites default to alpha; trails, ribbons and beams to additive.
pub enum Blend {
    /// Ordinary alpha blending: smoke, dust, tyre marks, solid shapes.
    alpha,
    /// Added (light, fire, magic, glowing streaks, lasers): order-independent within a layer.
    additive,
}

/// A Blend field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = Blend)]
pub struct Blend;

/// How a world sprite turns towards the camera that draws it: a billboard (three.js Sprite), a mode of og.Sprite and SpriteDesc. The turn is computed on the GPU from each drawing camera's own axes, so it never feeds back into the simulation. It turns about its anchor (a nine-slice as one panel), `rotation` still turns it in its plane, and its drop shadow is cast by the quad stood upright facing the sun. Without sortY, and tone mapped, it sorts back to front among the transparent meshes by its anchor's view depth; otherwise it keeps the sprite order. World text takes the same modes.
pub enum SpriteFacing {
    /// In the world's xy plane facing +z, as every sprite before billboards.
    none,
    /// In the camera's view plane: its x along the camera's right, its y along its up, as particle billboards (smoke, glints, impostors seen from any side).
    camera,
    /// Upright, turned about the world's y axis towards the camera: its y stays +y, its x the camera's right laid level. Trees, characters and props that must stand while the camera looks down on them.
    cameraY,
}

/// A SpriteFacing field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SpriteFacing)]
pub struct SpriteFacing;

/// The post stack beyond RenderSettings, and camera shake. Half-resolution GTAO is on initially in 3D, off in 2D; low quality disables it. Other effects default off and record no pass. Read after each tick; never feeds back into simulation.
/// AO, outlines, depth of field, motion blur and god rays turn on the depth-normal prepass. Grading, the colour adjustments, vignette, aberration, grain and the flash apply to the display colour after tone mapping, lens distortion bends the result, and the overlay comes after all of it.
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
    /// Half (the default) searches and blurs at half resolution with a normal- and depth-aware upsample; full searches every pixel. QualityPreset.high sets RenderSettings.aoResolution to full.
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
    /// The line colour, linear.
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
    /// Per-object and camera motion blur along the screen-space velocity.
    pub motionBlur: bool,
    /// The shutter as a fraction of the frame (0.5 is a 180 degree shutter).
    #[og::default(0.5)]
    #[og::min(0)]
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
    #[og::group("God rays")]
    /// Screen-space light shafts from the DirectionalLight (the sun must be in front of the camera). The sun casts them with its own light, as a source of a fixed angular size whatever size its disc is drawn, dimmed by the clouds over it; the bright sky around it adds its own.
    pub godRays: bool,
    /// How bright the shafts are.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::tunable]
    pub godRaysIntensity: f32,
    /// How fast the rays fade along their length.
    #[og::default(0.965)]
    #[og::min(0.5)]
    #[og::max(1)]
    pub godRaysDecay: f32,
    /// How far towards the sun each ray samples (a fraction of the distance).
    #[og::default(1)]
    #[og::min(0)]
    pub godRaysDensity: f32,
    /// A linear tint on the light the rays carry.
    #[og::default(1, 1, 1)]
    pub godRaysTint: Color,
    /// Taps per ray.
    #[og::default(48)]
    #[og::min(8)]
    #[og::max(128)]
    pub godRaysSamples: u32,
    /// Brightness (linear, before exposure) below which the sky and the sun carry no rays: only what is brighter casts shafts.
    #[og::default(2)]
    #[og::min(0)]
    pub godRaysThreshold: f32,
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
    #[og::group("Camera shake")]
    /// Camera shake held at a fixed level (decay it yourself): 0 none, 1 the most (the amplitude is trauma squared). Prefer og.camera.shake, which decays by itself; the frame shakes by the larger of the two. Smooth value noise by the tick, so a replay shakes the same. Visual only.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub shakeTrauma: f32,
    /// The largest offset at trauma 1, as a fraction of the view height.
    #[og::default(0.05)]
    #[og::min(0)]
    pub shakeMaxOffset: f32,
    /// The largest roll at trauma 1.
    #[og::default(3)]
    #[og::min(0)]
    #[og::unit(deg)]
    pub shakeMaxRoll: f32,
    /// How fast the shake moves.
    #[og::default(12)]
    #[og::min(0)]
    #[og::unit(hz)]
    pub shakeFrequency: f32,
    /// The shake's noise seed.
    pub shakeSeed: u32,
    #[og::group("Screen-space reflections")]
    /// Denoised stochastic SSR (FidelityFX SSSR/Frostbite): GGX rays up to ssrMaxRoughness reflect the previous lit frame; misses keep probes and environment. Opaque perspective 3D; needs the prepass. On by default in 3D; an authored false turns it off, and a look keeps it unless the look names it.
    pub ssr: bool,
    /// How far a reflected ray marches, in world units; the last fifth fades into the probes'. The march's cost is set by ssrSteps, not by the distance.
    #[og::default(100)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub ssrMaxDistance: f32,
    /// How far behind the depth buffer a surface is taken to extend: a ray passing behind a surface by less than this hits it.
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

/// How GlobalIllumination bounces the light.
pub enum GiMethod {
    /// In screen space: rays through the depth-normal prepass take the light the previous frame showed where they hit. Fine detail and contact, but nothing from off screen or behind what the screen shows.
    screen,
    /// With probes: a grid of probes around the camera, each casting rays through a simplified copy of the scene (meshes and terrains) every few frames, gathers light from every side, sky included; every lit surface takes its ambient light from the nearby probes that see it. Coarse: probeSpacing apart.
    probes,
    /// Probes for the light from the whole scene and the sky, the screen-space rays for the detail they see.
    both,
}

/// A GiMethod field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = GiMethod)]
pub struct GiMethod;

/// Bounced diffuse light from screen-space rays, probes, or both. Hits occlude ambient light (PostEffects.ao supplies that term when on). Read after each tick; never affects simulation.
/// 3D without this resource draws physical-intensity screen and probe GI without adding world or save state. A look that names it keeps that default for each field it does not name; a game that adds the resource itself starts it disabled. Low suppresses GI; medium keeps authored resolution (half by default), high uses full.
#[og::resource]
#[og::split(render3d)]
pub struct GlobalIllumination {
    /// Bounce the light.
    pub enabled: bool,
    /// In screen space, with probes, or both.
    pub method: GiMethod,
    /// Scales the bounced light; 1 is physical. With probes the sky's light and emission are not scaled, only what surfaces bounce.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// How far each ray travels at most: the reach of a bounce. A ray also stops where it leaves the screen, its steps spread over what it crosses on screen. With probes (`both`) the rays reach one probe spacing at most: farther, the probes give the light.
    #[og::default(16)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// How far behind the depth buffer a surface is taken to extend: a ray passing behind a surface by less than this hits it.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub thickness: f32,
    /// Steps along each ray: more finds thinner things and gives a smoother still frame.
    #[og::default(16)]
    #[og::min(4)]
    #[og::max(64)]
    pub steps: u32,
    /// Rays per pixel each frame, two to a line across the pixel (an odd count is the next even one); each gathers every surface along it, so two give the whole bounce. More is smoother and costlier (TAA adds the frames' rays together).
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(16)]
    pub rays: u32,
    /// How much of the ambient light the rays that hit something take away (1 physical, 0 the bounce is only added); not read while PostEffects.ao is on, whose term occludes.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub occlusion: f32,
    /// Half (the default) traces a quarter of the rays with a normal- and depth-aware upsample; full traces every pixel. With PostEffects.ao on, the AO is drawn at this resolution too. RenderSettings.aoResolution replaces it as it replaces the AO's; QualityPreset.high sets that to full.
    #[og::default(half)]
    pub resolution: AoResolution,
    /// With probes: the distance between neighbouring probes of the finest cascade (16 × 8 × 16 probes around the camera); each next cascade's probes are twice as far apart, reaching twice as far. About a third of a room's size indoors, a few metres outdoors.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::unit(m)]
    pub probeSpacing: f32,
    /// With probes: how many cascades, each doubling the reach of the one before (the first is updated every frame, the next every second frame, then every fourth).
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(4)]
    pub probeCascades: u32,
    /// With probes: rays each probe casts when it is updated; more is smoother and costlier.
    #[og::default(64)]
    #[og::min(32)]
    #[og::max(256)]
    pub probeRays: u32,
    /// The graphics quality's switch: false draws none and enabled keeps the game's choice. og.render.applyQuality writes it (false in the low preset, true in medium and high) on a world that has this resource; a game that names the resource after applying a preset applies the preset again.
    #[og::default(true)]
    pub allowed: bool,
}
