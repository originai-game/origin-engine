R='crates/og-render/src/'
def sub(path, pairs):
    s=open(R+path).read()
    for a,b in pairs:
        assert s.count(a)==1,(path,s.count(a),a[:70])
        s=s.replace(a,b)
    open(R+path,'w').write(s)
sub('fields/fluid.rs',[('''    /// The seconds its slowest water is in the air: from then on the fluid
    /// is the whole fall.
''','''    /// The seconds its water takes to fall: from then on it is a whole
    /// fall, lip to pool.
'''),('''    /// Whether the fall `key` has run long enough to be all of its water in
    /// the air ([`FluidLip::flight`]).
''','''    /// Whether the water of the fall `key` has reached its pool since it
    /// began ([`FluidLip::flight`]).
''')])
sub('systems/water/fall/fluid.rs',[('flight: time * RESIDENCE,','flight: time,')])
sub('graph/nodes/prepare_effects.rs',[('use crate::fluid::FluidWater;\n',''),
('        let fluids = self.world.visual_fluids.as_ref();\n',''),
('                |fall| fluids.is_some_and(|f| f.landed(fall)),\n','                self.world.visual_fluids.as_ref(),\n')])
sub('systems/water/prepare.rs',[('        landed: impl Fn(u64) -> bool,\n','        fluids: Option<&impl crate::fluid::FluidWater>,\n'),('view, landed)','view, fluids)')])
sub('systems/water/fall/mod.rs',[
('''//!   ([`River::resolves`]). The curtain stays until the fluid has fallen
//!   its height, so the water never stops as one takes over;
''','''//!   ([`River::resolves`]). One that was a curtain stays it until the
//!   fluid has fallen its height, so the water never stops between them;
'''),
('''    /// (the frame's coordinates). A fall the host drew as a fluid
    /// ([`FallFluids`]) is left to it once `landed` says of its key that the
    /// fluid has come all the way down. Courses no body draws any more are
    /// let go.
''','''    /// (the frame's coordinates). A fall the host drew as a fluid
    /// ([`FallFluids`]) is left to `fluids`, where the device simulates
    /// them; one a curtain was drawn of, once its fluid has landed. Courses
    /// no body draws any more are let go.
'''),
('        landed: impl Fn(u64) -> bool,\n','        fluids: Option<&impl FluidWater>,\n'),
('''            let left: Vec<usize> = (river.course.falls().iter().map(|f| f.point))
                .filter(|&point| {
                    let fluid = river.fluids.iter().find(|f| f.0 == point);
                    fluid.is_some_and(|f| landed(f.1)) || dry(&river.course, point)
                })
                .collect();
''','''            let mut same = self.courses.iter();
            let before = same.find(|c| c.course.same_course(&river.course));
            let left: Vec<usize> = (river.course.falls().iter().map(|f| f.point))
                .filter(|&point| {
                    let curtain = before.is_some_and(|c| !c.left.contains(&point));
                    let fluid = river.fluids.iter().find(|f| f.0 == point);
                    let falls = fluid
                        .zip(fluids)
                        .is_some_and(|(f, fluids)| !curtain || fluids.landed(f.1));
                    falls || dry(&river.course, point)
                })
                .collect();
'''),
('use super::quality::WaterQuality;\n','use super::quality::WaterQuality;\nuse crate::fluid::FluidWater;\n'),
])
