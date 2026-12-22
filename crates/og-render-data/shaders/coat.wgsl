// The hair around a point of a coat (og.groom): the strands between it and
// the hair's edge along ±x, ±y, ±z and along a ray, from the grids
// strands_density.wgsl leaves after the irradiance field's probes. After
// gi_probes.wgsl.

// Whether the pipeline draws a coat's strands (Batch::coat): false in every
// other physical pipeline, which has none of this code.
override OG_COAT: bool = false;

struct Coat {
  up: vec3<f32>,          // strands crossed along +x, +y, +z
  down: vec3<f32>,        // and along -x, -y, -z
  open: vec3<f32>,        // the light around that comes in, of every way
  way: vec3<f32>,         // where most of it comes from; shorter the more even
};

// The fragment's, for every light on it.
var<private> coat_here: Coat;
// Between it and the light being shaded (`coat_along`).
var<private> coat_ahead: vec2<f32>;

// strands_density.wgsl `packed`.
fn coat_cell(v: f32) -> vec3<f32> {
  let q = floor(vec3<f32>(v, v / 256.0, v / 65536.0));
  let root = (q - 256.0 * vec3<f32>(q.yz, 0.0)) / 255.0;
  return 16.0 * root * root;
}

// Coats that overlap (a beard under hair) shade each other.
fn coat_at(p: vec3<f32>) -> Coat {
  var o: Coat;
  let table = u32(probe_data.v[GI_HEADER_AT + 1u].y);
  if (table == 0u) { return o; }
  let coats = u32(probe_data.v[table].x);
  for (var k = 0u; k < coats; k++) {
    let lo = probe_data.v[table + 1u + 4u * k];
    let info = vec2<u32>(probe_data.v[table + 2u + 4u * k].xy);
    let n = f32(info.y);
    let g = (p - lo.xyz) / lo.w - 0.5;
    if (any(g < vec3<f32>(-0.5)) || any(g > vec3<f32>(n - 0.5))) { continue; }
    let base = clamp(floor(g), vec3<f32>(0.0), vec3<f32>(n - 2.0));
    let f = clamp(g - base, vec3<f32>(0.0), vec3<f32>(1.0));
    for (var c = 0u; c < 8u; c++) {
      let corner = vec3<u32>(c & 1u, (c >> 1u) & 1u, c >> 2u);
      let w = mix(vec3<f32>(1.0) - f, f, vec3<f32>(corner));
      let at = vec3<u32>(base) + corner;
      let i = info.x + 2u * ((at.z * info.y + at.y) * info.y + at.x);
      o.up += probe_data.v[i].xyz * (w.x * w.y * w.z);
      o.down += probe_data.v[i + 1u].xyz * (w.x * w.y * w.z);
    }
  }
  return o;
}

// How much of a light has met something before it is `metres` from `p`.
fn coat_met(source: ShadowLight, p: vec3<f32>, l: vec3<f32>, metres: f32) -> f32 {
  if (source.sun) { return 1.0 - sun_open_beyond(p, metres); }
  return 1.0 - light_visibility(source, p + l * metres, l, INTEGRATED);
}

// The strands the light of `source` (towards `l`, `far` away) crosses on its
// way to `p`, and how far from `p` it enters the hair (m). Summed slice by
// slice of the grid across the ray's main axis. A cell is coarser than the
// hair's edge: where the light has a shadow map (`mapped`), a slice counts as
// far as the map holds something before it, the first strands the light
// meets. Without one the sum starts half a cell on, as a cell cannot tell
// which strands are ahead of the one at `p`.
fn coat_along(source: ShadowLight, mapped: bool, p: vec3<f32>, l: vec3<f32>, far: f32) -> vec2<f32> {
  var o = vec2<f32>(0.0);
  let table = u32(probe_data.v[GI_HEADER_AT + 1u].y);
  if (table == 0u) { return o; }
  let size = abs(l);
  var a = 0u;
  if (size.y > size.x) { a = 1u; }
  if (size.z > size[a]) { a = 2u; }
  let b = (a + 1u) % 3u;
  let c = (a + 2u) % 3u;
  let ahead = sign(l[a]);
  let slope = l / size[a];
  let over = 1.0 / select(l, vec3<f32>(1e-9), size < vec3<f32>(1e-9));
  let coats = u32(probe_data.v[table].x);
  for (var k = 0u; k < coats; k++) {
    let row = table + 1u + 4u * k;
    let lo = probe_data.v[row];
    let info = vec2<u32>(probe_data.v[row + 1u].xy);
    // In and out of the box round the strands.
    let near_side = (probe_data.v[row + 2u].xyz - p) * over;
    let far_side = (probe_data.v[row + 3u].xyz - p) * over;
    let enter = min(near_side, far_side);
    let leave = max(near_side, far_side);
    let g = (p - lo.xyz) / lo.w - 0.5;
    // Slices are counted along the ray from the grid's corner.
    let here = g[a] * ahead;
    let slice = lo.w / size[a];
    let start = here + max(max(enter.x, max(enter.y, enter.z)) / slice, select(0.5, 0.0, mapped));
    let end = here + min(min(leave.x, min(leave.y, leave.z)), far) / slice;
    let first = floor(start + 0.5);
    let edge = (end - here) * slice;
    var met = 1.0;
    for (var j = 0u; j < info.y; j++) {
      let i = first + f32(j);
      let from_here = max(i - 0.5, start) - here;
      let share = min(i + 0.5, end) - here - from_here;
      if (share <= 0.0 || o.x > 12.0) { break; }
      if (mapped) {
        met = coat_met(source, p, l, (from_here + 0.5 * share) * slice);
        // Nothing from here to the light, or something past all the hair.
        if (met <= 0.0 || (j == 1u && coat_met(source, p, l, edge) >= 1.0)) {
          o.y = max(o.y, edge);
          break;
        }
      }
      let at = g + slope * (i - here);
      let base = clamp(floor(at), vec3<f32>(0.0), vec3<f32>(f32(info.y) - 2.0));
      let f = clamp(at - base, vec3<f32>(0.0), vec3<f32>(1.0));
      var corner = vec3<u32>(base);
      corner[a] = u32(clamp(round(at[a]), 0.0, f32(info.y) - 1.0));
      var own = vec3<f32>(0.0);
      for (var n = 0u; n < 4u; n++) {
        var q = corner;
        q[b] += n & 1u;
        q[c] += n >> 1u;
        let w = select(1.0 - f[b], f[b], (n & 1u) == 1u) * select(1.0 - f[c], f[c], n > 1u);
        own += coat_cell(probe_data.v[info.x + 2u * ((q.z * info.y + q.y) * info.y + q.x)].w) * w;
      }
      let crossed = dot(l * l, own) / size[a];
      if (crossed > 0.02) { o.y = max(o.y, (from_here + share) * slice); }
      o.x += crossed * share * met;
    }
  }
  return o;
}

// How much of a light towards `l`, `far` away, the coats' contacts leave a
// point: the head under the hair. A cell is too coarse for a solid's outline.
// The contacts are read after the coats' rows.
fn coat_clear(p: vec3<f32>, l: vec3<f32>, far: f32) -> f32 {
  let table = u32(probe_data.v[GI_HEADER_AT + 1u].y);
  if (table == 0u) { return 1.0; }
  let head = vec3<u32>(probe_data.v[table].xyz);
  var clear = 1.0;
  for (var k = 0u; k < head.y; k++) {
    let a = probe_data.v[table + head.z + 2u * k];
    let b = probe_data.v[table + head.z + 2u * k + 1u];
    let axis = b.xyz - a.xyz;
    let size = dot(axis, axis);
    let from_a = p - a.xyz;
    let along = dot(axis, l);
    // The nearest points of the ray and the axis.
    let apart = size - along * along;
    var t = 0.0;
    if (apart > 1e-6 * size) { t = clamp((dot(axis, from_a) - along * dot(l, from_a)) / apart, 0.0, 1.0); }
    let s = clamp(dot(a.xyz + axis * t - p, l), 0.0, far);
    if (size > 0.0) { t = clamp(dot(from_a + l * s, axis) / size, 0.0, 1.0); }
    // A ray that only leaves the contact it starts on is clear of it.
    if (s <= 0.0) { continue; }
    let radius = mix(a.w, b.w, t);
    clear *= 1.0 - smoothstep(0.0, 0.15 * radius + 1e-6, radius - distance(p + l * s, a.xyz + axis * t));
  }
  return clear;
}

// How much of the light around `p` the contacts leave it: each hides the
// share of all directions its nearest sphere spans, half of them at its
// surface.
fn coat_around(p: vec3<f32>) -> f32 {
  let table = u32(probe_data.v[GI_HEADER_AT + 1u].y);
  if (table == 0u) { return 1.0; }
  let head = vec3<u32>(probe_data.v[table].xyz);
  var clear = 1.0;
  for (var k = 0u; k < head.y; k++) {
    let a = probe_data.v[table + head.z + 2u * k];
    let b = probe_data.v[table + head.z + 2u * k + 1u];
    let axis = b.xyz - a.xyz;
    let t = clamp(dot(p - a.xyz, axis) / max(dot(axis, axis), 1e-12), 0.0, 1.0);
    let q = mix(a.w, b.w, t) / max(distance(p, a.xyz + axis * t), 1e-6);
    clear *= 0.5 + 0.5 * sqrt(max(1.0 - q * q, 0.0));
  }
  return clear;
}

// Dual scattering (Zinke et al., 2008): of the light that crossed `count`
// strands, x..z what they passed on forwards, coloured by each (`forward`,
// one strand's), and w what met none of them.
fn coat_light(count: f32, forward: vec3<f32>) -> vec4<f32> {
  let straight = exp(-count);
  return vec4<f32>((1.0 - straight) * pow(forward, vec3<f32>(count)), straight);
}

// What comes in from around, the mean over the six ways, and its way.
fn coat_opened(c: Coat, p: vec3<f32>, forward: vec3<f32>) -> Coat {
  var o = c;
  var sum = vec3<f32>(0.0);
  for (var a = 0u; a < 3u; a++) {
    let u = coat_light(c.up[a], forward);
    let d = coat_light(c.down[a], forward);
    sum += u.xyz + u.w + d.xyz + d.w;
    o.way[a] = dot(u.xyz + u.w - d.xyz - d.w, vec3<f32>(1.0 / 3.0));
  }
  o.open = sum / 6.0 * coat_around(p);
  return o;
}
