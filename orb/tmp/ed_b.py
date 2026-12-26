exec(open('/tmp/ed_a.py').read().split("V='")[0])
F='crates/og-render-data/shaders/fluid3d.wgsl'
ed(F,[
("  if (kind.spray || (kind.jet && in.white.x > 0.5)) {","  if (kind.spray || kind.jet) {"),
("finer covers its share of one. A jet tears into clumps of them.\n","finer covers its share of one. A jet's are its thread until it breaks,\n    // strung along it and overlapping, and leave it as clumps by the share\n    // of it the air has broken.\n"),
("""      let offset = vec2f(hash_unit(sample), hash_unit(sample + 1u)) * 2.0 - 1.0;
      let pick""","""      var offset = vec2f(hash_unit(sample), hash_unit(sample + 1u)) * 2.0 - 1.0;
      let pick"""),
("""      var span = mix(vec2f(0.10, 0.045), vec2f(0.37, 0.16), pick);
      var share = 0.42 / f32(PACKETS);
""","""      var span = mix(vec2f(0.10, 0.045), vec2f(0.37, 0.16), pick);
      var share = mix(strand.z, 0.42, in.white.x) / f32(PACKETS);
"""),
("""      span = min(vec2f(1), max(span, pixel));
      let delta = (at - offset * (1.0 - span)) / span;
""","""      span = min(vec2f(1), max(span, pixel));
      offset *= 1.0 - span;
      if (kind.jet) {
        span = mix(vec2f(0.6, strand.y), span, in.white.x);
        offset = mix(vec2f(0.4 * offset.x, strand.x), offset, in.white.x);
      }
      let delta = (at - offset) / span;
"""),
("""    kernel = mix(kernel, broad * max(1.0 - apart, 0.0) + drops, smoothstep(0.5, 1.0, in.white.x));
""","""    kernel = broad * max(1.0 - apart, 0.0) + drops;
"""),
("""  // Neither spray nor detached packets have a continuous front face.
  let kind = parcel_kind(in.sheet.z);
  let loose = kind.secondary || (kind.jet && in.white.x > 0.5);
""","""  // Neither spray nor a jet has a thread's face: a jet is the clear surface until it breaks and drops after.
  let kind = parcel_kind(in.sheet.z);
  let loose = kind.secondary || kind.jet;
"""),
])
