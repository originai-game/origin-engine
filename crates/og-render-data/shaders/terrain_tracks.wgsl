// The wheel ruts of a terrain's roads, after terrain_look.wgsl. The control
// map's last page says for every sample where across its road it lies
// (og-worldgen's Pavement::tracks): x its signed place across the section, y
// and z the rut's inner and outer edge on the same scale, w how the rut lies.
// The place runs straight on between samples, so each pixel finds its own and
// the rut's edges are as fine as the pixels, not as the samples.

struct Ruts {
  pressed: f32,        // how much of a rut's packed bed this is
  loose: f32,          // how much of the loose ground beside it
  soft: f32,           // how soft the ground is, where it is a rut's bed
  slope: vec2<f32>,    // the rut's sides: their height's change along the terrain's x and z, per metre
};

// At world `p`, field coordinates `s` and their finest resident tile. Its
// derivatives need uniform control flow.
fn terrain_ruts(first: Resident, s: vec2<f32>, p: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>) -> Ruts {
  var o = Ruts(0.0, 0.0, 0.0, vec2<f32>(0.0));
  if (terrain.track_edge.z < 0.5) { return o; }
  let sx = dpdxFine(s);
  let sy = dpdyFine(s);
  var t = vec4<f32>(0.5, 0.0, 0.0, 0.0);
  if (first.r.slot >= 0.0) {
    let c = terrain.tiles.y;
    let q = terrain.tiles.x;
    let pages = terrain.tiles.w;
    let uv = ((first.u - first.r.tile * q) / q * c + 1.0) / (c + 2.0);
    let k = c / (q * f32(1u << first.lvl) * (c + 2.0));
    t = textureSampleGrad(control_map, map_sampler, uv, i32(first.r.slot * pages + pages - 1.0), sx * k, sy * k);
    // As its tile fades in.
    t.w *= first.r.fade;
  }
  let place = t.x * 2.0 - 1.0;
  let px = dpdxFine(place);
  let py = dpdyFine(place);
  let half_width = 0.5 * (t.z - t.y);
  if (half_width < 0.004 || t.w <= 0.0) { return o; }
  // Gone before a pixel spans half a rut.
  let wide = max(abs(px), abs(py)) / half_width;
  let seen = 1.0 - smoothstep(0.5, 1.2, wide);
  if (seen <= 0.0) { return o; }
  let footprint = max(length(dpx), length(dpy));
  let at = (p + frame.origin.xyz).xz;
  let fine = mix(0.5, value_noise(at / 0.23), octave_seen(0.23, footprint));
  let broad = mix(0.5, value_noise(at / 0.9 + 7.3), octave_seen(0.9, footprint));
  let stray = (fine * 0.8 + broad * 1.2 - 1.0) * terrain.track_edge.x;
  // 0 along the wheel's middle, 1 at the rut's edge.
  let across = abs(place) - 0.5 * (t.y + t.z);
  let e = abs(across) / half_width + stray;
  let worn = min(t.w * 2.0, 1.0) * seen;
  o.pressed = worn * (1.0 - smoothstep(0.65 - 0.5 * wide, 1.15 + 0.5 * wide, e));
  o.soft = max(t.w * 2.0 - 1.0, 0.0);
  // Thrown out of the rut: most along its edge, in patches further off.
  o.loose = worn * smoothstep(0.9, 1.25, e) * (1.0 - smoothstep(1.5, 3.4, e + 1.2 * (broad - 0.5)));
  // The place's gradient over the field, from its change across the pixel.
  let det = sx.x * sy.y - sx.y * sy.x;
  if (abs(det) > 1e-12) {
    let grad = vec2<f32>(px * sy.y - py * sx.y, py * sx.x - px * sy.x) / det / terrain_cell();
    let side = clamp((e - 0.55) / 0.7, 0.0, 1.0);
    let rise = terrain.track.z * worn * 6.0 * side * (1.0 - side) / 0.7;
    let slope = grad * (sign(place) * sign(across) * rise / half_width);
    // A grazing pixel's own derivatives are rough: no steeper than a clod.
    o.slope = slope * min(1.0, 0.6 / max(length(slope), 1e-6));
  }
  return o;
}

// `look` as wheels left it: a rut's bed brighter, its stones pressed flat into
// it (their relief goes, their colours stay as sharp), or dark and slick
// on soft ground, and lower in the ground's relief, so that water stands in
// it first; the ground beside it loose and darker.
fn rutted(look: TerrainLook, ruts: Ruts, n: vec3<f32>) -> TerrainLook {
  var o = look;
  let slick = ruts.pressed * ruts.soft * terrain.track_edge.y;
  let dry = ruts.pressed * (1.0 - ruts.soft);
  o.albedo *= max(1.0 + terrain.track.x * dry - terrain.track.w * ruts.loose, 0.0) * (1.0 - 0.5 * slick);
  o.normal = normalize(mix(o.normal, n, terrain.track.y * ruts.pressed));
  o.roughness = mix(o.roughness, 0.4, slick);
  // Soft ground lies lowest: a hole fills before the rut it is in.
  o.height = o.height * (1.0 - mix(0.7, 0.97, ruts.soft) * ruts.pressed);
  return o;
}
