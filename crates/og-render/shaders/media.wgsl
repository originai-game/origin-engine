// What the air and the water between the eye and a point do to its light,
// for every pass that draws into the HDR target: the physical sky's air
// (aerial.wgsl), the frame's fog (distance and height, og.Fog) over it, the
// water the eye is under in its place (the sun's shafts in it are the water
// volume's) and the phase function of what scatters in them. Part of the
// frame group's text (shader_source.rs FRAME_WGSL), after frame.wgsl and
// aerial.wgsl.

// The ray the fog lies along to `p`: from the eye, or from the pixel's own point on the near plane (orthographic),
// its unit direction and its length.
struct FogRay {
  origin: vec3<f32>,
  dir: vec3<f32>,
  d: f32,
};

fn fog_ray(p: vec3<f32>) -> FogRay {
  var origin = frame.view_pos.xyz;
  if (frame.view_pos.w > 0.5) { origin = p - frame.view_forward.xyz * dot(p - frame.view_pos.xyz, frame.view_forward.xyz); }
  let to = p - origin;
  let d = length(to);
  return FogRay(origin, select(frame.view_forward.xyz, to / max(d, 1e-6), d > 1e-6), d);
}

// Fog: distance (exponential from start, or a linear ramp start..end) and
// exponential height fog integrated along the view ray, mixed towards the
// light the lit medium sends along it (`fog_lit`). Off (fog_color.w 0): the colour is returned as it came. Under
// water the water's (`underwater_path`) as one share of the colour let
// through and the light it adds.
fn fog_amount(p: vec3<f32>) -> vec4<f32> {
  if (frame.fog_color.w > 1.5) {
    let w = underwater_path(p);
    let amount = clamp(1.0 - luma(w.through), 0.0, 1.0);
    return vec4<f32>(w.light / max(amount, 1e-4), amount);
  }
  let ray = fog_ray(p);
  let origin = ray.origin;
  let d = ray.d;
  let dir = ray.dir;
  let to = dir * d;
  let fd = frame.fog_distance;
  var clear = exp(-fd.x * max(d - fd.y, 0.0));
  if (fd.z > fd.y) { clear *= 1.0 - clamp((d - fd.y) / (fd.z - fd.y), 0.0, 1.0); }
  let fh = frame.fog_height;
  if (fh.z > 0.0) {
    let k = fh.y;
    let y0 = origin.y - fh.x;
    let dy = to.y;
    let base_exp = exp(clamp(-k * y0, -80.0, 80.0));
    let k_dy = k * dy;
    var column = fh.z * base_exp * d;
    if (abs(k_dy) > 1e-4) {
      let factor = (1.0 - exp(clamp(-k_dy, -80.0, 80.0))) / k_dy;
      column = fh.z * base_exp * factor * d;
    }
    clear *= exp(-clamp(column, 0.0, 80.0));
  }
  let amount = min(1.0 - clear, fd.w);
  return vec4<f32>(fog_lit(origin + dir * (0.5 * min(d, 2000.0)), dir), amount);
}

// The light the fog's medium sends towards the eye along unit `dir` where it hides everything behind it, at `p`:
// its albedo (fog_color) of the key light, unshadowed but under the clouds (frame.wgsl `sun_radiance_at`), by its
// Henyey-Greenstein phase (fog_sun.x), and of the sky's light from every side (sky_sh.wgsl `sky_mean`, the volume's
// `env_in`). The volume's own closed form past its grid (volumetric.wgsl `far_air`) is the same light: one medium,
// lit alike by every tier. Unlit, it is dark: the night's fog is as dim as the night's light.
fn fog_lit(p: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
  let l = normalize(frame.light_dir.xyz);
  let sun = sun_radiance_at(p) * hg_phase(dot(dir, l), frame.fog_sun.x);
  return frame.fog_color.rgb * (sun + sky_mean() * frame.params.x);
}

// The water the eye is under (fog_color.w 2, systems/water/underwater.rs `Underwater`): fog_color.rgb what it
// scatters per metre, fog_sun.rgb what it takes out (its extinction), fog_height.x its surface's height and y the
// daylight's diffuse attenuation over the extinction, fog_sun.w the share of the sun's light the volume draws as shafts.
//
// Daylight enters through the surface (`underwater_daylight`) and falls off with depth by the diffuse attenuation, each
// colour at its own rate (the red first), so the water is lit less the deeper it is, and so is what stands in it. A ray
// gathers the light the water scatters along it, the integral of b e^{-K depth(s)} e^{-c s} (the single-scattering
// water body of Premoze and Ashikhmin, "Rendering natural waters", 2001): brighter looking up than down, darker and
// bluer or greener the deeper the eye. The ray's water ends at the surface: what lies over it is seen through the
// surface, which the water's own pass draws and fogs.
struct WaterPath {
  // What of a point's light, as the daylight at the surface would light it, reaches the eye: dimmed by the depth it
  // lies at and by the water between.
  through: vec3<f32>,
  // The light the water between scatters to the eye, but the sun's share the volume draws as shafts.
  light: vec3<f32>,
};

fn underwater_path(p: vec3<f32>) -> WaterPath {
  let ray = fog_ray(p);
  let c = max(frame.fog_sun.rgb, vec3<f32>(1e-5));
  let k = frame.fog_height.y * c;
  let depth0 = max(frame.fog_height.x - ray.origin.y, 0.0);
  var d = ray.d;
  if (ray.dir.y > 1e-5) { d = min(d, depth0 / ray.dir.y); }
  let slant = max(c - k * ray.dir.y, 0.2 * c);
  let lit = frame.fog_color.rgb * underwater_daylight(underwater_sun()) * exp(-k * depth0);
  let dim = exp(-k * max(frame.fog_height.x - p.y, 0.0));
  return WaterPath(dim * exp(-c * d), lit * (1.0 - exp(-slant * d)) / slant);
}

// The daylight entering the water, per π: the sun's on a level surface and the sky's (sky_sh.wgsl), less `sun` of the
// sun's.
fn underwater_daylight(sun: f32) -> vec3<f32> {
  let l = normalize(frame.light_dir.xyz);
  let sky = sky_irradiance(vec3<f32>(0.0, 1.0, 0.0)) * frame.params.x;
  return frame.light_color.rgb * (max(l.y, 0.0) / PI * (1.0 - sun)) + sky;
}

// The share of the sun's light in the water that is still in its beam, scattered once (fog_sun.w, none with the sun
// down), which the water volume draws and the water's path leaves out (volumetric.wgsl `water_in`): the sun's light
// in the water is not even, the waves focus it and whatever stands in it shadows it, so it reaches the eye as shafts.
// 0 where no volume is drawn: the path holds it all.
fn underwater_sun() -> f32 {
  return frame.fog_sun.w * smoothstep(0.0, 0.15, normalize(frame.light_dir.xyz).y);
}

// What a surface at `p` of radiance `color` writes into the frame's HDR
// target: seen through the air and the fog, in the frame's exposure
// (frame.wgsl `exposed`). The last step of every surface's fragment.
//
// For an opaque surface (one the prepass draws, the water's among them):
// in the main camera's view with the air's volume (frame.aerial.x 2,
// aerial.rs) its pass draws the air and the fog over the surfaces by their
// depth, so the colour is only exposed; elsewhere `apply_fog_over`'s.
fn apply_fog(color: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
  if (frame.aerial.x > 1.5) { return exposed(color); }
  return apply_fog_over(color, p);
}

// `apply_fog` for a surface drawn over the opaque scene (blended and
// transmissive surfaces, particles, sprites): the air (aerial.wgsl
// `air_to`), then the fog in front of it.
fn apply_fog_over(color: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
  return exposed(fogged(color, p));
}

// The radiance `color` of a surface at `p` through the air and the fog.
fn fogged(color: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
  let air = air_to(p);
  let c = color * air.a + air.rgb;
  if (frame.fog_color.w > 1.5) {
    let w = underwater_path(p);
    return c * w.through + w.light;
  }
  if (frame.fog_color.w < 0.5) { return c; }
  let f = fog_amount(p);
  return mix(c, f.rgb, f.a);
}

// `apply_fog_over` for a surface drawn over the opaque scene (`over`: a
// blended or transmissive material), else `apply_fog`.
fn apply_fog_as(color: vec3<f32>, p: vec3<f32>, over: bool) -> vec3<f32> {
  if (over) { return apply_fog_over(color, p); }
  return apply_fog(color, p);
}

// How much of something blended that adds or takes away light (particles,
// strips) still shows through the air and the fog: it fades into the scene
// behind it. 1 without either.
fn fog_keep(p: vec3<f32>) -> f32 {
  var keep = air_to(p).a;
  if (frame.fog_color.w > 0.5) { keep *= 1.0 - fog_amount(p).a; }
  return keep;
}

// The Henyey-Greenstein phase function: the share of light scattered by
// the angle whose cosine is `cos_t` (between the light's travel and the
// scattered ray), per steradian, for the mean cosine `g` (0 even, towards 1
// forward). An even share is 0.25 / PI.
fn hg_phase(cos_t: f32, g: f32) -> f32 {
  let g2 = g * g;
  return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * cos_t, 1e-4), 1.5));
}

// Draine's phase function (Draine 2003, "Scattering by Interstellar Dust
// Grains"), Henyey-Greenstein's with a lobe that rises again backwards by
// `a` (0: Henyey-Greenstein's own): with it Jendersie and d'Eon fit Mie
// scattering by water droplets (sky.wgsl `cloud_phase`).
fn draine_phase(cos_t: f32, g: f32, a: f32) -> f32 {
  let g2 = g * g;
  return (1.0 - g2) * (1.0 + a * cos_t * cos_t)
    / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * cos_t, 1e-5), 1.5) * (1.0 + a * (1.0 + 2.0 * g2) / 3.0));
}
