// The clipmap's vertices (waves/clipmap.rs; the vertex stage of a sea's surface and of a lake drawn as the clipmap).
// The draw is indexed: vertex `vi` is first every level's grid point in turn ((cells + 1)² a level, row by row from
// -z), then the horizon ring's far edge, one point for each of the outermost level's even edge points; the indices
// make each level's ring of cells about the level inside it and the ring to the horizon from the outermost (whose
// near edge is that level's even edge points). Its displacement is this frame's fill (water_clip_fill.wgsl) where the
// device has compute, else its waves summed here.

// The clipmap's displacement per grid point: layer 2 l the level l's now, 2 l + 1 a frame earlier (rgba32float).
@group(1) @binding(11) var clip_grid: texture_2d_array<f32>;

// A vertex of the clipmap: its rest point (frame xz), its displacement now and a frame earlier, and whether it is
// left out (never: the indices draw no cell twice and none in a hole).
struct ClipVertex {
  rest: vec2<f32>,
  d: vec3<f32>,
  d_prev: vec3<f32>,
  skip: bool,
};

fn clip_vertex(vi: u32) -> ClipVertex {
  let levels = u32(water.waves.clip.x);
  let s = u32(water.waves.clip.y);
  let per = (s + 1u) * (s + 1u);
  var o: ClipVertex;
  o.skip = false;
  if (vi < levels * per) {
    let level = vi / per;
    let r = vi % per;
    let ij = vec2<u32>(r % (s + 1u), r / (s + 1u));
    let g = vec2<f32>(ij) - f32(s) * 0.5;
    o.rest = clip_rest(level, g);
    if (water.waves.clip.w > 0.5) {
      o.d = textureLoad(clip_grid, ij, 2u * level, 0).xyz;
      o.d_prev = textureLoad(clip_grid, ij, 2u * level + 1u, 0).xyz;
    } else {
      let w = clip_point(level, g);
      o.d = w.d;
      o.d_prev = w.d_prev;
    }
    return o;
  }
  // The horizon ring's far edge: the outermost level's even edge point t pushed out to the ring's radius, flat.
  let t = vi - levels * per;
  let half = s / 2u;
  let last = water.waves.levels[levels - 1u];
  let h = f32(half) * last.z;
  let along = f32(t % half) * 2.0 * last.z;
  var q: vec2<f32>;
  switch (t / half) {
    case 0u: { q = vec2<f32>(-h + along, -h); }
    case 1u: { q = vec2<f32>(h, -h + along); }
    case 2u: { q = vec2<f32>(h - along, h); }
    default: { q = vec2<f32>(-h, h - along); }
  }
  o.rest = last.xy + q * max(water.waves.clip.z / h, 1.0);
  o.d = vec3<f32>(0.0);
  o.d_prev = vec3<f32>(0.0);
  return o;
}
