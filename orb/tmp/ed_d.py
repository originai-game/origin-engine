exec(open('/tmp/ed_a.py').read().split("V='")[0])
F='crates/og-render-data/shaders/fluid3d.wgsl'
ed(F,[
("""  look: vec4<f32>,     // x: refraction, y: 1 orthographic, z: optical density per metre of fluid, w: particle radius
};""","""  look: vec4<f32>,     // x: refraction, y: 1 orthographic, z: optical density per metre of fluid, w: particle radius
  scattered: vec4<f32>, // rgb: the share of the light it takes that it scatters back, w: 1 where it is told (0: its colour)
};"""),
("  s.albedo = color;\n","  s.albedo = mix(color, fluid.scattered.rgb, fluid.scattered.w);\n"),
])
R='crates/og-render/src/systems/fluids/fluid3d.rs'
ed(R,[
("""    screen: [f32; 4],
    look: [f32; 4],
}
""","""    screen: [f32; 4],
    look: [f32; 4],
    scattered: [f32; 4],
}
"""),
("""            first.radius.max(1e-4),
        ],
    };""","""            first.radius.max(1e-4),
        ],
        scattered: first
            .scattered
            .map_or([0.0; 4], |c| c.clamp(Vec3::ZERO, Vec3::ONE).extend(1.0).to_array()),
    };"""),
])
s=open(R).read()
s=s.replace("(how much\n//! it reflects and refracts, how much it is smoothed)","(how much\n//! it reflects, refracts and scatters, how much it is smoothed)"); open(R,'w').write(s)
ed('crates/og-render/src/fields/fluid.rs',[
("""    pub color: Vec3,
    /// How much of the light passing""","""    pub color: Vec3,
    /// The share of the light the body takes that it scatters back, linear
    /// rgb (`None`: `color`, a fluid milky with what it carries). Clear
    /// water absorbs nearly all of it.
    pub scattered: Option<Vec3>,
    /// How much of the light passing"""),
("            opacity: 0.6,\n","            scattered: None,\n            opacity: 0.6,\n"),
])
ed('crates/og-render/src/systems/water/fall/fluid.rs',[
("""        opacity: (1.0 - (-seen).exp()).clamp(0.0, 0.999),
""","""        scattered: Some(BACKSCATTER * body.optics.scattering.max(Vec3::ZERO) / extinction),
        opacity: (1.0 - (-seen).exp()).clamp(0.0, 0.999),
"""),
("""/// Flight headroom""","""/// The share of the light water scatters that it sends back
/// (water_optics.wgsl `WATER_BACKSCATTER`).
const BACKSCATTER: f32 = 2.0 * (0.8 * 0.0229 + 0.2 * 0.5);
/// Flight headroom"""),
])
p='crates/og-runtime/src/present/atmosphere/fluid.rs'; s=open(p).read()
assert s.count("opacity: v.opacity,\n")==2
import re
s=re.sub(r"( +)opacity: v\.opacity,\n",r"\1scattered: None,\n\1opacity: v.opacity,\n",s); open(p,'w').write(s)
