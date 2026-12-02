// A wave field's cascades (waves/fft.rs): each cascade's spectrum evolved to the waves' clock and transformed to the
// surface (Tessendorf 2001), one row or column of N texels per workgroup in workgroup memory, rows first, then columns.
// Prepended by the transform's size (N, LOGN, HALF = N / 2), the library and fft.wgsl.
//
// Eight real fields come out of four complex transforms (a real field's spectrum is Hermitian, so A + iB transforms
// to a + ib): (Dx, H), (Dz, ∂Dx/∂x), (∂H/∂x, ∂H/∂z), (∂Dz/∂z, ∂Dx/∂z). A wave a cos(k·x) moves the surface by
// -λ a k/|k| sin(k·x) along k (its crests bunch: the Jacobian falls under one there), so D̂ = iλ k/|k| Ĥ and the
// displacement's derivatives are -λ k_i k_j / |k| Ĥ. Written per cascade c into the field: layer 3c (Dx, H, Dz,
// ∂Dx/∂x), 3c + 1 (∂H/∂x, ∂H/∂z, ∂Dz/∂z, ∂Dx/∂z), 3c + 2 the slopes' second moments the mips average (LEAN mapping:
// (∂H/∂x)², (∂H/∂z)², ∂H/∂x ∂H/∂z).
//
// The spectrum's layout and its time folding (a e^{∓iωt}, ω = 2π m / 4096 s, the product m · phase split for
// float32) after goldflag/blue-water-sea-and-sky's ocean/shaders/fft.wgsl (MIT, Copyright (c) 2026 Bill Yang; notices:
// third_party/ocean/).

struct FftParams {
  // x: the cascades.
  tiles: vec4<u32>,
  // x: the phase, the waves' clock over 4096 s (0 to 1), y: the horizontal displacement's scale λ.
  time: vec4<f32>,
  // Per cascade: its wavenumber step 2π / its tile.
  dk: vec4<f32>,
};

@group(0) @binding(0) var<uniform> fft: FftParams;
// Per texel (Re a, Im a, ±m, 0), cascades one after another, rows of x.
@group(0) @binding(1) var<storage, read> spectrum: array<vec4<f32>>;
// The rows' transforms: per texel two vec4, the four complex signals.
@group(0) @binding(2) var<storage, read_write> rows_out: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read> rows_in: array<vec4<f32>>;
@group(0) @binding(4) var field: texture_storage_2d_array<rgba16float, write>;

var<workgroup> wa: array<vec4<f32>, N>;
var<workgroup> wb: array<vec4<f32>, N>;

// The inverse transform of wa and wb in place (inputs already bit-reversed): y[j] = Σ x[n] e^{+2πi jn/N}.
fn butterflies(t: u32) {
  for (var s = 0u; s < LOGN; s++) {
    let f = butterfly(t, s, 1.0);
    let a0 = wa[f.i0];
    let a1 = wa[f.i1];
    let ta = vec4<f32>(cmul(a1.xy, f.w), cmul(a1.zw, f.w));
    wa[f.i0] = a0 + ta;
    wa[f.i1] = a0 - ta;
    let b0 = wb[f.i0];
    let b1 = wb[f.i1];
    let tb = vec4<f32>(cmul(b1.xy, f.w), cmul(b1.zw, f.w));
    wb[f.i0] = b0 + tb;
    wb[f.i1] = b0 - tb;
    workgroupBarrier();
  }
}

// The four packed signals of texel (x, z) of cascade c at the frame's time: (P0, P1) and (P2, P3).
struct Packed {
  a: vec4<f32>,
  b: vec4<f32>,
};

fn evolve(x: u32, z: u32, c: u32) -> Packed {
  let s = spectrum[(c * N + z) * N + x];
  let dk = fft.dk[c];
  let kx = signed_index(x) * dk;
  let kz = signed_index(z) * dk;
  let k = sqrt(kx * kx + kz * kz);
  if (k < 1e-6 || s.z == 0.0) {
    return Packed(vec4<f32>(0.0), vec4<f32>(0.0));
  }
  // H = a e^{-2πi m phase}, m phase split as 256 high + low so float32 keeps about 1e-5 of a turn.
  let phase = fft.time.x;
  let high = floor(s.z / 256.0);
  let low = s.z - high * 256.0;
  let turn = fract(high * fract(phase * 256.0) + low * phase) * 2.0 * PI;
  let co = cos(turn);
  let si = sin(turn);
  let h = vec2<f32>(s.x * co + s.y * si, s.y * co - s.x * si);
  let ih = mul_i(h);
  let lam = fft.time.y;
  let ux = kx / k;
  let uz = kz / k;
  let dx = ih * (lam * ux);
  let dz = ih * (lam * uz);
  let jxx = -h * (lam * kx * ux);
  let jzz = -h * (lam * kz * uz);
  let jxz = -h * (lam * kx * uz);
  return Packed(
    vec4<f32>(dx + mul_i(h), dz + mul_i(jxx)),
    vec4<f32>(ih * kx + mul_i(ih * kz), jzz + mul_i(jxz)),
  );
}

// Rows: workgroup (z, 0, c) evolves and transforms row z of cascade c along x.
@compute @workgroup_size(HALF)
fn rows(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) t: u32) {
  let z = wg.x;
  let c = wg.z;
  let base = (c * N + z) * N;
  for (var e = t; e < N; e += HALF) {
    let p = evolve(e, z, c);
    wa[bitrev(e)] = p.a;
    wb[bitrev(e)] = p.b;
  }
  workgroupBarrier();
  butterflies(t);
  for (var e = t; e < N; e += HALF) {
    rows_out[2u * (base + e)] = wa[e];
    rows_out[2u * (base + e) + 1u] = wb[e];
  }
}

fn emit(x: u32, z: u32, c: u32, a: vec4<f32>, b: vec4<f32>) {
  let p = vec2<u32>(x, z);
  textureStore(field, p, 3u * c, vec4<f32>(a.x, a.y, a.z, a.w));
  textureStore(field, p, 3u * c + 1u, vec4<f32>(b.x, b.y, b.z, b.w));
  textureStore(field, p, 3u * c + 2u, vec4<f32>(b.x * b.x, b.y * b.y, b.x * b.y, 0.0));
}

// Columns: workgroup (x, 0, c) transforms column x of cascade c along z and writes the field.
@compute @workgroup_size(HALF)
fn columns(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) t: u32) {
  let x = wg.x;
  let c = wg.z;
  for (var e = t; e < N; e += HALF) {
    let i = (c * N + e) * N + x;
    wa[bitrev(e)] = rows_in[2u * i];
    wb[bitrev(e)] = rows_in[2u * i + 1u];
  }
  workgroupBarrier();
  butterflies(t);
  for (var e = t; e < N; e += HALF) {
    emit(x, e, c, wa[e], wb[e]);
  }
}
