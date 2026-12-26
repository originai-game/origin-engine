p='crates/og-render-data/shaders/fluid3d.wgsl'; s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("""// How wide the drops of a splash are (m).
const WHITE_DROP: f32 = 0.004;
""","")
r("""    // A parcel represents many drops. Divide its optical area between
    // velocity-aligned packets, resolving them only above a pixel.
""","""    // A parcel represents many drops. Divide its optical area between
    // velocity-aligned packets, resolving them only above a pixel. A jet
    // tears into clumps of them. A splash is single drops, each drawn out
    // by its own travel while the shutter is open (the variance vs_sphere
    // added).
""")
a=s.index("    var drops = 0.0;\n"); b=s.index("    kernel = mix(kernel, mix(broad, drops / f32(PACKETS), apart)")
s=s[:a]+"""    let travel = 0.577 * sqrt(max(1.0 - reach * reach / (long * long), 0.0));
    // Its drops' diameters fall off exponentially about `size`, a third of
    // their Sauter mean, so a few large ones hold much of its area. Those
    // stand apart, each with its own share; the rest are the haze.
    let size = 2.0 * in.color_k.w / 3.0;
    let count = in.white.y / (PI * size * size);
    var drops = 0.0;
    var apart = 0.0;
    const PACKETS = 48u;
    for (var j = 0u; j < PACKETS; j++) {
      if (kind.spray && f32(j) >= count) { break; }
      let sample = seed + 4u * j;
      let offset = vec2f(hash_unit(sample), hash_unit(sample + 1u)) * 2.0 - 1.0;
      let pick = hash_unit(sample + 2u);
      var span = mix(vec2f(0.10, 0.045), vec2f(0.37, 0.16), pick);
      var share = 0.42 / f32(PACKETS);
      if (kind.spray) {
        // The j-th largest of `count`.
        let wide = -log((f32(j) + max(pick, 0.01)) / max(count, f32(j) + 1.0));
        span = vec2f(travel, wide * size / reach);
        share = 0.5 * wide * wide / count;
      }
      span = min(vec2f(1), max(span, pixel));
      let delta = (at - offset * (1.0 - span)) / span;
      drops += share * max(exp(-WHITE_SIGMAS * dot(delta, delta)) - exp(-WHITE_SIGMAS), 0.0) / (span.x * span.y);
      apart += share;
    }
"""+s[b:]
r("mix(broad, drops / f32(PACKETS), apart)","broad * max(1.0 - apart, 0.0) + drops")
r("""  // Neither spray nor detached packets have a continuous front face.
  let kind = parcel_kind(in.sheet.z);
  let loose = kind.secondary || (kind.jet && in.white.x > 0.5);
""","""  // Neither spray nor a jet has a thread's face. A jet is the clear surface until it breaks and packets once it has;
  // on its way between, a face covering little of it was a hairline down its middle, drawn as opaque as a thread.
  let kind = parcel_kind(in.sheet.z);
  let loose = kind.secondary || kind.jet;
""")
open(p,'w').write(s)
p='crates/og-render-data/shaders/visual_fluid.wgsl'; s=open(p).read()
r("""    instances[out + 1u] = vec4f(0.0);
    instances[out + 2u] = vec4f(1.0, area""","""    // It has no clear surface to colour: w is its drops' Sauter mean radius (m).
    instances[out + 1u] = vec4f(vec3f(0.0), abs(p.radius));
    instances[out + 2u] = vec4f(1.0, area""")
open(p,'w').write(s)
