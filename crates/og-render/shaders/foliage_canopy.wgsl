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
// unit direction `d`: from inside, to where the ray leaves; from outside,
// the chord ahead of the point.
fn meshlet_crown_path(q: vec3<f32>, d: vec3<f32>, h: vec3<f32>) -> f32 {
  let e = d / h;
  let qa = dot(e, e);
  let qb = dot(q, e);
  let qc = dot(q, q) - 1.0;
  let disc = qb * qb - qa * qc;
  if (disc <= 0.0) { return 0.0; }
  let root = sqrt(disc);
  return select(max(2.0 * root / qa, 0.0) * f32(qb < 0.0), (root - qb) / qa, qc < 0.0);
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

// A world direction `d` in the mesh's own space (normalised: a scaled
// instance turns it as its shape turns).
fn meshlet_model_dir(model: mat4x4<f32>, d: vec3<f32>) -> vec3<f32> {
  let m = transpose(mat3x3<f32>(model[0].xyz, model[1].xyz, model[2].xyz)) * d;
  if (dot(m, m) <= 1e-20) { return vec3<f32>(0.0, 1.0, 0.0); }
  return normalize(m);
}

// What the tree's own crown hides from the point `p` (the mesh's own
// space, at rest): x of the light around it, facing `axis` (its normal in
// that space; a leaf card's, which is lit from both faces, the canopy
// dome's), y of the sun towards `sun` (that space); 0 none, towards 1
// deep in a dense crown. After Hegeman, Premoze, Ashikhmin and Drettakis,
// "Approximate ambient occlusion for trees" (I3D 2006): the crown is an
// ellipsoid of randomly placed leaves, `h0` the region's first row (its
// centre) and `h4` its fifth (half-extents, extinction), and light
// reaches `p` through gaps and clumps: mean Beer transmittance for an
// exponential distribution of leaf columns, 1/(1 + mean depth), from the
// sky or the ground: seven directions of the hemisphere about `axis`,
// cosine-weighted, and the sun's own. The ellipsoid a point lies in is
// the crown's drawn in to its surface the point's way (`outline`:
// `crown_reach`'s), so a leaf on the crown's face is on the ellipsoid's
// whatever the crown's shape.
fn meshlet_crown(p: vec3<f32>, axis: vec3<f32>, sun: vec3<f32>, h0: vec4<f32>, h4: vec4<f32>, outline: f32) -> vec2<f32> {
  if (h4.w <= 0.0 || min(h4.x, min(h4.y, h4.z)) <= 0.0 || dot(axis, axis) <= 1e-12) { return vec2<f32>(0.0); }
  let z = normalize(axis);
  let x = normalize(cross(select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(z.y) > 0.9), z));
  let y = cross(z, x);
  let from_centre = p - h0.xyz;
  let way = from_centre / h4.xyz;
  let h = h4.xyz * crown_reach(outline, way.y / max(length(way), 1e-6));
  let q = from_centre / h;
  var seen = 0.0;
  for (var k = 0u; k < 7u; k++) {
    // The axis, then six at 50 degrees from it.
    var d = z;
    var w = 0.25;
    if (k > 0u) {
      let a = f32(k) * 1.0471976;
      d = z * 0.643 + (x * cos(a) + y * sin(a)) * 0.766;
      w = 0.125;
    }
    seen += w / (1.0 + h4.w * meshlet_crown_path(q, d, h));
  }
  return vec2<f32>(1.0 - seen, 1.0 - 1.0 / (1.0 + h4.w * meshlet_crown_path(q, sun, h)));
}

// `meshlet_crown`'s axis for a vertex of normal `n` (the mesh's own
// space): a leaf card's, the canopy dome at its anchor `f1` about the
// centre in the region's first row `h0`, with `h1` its second (x: 1 for a
// mesh of leaf cards).
fn meshlet_crown_axis(n: vec3<f32>, f1: vec4<f32>, h0: vec4<f32>, h1: vec4<f32>) -> vec3<f32> {
  if (h1.x > 0.5) { return foliage_normal(n, f1.xyz, h0.xyz, 1.0); }
  return n;
}
