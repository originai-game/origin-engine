R='/home/user/workspace/repo/crates/og-render/src/'
def ed(p,*subs):
    s=open(R+p).read()
    for a,b in subs:
        assert s.count(a)==1,(p,a[:80],s.count(a)); s=s.replace(a,b)
    open(R+p,'w').write(s)
# body
ed('systems/water/body.rs',("""    /// Its falls whose water in the air is a fluid of the scene's
    /// ([`crate::FallFluids`]): each one's [`og_env::river::Fall::point`]
    /// and its fluid's [`crate::VisualFluid::key`]. The rest are the
    /// renderer's meshes.
    pub fluids: Vec<(usize, u64)>,
}
""","""    /// Its falls whose water in the air is a fluid of the scene's
    /// ([`crate::FallFluids`]). The rest are the renderer's meshes.
    pub fluids: Vec<FallFluid>,
}

/// A fall of a river that is a fluid, or becoming one or ceasing to be: the
/// water that left its lip while it was a mesh falls as one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FallFluid {
    /// Its [`og_env::river::Fall::point`].
    pub point: usize,
    /// Its fluid's [`crate::VisualFluid::key`].
    pub key: u64,
    /// The mesh's part of it: the water that left the lip between so many
    /// and so many seconds ago. From 0, the lip is the mesh's.
    pub mesh: [f32; 2],
}
"""))
# fields/fluid.rs
p='fields/fluid.rs'; s=open(R+p).read()
a=s.index("    /// The seconds its water takes to fall: from then on"); b=s.index("    /// Of each strip the cumulative")
s=s[:a]+s[b:]
a=s.index("\n    /// Whether the water of the fall `key` has reached"); b=s.index("}\n",a)
s=s[:a]+s[b:]
s=s.replace("""    /// Particles a cell at rest.
    pub rest_density: f32,
}

impl Grid {
""","""    /// Particles a cell at rest.
    pub rest_density: f32,
}

impl Grid {
    /// What a tick of it asks of the device, in passes over a particle or a
    /// cell.
    pub(crate) fn work(&self) -> f32 {
        let cells = self.dims.map(|d| d as f32).iter().product::<f32>();
        self.substeps as f32 * (4.0 * self.n as f32 + 2.0 * cells)
    }

""")
open(R+p,'w').write(s)
# visual_fluid.rs
p='systems/fluids/visual_fluid.rs'; s=open(R+p).read()
a=s.index("\n    fn landed(&self"); b=s.index("\n    }\n",a)+len("\n    }\n")
s=s[:a]+s[b:]
s=s.replace("            tick_dt: 0.0,\n","").replace("        self.tick_dt = tick_dt;\n","")
open(R+p,'w').write(s)
