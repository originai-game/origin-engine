// The terrain's macro look (terrain_lit.wgsl's `terrain_look` and its
// stamps): a layer's slow drift of tone over the ground and, on slopes,
// its macro relief. After terrain_layers.wgsl (hex_hash), before
// terrain_lit.wgsl.

// ── Macro variation ─────────────────────────────────────────────────────
// What keeps a field of one layer from reading as one tint from afar: a
// slow drift of brightness and hue over the ground (value noise over
// world xz, measured in the layer's repeats, so it is the same wherever
// the frame's origin is).

fn value_noise(x: vec2<f32>) -> f32 {
  let i = floor(x);
  let f = x - i;
  let u = f * f * (3.0 - 2.0 * f);
  let c = vec2<i32>(i);
  // The cell's four corners' hashes in one loop (one copy of the hash).
  var h = vec4<f32>(0.0);
  for (var j = 0u; j < 4u; j++) {
    h[j] = hex_hash(c + vec2<i32>(i32(j & 1u), i32(j >> 1u))).x;
  }
  return mix(mix(h.x, h.y, u.x), mix(h.z, h.w, u.x), u.y);
}

fn macro_tint(li: u32, p: vec3<f32>) -> vec3<f32> {
  if (terrain.layers[li].look.w <= 0.0) { return vec3<f32>(1.0); }
  let m = clamp(terrain.layers[li].look.w, 0.0, 1.0);
  let at = (p.xz + frame.origin.xz) * terrain.layers[li].mapping.x;
  // Three octaves in one loop (one copy of the noise's code): the slow
  // drift's two, then the hue's.
  let scale = array<f32, 3>(16.0, 5.0, 40.0);
  let shift = array<vec2<f32>, 3>(vec2<f32>(0.0), vec2<f32>(17.3, 5.1), vec2<f32>(3.1, 41.7));
  var v: array<f32, 3>;
  for (var j = 0u; j < 3u; j++) { v[j] = value_noise(at / scale[j] + shift[j]); }
  let slow = v[0] * 0.65 + v[1] * 0.35;
  let hue = v[2];
  let bright = 1.0 + m * 0.6 * (slow - 0.5);
  // The patches lean towards the layer's macroColor, smoothly over the
  // noise's upper half so they read as patches, not a wash.
  let lean = m * smoothstep(0.3, 0.75, hue);
  return bright * mix(vec3<f32>(1.0), terrain.layers[li].tint.rgb, lean);
}

// ── Macro relief ────────────────────────────────────────────────────────
// Far off, a slope keeps only its height field's shape: its layers' maps
// filter down to their mean colour and a flat normal, and a mountain reads
// as smooth clay. Its layers' macro variation also lays gullies and spurs
// over it: a ridged value noise of the world's xz in six octaves, 96 m down
// to 3 m, each faded in while its period spans several pixels (never
// aliasing; as the ground nears, the finer ones come in), bending the
// normal by its slope and shading the albedo lighter on its spurs, darker
// in its gullies. Read along xz, it stretches down the fall line as a
// slope steepens, as water cuts its runnels. Only on slopes (none on the
// level, where fields and floors lie, nor on faces near vertical, which
// the height field cannot place it on).

// Value noise and its slope along x and y (`value_noise`'s, with
// derivatives).
fn value_noise_d(x: vec2<f32>) -> vec3<f32> {
  let i = floor(x);
  let f = x - i;
  let u = f * f * (3.0 - 2.0 * f);
  let du = 6.0 * f * (1.0 - f);
  let c = vec2<i32>(i);
  var h = vec4<f32>(0.0);
  for (var j = 0u; j < 4u; j++) {
    h[j] = hex_hash(c + vec2<i32>(i32(j & 1u), i32(j >> 1u))).x;
  }
  let k = h.x - h.y - h.z + h.w;
  return vec3<f32>(
    h.x + (h.y - h.x) * u.x + (h.z - h.x) * u.y + k * u.x * u.y,
    du.x * ((h.y - h.x) + k * u.y),
    du.y * ((h.z - h.x) + k * u.x),
  );
}

struct MacroRelief {
  // What turns the normal (across it).
  bend: vec3<f32>,
  // What multiplies the albedo.
  shade: f32,
};

// At `p` on ground of normal `n`, a pixel spanning `footprint` metres, the
// layers' blended macro variation `m`.
fn macro_relief(p: vec3<f32>, n: vec3<f32>, footprint: f32, m: f32) -> MacroRelief {
  var o = MacroRelief(vec3<f32>(0.0), 1.0);
  let steep = 1.0 - clamp(n.y, 0.0, 1.0);
  let k = clamp(m, 0.0, 1.0) * smoothstep(0.03, 0.3, steep) * (1.0 - smoothstep(0.7, 0.92, steep));
  if (k <= 0.0) { return o; }
  let at = p.xz + frame.origin.xz;
  var slope = vec2<f32>(0.0);
  var ridge = 0.0;
  var seen_sum = 0.0;
  var period = 96.0;
  for (var j = 0u; j < 6u; j++) {
    let seen = smoothstep(3.0, 8.0, period / max(footprint, 1e-4));
    if (seen > 0.0) {
      let v = value_noise_d(at / period + vec2<f32>(f32(j) * 17.13, f32(j) * 5.71));
      // Ridged: spurs where the noise is at its middle, gullies at its
      // ends. A height of a tenth of the period, so every octave adds as
      // much slope.
      let side = select(-1.0, 1.0, v.x >= 0.5);
      slope += seen * 0.2 * -side * v.yz;
      ridge += seen * (1.0 - abs(2.0 * v.x - 1.0));
      seen_sum += seen;
    }
    period *= 0.5;
  }
  if (seen_sum <= 0.0) { return o; }
  var bend = vec3<f32>(-slope.x, 0.0, -slope.y) * (5.0 * k);
  o.bend = bend - n * dot(bend, n);
  o.shade = 1.0 + 1.4 * k * (ridge / seen_sum - 0.5);
  return o;
}
