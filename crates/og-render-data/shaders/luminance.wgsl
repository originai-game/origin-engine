// Raster histogram: one point per source pixel, additive blending into
// its bin. Each 32x16 tile has a 32x8 histogram. Four channels split the
// tile's 512 votes so each half holds at most 128 * 16 = 2048, exact.
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> meter: HistParams;

struct Vote { @builtin(position) pos: vec4<f32>, @location(0) weight: vec4<f32> };

@vertex
fn vs_vote(@builtin(vertex_index) i: u32) -> Vote {
  let size = textureDimensions(source);
  let p = vec2<u32>(i % size.x, i / size.x);
  let vote = meter_vote(textureLoad(source, p, 0), p, size, meter);
  let tile = p / vec2<u32>(32, 16);
  let dims = ((size + vec2<u32>(31, 15)) / vec2<u32>(32, 16)) * vec2<u32>(32, 8);
  let bin = tile * vec2<u32>(32, 8) + vec2<u32>(vote.x % 32u, vote.x / 32u);
  let uv = (vec2<f32>(bin) + 0.5) / vec2<f32>(dims);
  var weight = vec4<f32>(0.0);
  weight[p.x % 4u] = f32(vote.y);
  return Vote(vec4<f32>(uv * vec2<f32>(2, -2) + vec2<f32>(-1, 1), 0, 1), weight);
}

@fragment fn fs_vote(v: Vote) -> @location(0) vec4<f32> { return v.weight; }

@fragment fn fs_meter_bins(in: VsOut) -> @location(0) f32 {
  let size = textureDimensions(source);
  let b = u32(in.pos.x);
  var w = 0u;
  for (var y = b / 32u; y < size.y; y += 8u) {
    for (var x = b % 32u; x < size.x; x += 32u) {
      w += u32(dot(textureLoad(source, vec2<u32>(x, y), 0), vec4<f32>(1.0)));
    }
  }
  return f32(w);
}

@fragment fn fs_meter_window() -> @location(0) vec4<f32> {
  var bins: array<f32, 256>;
  for (var b = 0u; b < 256u; b++) { bins[b] = textureLoad(source, vec2<u32>(b, 0), 0).r; }
  return meter_reduce(&bins, meter.window.xy);
}
