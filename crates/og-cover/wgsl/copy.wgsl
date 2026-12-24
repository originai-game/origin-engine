// og-cover copy.rs: a kept copy stood on the ground. Its draws are the
// CPU's bits; the rotation and scales are float (to the last few bits).

struct CoverShaped {
  // Metres from the job's own.lo along x and z; y metres above the drawn
  // ground there (its sink, less than 0), which the host adds.
  at: vec3<f32>,
  rotation: vec4<f32>,
  scale: vec3<f32>,
};

// Where along its scale range copy `rec` (cover_emit's record) of rule
// `k` stands, Q16.
fn cover_copy_share(k: u32, rec: vec4<u32>) -> u32 {
  let rule = cover_job.rules[k];
  var s = cover_skewed(cover_draw16(rec.w, 20u), i32(rule.look.x));
  if (rule.look.y != COVER_NONE) {
    let g = cover_share(rule.look.y, i32(rec.x), i32(rec.y), 0u);
    s = (3u * g + s) >> 2u;
  }
  return min(s, COVER_ONE);
}

// The share of its scale a copy of rule `k` keeps at edge `edge` (Q16).
fn cover_edge_scale(k: u32, edge: u32) -> f32 {
  let e = bitcast<f32>(cover_job.rules[k].place.z);
  return e + (1.0 - e) * (f32(min(edge, COVER_ONE)) / 65536.0);
}

fn cover_shape(k: u32, rec: vec4<u32>) -> CoverShaped {
  let rule = cover_job.rules[k];
  let x = i32(rec.x);
  let z = i32(rec.y);
  var g = vec2<i32>(0, 0);
  if (cover_job.ground.x != COVER_NONE) {
    g = cover_gradient(cover_job.ground.x, x, z);
  }
  let gx = f32(g.x) / 4096.0;
  let gz = f32(g.y) / 4096.0;
  let t = f32(cover_copy_share(k, rec)) / 65536.0;
  let uniform = (rule.shape.x + (rule.shape.y - rule.shape.x) * t) * cover_edge_scale(k, rec.z >> 15u);
  let jitter = f32(rule.look.z) / 65536.0;
  let scale = uniform * (vec3<f32>(1.0) + jitter * (vec3<f32>(
    f32(cover_draw16(rec.w, 21u)), f32(cover_draw16(rec.w, 22u)), f32(cover_draw16(rec.w, 23u))) / 32767.5 - 1.0));
  let n_len = sqrt(gx * gx + 1.0 + gz * gz);
  let a = clamp(rule.shape.z, 0.0, 1.0);
  var u = vec3<f32>(-gx / n_len * a, 1.0 + (1.0 / n_len - 1.0) * a, -gz / n_len * a);
  u = u / sqrt(dot(u, u));
  var arc = vec3<f32>(u.z, -u.x, 1.0 + u.y);
  arc = arc / sqrt(dot(arc, arc));
  let td = vec2<f32>(cover_disc(rec.w, 30u));
  let tn = td / sqrt(dot(td, td));
  var q = vec4<f32>(arc.x * tn.y - arc.y * tn.x, arc.z * tn.x, arc.y * tn.y + arc.x * tn.x, arc.z * tn.y);
  if (rule.shape.w > 0.0) {
    let bd = vec2<f32>(cover_disc(rec.w, 50u));
    let bn = bd / sqrt(dot(bd, bd));
    let half = 0.5 * rule.shape.w * (f32(cover_draw16(rec.w, 60u)) / 65536.0);
    let x2 = half * half;
    let sh = half * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0))));
    let ch = 1.0 - x2 / 2.0 * (1.0 - x2 / 12.0 * (1.0 - x2 / 30.0 * (1.0 - x2 / 56.0)));
    let l = vec4<f32>(bn.x * sh, 0.0, bn.y * sh, ch);
    let p = vec4<f32>(
      l.w * q.x + l.x * q.w + l.y * q.z - l.z * q.y,
      l.w * q.y - l.x * q.z + l.y * q.w + l.z * q.x,
      l.w * q.z + l.x * q.y - l.y * q.x + l.z * q.w,
      l.w * q.w - l.x * q.x - l.y * q.y - l.z * q.z);
    q = p / sqrt(dot(p, p));
  }
  let sink = bitcast<f32>(rule.look.w);
  var y = -sink * scale.y * (1.0 + sqrt(gx * gx + gz * gz));
  let girth = bitcast<f32>(rule.place.w);
  if (girth > 0.0) {
    let v = vec3<f32>(
      2.0 * (q.x * q.y - q.w * q.z),
      1.0 - 2.0 * (q.x * q.x + q.z * q.z),
      2.0 * (q.y * q.z + q.w * q.x));
    let n = vec3<f32>(-gx, 1.0, -gz);
    let across = n - dot(n, v) * v;
    y -= girth * max(scale.x, scale.z) * sqrt(dot(across, across));
  }
  var o: CoverShaped;
  o.at = vec3<f32>(
    f32(x - cover_job.own.x) / 256.0,
    y,
    f32(z - cover_job.own.y) / 256.0);
  o.rotation = q;
  o.scale = scale;
  return o;
}
