// The crown's self-shadowing and its leaves' shading normal: the canopy
// dome a leaf card is lit along (`foliage_normal`) and what the tree's own
// crown hides from a point of it, of the sky and of the sun
// (`meshlet_crown`). Binding-free; computed in the vertex stages of every
// tier that draws a foliage mesh (the meshlet path, the scattered copies,
// their cards), so the lit fragment (foliage_bsdf.wgsl's transmission and
// the ambient gather) reads one occlusion for both lights. The dome is
// SeedThree's (Copyright (c) 2026 SkyeShark, MIT;
// third_party/vegetation/SeedThree.LICENSE).

// SeedThree's canopy dome, blended before the inverse-transpose and normal
// mapping. The centre comes from all leaf anchors, not the trunk's bounds.
fn foliage_normal(n: vec3f, anchor: vec3f, center: vec3f, strength: f32) -> vec3f {
  if (strength <= 0.0) { return n; }
  let radial = anchor - center;
  var dome = vec3f(0.0, 1.0, 0.0);
  if (dot(radial, radial) > 1e-12) {
    dome = normalize(normalize(radial) + vec3f(0.0, 0.45, 0.0));
  }
  let blended = mix(n, dome, clamp(strength, 0.0, 1.0));
  if (dot(blended, blended) <= 1e-12) { return dome; }
  return normalize(blended);
}

// The path inside a crown (an ellipsoid of half-extents `h`, in the
// mesh's own space) from the point `q` (its position over `h`) along the
// unit direction `d`: x is the length in foliage; y is the distance to
// the exit, including any open air before the ray enters the crown.
fn meshlet_crown_path(q: vec3<f32>, d: vec3<f32>, h: vec3<f32>) -> vec2f {
  let e = d / h;
  let qa = dot(e, e);
  let qb = dot(q, e);
  let qc = dot(q, q) - 1.0;
  let disc = qb * qb - qa * qc;
  let root = sqrt(max(disc, 0.0));
  let far = max(root - qb, 0.0) / qa;
  return vec2f(min(far, 2.0 * root / qa), select(0.0, far, disc > 0.0));
}

// Keep the six ring angles constant at the call sites. All seven rays
// use the same ellipsoid, so the GPU can share its reciprocal axes.
fn crown_ring(q: vec3f, h: vec3f, basis: mat3x3f, a: f32, extinction: f32) -> f32 {
  let d = basis[2] * 0.643 + (basis[0] * cos(a) + basis[1] * sin(a)) * 0.766;
  return 0.125 / (1.0 + extinction * meshlet_crown_path(q, d, h).x);
}

// The least reach a crown's outline states and the step between two
// (crown.rs `CrownReach`).
const CROWN_REACH_MIN: f32 = 0.2;
const CROWN_REACH_STEP: f32 = 0.08;

// Where a crown's surface lies towards a direction `up` high (its y over
// its length, in the crown ellipsoid's own proportions), as a share of
// the ellipsoid's radius that way: `outline` holds six reaches (each the
// typical leaf's that way), from straight down to straight up, four bits
// each (crown.rs `CrownReach::packed`), linear between two. A crown is
// its box's ellipsoid only when it is round: a conifer's sides end well
// inside it.
fn crown_reach(outline: f32, up: f32) -> f32 {
  let bits = u32(outline);
  let at = clamp(up * 2.5 + 2.5, 0.0, 4.999);
  let band = u32(at);
  let below = f32((bits >> (4u * band)) & 15u);
  let above = f32((bits >> (4u * band + 4u)) & 15u);
  return CROWN_REACH_MIN + CROWN_REACH_STEP * mix(below, above, at - f32(band));
}

// Inverse-transform a world unit ray, retaining the world distance per
// local metre in w. The longest model axis need not point at the sun.
fn meshlet_model_ray(model: mat4x4<f32>, d: vec3<f32>) -> vec4f {
  let a = model[0].xyz;
  let b = model[1].xyz;
  let c = model[2].xyz;
  let det = dot(a, cross(b, c));
  let ray = vec3f(dot(cross(b, c), d), dot(cross(c, a), d), dot(cross(a, b), d));
  let len = length(ray);
  if (len <= 1e-12 || det == 0.0) { return vec4f(0.0, 1.0, 0.0, 0.0); }
  return vec4f(ray * sign(det), abs(det)) / len;
}

// What the tree's own crown hides from the point `p` (the mesh's own
// space, at rest): x of the light around it, facing `axis` (its normal in
// that space; a leaf card's, which is lit from both faces, the canopy
// dome's), y of the sun towards `sun` (that space), and z the path length
// in model space along `sun` to exit the crown ellipsoid (used to probe
// external shadows outside this tree's own canopy). 0 none, towards 1
// deep in a dense crown.
fn meshlet_crown(p: vec3<f32>, axis: vec3<f32>, sun: vec3<f32>, h0: vec4<f32>, h4: vec4<f32>, outline: f32) -> vec3<f32> {
  if (h4.w <= 0.0 || min(h4.x, min(h4.y, h4.z)) <= 0.0 || dot(axis, axis) <= 1e-12) { return vec3<f32>(0.0); }
  let z = normalize(axis);
  let x = normalize(cross(select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(z.y) > 0.9), z));
  let y = cross(z, x);
  let from_centre = p - h0.xyz;
  let way = from_centre / h4.xyz;
  let h = h4.xyz * crown_reach(outline, way.y / max(length(way), 1e-6));
  let q = from_centre / h;
  let basis = mat3x3f(x, y, z);
  const step = 1.0471976f;
  var seen = 0.25 / (1.0 + h4.w * meshlet_crown_path(q, z, h).x);
  seen += crown_ring(q, h, basis, step, h4.w);
  seen += crown_ring(q, h, basis, 2.0 * step, h4.w);
  seen += crown_ring(q, h, basis, 3.0 * step, h4.w);
  seen += crown_ring(q, h, basis, 4.0 * step, h4.w);
  seen += crown_ring(q, h, basis, 5.0 * step, h4.w);
  seen += crown_ring(q, h, basis, 6.0 * step, h4.w);
  let sun_path = meshlet_crown_path(q, sun, h);
  return vec3<f32>(1.0 - seen, 1.0 - 1.0 / (1.0 + h4.w * sun_path.x), sun_path.y);
}

// A mossy wood's vertex colour `c` where its surface faces `n` in the world:
// what moss makes of it (`h2`, the third row of the foliage header, its w 1
// for such wood) over as much as its alpha says grows on the shaded side.
// `shade`: the way that side faces, x and z (frame.weather_depth.zw).
// Any other mesh's colour is left as it is.
fn wood_moss(c: vec4<f32>, h2: vec4<f32>, n: vec3<f32>, shade: vec2<f32>) -> vec4<f32> {
  if (h2.w < 0.5) { return c; }
  let damp = clamp(0.25 + 1.25 * dot(n.xz, shade), 0.0, 1.0);
  return vec4<f32>(mix(c.rgb, h2.xyz, c.a * damp), 1.0);
}

// `meshlet_crown`'s axis for a vertex of normal `n` (the mesh's own
// space): a leaf card's, the canopy dome at its anchor `f1` about the
// centre in the region's first row `h0`, with `h1` its second (x: 1 for a
// mesh of leaf cards).
fn meshlet_crown_axis(n: vec3<f32>, f1: vec4<f32>, h0: vec4<f32>, h1: vec4<f32>) -> vec3<f32> {
  if (h1.x > 0.5) { return foliage_normal(n, f1.xyz, h0.xyz, 1.0); }
  return n;
}
