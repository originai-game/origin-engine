import re
R='/home/user/workspace/repo/'
def ed(p,*subs):
    s=open(R+p).read()
    for a,b,*n in subs:
        c=s.count(a); want=n[0] if n else 1
        assert c==want,(p,a,c)
        s=s.replace(a,b)
    open(R+p,'w').write(s)
W='crates/og-worldgen/src/terrain/water.rs'
ed(W,
("""    /// Square metres of ground draining to a sample before a river starts there.
    pub source: f32,
""","""    /// Square metres of ground draining to a sample before a river starts there.
    pub source: f32,
    /// The water a square kilometre of ground gives its rivers (m³/s).
    pub runoff: f32,
"""),
("            source: 20_000.0,\n","            source: 20_000.0,\n            runoff: 30.0,\n"),
("""    /// How far past the waterline its banks are cut (m).
    pub bank: f32,
}
""","""    /// How far past the waterline its banks are cut (m).
    pub bank: f32,
    /// The water it carries (m³/s): what the ground draining to it gives,
    /// stepping up where a tributary joins. Ground past the terrain's edge
    /// gives none.
    pub flow: f32,
}
"""),
("""    /// The water it carries at its mouth (m³/s): its current there over its
    /// channel's area, a parabola's two thirds of width by depth.
    pub discharge: f32,
""",""),
("            discharge: mouth.speed * (2.0 / 3.0) * mouth.width * mouth.depth,\n",""),
("""    top: f32,
    bank: f32,
    /// A fall's lip or foot.
""","""    top: f32,
    bank: f32,
    flow: f32,
    /// A fall's lip or foot.
"""),
("""            bank: l(a.bank, b.bank),
            fall: false,
""","""            bank: l(a.bank, b.bank),
            // A tributary's water comes all at once, where it joins.
            flow: if t < 1.0 { a.flow } else { b.flow },
            fall: false,
"""),
("""            depth: (p.depth * root(ratio * ratio, 5)).min(p.max_depth),
""","""            depth: (p.depth * root(ratio * ratio, 5)).min(p.max_depth),
            flow: areas[j] * 1e-6 * p.runoff,
"""),
("""                    bank: v.bank,
                }
            })
            .collect();
        rivers.push(""","""                    bank: v.bank,
                    flow: v.flow,
                }
            })
            .collect();
        rivers.push("""),
)
ed('crates/og-worldgen/src/terrain/recipe.rs',
('const RIVER_COLUMNS: [&str; 10] = [\n    "river", "from", "x", "z", "level", "width", "depth", "speed", "white", "bank",\n','const RIVER_COLUMNS: [&str; 11] = [\n    "river", "from", "x", "z", "level", "width", "depth", "speed", "white", "bank", "flow",\n'),
("            bank: f(row[9]),\n","            bank: f(row[9]),\n            flow: f(row[10]),\n"),
("        let Water {\n            source,\n","        let Water {\n            source,\n            runoff,\n"),
("                source, width, max_width,","                source, runoff, width, max_width,"),
("p.x, p.z, p.level, p.width, p.depth, p.speed, p.white, p.bank,","p.x, p.z, p.level, p.width, p.depth, p.speed, p.white, p.bank, p.flow,"),
)
ed('crates/og-generation/src/terrain.rs',
("                source: w.source,\n","                source: w.source,\n                runoff: w.runoff,\n"),
("p.x, p.level, p.z, p.width, p.depth, p.speed, p.white, p.bank,","p.x, p.level, p.z, p.width, p.depth, p.speed, p.white, p.bank, p.flow,"),
("                discharge: r.discharge,\n",""),
)
ed('crates/og-generation/src/riverbed.rs',("as_chunks::<8>()","as_chunks::<9>()"))
ed('crates/og-generation/src/riparian.rs',("as_chunks::<8>()","as_chunks::<9>()",3),("                    || p[5] < 0.\n","                    || p[5] < 0.\n                    || p[8] < 0.\n"))
ed('crates/og-bundle/src/format/world.rs',
("""    /// water's level, width as drawn, depth mid-stream, current mid-stream
    /// (m/s) and how white it breaks (0 to 1).
""","""    /// water's level, width as drawn, depth mid-stream, current mid-stream
    /// (m/s), how white it breaks (0 to 1) and the water it carries (m³/s).
"""),
("        speed: f32,\n        white: f32,\n    }\n);\n","        speed: f32,\n        white: f32,\n        flow: f32,\n    }\n);\n"))
ed('crates/og-cook/src/cook/systems/terrain.rs',("                    white: p.white,\n","                    white: p.white,\n                    flow: p.flow,\n"))
ed('crates/og-runtime/src/bind/terrain_water.rs',
("as_chunks::<8>()","as_chunks::<9>()"),
("                    || !(0.0..=1.0).contains(&p[6])\n","                    || !(0.0..=1.0).contains(&p[6])\n                    || p[8] < 0.0\n"),
("&[x, level, z, width, depth, speed, white, _]","&[x, level, z, width, depth, speed, white, _, flow]"),
("                        speed,\n                        white,\n","                        speed,\n                        white,\n                        flow,\n"),
("                            flow: None,\n","                            flow: Some(p.flow * across * scale.y.abs()),\n"),
("    // Widths scale with the terrain across, depths with it upright.\n","    // Widths scale with the terrain across, depths with it upright, and the\n    // water carried with both.\n"),
)
ed('crates/og-api/api/procgen.rs',
("""    pub source: f32,
    /// A river's width at its source; it widens""","""    pub source: f32,
    /// The water each square kilometre of ground gives its rivers (m3/s). A river carries what the ground draining to it gives, stepping up where a tributary joins; ground past the terrain's edge gives none. A real landscape gives about 0.02 on average: the default is a storm's, so a map a kilometre or two across has rivers that fill their channels.
    #[og::default(30)]
    #[og::min(0.001)]
    #[og::max(1000000)]
    pub runoff: f32,
    /// A river's width at its source; it widens"""),
("    /// Repeated x, water elevation, z, width, depth, speed, whitewater fraction and bank run (metres, seconds).\n","    /// Repeated x, water elevation, z, width, depth, speed, whitewater fraction, bank run and flow (metres, seconds). The flow is the water carried in cubic metres per second; the last station's is the outflow at the mouth.\n"),
("""    /// Outflow at the mouth in cubic metres per second.
    pub discharge: f32,
""",""),
)
p='packages/engine/tests/basin.test.ts'; s=open(R+p).read()
s=s.replace(" discharge:1,","").replace("discharge:1,","")
s=s.replace("p.length % 8","p.length % 9").replace("const i = index * 8;","const i = index * 9;")
s=s.replace("p[i+1] - p[i+9]).toBe","p[i+1] - p[i+10]).toBe").replace("p[i] - p[i+8], p[i+2] - p[i+10]","p[i] - p[i+9], p[i+2] - p[i+11]")
s=s.replace("[1,0.2,4,3,0.2,speed,0,1, 8,0.2,4,3,0.2,speed,0,1]","[1,0.2,4,3,0.2,speed,0,1,1, 8,0.2,4,3,0.2,speed,0,1,1]")
s=s.replace("{length:21*8},(_,i)=>[1+Math.floor(i/8)*0.5,0.16,4,3,0.16,4,0,1][i%8]","{length:21*9},(_,i)=>[1+Math.floor(i/9)*0.5,0.16,4,3,0.16,4,0,1,1][i%9]")
s=s.replace("[x,level,4,3,0.6,1,0,1]","[x,level,4,3,0.6,1,0,1,1]")
s=s.replace("[0,0.1,3,3,0.1,speed,0,1,10,0.1,3,3,0.1,speed,0,1]","[0,0.1,3,3,0.1,speed,0,1,1,10,0.1,3,3,0.1,speed,0,1,1]")
s=s.replace("[0,level,2,2,0.2,1,0,1,6,level,2,2,0.2,1,0,1]","[0,level,2,2,0.2,1,0,1,1,6,level,2,2,0.2,1,0,1,1]")
s=s.replace("[0,0.1,3,3,0.1,1,0,1,10,0.1,3,3,0.1,1,0,1]","[0,0.1,3,3,0.1,1,0,1,1,10,0.1,3,3,0.1,1,0,1,1]")
open(R+p,'w').write(s)
