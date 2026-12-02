// What the air and the water between the eye and a point do to its light,
// for every pass that draws into the HDR target: the physical sky's air
// (aerial.wgsl), the frame's fog (distance and height, og.Fog) over it, the
// underwater view's water body (the sun's shafts in it are the water
// volume's) and the phase function of what scatters in them. Part of the
// frame group's text (shader_source.rs FRAME_WGSL), after frame.wgsl and
// aerial.wgsl.

// Fog: distance (exponential from start, or a linear ramp start..end) and
// exponential height fog integrated along the view ray, mixed towards the
// fog colour, which turns towards the sun's scattering colour looking into
// the sun. Off (fog_color.w 0): the colour is returned as it came.
fn fog_amount(p: vec3<f32>) -> vec4<f32> {
  let ortho = frame.view_pos.w > 0.5;
  // The ray's origin: the eye, or the pixel's own point on the near plane (orthographic).
  var origin = frame.view_pos.xyz;
  if (ortho) { origin = p - frame.view_forward.xyz * dot(p - frame.view_pos.xyz, frame.view_forward.xyz); }
  let to = p - origin;
  let d = length(to);
  let dir = select(frame.view_forward.xyz, to / max(d, 1e-6), d > 1e-6);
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
  if (frame.fog_color.w > 1.5) { return vec4<f32>(underwater_light(origin, dir, d, amount), amount); }
  // Into the sun the sky draws (sky_sun_dir zero without one: the first light's): the colour is the sky's glow under
  // the sun, so it stays there when the light is the moon's (og.DayNight hands it to the moon soon after sunset).
  let drawn = dot(frame.sky_sun_dir.xyz, frame.sky_sun_dir.xyz) > 0.5;
  let to_sun = normalize(select(frame.light_dir.xyz, frame.sky_sun_dir.xyz, drawn));
  let sun = pow(max(dot(dir, to_sun), 0.0), max(frame.fog_sun.w, 1e-3));
  return vec4<f32>(mix(frame.fog_color.rgb, frame.fog_sun.rgb, sun), amount);
}

// The underwater view's light (fog_color.w 2, water.rs `underwater_fog`) on a ray from `origin` along `dir` for `d`
// metres, as the colour the fog's `amount` mixes in. The fog colour is the water looking level just under the surface.
// Daylight falls off with depth (fog_height: x the surface's height, y its attenuation per metre), so the light a ray
// gathers is the integral of e^{-K depth(s)} e^{-c s} over it (the single-scattering water body of Premoze and
// Ashikhmin, "Rendering natural waters", 2001): brighter looking up than down, and darker the deeper the eye.
// The sun's own share of it is the volume's to draw (`underwater_sun`), in shafts.
fn underwater_light(origin: vec3<f32>, dir: vec3<f32>, d: f32, amount: f32) -> vec3<f32> {
  return underwater_body(origin, dir, d, amount, underwater_sun());
}

// The share of the water body's light that is the sun's own, scattered once (fog_sun.w, none with the sun down),
// which the water volume draws and this fog leaves out (volumetric.wgsl `water_in`): the sun's light in the water is
// not even, the waves focus it and whatever stands in it shadows it, so it reaches the eye as shafts. The rest (the
// sky's light and what has scattered more than once) is even. 0 where no volume is drawn: the body is whole.
fn underwater_sun() -> f32 {
  return frame.fog_sun.w * smoothstep(0.0, 0.15, normalize(frame.light_dir.xyz).y);
}

// `underwater_light` less `sun` of it (0: the water's whole even light, as the surface mirrors it from below:
// water.wgsl).
fn underwater_body(origin: vec3<f32>, dir: vec3<f32>, d: f32, amount: f32, sun: f32) -> vec3<f32> {
  let c = max(frame.fog_distance.x, 1e-5);
  let k = frame.fog_height.y;
  let depth0 = max(frame.fog_height.x - origin.y, 0.0);
  let slant = max(c - k * dir.y, 0.2 * c);
  let reach = 1.0 - exp(-slant * d);
  return frame.fog_color.rgb * exp(-k * depth0) * reach * c / (slant * max(amount, 1e-4)) * (1.0 - sun);
}

// The air and the fog between the eye and an opaque surface at `p` (one the
// prepass draws, and the water, which the front depth holds): in the main
// camera's view with the air's volume (frame.aerial.x 2, aerial.rs) its pass
// draws both over the surfaces by their depth, so the colour is returned as
// it came; elsewhere `apply_fog_over`'s.
fn apply_fog(color: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
  if (frame.aerial.x > 1.5) { return color; }
  return apply_fog_over(color, p);
}

// The air and the fog between the eye and a surface at `p` drawn over the
// opaque scene (blended and transmissive surfaces, particles, sprites): the
// air (aerial.wgsl `air_to`), then the fog in front of it.
fn apply_fog_over(color: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
  let air = air_to(p);
  let c = color * air.a + air.rgb;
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
