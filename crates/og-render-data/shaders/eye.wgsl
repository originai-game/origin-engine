// An eye (physical.rs `irisRadius`): the iris is a disc under the cornea,
// a clear dome over it filled with the aqueous humour, so it is seen
// refracted: it lies deeper than the surface that is drawn, shifts
// against the white of the eye as the eye turns, and stays in view from
// the side where a painted iris would thin to a sliver (Jimenez, Next
// Generation Character Rendering, GDC 2013). The cornea's own reflection
// is the material's clear coat.

// Where the base colour is read for the surface at `uv`: inside the iris
// (within `radius` of the centre of the uv square) the view ray is bent
// into the cornea (`ior`) and followed down to the iris, which lies
// `depth` radii under the cornea's top and meets it at the rim; outside
// it, `uv`. `t` and `bt` are the tangent frame (the bitangent up the
// image), `n` the surface's normal towards the eye `v`.
fn iris_uv(uv: vec2<f32>, t: vec3<f32>, bt: vec3<f32>, n: vec3<f32>, v: vec3<f32>, ior: f32, radius: f32, depth: f32) -> vec2<f32> {
  let c = (uv - vec2<f32>(0.5)) / radius;
  let r2 = dot(c, c);
  if (r2 >= 1.0) { return uv; }
  let ray = refract(-v, n, 1.0 / ior);
  // The cornea's height over the iris here: a dome, none at the rim.
  let height = radius * depth * (1.0 - r2);
  return uv + vec2<f32>(dot(ray, t), -dot(ray, bt)) / max(-dot(ray, n), 0.2) * height;
}

// Whether the pipeline draws an eye (Batch::coat): false in every other
// physical pipeline, which has none of what follows.
override OG_EYE: bool = false;

// The iris behind the fragment: a flat disc, `depth` radii under the top of the
// dome that `iris_uv` looks through, whose height over it is
// depth * (1 - r * r) at r radii from its centre.
struct Iris {
  share: f32,             // how much of the fragment it is (0: the white)
  seen: vec2<f32>,        // the point of it that is seen, in radii along uv
  under: vec2<f32>,       // and the one under the fragment
  x: vec3<f32>,           // its plane, along uv
  y: vec3<f32>,
  axis: vec3<f32>,        // the way out of it
  size: f32,              // its radius (m)
  depth: f32,
};
var<private> iris: Iris;

// The iris behind the surface at `uv`, seen at `seen` (`iris_uv`), `metres` to
// one of uv. The surface leans from its axis as the dome does.
fn iris_at(uv: vec2<f32>, seen: vec2<f32>, t: vec3<f32>, bt: vec3<f32>, n: vec3<f32>, radius: f32, depth: f32, metres: f32) -> Iris {
  var o: Iris;
  o.under = (uv - vec2<f32>(0.5)) / radius;
  let r = length(o.under);
  // The rim is as soft as the limbus.
  o.share = 1.0 - smoothstep(0.9, 1.0, r);
  o.seen = (seen - vec2<f32>(0.5)) / radius;
  o.depth = depth;
  o.size = radius * metres;
  let slope = 2.0 * depth * r;
  let cosine = inverseSqrt(1.0 + slope * slope);
  let out = o.under / max(r, 1e-6);
  let aside = safe_normalize(t * out.x - bt * out.y, t);
  o.axis = safe_normalize(cosine * n - slope * cosine * aside, n);
  o.x = safe_normalize(t - o.axis * dot(o.axis, t), t);
  o.y = safe_normalize(o.axis * dot(o.axis, bt) - bt, -bt);
  return o;
}

// How far aside of `p` on the dome a light from `d` meets the iris, both in the
// iris's own frame.
fn iris_bent(p: vec2<f32>, d: vec3<f32>, ior: f32) -> vec2<f32> {
  let ray = refract(-d, normalize(vec3<f32>(2.0 * iris.depth * p, 1.0)), 1.0 / ior);
  return ray.xy * (iris.depth * max(1.0 - dot(p, p), 0.0) / max(-ray.z, 0.2));
}

// Where a light gets into the eye on its way to the point of the iris seen.
struct IrisLight {
  from_here: vec3<f32>,   // from the fragment (m)
  n: vec3<f32>,           // the cornea's normal there
  // How much brighter it is on the iris than on the cornea there: the cornea
  // gathers it on the far side of the iris. 0 where the white is in its way.
  gain: f32,
};

fn iris_light(l: vec3<f32>, ior: f32) -> IrisLight {
  let d = vec3<f32>(dot(l, iris.x), dot(l, iris.y), dot(l, iris.axis));
  // The dome's point that sends it there: each step is under half as far out.
  var p = iris.seen;
  for (var i = 0; i < 4; i++) { p = iris.seen - iris_bent(p, d, ior); }
  // A beam's share of the dome over what it covers of the iris.
  let e = 0.02;
  let to = p + iris_bent(p, d, ior);
  let a = (p + vec2<f32>(e, 0.0) + iris_bent(p + vec2<f32>(e, 0.0), d, ior) - to) / e;
  let b = (p + vec2<f32>(0.0, e) + iris_bent(p + vec2<f32>(0.0, e), d, ior) - to) / e;
  let slope = 2.0 * iris.depth * p;
  var o: IrisLight;
  o.n = safe_normalize(iris.x * slope.x + iris.y * slope.y + iris.axis, iris.axis);
  o.gain = sqrt(1.0 + dot(slope, slope)) / max(abs(a.x * b.y - a.y * b.x), 0.2) * (1.0 - smoothstep(0.95, 1.05, length(p)));
  let aside = p - iris.under;
  let up = iris.depth * (dot(iris.under, iris.under) - dot(p, p));
  o.from_here = iris.size * (iris.x * aside.x + iris.y * aside.y + iris.axis * up);
  return o;
}
