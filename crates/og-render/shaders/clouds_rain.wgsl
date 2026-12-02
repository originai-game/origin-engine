// The rain under the clouds (clouds.rs `CloudLayer::rain`): its span along
// a view ray under the lowest layer's base, and its shafts there. In the
// sky's module after clouds_march.wgsl.

// The rain shafts' span along unit `d` from altitude `viewer` under the
// lowest layer's base: from CLOUD_RAIN_NEAR (the weather's own particles
// fill the air nearer) to the base or CLOUD_RAIN_FAR. (-1, -1): none.
fn cloud_rain_span(viewer: f32, d: vec3<f32>, radius: f32) -> vec2<f32> {
  if (frame.clouds[CLOUD_LAYERS].w < 0.0 || frame.clouds[CLOUD_MARCH].w <= 0.0) { return vec2<f32>(-1.0); }
  let low = cloud_lowest();
  if (cloud_row(low, 2u).w <= 0.0) { return vec2<f32>(-1.0); }
  let base = cloud_row(low, 0u).z;
  if (viewer >= base) { return vec2<f32>(-1.0); }
  let hit = cloud_sphere_h(viewer, d, base, radius);
  let e = min(max(hit.y, 0.0), CLOUD_RAIN_FAR);
  if (e <= CLOUD_RAIN_NEAR) { return vec2<f32>(-1.0); }
  return vec2<f32>(CLOUD_RAIN_NEAR, e);
}

// The rain shafts' span (cloud_rain_span): nearer, the weather's own
// particles fill the air; farther, the air has taken them.
const CLOUD_RAIN_NEAR: f32 = 1500.0;

const CLOUD_RAIN_FAR: f32 = 40000.0;

// The rain's extinction per metre at its heaviest, in a shaft's core: a
// kilometre and a half of a heavy shower hides what is behind, so a storm's
// shaft stands as a curtain. (A deck's rain is not one even veil over the
// horizon: it falls only from the rain field's cores, cloud_rain.)
const CLOUD_RAIN_EXTINCTION: f32 = 1.2e-3;

// The rain falling from the lowest layer along `ray` from `start` to `end`
// metres: shafts under its thickest clouds where the map's rain field is
// (clouds_noise.wgsl), slanted by the wind as they fall (CLOUD_LAYER + 3),
// streaked along their fall by the shape noise drawn out a dozen times
// taller than wide (heavier and lighter curtains a few hundred metres
// across), a light rain's evaporating on its way down (virga), a heavy
// one's reaching the ground; lit by the cloud's base over it (the sky and
// the sun over the cloud, as much as its cover lets under it: the grey of
// an overcast's base, not the clear sky's blue), the ground under it and
// what of the key comes through the cloud. (Lit by the clear sky dimmed,
// the rain under a deck stood along the horizon as a blue band, and of
// one density in its shafts it drew no shaft.)
fn cloud_rain(ray: CloudRay, start: f32, end: f32, lit: CloudLit) -> CloudSpan {
  let c = frame.clouds;
  let layer = cloud_lowest();
  let l0 = cloud_row(layer, 0u);
  let rain = cloud_row(layer, 2u).w;
  let fall = cloud_row(layer, 3u).yz;
  let place = cloud_row(layer, 1u).xy;
  let radius = cloud_radius();
  let n = c[CLOUD_MARCH].w;
  let dt = (end - start) / n;
  // Where it has evaporated: a light rain under the base's upper half.
  let floor_h = l0.z * clamp(0.85 - rain, 0.0, 1.0);
  var transmittance = 1.0;
  var scattered = vec3<f32>(0.0);
  var depth = 0.0;
  let phase = mix(hg_phase(lit.cos_t, 0.6), 1.0 / (4.0 * PI), 0.5);
  let over = cloud_sun(ray.o + ray.d * start, l0.z, lit.to_light, lit.light, lit.physical);
  let base_light = (lit.sky_up + over * max(lit.to_light.y, 0.0) / PI) * cloud_under();
  let scale = frame.clouds[CLOUD_FIELD].x;
  for (var i = 0u; i < u32(n); i++) {
    let t = start + (f32(i) + ray.jitter) * dt;
    let p = ray.o + ray.d * t;
    let h = cloud_height_at(ray.viewer, ray.d, t, p, radius);
    if (h >= l0.z) { break; }
    // Where the drop at `p` left the cloud.
    let xz = p.xz + ray.ortho + place + fall * (l0.z - h);
    let col = cloud_column(layer, vec3<f32>(xz.x, l0.z + 0.05 * (cloud_row(layer, 3u).x - l0.z), xz.y), false);
    let cores = textureSampleLevel(cloud_map, cloud_sampler, xz / cloud_period(), 1, 1.0).a;
    let falls = smoothstep(0.35, 0.85, col.inside) * smoothstep(0.8 - 0.45 * rain, 0.92 - 0.45 * rain, cores);
    let streak = textureSampleLevel(cloud_noise, cloud_sampler, vec3<f32>(xz.x * (6.0 / scale), h * (0.5 / scale), xz.y * (6.0 / scale)), 1.0).r;
    // (Thinned over the last two fifths of its span: the air takes it, with
    // no edge where the span ends.)
    let far = 1.0 - smoothstep(0.6 * CLOUD_RAIN_FAR, CLOUD_RAIN_FAR, t);
    let sigma = CLOUD_RAIN_EXTINCTION * rain * falls * far * smoothstep(floor_h - 300.0, floor_h + 300.0, h) * mix(1.6, 0.15, streak);
    if (sigma <= 0.0) { continue; }
    var shade = 0.2;
    if (c[CLOUD_MARCH].x > 0.5) { shade = cloud_through(layer, xz + c[CLOUD_SHADOW].xy * (l0.z - h)); }
    let light = cloud_view_fog((0.5 * (base_light + lit.sky_low) + cloud_sun(p, h, lit.to_light, lit.light, lit.physical) * shade * phase) * c[CLOUD_LOOK].rgb, ray.d, t);
    let seg = exp(-sigma * dt);
    scattered += transmittance * light * (1.0 - seg);
    depth += t * transmittance * (1.0 - seg);
    transmittance *= seg;
  }
  var at = start;
  if (transmittance < 0.999) { at = depth / (1.0 - transmittance); }
  return CloudSpan(scattered, transmittance, at);
}
