// 3D particle fluids drawn as a screen-space surface (og-physics'
// og.Fluid3D, fluid3d.rs): the particles, uploaded by the CPU each frame
// as instances, are drawn as sphere imposters twice, once for the nearest
// view depth (a depth test, its own target) and once added up for the
// thickness and colour (each sphere's chord through the pixel, weighted
// by the fluid's optical density). fluid3d_blur.wgsl smooths the depth
// with the narrow-range filter, and the composite, drawn in the main
// pass after the scene is copied, rebuilds the surface from it: normals
// from the smoothed depth, the copied scene seen along the ray refracted
// through its thickness and absorbed per channel (Beer-Lambert), the sun (with its shadows), the image-based
// light and the clustered local lights scattered by its colour, the
// environment reflected by Schlick's Fresnel, and fog; over it the white
// water (below), lit on the face its threads make. It writes its
// depth, so what is drawn after it sorts against it. No storage buffer,
// no compute. Prepended by frame.wgsl,
// lighting.wgsl and the light tables (clusters.rs).

struct FluidUniform {
  right: vec4<f32>,    // xyz: the camera's right, w: pixels per metre at view depth 1 (perspective) or per metre (orthographic)
  up: vec4<f32>,       // xyz: the camera's up, w: reflectivity
  screen: vec4<f32>,   // w, h, 1/w, 1/h
  look: vec4<f32>,     // x: refraction, y: 1 orthographic, z: optical density per metre of fluid, w: particle radius
  scattered: vec4<f32>, // rgb: the share of the light it takes that it scatters back, w: 1 where it is told, of water (0: its colour, evenly)
};

@group(1) @binding(0) var<uniform> fluid: FluidUniform;
@group(1) @binding(1) var fluid_depth: texture_2d<f32>;   // the smoothed view depth (FAR_DEPTH: none)
@group(1) @binding(2) var fluid_thick: texture_2d<f32>;   // rgb: colour x density, a: optical depth
@group(1) @binding(3) var scene_color: texture_2d<f32>;   // the scene drawn so far
@group(1) @binding(4) var fluid_sampler: sampler;
@group(1) @binding(5) var scene_depth: texture_2d<f32>;   // the prepass's view depth
@group(1) @binding(6) var fluid_white: texture_2d<f32>;   // r: the white water's optical depth, g: the same times its view depth (WHITE_DEPTH), b: the same times how much it is falling water, a: the same times its evenly spread share (SphereOut.sheet)
@group(1) @binding(7) var fluid_front: texture_2d<f32>;   // r: the view depth of the white water's face (FAR_DEPTH: none)
@group(1) @binding(8) var fluid_within: texture_2d<f32>;  // at half the size, the light within the white water (within): rg white_middle, b the sun's share, a 1 (0: no white water)

// The white water: the share of a particle the air has broken into drops is no surface but a volume of them, a
// Gaussian of optical depth about the particle (its drops' cross-section over the space it is spread through), added
// up beside the thickness with its view depth. The composite lights that volume as the many-times-scattering white
// it is: the two-stream slab of a conservative, forward-scattering medium (water_curtain.wgsl), which sends back
// 1 - T of the light on it and passes T = 1 / (1 + 3/4 tau (1 - g)), so a veil of spray is grey from the sun's side
// and glows from the far side, and the body of a fall is white from both. Its faces are the volume's own shape: it
// stands toward the eye where it is thicker and nearer.

// What the white water's view depth is stored times, so that a thick column far off stays within a half float.
const WHITE_DEPTH: f32 = 0.03125;
// The share of a particle the air has broken (its foam) from which its white water is torn into threads, and by
// which it is threads alone. Under the first it is the aerated layer on a sheet's faces: spread evenly, with no
// thread to stand as a face.
const WHITE_TORN: vec2<f32> = vec2<f32>(0.3, 0.9);
// The Gaussian's extent in its sigmas, and its integral over the unit disc less the cut at its rim.
const WHITE_SIGMAS: f32 = 4.5;
const WHITE_NORM: f32 = 0.2086;
// What the eye holds of a moving drop (s): it draws falling water out into threads as a camera's shutter does.
const WHITE_SHUTTER: f32 = 0.033;
// The optical depth of one of the clumps and ligaments the drops come in: the white water along a pixel is so many
// of them, each all but opaque, and the pixel shows them by how much of it they cover. A thin edge of a fall is a
// few white threads with the scene between them, not an even grey veil.
const WHITE_CLUMP: f32 = 6.0;
// Drops in air scatter forward (Mie, some millimetres across).
const WHITE_G: f32 = 0.85;
// What the drops' water returns of the light it scatters.
const WHITE_ALBEDO: vec3<f32> = vec3<f32>(0.93, 0.96, 0.98);
// How wide the threads are that falling water's drops come in (m): the ligaments a torn sheet draws out, some
// centimetres across. Drawn no finer than two pixels.
const WHITE_THREAD: f32 = 0.02;
// How much narrower across its way than the drops are spread a particle's face is: water falls drawn out along its
// way, and the drops about it are the spray off that.
const WHITE_SLIM: f32 = 1.6;
// The share of the white water's optical depth that is fine drops between its threads: what a pixel shows of it
// where no thread's face is.
const WHITE_FINE: f32 = 0.3;

// How far before and behind their mean depth the drops along a pixel stand, at most (m).
const WHITE_DEEP: f32 = 0.3;

const NONE: f32 = 1.0e8;

struct SphereOut {
  @builtin(position) clip: vec4<f32>,
  // The point's place on the quad from the particle's centre, along the camera's right and up (m).
  @location(0) off: vec2<f32>,
  @location(1) center: vec3<f32>,
  // The radius of what the air has left of it as the surface's sphere.
  @location(2) radius: f32,
  @location(3) color_k: vec4<f32>,
  // Drop fraction, optical cross-section (m²) and radius of the distribution (m).
  @location(4) white: vec3<f32>,
  // xy the way its drops streak on the quad (unit, along right and up), z half their streak's length over the radius
  // they are spread over (m)
  @location(5) streak: vec3<f32>,
  // x how much it is falling water (fast, and down or up more than across), y the share of its white water that is
  // spread evenly, not torn into threads (WHITE_TORN), z the packed parcel tag
  @location(6) @interpolate(flat, either) sheet: vec3<f32>,
};

// visual_fluid.draw and draw_secondary: negative phase for a jet,
// zero for ordinary liquid, 1 + phase for spray, 2 + phase for mist,
// 3 + emergence for pool water.
struct ParcelKind {
  jet: bool,
  spray: bool,
  mist: bool,
  secondary: bool,
  emerged: f32,
};

fn parcel_kind(tag: f32) -> ParcelKind {
  let spray = tag >= 1.0 && tag < 2.0;
  let mist = tag >= 2.0 && tag < 3.0;
  return ParcelKind(tag < 0.0, spray, mist, spray || mist, select(1.0, tag - 3.0, tag >= 3.0));
}

@vertex
fn vs_sphere(
  @builtin(vertex_index) vi: u32,
  @location(0) center_radius: vec4<f32>,
  @location(1) color_k: vec4<f32>,
  @location(2) white: vec4<f32>,
  @location(3) flow: vec4<f32>,
) -> SphereOut {
  // A submerged pool parcel contributes pressure and contact events,
  // not another refracting surface over the river's own water.
  let kind = parcel_kind(flow.w);
  let emerged = kind.emerged;
  let c = quad_corner(vi) * 2.0 - 1.0;
  let air = clamp(white.x, 0.0, 1.0);
  let r = center_radius.w * pow(emerged * (1.0 - air), 1.0 / 3.0);
  // Its drops as the eye holds them: drawn out along their way by what they move while it does (WHITE_SHUTTER).
  let across_view = vec2<f32>(dot(flow.xyz, fluid.right.xyz), dot(flow.xyz, fluid.up.xyz));
  let speed = length(across_view);
  let along = select(vec2<f32>(1.0, 0.0), across_view / max(speed, 1e-6), speed > 1e-3);
  var drawn = select(0.0, white.z, air > 0.0 && center_radius.w > 0.0 && emerged > 0.0);
  // Filter subpixel drops over a pixel without increasing optical area.
  if (kind.secondary && drawn > 0.0) {
    let depth = select(max(view_depth_of(center_radius.xyz), 1e-3), 1.0, fluid.look.y > 0.5);
    // Convolve the three-sigma support with the pixel footprint. The
    // normalized bell below dilutes peak extinction in both dimensions.
    let footprint = 1.5 * depth / fluid.right.w;
    drawn = length(vec2f(drawn, footprint));
  }
  // Project the ellipsoid's axial radius (white.w) onto the view plane.
  // Seen end-on, the kernel is circular. The integral in fs_white is
  // independent of its aspect ratio and of the shutter interval.
  let fast = length(flow.xyz);
  let side_on = saturate(speed / max(fast, 1e-6));
  let axial = max(drawn, white.w);
  let projected = sqrt(mix(drawn * drawn, axial * axial, side_on * side_on));
  // Broken water loses correlation across the parcel. Only the motion
  // within one coherent diameter contributes to a single bright streak.
  let travel = WHITE_SHUTTER * speed;
  let blur = select(travel, mix(travel, min(travel, 2.0 * drawn), air), kind.jet);
  // A uniform shutter of travel L adds L²/12 to the variance.
  let shutter = sqrt(projected * projected + 0.75 * travel * travel);
  let long = select(0.0, select(projected + 0.5 * blur, shutter, kind.secondary) - drawn, drawn > 0.0);
  let half = vec2<f32>(max(r, drawn + long), max(r, drawn));
  let off = along * (c.x * half.x) + vec2<f32>(-along.y, along.x) * (c.y * half.y);
  let world = center_radius.xyz + fluid.right.xyz * off.x + fluid.up.xyz * off.y;
  var o: SphereOut;
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  o.off = off;
  o.center = center_radius.xyz;
  o.radius = r;
  o.color_k = color_k;
  o.white = vec3<f32>(air, white.y * emerged, drawn);
  o.streak = vec3<f32>(along, long);
  o.sheet = vec3<f32>(
    smoothstep(1.0, 3.0, fast) * smoothstep(0.5, 0.9, abs(flow.y) / max(fast, 1e-3)),
    1.0 - smoothstep(WHITE_TORN.x, WHITE_TORN.y, air),
    flow.w,
  );
  if (kind.secondary) { o.sheet = vec3f(1.0, 1.0, flow.w); }
  return o;
}

struct DepthOut {
  @location(0) depth: vec4<f32>,
  @builtin(frag_depth) frag: f32,
};

// The nearest point of the spheres: its view depth, tested in depth.
@fragment
fn fs_depth(in: SphereOut) -> DepthOut {
  let corner = in.off / max(in.radius, 1e-6);
  let rr = dot(corner, corner);
  let z = sqrt(max(1.0 - rr, 0.0));
  let on_quad = in.center + fluid.right.xyz * in.off.x + fluid.up.xyz * in.off.y;
  let front = on_quad - frame.view_forward.xyz * (in.radius * z);
  let d = view_depth_of(front);
  let scene = textureLoad(scene_depth, vec2<i32>(in.clip.xy), 0).r;
  // A particle more than half drops is none of the surface.
  if (rr > 1.0 || d > scene || in.white.x > 0.5) { discard; }
  let c = frame.view_proj * vec4<f32>(front, 1.0);
  var o: DepthOut;
  o.depth = vec4<f32>(d, 1.0, 0.0, 0.0);
  o.frag = clamp(c.z / max(abs(c.w), 1e-6), 0.0, 1.0);
  return o;
}

// Each sphere's chord through the pixel, cut where it passes behind the
// scene, weighted by its optical density (color_k.w: -ln(1 - opacity) per
// metre times the particle's share of the volume), added up.
@fragment
fn fs_thick(in: SphereOut) -> @location(0) vec4<f32> {
  let corner = in.off / max(in.radius, 1e-6);
  let rr = dot(corner, corner);
  let z = sqrt(max(1.0 - rr, 0.0));
  let center_depth = view_depth_of(in.center);
  let front = center_depth - in.radius * z;
  let scene = textureLoad(scene_depth, vec2<i32>(in.clip.xy), 0).r;
  let chord = clamp(scene - front, 0.0, 2.0 * in.radius * z);
  if (rr > 1.0 || chord <= 0.0) { discard; }
  let w = chord * in.color_k.w;
  return vec4<f32>(in.color_k.rgb * w, w);
}

// A parcel in free flight holds a narrow ligament and a diffuse halo.
// Contract its Gaussian across the velocity, not along it. The reciprocal
// width in the integral keeps the parcel's optical cross-section unchanged.
fn ligament(in: SphereOut, reach: f32, along: f32) -> vec3f {
  if (!parcel_kind(in.sheet.z).jet) { return vec3f(0.0, 1.0, 0.0); }
  let phase = -in.sheet.z - 1.0;
  let depth = select(max(view_depth_of(in.center), 1e-3), 1.0, fluid.look.y > 0.5);
  let pixels = reach * fluid.right.w / depth;
  let eddy = grad_noise2(vec2f(phase * 61.0, along * (2.0 + 4.0 * phase)), 59u);
  let width = mix(1.0, clamp(0.12 + 0.24 * phase + 0.24 * eddy, min(1.0, 1.5 / max(pixels, 1e-3)), 1.0), in.sheet.x);
  let offset = clamp(phase - 0.5 + 0.15 * eddy, -1.0, 1.0) * (1.0 - width);
  return vec3f(offset, width, 0.85 * (1.0 - width));
}

@fragment
fn fs_white(in: SphereOut) -> @location(0) vec4<f32> {
  let center_depth = view_depth_of(in.center);
  let scene = textureLoad(scene_depth, vec2<i32>(in.clip.xy), 0).r;
  let reach = max(in.white.z, 1e-4);
  let long = reach + in.streak.z;
  let at = vec2<f32>(dot(in.off, in.streak.xy) / long, dot(in.off, vec2<f32>(-in.streak.y, in.streak.x)) / reach);
  let q = dot(at, at);
  let broad = max(exp(-WHITE_SIGMAS * q) - exp(-WHITE_SIGMAS), 0.0);
  var kernel = broad;
  let kind = parcel_kind(in.sheet.z);
  // The visible chord vanishes at the rim. A constant depth slab would
  // leak a cloud through a rock even where only its fringe overlaps it.
  let chord = select(reach, reach * sqrt(max(1.0 - q, 1e-6)), kind.secondary);
  let part = saturate((scene - center_depth + chord) / (2.0 * chord));
  let standing = select(part, smoothstep(0.0, 1.0, part), kind.mist);
  let holds = in.white.x * in.white.y * standing;
  if (holds > 0.0 && (kind.spray || kind.jet)) {
    // A parcel represents many drops. Divide its optical area between
    // velocity-aligned packets, resolving them only above a pixel: what is
    // finer covers its share of one. A jet's are its thread until it breaks,
    // strung along it and overlapping, and leave it as clumps by the share
    // of it the air has broken.
    let depth = select(max(center_depth, 1e-3), 1.0, fluid.look.y > 0.5);
    let pixel = vec2f(1.5 * depth) / (fluid.right.w * vec2f(long, reach));
    let seed = bitcast<u32>(in.sheet.z);
    // A splash is single drops, each drawn out by its own travel while the
    // shutter is open (the variance vs_sphere added) and as wide as it is.
    // Over a radius there are as many as its -3/2 power, from the largest
    // (color_k.w) down to a tenth of it. The largest stand apart, each with
    // its own share of the area; the rest are the haze.
    let travel = 0.577 * sqrt(max(1.0 - reach * reach / (long * long), 0.0));
    let widest = in.color_k.w;
    let count = in.white.y / (0.421 * widest * widest);
    let strand = ligament(in, reach, at.x);
    var drops = 0.0;
    var apart = 0.0;
    const PACKETS = 48.0;
    // A thread's lie over each other along it, so a few draw it whole; it
    // takes the rest on as it breaks, the last by its share of one.
    let many = select(clamp(2.0 * PACKETS * in.white.x, 12.0, PACKETS), min(count, PACKETS), kind.spray);
    // Its share of the area is the same whichever packets a pixel meets.
    let loose = mix(strand.z, 0.42, in.white.x);
    if (kind.jet) { apart = loose; }
    for (var j = 0u; f32(j) < many; j++) {
      let sample = seed + 4u * j;
      let aside = hash_unit(sample + 1u) * 2.0 - 1.0;
      var share = loose * min(many - f32(j), 1.0) / many;
      // How wide it is: at most, for a jet's.
      var across = 0.16;
      if (kind.spray) {
        // The j-th largest of `count`, in the largest's radius. A disc's
        // Gaussian reaches half as far again as its edge.
        let wide = pow(1.0 + 30.6 * (f32(j) + hash_unit(sample + 2u)) / count, -2.0 / 3.0);
        across = 1.5 * wide * widest / reach;
        share = 2.0 * PI * wide * wide / (0.421 * count);
        apart += share;
      }
      across = min(1.0, max(across, pixel.y));
      // The wider it is the nearer the middle it stands, by no more than it
      // grows: what its widest misses, it misses. Most miss a pixel.
      var middle = aside * (1.0 - across);
      if (kind.jet) {
        across = mix(strand.y, across, in.white.x);
        middle = mix(strand.x, middle, in.white.x);
      }
      if (abs(at.y - middle) >= across) { continue; }
      var offset = vec2f(hash_unit(sample) * 2.0 - 1.0, middle);
      var span = vec2f(travel, across);
      if (kind.spray) {
        span.x = min(1.0, max(span.x, pixel.x));
        offset.x *= 1.0 - span.x;
      } else {
        span = min(vec2f(1.0), max(mix(vec2f(0.10, 0.045), vec2f(0.37, 0.16), hash_unit(sample + 2u)), pixel));
        offset = vec2f(offset.x, aside) * (1.0 - span);
        span = mix(vec2f(0.6, strand.y), span, in.white.x);
        offset = mix(vec2f(0.4 * offset.x, strand.x), offset, in.white.x);
      }
      let delta = (at - offset) / span;
      drops += share * max(exp(-WHITE_SIGMAS * dot(delta, delta)) - exp(-WHITE_SIGMAS), 0.0) / (span.x * span.y);
    }
    // Few drops can sum to a little more than their mean.
    kernel = broad * max(1.0 - apart, 0.0) + drops;
  }
  let bell = kernel / (WHITE_NORM * PI * reach * long);
  let tau = holds * bell;
  if (tau <= 0.0) { discard; }
  // Store the centre of the part in front of the scene. The centre of the whole tuft can be behind the
  // occluder, losing even its visible drops to the composite's depth test.
  let visible_depth = center_depth - chord * (1.0 - part);
  return vec4<f32>(tau, tau * visible_depth * WHITE_DEPTH, tau * in.sheet.xy);
}

// Nearest face of the velocity-aligned drop volumes, tested against scene depth.
@fragment
fn fs_front(in: SphereOut) -> DepthOut {
  let center_depth = view_depth_of(in.center);
  let scene = textureLoad(scene_depth, vec2<i32>(in.clip.xy), 0).r;
  let reach = max(in.white.z, 1e-4);
  let long = reach + in.streak.z;
  // Metres along its way and across it.
  let off = vec2<f32>(dot(in.off, in.streak.xy), dot(in.off, vec2<f32>(-in.streak.y, in.streak.x)));
  let at = off / vec2<f32>(long, reach);
  let stands = sqrt(max(1.0 - at.x * at.x - WHITE_SLIM * WHITE_SLIM * at.y * at.y, 0.0));
  // Neither spray nor a jet has a thread's face: a jet is the clear surface until it breaks and drops after.
  let kind = parcel_kind(in.sheet.z);
  let loose = kind.secondary || kind.jet;
  // Its clumps cover the share of it they do of a pixel through its middle (the composite's cover): so much of
  // it is face, from its middle out, the rest left to what is behind it.
  let through = in.white.x * in.white.y * (1.0 - exp(-WHITE_SIGMAS)) / (WHITE_NORM * PI * reach * long);
  let covers = (1.0 - exp(-through / WHITE_CLUMP)) * (1.0 - in.sheet.y);
  let on_quad = in.center + fluid.right.xyz * in.off.x + fluid.up.xyz * in.off.y;
  let front = on_quad - frame.view_forward.xyz * (reach * stands);
  let d = view_depth_of(front);
  if (loose || stands <= 1.0 - covers || d > scene) { discard; }
  let c = frame.view_proj * vec4<f32>(front, 1.0);
  var o: DepthOut;
  o.depth = vec4<f32>(d, 1.0, 0.0, 0.0);
  o.frag = clamp(c.z / max(abs(c.w), 1e-6), 0.0, 1.0);
  return o;
}

// The view depth of the white water's face at `px`: NONE where there is none.
fn front_at(px: vec2<i32>) -> f32 {
  if (any(px < vec2<i32>(0)) || any(px >= vec2<i32>(fluid.screen.xy))) { return NONE; }
  let d = textureLoad(fluid_front, px, 0).r;
  return select(d, NONE, d >= NONE);
}

// The white water at `pos` (pixels): x its optical depth, y its view depth (`or` where there is none).
// Past the edge of the view it goes on as it is there: ended there, it turned its faces to the edge.
fn white_at(pos: vec2<f32>, or: f32) -> vec2<f32> {
  let at = clamp(pos, vec2<f32>(0.5), fluid.screen.xy - 0.5);
  let w = textureSampleLevel(fluid_white, fluid_sampler, at * fluid.screen.zw, 0.0).rg;
  return vec2<f32>(w.x, select(or, w.y / (max(w.x, 1e-6) * WHITE_DEPTH), w.x > 1e-4));
}

// Where the light on the white water about `pos` (pixels) is found: x the mean view depth of all of it within
// WHITE_DEEP, y how far its own depths spread about that (m). Light crosses drops many times before it leaves them, so
// it differs over the volume and not from one drop to the next. Each pixel's own mean depth jumps with the few drops
// it holds: lit there, neighbours fell either side of a shadow's edge, or in another probe's light, and drew as
// splinters and dark specks.
fn white_middle(pos: vec2<f32>, d: f32, px_per_m: f32) -> vec2<f32> {
  const TAPS = 16;
  let far = clamp(WHITE_DEEP * px_per_m, 1.0, 96.0);
  var sum = vec3<f32>(0.0);
  for (var k = 0; k < TAPS; k++) {
    let t = (f32(k) + 0.5) / f32(TAPS);
    let a = f32(k) * 2.399963;
    let w = white_at(pos + vec2<f32>(cos(a), sin(a)) * (far * sqrt(t)), d);
    // From `d`: a depth's square loses the spread far off.
    let off = w.y - d;
    sum += w.x * (1.0 - t) * vec3<f32>(1.0, off, off * off);
  }
  if (sum.x <= 1e-4) { return vec2<f32>(d, 0.0); }
  let mean = sum.y / sum.x;
  return vec2<f32>(d + mean, sqrt(max(sum.z / sum.x - mean * mean, 0.0)));
}

// The white water at `pos` (pixels) by its optical depth: x how much of it is falling water, y the share of it
// spread evenly and not torn into threads (SphereOut.sheet).
fn white_sheet_at(pos: vec2<f32>) -> vec2<f32> {
  if (any(pos < vec2<f32>(0.0)) || any(pos >= fluid.screen.xy)) { return vec2<f32>(0.0); }
  let w = textureSampleLevel(fluid_white, fluid_sampler, pos * fluid.screen.zw, 0.0);
  return saturate(w.ba / max(w.r, 1e-6));
}

// The face the pixel `px` shows: none where loose drops, which have no face, stand nearer than the white water's own
// (its mean depth is before the face). They hide it, and a pixel drawn as the thread behind them was a dark hole.
fn face_at(px: vec2<i32>) -> f32 {
  let face = front_at(px);
  return select(face, NONE, white_at(vec2<f32>(px) + 0.5, NONE).y < face);
}

struct FullOut { @builtin(position) pos: vec4<f32> };

@vertex
fn vs(@builtin(vertex_index) i: u32) -> FullOut {
  var o: FullOut;
  o.pos = fullscreen_clip(i);
  return o;
}

// The point at pixel `px` (its centre) and view depth `d`, from the eye: a
// few metres long wherever the camera stands. As a world point it is
// rounded at the camera's distance from the frame's zero (half a millimetre
// 5.8 km out), and the surface's tangents, each the difference of two such
// points a pixel apart, were that rounding: the surface drew faceted and
// lost its highlights.
fn from_eye(px: vec2<f32>, d: f32) -> vec3<f32> {
  let uv = px * fluid.screen.zw;
  let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
  let forward = frame.view_forward.xyz;
  if (fluid.look.y > 0.5) {
    // Orthographic: the pixel's point on the near plane (the plane's middle
    // taken from the eye before the pixel's place on it is added), moved
    // along the view to the depth.
    let near = frame.inv_view_proj[0].xyz * ndc.x + frame.inv_view_proj[1].xyz * ndc.y
      + (frame.inv_view_proj[3].xyz - frame.view_pos.xyz);
    return near + forward * (d - dot(near, forward));
  }
  let dir = pixel_ray(ndc);
  return dir * (d / max(dot(dir, forward), 1e-6));
}

// The smoothed depth (negated where only the coverage reached, from the
// surface that reached it) and the coverage (fluid3d_blur.wgsl).
fn smoothed_at(px: vec2<i32>) -> vec2<f32> {
  let size = vec2<i32>(fluid.screen.xy);
  return textureLoad(fluid_depth, clamp(px, vec2<i32>(0), size - vec2<i32>(1)), 0).rg;
}

// The surface's depth at `px`: NONE off it.
fn depth_at(px: vec2<i32>) -> f32 {
  let d = smoothed_at(px).r;
  return select(d, NONE, d < 0.0);
}

// The surface's tangent along `step` (a pixel offset) at the pixel's point
// `rel` from the eye: the two one-sided differences weighted towards the
// side whose depth differs less, so silhouettes keep their own slope. The weight is continuous: where both
// sides differ alike (anywhere the surface is smooth) they count half each,
// and a last-bit difference in depth moves the normal by as little. Taking
// the lesser side outright flipped there between GPUs, and the specular
// drew the flips as stripes over the whole body.
fn tangent(px: vec2<i32>, rel: vec3<f32>, d: f32, step: vec2<i32>) -> vec3<f32> {
  return tangent_between(px, rel, d, step, depth_at(px + step), depth_at(px - step));
}

// The same of any depth: `df` at `px + step`, `db` at `px - step` (NONE: none there).
fn tangent_between(px: vec2<i32>, rel: vec3<f32>, d: f32, step: vec2<i32>, df: f32, db: f32) -> vec3<f32> {
  let pc = vec2<f32>(px) + vec2<f32>(0.5);
  if (df < NONE && db < NONE) {
    let ef = (df - d) * (df - d);
    let eb = (db - d) * (db - d);
    let w = select(0.5, eb / (ef + eb), ef + eb > 0.0);
    let forward = from_eye(pc + vec2<f32>(step), df) - rel;
    let back = rel - from_eye(pc - vec2<f32>(step), db);
    return mix(back, forward, w);
  }
  if (df < NONE) {
    return from_eye(pc + vec2<f32>(step), df) - rel;
  }
  if (db < NONE) {
    return rel - from_eye(pc - vec2<f32>(step), db);
  }
  return from_eye(pc + vec2<f32>(step), d) - rel;
}

// The thickness and colour about pixel `pos` at view depth `d`, through a Gaussian over a particle's drawn radius as
// seen there (screen-space fluid rendering: van der Laan, Green and Sainz, "Screen Space Fluid Rendering with
// Curvature Flow", I3D 2009; Green, "Screen Space Fluid Rendering for Games", GDC 2010, blur the thickness as
// well as the depth). The sum of the spheres' chords is a heap of caps, each falling to nothing at its rim with an
// infinite slope; the refraction's path is read from it, and read per pixel it shifted what is seen through the
// fluid by a different length every few pixels: the edges of anything under it drew as rows of teeth. Taps off the
// fluid count as none, so the column also thins smoothly to the silhouette.
fn thickness_at(pos: vec2<f32>, d: f32) -> vec4<f32> {
  var r = fluid.right.w * fluid.look.w;
  if (fluid.look.y < 0.5) { r /= max(d, 1e-3); }
  r = clamp(r, 1.0, 24.0);
  var sum = textureSampleLevel(fluid_thick, fluid_sampler, pos * fluid.screen.zw, 0.0);
  var wsum = 1.0;
  // Four rings of eight, each turned half a step from the last, out to twice the radius (sigma the radius, the
  // coverage's: fluid3d_blur.wgsl), so the column thins to the smoothed outline, not to the spheres' scallops.
  // A tap whose column the scene cuts short where this pixel's runs on (or the other way about) is left out: a
  // film over a ball took the pool's column around it. Surfaces far behind the fluid cut neither.
  let reach = d + 4.0 * fluid.look.w;
  let cut = textureLoad(scene_depth, vec2<i32>(pos), 0).r < reach;
  for (var k = 0; k < 32; k++) {
    let ring = f32(k / 8);
    let a = (f32(k % 8) + 0.5 * f32(k / 8 % 2)) * (PI / 4.0);
    let dist = 0.5 + 0.5 * ring;
    let at = pos + vec2<f32>(cos(a), sin(a)) * (r * dist);
    let over = textureLoad(scene_depth, clamp(vec2<i32>(at), vec2<i32>(0), vec2<i32>(fluid.screen.xy) - 1), 0).r;
    let w = select(0.0, exp(-0.5 * dist * dist) * dist, (over < reach) == cut);
    sum += textureSampleLevel(fluid_thick, fluid_sampler, at * fluid.screen.zw, 0.0) * w;
    wsum += w;
  }
  return sum / wsum;
}

// Broken water receives sunlight throughout the column: how much of it reaches the white water `radius` about
// `p`, across the line of sight and along it. Filter each sample: with one tap a shadow's edge drew as twelve
// steps, and turning the samples per pixel as grain, which falling water outruns the temporal resolve's averaging of.
fn sun_within(p: vec3f, v: vec3f, radius: f32) -> f32 {
  let l = safe_normalize(frame.light_dir.xyz, vec3f(0.0, 1.0, 0.0));
  let basis = orthonormal_basis(v);
  var visibility = 0.0;
  for (var j = 0; j < 12; j++) {
    let t = (f32(j) + 0.5) / 12.0;
    let a = f32(j) * 2.399963;
    let radial = (basis[0] * cos(a) + basis[1] * sin(a)) * sqrt(t * (1.0 - t));
    let sample_p = p + radius * (radial + v * (1.0 - 2.0 * t));
    visibility += light_visibility(SUN_LIGHT, sample_p, l, OFF_SURFACE) / 12.0;
  }
  return visibility;
}

// The light within the white water at `pos` (pixels) with its face or its mean at view depth `d`: xy white_middle, z
// how much of the sun reaches it (sun_within), 1 without a shadowed sun.
fn within(pos: vec2f, d: f32) -> vec3f {
  let middle = white_middle(pos, d, px_per_m_at(d));
  var sun = 1.0;
  if (frame.light_dir.w > 0.5) {
    let p = frame.view_pos.xyz + from_eye(pos, middle.x);
    sun = sun_within(p, toward_eye(p), white_sheet_at(pos).x * min(WHITE_DEEP, 2.0 * fluid.look.w + middle.y));
  }
  return vec3f(middle, sun);
}

fn px_per_m_at(d: f32) -> f32 { return select(fluid.right.w / d, fluid.right.w, fluid.look.y > 0.5); }

// What a pixel shows of the white water: xy white_at, z the view depth it is lit and tested at, w 1 where that is a
// thread's face. None where z is 0.
fn white_seen(px: vec2i) -> vec4f {
  let white = white_at(vec2f(px) + 0.5, 1.0);
  let face = face_at(px);
  let faced = face < NONE;
  let d = select(max(white.y, 0.05), face, faced);
  let seen = white.x >= 2e-3 && d > 0.0 && d < textureLoad(scene_depth, px, 0).r;
  return vec4f(white, select(0.0, d, seen), f32(faced));
}

// `within` for each two by two pixels, at the first of them with white water: it is taken over up to a third of a
// metre of the volume, and hardly differs between them.
@fragment
fn fs_within(in: FullOut) -> @location(0) vec4f {
  let corner = 2 * vec2i(in.pos.xy);
  let last = vec2i(fluid.screen.xy) - 1;
  var px = corner;
  var d = 0.0;
  for (var k = 0; k < 4 && d <= 0.0; k++) {
    px = min(corner + vec2i(k & 1, k >> 1), last);
    d = white_seen(px).z;
  }
  if (d <= 0.0) { return vec4f(0.0); }
  return vec4f(within(vec2f(px) + 0.5, d), 1.0);
}

// `within` at the pixel at `pos`, from the four of fs_within's about it that lie in the same water: its mean depth
// is `mean`. At the edge of a sheet before another there may be none, and it is found there.
fn within_at(pos: vec2f, d: f32, mean: f32) -> vec3f {
  let at = 0.5 * pos - 0.5;
  let base = floor(at);
  let f = at - base;
  let last = vec2i(textureDimensions(fluid_within)) - 1;
  var sum = vec4f(0.0);
  for (var k = 0; k < 4; k++) {
    let step = vec2f(f32(k & 1), f32(k >> 1));
    let there = textureLoad(fluid_within, clamp(vec2i(base + step), vec2i(0), last), 0);
    let near = max(0.5 * WHITE_DEEP, 0.02 * mean) + min(there.y, WHITE_DEEP);
    let share = mix(1.0 - f, f, step);
    sum += vec4f(there.xyz, 1.0) * select(0.0, share.x * share.y, there.a > 0.5 && abs(there.x - mean) < near);
  }
  if (sum.w < 0.05) { return vec3f(d, 0.0, -5.0); }
  return sum.xyz / sum.w;
}

// A thread in the way of the light passes what one clump does. Stop at a local source or at the edge of
// the view: clamping a ray outside it to the last pixel made that thread shadow the whole edge.
fn thread_visibility(p: vec3f, l: vec3f, distance_to_light: f32) -> f32 {
  var shaded = 0.0;
  for (var k = 1; k <= 6; k++) {
    let step = f32(k) * 1.5 * WHITE_THREAD;
    if (step >= distance_to_light) { break; }
    let s = p + l * step;
    let c = frame.view_proj * vec4f(s, 1.0);
    if (c.w <= 1e-6 || c.z < 0.0 || c.z > c.w || any(abs(c.xy) > vec2f(c.w))) { break; }
    let at = (vec2f(c.x, -c.y) / c.w * 0.5 + 0.5) * fluid.screen.xy;
    let before = view_depth_of(s) - front_at(vec2i(at));
    shaded = max(shaded, select(0.0, saturate(before / WHITE_THREAD), before < 0.5));
  }
  return mix(1.0, CLUMP_PASSES, shaded);
}

const CLUMP_PASSES = 1.0 / (1.0 + 0.75 * WHITE_CLUMP * (1.0 - WHITE_G));

// The same two-stream response for every source: reflected light wraps around the threads and transmitted
// light peaks looking into the source. The opaque scene's contact mask does not belong to these drops. `tufts`: how
// much of it stands as tufts of its own that shade each other (thread_visibility, from the thread's `face`), 0 for
// none; `sun`: how much of the sun reaches into it (within), less than 0 to be found at `p`.
fn white_direct(p: vec3f, face: vec3f, n: vec3f, v: vec3f, frag: vec2f, tufts: f32, back: f32, through: f32, sun: f32) -> vec3f {
  let lights = frame_lights(frag, p);
  var result = vec3f(0.0);
  // Sun first, then the lights of the drops' own cluster, not the clear surface's.
  for (var k = 0u; k <= lights.y; k++) {
    var source = SUN_LIGHT;
    var l: vec3f;
    var distance_to_light = NONE;
    var radiance: vec3f;
    if (k == 0u) {
      l = safe_normalize(frame.light_dir.xyz, vec3f(0.0, 1.0, 0.0));
      radiance = sun_radiance_at(p);
    } else {
      let light = frame_light(lights, k - 1u);
      let r = local_reach(light, 1.0, p, n);
      if (!r.lit) { continue; }
      source = ShadowLight(light, false);
      l = r.l;
      distance_to_light = length(light.position_range.xyz - p);
      radiance = r.radiance;
      if (light.color_kind.w < -0.5) {
        // Integrate the emitter on a white receiver facing it; scatter the result from its centre direction.
        var receiver: Surface;
        receiver.albedo = vec3f(1.0);
        receiver.roughness = 1.0;
        l = safe_normalize(l, n);
        radiance = area_shade(light, receiver, p, l, l, v).diffuse * PI;
      }
    }
    var visibility = 1.0;
    if (source.sun && frame.light_dir.w > 0.5 && sun >= 0.0) {
      visibility = sun;
    } else if (!source.sun || frame.light_dir.w > 0.5) {
      visibility = light_visibility(source, p, n, OFF_SURFACE);
    }
    if (tufts > 0.0 && visibility > 0.0) { visibility *= mix(1.0, thread_visibility(face, l, distance_to_light), tufts); }
    let reflected = max((dot(n, l) + 0.35) / 1.35, 0.0) * back;
    let transmitted = (0.25 + 0.75 * max(dot(l, -v), 0.0)) * through;
    result += radiance * visibility * ((reflected + transmitted) / PI);
  }
  return result;
}

struct CompositeOut {
  @location(0) color: vec4<f32>,
  @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_composite(in: FullOut) -> CompositeOut {
  return composite_fluid(in, false);
}

// Diffuse drops still test against water and rock, but writing their
// depth would cut an opaque silhouette out of the later fog resolve.
@fragment
fn fs_veil(in: FullOut) -> CompositeOut {
  return composite_fluid(in, true);
}

fn composite_fluid(in: FullOut, veil_only: bool) -> CompositeOut {
  let px = vec2<i32>(in.pos.xy);
  // The outline: where the smoothed coverage passes a half, anti-aliased over its pixel-wide slope. Inside it a
  // pixel no sphere drew (a notch between two) stands at the depth of the surface the coverage came from, facing
  // out along the outline. One discard only (Metal miscompiles fragments with several).
  let here = smoothed_at(px);
  let slope = vec2<f32>(
    smoothed_at(px + vec2<i32>(1, 0)).g - smoothed_at(px - vec2<i32>(1, 0)).g,
    smoothed_at(px + vec2<i32>(0, 1)).g - smoothed_at(px - vec2<i32>(0, 1)).g,
  ) * 0.5;
  var edge = saturate((here.g - 0.5) / max(length(slope), 1e-3) + 0.5);
  let filled = here.r < 0.0;
  let d = abs(here.r);
  // The flow shrinks a body no wider than the smoothing away (a lone drop's coverage peaks under a half): where
  // no fluid within two radii is covered past a half, a sphere keeps its own outline.
  if (!filled && d < NONE && edge < 1.0) {
    var reach = fluid.right.w * fluid.look.w;
    if (fluid.look.y < 0.5) { reach /= max(d, 1e-3); }
    var most = 0.0;
    for (var k = 0; k < 8; k++) {
      let a = f32(k) * (PI / 4.0);
      most = max(most, smoothed_at(px + vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * 2.0 * reach))).g);
    }
    edge = max(edge, select(0.0, 1.0, most < 0.5));
  }
  // Recheck the smoothed surface against the scene: a nearer thread may win the hardware depth test for both.
  let scene = textureLoad(scene_depth, px, 0).r;
  let surfaced = edge > 0.0 && d < NONE && d < scene;
  let seen = white_seen(px);
  let d_w = seen.z;
  let faced = seen.w > 0.5;
  let spray = d_w > 0.0;
  if ((!surfaced && !spray) || veil_only != (!surfaced && !faced)) { discard; }

  // Premultiplied, nearest first. The copied scene holds no white water, so the surface is given what stands
  // behind it: left out, the surface cut dark holes in the fall wherever it lay before the drops.
  var color = vec4f(0.0);
  var over = vec4f(0.0);
  var under = vec4f(0.0);
  var nearest = d;
  let in_front = !surfaced || d_w < d;
  if (spray) {
    let veil = white_color(in, seen.xy, d_w, faced);
    // Loose drops stand about their mean depth: the surface hides those behind it, and a clear bead among them no
    // more than that. A thread's face is before it or behind.
    var ahead = 1.0;
    if (surfaced) { ahead = select(saturate(0.5 + 0.5 * (d - d_w) / WHITE_DEEP), f32(in_front), faced); }
    // The aerated layer of water not yet torn is on its faces, over its clear core, whatever depth its drops
    // were added up at.
    over = veil * max(ahead, white_sheet_at(in.pos.xy).y);
    // What of the veil is behind, as it is before `over` hides its share of it: the two make the veil again.
    under = (veil - over) / max(1.0 - over.a, 1e-4);
    if (in_front) { nearest = d_w; }
  }
  if (surfaced) { color = vec4f(clear_color(in, d, here, slope, filled, under), 1.0) * edge; }
  color = over + (color + under * (1.0 - edge)) * (1.0 - over.a);
  let c = frame.view_proj * vec4f(frame.view_pos.xyz + from_eye(in.pos.xy, nearest), 1.0);
  var o: CompositeOut;
  o.color = finite_half(color);
  o.depth = clamp(c.z / max(abs(c.w), 1e-6), 0.0, 1.0);
  if (frame.light_color.w > 0.5) { o.color = debug_unsupported(in.pos.xy); }
  return o;
}

// `under`: the white water behind the surface (premultiplied, exposed).
fn clear_color(in: FullOut, d: f32, here: vec2f, slope: vec2f, filled: bool, under: vec4f) -> vec3f {
  let px = vec2i(in.pos.xy);
  let rel = from_eye(in.pos.xy, d);
  let p = frame.view_pos.xyz + rel;
  let tx = tangent(px, rel, d, vec2<i32>(1, 0));
  let ty = tangent(px, rel, d, vec2<i32>(0, 1));
  let v = toward_eye(p);
  // A pixel whose neighbours are all at its own point (a lone sphere's
  // rim) has no tangent plane: it faces the eye.
  // This is a front depth surface, not the full-screen triangle's side:
  // screen y runs down, so right cross down reversed faces the camera.
  let nc = cross(ty, tx);
  var n = select(v, nc * inverseSqrt(max(dot(nc, nc), 1e-30)), dot(nc, nc) > 1e-20);
  // Near the outline the surface faces out along it, down the coverage's slope (on screen, y down, and so in the
  // world): wholly in a filled notch, which has no depth of its own to turn, and blending in over the spheres' rims
  // inside it, which still turned away at the spheres' own outline and lit as seams along the notch.
  var toward_outline = select(saturate((0.75 - here.g) * 4.0), 1.0, filled);
  if (dot(slope, slope) <= 1e-12) { toward_outline = 0.0; }
  let out_px = -slope * inverseSqrt(max(dot(slope, slope), 1e-12));
  let n_outline = safe_normalize(fluid.right.xyz * out_px.x - fluid.up.xyz * out_px.y + v * 0.25, v);
  n = safe_normalize(mix(n, n_outline, toward_outline), v);

  let thick = thickness_at(in.pos.xy, d);
  let a = max(thick.a, 1e-5);
  let color = clamp(thick.rgb / a, vec3<f32>(0.0), vec3<f32>(1.0));
  // Beer-Lambert per channel: the colour is the light left after a unit
  // of optical depth, scaled so the channels' mean extinction is the
  // optical depth's. Shallow water stays clear, deep water darkens to its
  // colour, and a white body (foam) absorbs evenly.
  let ext = -log(clamp(color, vec3<f32>(0.02), vec3<f32>(0.98)));
  let mean_ext = (ext.r + ext.g + ext.b) / 3.0;
  let transmit3 = exp(-a * ext / max(mean_ext, 1e-4));
  let transmit = (transmit3.r + transmit3.g + transmit3.b) / 3.0;

  // What lies behind, seen along the ray refracted into the body (water's
  // index) to the far side of its thickness, unless that is in front of
  // the surface.
  let uv = in.pos.xy * fluid.screen.zw;
  let path = min(a / max(fluid.look.z, 1e-4), 2.0);
  // The refraction bends by the surface's slope over a particle's radius as seen there, not by the pixel's own:
  // its path is metres long, so the slope's last pixel-scale ripple (the smoothed spheres' residue) moved what is
  // seen through the fluid by whole pixels from one pixel to the next, and every edge under it tore into steps.
  var reach = fluid.right.w * fluid.look.w;
  if (fluid.look.y < 0.5) { reach /= max(d, 1e-3); }
  let k = i32(clamp(round(reach), 1.0, 16.0));
  let wc = cross(tangent(px, rel, d, vec2<i32>(0, k)), tangent(px, rel, d, vec2<i32>(k, 0)));
  let n_wide = safe_normalize(mix(select(n, wc * inverseSqrt(max(dot(wc, wc), 1e-30)), dot(wc, wc) > 1e-20), n_outline,
    toward_outline), n);
  let into = refract(-v, n_wide, 1.0 / 1.333);
  let exit = frame.view_proj * vec4<f32>(p + into * path * fluid.look.x, 1.0);
  var ruv = uv;
  if (exit.w > 1e-4) {
    ruv = clamp(vec2<f32>(exit.x, -exit.y) / exit.w * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
  }
  let behind = textureLoad(scene_depth, clamp(vec2<i32>(ruv * fluid.screen.xy), vec2<i32>(0), vec2<i32>(fluid.screen.xy) - 1), 0).r;
  if (behind < d) { ruv = uv; }
  let background = unexposed(under.rgb + textureSampleLevel(scene_color, fluid_sampler, ruv, 0.0).rgb * (1.0 - under.a));
  let through = background * transmit3;

  // Light scattered by the body: the sun, the image-based light, the local lights.
  var s: Surface;
  s.albedo = color * (1.0 - fluid.scattered.w);
  s.metallic = 0.0;
  s.roughness = 0.12;
  s.f0 = vec3<f32>(0.02);
  s.coat = 0.0;
  s.coat_roughness = 0.0;
  s.coat_normal = n;
  let l = safe_normalize(frame.light_dir.xyz, vec3<f32>(0.0, 1.0, 0.0));
  let n_dot_l = max(dot(n, l), 0.0);
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5) { shadow = light_visibility(SUN_LIGHT, p, n, OFF_SURFACE); }
  // The sun's disc on the surface, apart from what the body under it scatters: it does not wait on the body's
  // depth, and it is counted once.
  var mirror = s;
  mirror.albedo = vec3<f32>(0.0);
  let glint = brdf(mirror, n, v, l) * frame.light_color.rgb * shadow;
  let sun = StyleSun(brdf(s, n, v, l) * frame.light_color.rgb * shadow - glint, 1.0);
  // The caustics, the local lights and the light around the body, as every
  // lit surface's (surface_shade.wgsl). It reads none of the screen's
  // occlusion or reflections: it lies over the surfaces those were made for.
  let at = ShadeAt(p, n, n, v, in.pos.xy, false, false, false);
  let lit = surface_shade(s, at, sun, n_dot_l * shadow, vec3<f32>(0.0), 1.0, 1.0);
  var out = through + (lit.direct + lit.diffuse) * (1.0 - transmit);
  // Water's own scattering, as the curtain's over the lip (water_light.wgsl), half of the light around it the sky's.
  if (fluid.scattered.w > 0.5) {
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let around = surface_irradiance(ShadeAt(p, up, up, v, in.pos.xy, false, false, false), up, gi_sample_at(p, up)) * 0.5;
    out += water_glow(ext, fluid.scattered.rgb * ext, 1.0 - transmit3, -dot(l, v), frame.light_color.rgb * shadow, around);
  }

  // What the surface reflects of the light around it (the split sum at
  // water's reflectance) in place of what it lets through (Schlick).
  // Smoothing bends the silhouette towards the sky even where the
  // accumulated fluid column tends to zero. Over one particle diameter,
  // fade both reflected energy and its extinction of the background;
  // a vanishing column must not leave a fully reflective shell.
  let coverage = smoothstep(0.0, 2.0 * fluid.look.w, path);
  let n_dot_v = saturate(dot(n, v));
  let fresnel = clamp((0.02 + 0.98 * pow(1.0 - n_dot_v, 5.0)) * fluid.up.w, 0.0, 1.0) * coverage;
  out = out * (1.0 - fresnel) + lit.specular * fluid.up.w * coverage;
  out += glint * fluid.up.w * coverage * sun_cloud_restore(p);
  return apply_fog(out, p);
}

fn white_color(in: FullOut, white: vec2f, d_w: f32, faced: bool) -> vec4f {
  let px = vec2i(in.pos.xy);
  // The white water stands toward the eye by its opacity, over a few particles' radii, and
  // by its own depth where both sides of the pixel hold some. Falling water is one sheet many particles deep: its
  // face is taken over a wider support, so it turns as the sheet does and not as each particle's own share of
  // the optical depth, which showed in the light from around it as patches of sky and of the ground's bounce.
  let px_per_m = px_per_m_at(d_w);
  let sheet = white_sheet_at(in.pos.xy);
  let falling = sheet.x;
  let span = clamp(px_per_m * fluid.look.w, 1.0, 12.0) * mix(1.0, 1.6, falling);
  let wx0 = white_at(in.pos.xy - vec2<f32>(span, 0.0), d_w);
  let wx1 = white_at(in.pos.xy + vec2<f32>(span, 0.0), d_w);
  let wy0 = white_at(in.pos.xy - vec2<f32>(0.0, span), d_w);
  let wy1 = white_at(in.pos.xy + vec2<f32>(0.0, span), d_w);
  let lit = within_at(in.pos.xy, d_w, white.y);
  let p_w = frame.view_pos.xyz + from_eye(in.pos.xy, lit.x);
  let stand = 2.0 * fluid.look.w;
  let opaque = vec4<f32>(1.0) - exp(-vec4<f32>(wx0.x, wx1.x, wy0.x, wy1.x) / WHITE_CLUMP);
  let per_m = px_per_m / (2.0 * span);
  let rise_x = (stand * (opaque.y - opaque.x) - (wx1.y - wx0.y) * min(opaque.x, opaque.y)) * per_m;
  let rise_y = (stand * (opaque.w - opaque.z) - (wy1.y - wy0.y) * min(opaque.z, opaque.w)) * per_m;
  let v_w = toward_eye(p_w);
  let n_w = safe_normalize(v_w - fluid.right.xyz * rise_x + fluid.up.xyz * rise_y, v_w);
  let tufts_w = f32(faced);
  // The light it sends back and passes on (the two-stream slab), the sun's wrapped round its faces as light crosses
  // drops, and the light around it.
  // A thread's face covers its pixel (its edge over the pixels beside it); between threads the pixel shows the
  // fine drops, and the aerated layer of water not yet torn (its evenly spread share), which hides what is behind
  // it by all of its optical depth: a sheet turns white from its brink down as an even veil, not thread by thread.
  let beside = f32(face_at(px + vec2<i32>(1, 0)) < NONE) + f32(face_at(px - vec2<i32>(1, 0)) < NONE)
    + f32(face_at(px + vec2<i32>(0, 1)) < NONE) + f32(face_at(px - vec2<i32>(0, 1)) < NONE);
  let threads_w = (2.0 * f32(faced) + beside) / 6.0;
  // Forward-scattered light retains the background direction. Use the
  // transport optical depth for extinction, as for the slab below.
  let veil_w = 1.0 - exp(-white.x * mix(WHITE_FINE / WHITE_CLUMP, 1.0 - WHITE_G, sheet.y));
  let cover_w = mix(veil_w, max(veil_w, 1.0 - exp(-max(white.x, WHITE_CLUMP) / WHITE_CLUMP)), threads_w);
  let tau_w = mix(white.x, max(white.x, WHITE_CLUMP), threads_w);
  let passed_w = 1.0 / (1.0 + 0.75 * tau_w * (1.0 - WHITE_G));
  let back_w = cover_w * (1.0 - passed_w);
  let through_w = cover_w * max(passed_w - exp(-tau_w), 0.0);
  let face_w = frame.view_pos.xyz + from_eye(in.pos.xy, d_w);
  let direct_w = white_direct(p_w, face_w, n_w, v_w, in.pos.xy, tufts_w, back_w, through_w, select(-1.0, lit.z, falling > 0.0));
  let gi_w = gi_sample_at(p_w, n_w);
  let around_w = surface_irradiance(ShadeAt(p_w, n_w, n_w, v_w, in.pos.xy, false, false, false), n_w, gi_w);
  if (cover_w > 0.0) { return vec4f(select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 1.0), lit.z < -4.0) * 1000.0, 1.0); }
  let white_light = WHITE_ALBEDO * (direct_w + around_w * cover_w);
  return vec4f(apply_fog(white_light / max(cover_w, 1e-4), p_w) * cover_w, cover_w);
}
