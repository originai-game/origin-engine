import re
def ed(p,prs):
    s=open(p).read()
    for a,b in prs:
        assert s.count(a)==1,(p,s.count(a),a); s=s.replace(a,b)
    open(p,'w').write(s)
V='crates/og-render-data/shaders/visual_fluid.wgsl'; F='crates/og-render-data/shaders/fluid3d.wgsl'
ed(V,[
("""// Within a crown's life (4 D of the fall's length) and its width (4 D) there
// land CROWDING times as many as the water's share of the air it falls in: a
// dense stream throws little and a scattered one the most.
""","""// CROWDING times the water's share of the air it falls in is how many land so
// for each that does not: drops dropped at random, each lost that falls inside
// the crown of one that was not, its rim as wide over its life as measured
// (Murphy et al., J. Fluid Mech. 780, 2015: 1.7 D at the most, closed after
// 26 D of fall), give 180 at a tenth water and 160 at four tenths. A dense
// stream throws little and a scattered one the most.
"""),
("const CROWDING: f32 = 96.0;\n","""const CROWDING: f32 = 165.0;
// A crown's drops: as many over a radius as its -3/2 power, up to CROWN_WIDEST
// of the striking drop's and down to a tenth of that (arXiv 2604.10491). Their
// Sauter mean radius over the largest.
const CROWN_WIDEST: f32 = 0.24;
const CROWN_SAUTER: f32 = 0.472;
"""),
("fn is_mist(radius: f32) -> bool { return radius > 0.0 && radius < 0.0002; }","fn is_mist(radius: f32) -> bool { return radius > 0.0 && radius < 0.00012; }"),
("""    let radius = select(mix(0.0005, 0.0025, u), mix(0.00003, 0.0001, u), fine);
""","""    // The drop that struck: what its thread broke into, no wider than the air
    // it falls through leaves whole (a gas Weber number of 12).
    let whole = 6.0 * CAPILLARY / (AIR_TO_WATER * strike * strike);
    let struck = max(word(DROP_RADIUS), min(1.89 * parent.C[2].w, whole));
    let radius = select(CROWN_SAUTER * CROWN_WIDEST * struck, mix(0.00003, 0.0001, u), fine);
"""),
("""    instances[out + 1u] = vec4f(0.0);
    instances[out + 2u] = vec4f(1.0, area""","""    // It has no clear surface to colour: w is the radius of its largest drops.
    instances[out + 1u] = vec4f(vec3f(0.0), abs(p.radius) / CROWN_SAUTER);
    instances[out + 2u] = vec4f(1.0, area"""),
])
s=open(F).read()
a=s.index("    // A parcel represents many drops. Divide its optical area between\n"); b=s.index("  let bell = kernel / (WHITE_NORM * PI * reach * long);")
s=s[:a]+"""    // A parcel represents many drops. Divide its optical area between
    // velocity-aligned packets, resolving them only above a pixel: what is
    // finer covers its share of one. A jet tears into clumps of them.
    let depth = select(max(center_depth, 1e-3), 1.0, fluid.look.y > 0.5);
    let pixel = vec2f(1.5 * depth) / (fluid.right.w * vec2f(long, reach));
    let seed = bitcast<u32>(in.sheet.z);
    // A splash is single drops, each drawn out by its own travel while the
    // shutter is open (the variance vs_sphere added) and as wide as it is.
    // Over a radius there are as many as its -3/2 power, from the largest
    // (color_k.w) down to a tenth of it. The largest stand apart, each with
    // its own share of the area; the rest are the haze.
    let travel = 0.577 * sqrt(max(1.0 - reach * reach / (long * long), 0.0));
    let widest = in.color_k.w;
    let count = in.white.y / (0.421 * widest * widest);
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
        // The j-th largest of `count`, in the largest's radius. A disc's
        // Gaussian reaches half as far again as its edge.
        let wide = pow(1.0 + 30.6 * (f32(j) + pick) / count, -2.0 / 3.0);
        span = vec2f(travel, 1.5 * wide * widest / reach);
        share = 2.0 * PI * wide * wide / (0.421 * count);
      }
      span = min(vec2f(1), max(span, pixel));
      let delta = (at - offset * (1.0 - span)) / span;
      drops += share * max(exp(-WHITE_SIGMAS * dot(delta, delta)) - exp(-WHITE_SIGMAS), 0.0) / (span.x * span.y);
      apart += share;
    }
    // Few drops can sum to a little more than their mean.
    kernel = mix(kernel, broad * max(1.0 - apart, 0.0) + drops, smoothstep(0.5, 1.0, in.white.x));
  }
"""+s[b:]
s=s.replace("""// How wide the drops of a splash are (m).
const WHITE_DROP: f32 = 0.004;
""","")
open(F,'w').write(s)
