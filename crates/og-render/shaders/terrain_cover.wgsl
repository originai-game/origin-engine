// What grows on the ground as the ground shows it (cover/field.rs, after
// cover_field.wgsl), for the lit passes (terrain_lit.wgsl) and the
// stamps' foot (terrain_stamp.wgsl): the damp ground darker, leaf litter
// under a canopy, the low cover's mean colour between and past its blades
// and past its copies' reach, and past where the trees' copies end the
// far canopy over it all, lifted to its crowns where the vertex stage
// reads the field (`terrain_canopy_lift`).

// Whether a pipeline reads the cover field (pipeline_features.rs).
override OG_COVER: bool = true;

struct TerrainCover {
  albedo: vec3<f32>,
  // The shares of the sun's and the sky's light it takes (terrain_shade).
  light: vec2<f32>,
  // The sunlight its blades and leaves let through to the eye, for the sun's own.
  through: vec3<f32>,
};

// The fallen leaves and needles under a canopy (linear albedo).
const COVER_LITTER: vec3<f32> = vec3<f32>(0.105, 0.072, 0.045);

// How high over the ground the far canopy's surface stands, as a share
// of its crowns' tops, for a canopy hiding `a` of the sky: none for a
// few trees, most of the way up where the crowns close.
fn cover_canopy_rise(a: f32) -> f32 {
  return smoothstep(0.03, 0.35, a) * (0.55 + 0.35 * a);
}

// The far canopy's lift over the ground at world `p` (m): its crowns'
// surface past where their copies end, risen over the copies' fade.
fn cover_canopy_lift(p: vec3<f32>) -> f32 {
  if (!OG_COVER || cover_view.info.x < 0.5) { return 0.0; }
  let dist = distance(p, frame.view_pos.xyz);
  if (dist < cover_view.info.w) { return 0.0; }
  let c = cover_at(p.xz);
  return c.canopy_height * cover_canopy_rise(c.canopy.a) * cover_canopy_far(dist, c);
}

// Normal `n` turned by the far canopy's lift over the drawn triangle,
// from the lift's and the position's screen derivatives (`dl`, `dpx`,
// `dpy`): the ground's own where nothing lifts it, its wood's edges
// facing out where it rises.
fn cover_lifted_normal(n: vec3<f32>, dl: vec2<f32>, dpx: vec3<f32>, dpy: vec3<f32>) -> vec3<f32> {
  let det = dpx.x * dpy.z - dpx.z * dpy.x;
  if (abs(det) < 1e-10 || (dl.x == 0.0 && dl.y == 0.0)) { return n; }
  let slope = vec2<f32>(dl.x * dpy.z - dl.y * dpx.z, dpx.x * dl.y - dpy.x * dl.x) / det;
  return normalize(n - vec3<f32>(slope.x, 0.0, slope.y) * max(n.y, 0.2));
}

// The ground of albedo `albedo` at `p` (frame), normal `n`, a pixel
// reaching `footprint` metres across it.
fn terrain_cover(albedo: vec3<f32>, p: vec3<f32>, n: vec3<f32>, footprint: f32) -> TerrainCover {
  var o = TerrainCover(albedo, vec2<f32>(1.0), vec3<f32>(0.0));
  if (!OG_COVER || cover_view.info.x < 0.5) { return o; }
  let c = cover_at(p.xz);
  let at = p.xz + frame.origin.xz;
  let eye = frame.view_pos.xyz;
  let dist = distance(p, eye);
  // Damp ground darkens; under a canopy it lies in its litter, in patches.
  var ground = albedo * mix(1.0, 0.75, smoothstep(0.55, 1.0, c.moisture));
  let litter = COVER_LITTER * (0.85 + 0.3 * grad_noise2(at / 2.3, 0x4c1u));
  ground = mix(ground, litter, 0.6 * c.understory);
  // The low cover between and past its blades, and past its copies'
  // reach: its mean colour, with the grain of its tufts while a pixel
  // resolves it.
  let low = cover_ground_seen(dist, c);
  let grain = grad_noise2(at / 0.7, 0x9a3u) * (1.0 - smoothstep(0.3, 1.5, footprint));
  o.albedo = mix(ground, c.ground.rgb * (1.0 + 0.25 * grain), low);
  // The blades shade their own floor; a canopy takes the sky over it.
  o.light = vec2<f32>(mix(1.0, 0.85, low), mix(1.0, 0.8, low) * (1.0 - 0.45 * c.understory));
  let v = toward_eye(p);
  let l = normalize(frame.light_dir.xyz);
  o.through = foliage_transmission(c.ground.rgb, vec3<f32>(1.0), 0.5, n, v, l) * low * 0.5;
  // The far canopy: past the trees' copies the ground's surface is their
  // crowns', as much of it as they hide from this eye (more aslant), lit
  // through and shading itself (sun on its lee faces, the sky inside it);
  // its crowns and the stands of them lighter and darker, warmer and
  // cooler, while a pixel resolves them.
  let far = cover_canopy_far(dist, c);
  if (far > 0.0 && c.canopy.a > 0.0) {
    let across = length(eye.xz - p.xz);
    let tan_view = min(across / max(eye.y - p.y, 0.05 * across + 1e-3), 20.0);
    let hidden = cover_canopy_seen(c, tan_view) * far;
    let radius = max(0.25 * c.canopy_height, 1.5);
    let crowns = 1.0 + 0.3 * grad_noise2(at / radius, 0x2d7u) * (1.0 - smoothstep(radius, 4.0 * radius, footprint));
    let stands = grad_noise2(at / 41.0, 0x5b1u) * (1.0 - smoothstep(41.0, 160.0, footprint));
    let tone = c.canopy.rgb * crowns * (1.0 + 0.18 * stands) * vec3<f32>(1.0 + 0.08 * stands, 1.0, 1.0 - 0.1 * stands);
    o.albedo = mix(o.albedo, tone, hidden);
    o.light = mix(o.light, vec2<f32>(0.78, 0.6), hidden);
    o.through = mix(o.through, foliage_transmission(c.canopy.rgb, vec3<f32>(1.0), 0.6, n, v, l), hidden);
  }
  return o;
}
