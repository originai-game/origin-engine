// The hair around a point of a coat (og.groom): the strands between it and
// the hair's edge along ±x, ±y, ±z, from the grids strands_density.wgsl
// leaves after the irradiance field's probes. After gi_probes.wgsl.

// Whether the pipeline draws a coat's strands (Batch::coat): false in every
// other physical pipeline, which has none of this code.
override OG_COAT: bool = false;

struct Coat {
  up: vec3<f32>,          // strands crossed along +x, +y, +z
  down: vec3<f32>,        // and along -x, -y, -z
  reach_up: vec3<f32>,    // how far the hair's edge is that way (m)
  reach_down: vec3<f32>,
  open: vec3<f32>,        // the light around that comes in, of every way
};

// The fragment's, for every light on it.
var<private> coat_here: Coat;

// strands_density.wgsl `packed`: the crossings, then the cells to the edge.
fn coat_unpack(v: vec3<f32>) -> mat2x3<f32> {
  let count = floor(v / 4096.0);
  let root = count / 4095.0;
  return mat2x3<f32>(64.0 * root * root, (v - count * 4096.0) / 100.0);
}

// Coats that overlap (a beard under hair) shade each other.
fn coat_at(p: vec3<f32>) -> Coat {
  var o: Coat;
  let table = u32(probe_data.v[GI_HEADER_AT + 1u].y);
  if (table == 0u) { return o; }
  let coats = u32(probe_data.v[table].x);
  for (var k = 0u; k < coats; k++) {
    let lo = probe_data.v[table + 1u + 2u * k];
    let info = vec2<u32>(probe_data.v[table + 2u + 2u * k].xy);
    let n = f32(info.y);
    let g = (p - lo.xyz) / lo.w - 0.5;
    if (any(g < vec3<f32>(-0.5)) || any(g > vec3<f32>(n - 0.5))) { continue; }
    let base = clamp(floor(g), vec3<f32>(0.0), vec3<f32>(n - 2.0));
    let f = clamp(g - base, vec3<f32>(0.0), vec3<f32>(1.0));
    var up = mat2x3<f32>();
    var down = mat2x3<f32>();
    for (var c = 0u; c < 8u; c++) {
      let corner = vec3<u32>(c & 1u, (c >> 1u) & 1u, c >> 2u);
      let w = mix(vec3<f32>(1.0) - f, f, vec3<f32>(corner));
      let at = vec3<u32>(base) + corner;
      let i = info.x + 2u * ((at.z * info.y + at.y) * info.y + at.x);
      up += coat_unpack(probe_data.v[i].xyz) * (w.x * w.y * w.z);
      down += coat_unpack(probe_data.v[i + 1u].xyz) * (w.x * w.y * w.z);
    }
    o.up += up[0];
    o.down += down[0];
    o.reach_up = max(o.reach_up, up[1] * lo.w);
    o.reach_down = max(o.reach_down, down[1] * lo.w);
  }
  return o;
}

// The strands crossed towards `l`, and how far the light entered the hair (m).
fn coat_toward(c: Coat, l: vec3<f32>) -> vec2<f32> {
  let side = l > vec3<f32>(0.0);
  let w = l * l;
  return vec2<f32>(dot(w, select(c.down, c.up, side)), dot(w, select(c.reach_down, c.reach_up, side)));
}

// Dual scattering (Zinke et al., 2008): of the light that crossed `count`
// strands, x..z what they passed on forwards, coloured by each (`forward`,
// one strand's), and w what met none of them.
fn coat_light(count: f32, forward: vec3<f32>) -> vec4<f32> {
  let straight = exp(-count);
  return vec4<f32>((1.0 - straight) * pow(forward, vec3<f32>(count)), straight);
}

// The mean over the six ways of what comes in from around.
fn coat_open(c: Coat, forward: vec3<f32>) -> vec3<f32> {
  var sum = vec3<f32>(0.0);
  for (var a = 0u; a < 3u; a++) {
    let u = coat_light(c.up[a], forward);
    let d = coat_light(c.down[a], forward);
    sum += u.xyz + u.w + d.xyz + d.w;
  }
  return sum / 6.0;
}
