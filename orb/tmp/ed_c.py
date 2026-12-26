exec(open('/tmp/ed_a.py').read().split("V='")[0])
F='crates/og-render-data/shaders/fluid3d.wgsl'
ed(F,[
("""  let strand = ligament(in, reach, at.x);
  let thin = vec2f(at.x, (at.y - strand.x) / strand.y);
  let broad""","""  let broad"""),
("""  let core = max(exp(-WHITE_SIGMAS * dot(thin, thin)) - exp(-WHITE_SIGMAS), 0.0) / strand.y;
  var kernel = mix(broad, core, strand.z);
""","""  var kernel = broad;
"""),
("""    var drops = 0.0;
    var apart = 0.0;
""","""    let strand = ligament(in, reach, at.x);
    var drops = 0.0;
    var apart = 0.0;
"""),
("""  let strand = ligament(in, reach, at.x);
  let across = (at.y - strand.x) / strand.y;
  let stands = sqrt(max(1.0 - at.x * at.x - WHITE_SLIM * WHITE_SLIM * across * across, 0.0));
""","""  let stands = sqrt(max(1.0 - at.x * at.x - WHITE_SLIM * WHITE_SLIM * at.y * at.y, 0.0));
"""),
("exp(-through / (strand.y * WHITE_CLUMP))","exp(-through / WHITE_CLUMP)"),
])
