// A material shader's `shape_at`: the surface an author's distance function
// has in the mesh's box, found along the pixel's ray (sphere tracing, Hart
// 1996). The box's far faces are drawn, so the eye may stand inside, and
// everything is asked in the box's own space, where a distance is a distance
// however the instance is turned or sized. After the hooks and instance.wgsl;
// shape_lit.wgsl and shape_shadow.wgsl hold the passes' entry points.

// Steps a ray may take: one that grazes the surface needs the most.
const SHAPE_STEPS: i32 = 80;
// How near the surface, in half pixels, a step may guess where it lies, and
// the least the distance is taken to fall a metre: a guess leaps what is
// thinner than NEAR * (1 / FALLS - 1) half pixels, so both stay small.
const SHAPE_NEAR: f32 = 4.0;
const SHAPE_FALLS: f32 = 0.5;

// What the ray of a pixel needs of its instance.
struct ShapeBox {
  // The instance's axes.
  axes: mat3x3<f32>,
  // Half the box's size: its corners lie at plus and minus this.
  half: vec3<f32>,
};

struct ShapeHit {
  found: bool,
  local: vec3<f32>,
  world: vec3<f32>,
  // Outwards and of unit length, in the box's own space.
  normal: vec3<f32>,
  // The distance the function gave there, a pixel's width or less.
  rest: f32,
};

// `v` taken back through `m`.
fn shape_back(m: mat3x3<f32>, v: vec3<f32>) -> vec3<f32> {
  let bc = cross(m[1], m[2]);
  return vec3<f32>(dot(bc, v), dot(cross(m[2], m[0]), v), dot(cross(m[0], m[1]), v)) / dot(m[0], bc);
}

// The first surface along `ray` (world metres, from its start to the far face
// at `world`, `local` in the box): `pixel` is half a pixel's width a metre
// along the ray, `least` the same however near. `h` holds all but the place.
// A ray that passes by within `give` of those widths has met the surface
// where it came nearest; the steps are the same whatever it is.
fn shape_hit(b: ShapeBox, h_in: Hook, p: Params, world: vec3<f32>, local: vec3<f32>, ray: vec3<f32>, pixel: f32, least: f32, give: f32) -> ShapeHit {
  var h = h_in;
  var o: ShapeHit;
  let back = shape_back(b.axes, ray);
  let whole = length(back);
  let dir = back / whole;
  let scale = length(ray) / whole;
  let start = local - back;
  let inv = 1.0 / select(dir, vec3<f32>(1e-9), abs(dir) < vec3<f32>(1e-9));
  let near = min((-b.half - start) * inv, (b.half - start) * inv);
  var t = max(max(near.x, max(near.y, near.z)), 0.0);
  var d = 0.0;
  var width = 0.0;
  // The last place outside, and the distance there (0: none yet).
  var before = vec2<f32>(t, 0.0);
  // Where the ray came nearest, and how near in widths.
  var nearest = vec3<f32>(0.0, 0.0, 1e9);
  for (var i = 0; i < SHAPE_STEPS; i++) {
    h.local = start + dir * t;
    d = shape_at(h, p);
    width = max(pixel * t, least / scale);
    // (Without a place before, the ray starts inside: cut there.)
    if (abs(d) < width || (d < 0.0 && before.y <= 0.0)) { o.found = true; break; }
    if (d < nearest.z * width) { nearest = vec3<f32>(t, d, d / width); }
    if (d > 0.0) {
      // Within a few pixels, to where the last two distances say it lies: a
      // distance at a time, a slanting ray comes nearer by a share of it.
      let falls = (before.y - d) / max(t - before.x, 1e-9);
      let step = select(d, d / clamp(falls, SHAPE_FALLS, 1.0), falls > 0.0 && d < SHAPE_NEAR * width);
      before = vec2<f32>(t, d);
      t += step;
      if (t > whole) { break; }
    } else {
      // A function steeper than a distance sent the ray through the surface:
      // it lies between, about where the two would meet.
      o.found = true;
      t = mix(before.x, t, clamp(before.y / (before.y - d), 0.1, 0.9));
    }
  }
  // Out of steps along the surface: on it to within a few pixels.
  o.found = o.found || (t <= whole && d < 4.0 * width);
  if (!o.found && nearest.z < give) {
    o.found = true;
    d = nearest.y;
    h.local = start + dir * nearest.x;
  }
  o.local = h.local;
  o.world = world - ray + ray * (dot(h.local - start, dir) / whole);
  o.rest = d;
  return o;
}

// The way the distance grows at a hit, from three places `step` beside it.
fn shape_normal(h_in: Hook, p: Params, hit: ShapeHit, step: f32) -> vec3<f32> {
  var h = h_in;
  h.world = hit.world;
  var n = vec3<f32>(0.0);
  for (var i = 0; i < 3; i++) {
    h.local = hit.local;
    h.local[i] += step;
    n[i] = shape_at(h, p) - hit.rest;
  }
  return safe_normalize(n, vec3<f32>(0.0, 1.0, 0.0));
}
