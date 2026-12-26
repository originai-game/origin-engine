def r(p,a,b,n=1):
    s=open(p).read(); assert s.count(a)==n,(p,a,s.count(a)); open(p,'w').write(s.replace(a,b))
d='crates/og-render/src/systems/water/'
p=d+'pipelines.rs'
r(p,"use crate::pipeline_features::{Features, Variants};\n","use crate::pipeline_features::{Features, Variants};\nuse crate::post::reactive::MARKED;\n")
r(p,'''/// features and the full one (pipeline_features.rs), each at the frame's
/// samples and, made [`crate::post::reactive::MARKED`], with the reactive
/// target beside the HDR one (`fs_marked`).
''','''/// features and the full one (pipeline_features.rs).
''')
r(p,'''    pub clip: Lit,
    pub mesh: Lit,
''','''    /// The main pass's, by [`Geometry`]: at the frame's samples, then made
    /// [`MARKED`], with the reactive target beside the HDR one (`fs_marked`).
    pub lit: [[Lit; 2]; 2],
''')
r(p,"let lit = |label: &'static str, geometry: Geometry| {","let lit = |label: &'static str, geometry: Geometry, samples: u32| {")
r(p,"let marked = samples & crate::post::reactive::MARKED != 0;","let marked = samples & MARKED != 0;")
r(p,'''            clip: lit("water", Geometry::Clip),
            mesh: lit("water mesh", Geometry::Mesh),
''','''            lit: [("water", Geometry::Clip), ("water mesh", Geometry::Mesh)]
                .map(|(label, g)| [samples, 1 | MARKED].map(|s| lit(label, g, s))),
''')
r(p,'''    /// The main pass's surface pipeline of `geometry`.
    pub fn lit(&self, geometry: Geometry) -> &Lit {
        match geometry {
            Geometry::Clip => &self.clip,
            Geometry::Mesh => &self.mesh,
        }
    }
''','''    /// The main pass's surface pipeline of `geometry`; `marked`: in its part
    /// with the reactive target.
    pub fn lit(&self, geometry: Geometry, marked: bool) -> &Lit {
        &self.lit[geometry as usize][usize::from(marked)]
    }
''')
r(p,"for p in self.clip.each().chain(self.mesh.each()) {","for p in self.lit.iter().flat_map(|[plain, _]| plain.each()) {")
r(d+'draw.rs','''            // With the reactive target, the full variant's twin (made with
            // every feature: one twin serves every frame's features).
            let lit = self.pipelines.lit(d.shape.geometry());
            let pipeline = if marked {
                lit.full_for(features).extra().get()
            } else {
                lit.get(features)
            };
            let Some(pipeline) = pipeline else {
''','''            let lit = self.pipelines.lit(d.shape.geometry(), marked);
            let Some(pipeline) = lit.get(features) else {
''')
p=d+'prepare.rs'
r(p,'''    /// (deferred.rs). `features`: the frame's (pipeline_features.rs).
    pub(crate) fn start(&self, bodies: &[WaterBody], features: Features, prepass: bool) {
''','''    /// (deferred.rs). `features`: the frame's (pipeline_features.rs);
    /// `marked`: its main pass draws them with the reactive target.
    pub(crate) fn start(
        &self,
        bodies: &[WaterBody],
        features: Features,
        prepass: bool,
        marked: bool,
    ) {
''')
r(p,"self.pipelines.lit(geometry).start(features);","self.pipelines.lit(geometry, marked).start(features);")
r(p,'''            p.clip.full(),
            p.mesh.full(),
''','''            p.lit(Geometry::Clip, false).full(),
            p.lit(Geometry::Mesh, false).full(),
''')
r('crates/og-render/src/graph/nodes/prepare_effects.rs','w.start(scene_water, self.frame_features, effects.prepass);','''w.start(
                scene_water,
                self.frame_features,
                effects.prepass,
                self.marking.attached(),
            );''')
