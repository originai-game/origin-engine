import re
def edit(p, reps):
    s=open(p).read()
    for a,b in reps:
        assert s.count(a)==1,(p,s.count(a),a); s=s.replace(a,b)
    open(p,'w').write(s)
edit('crates/og-render-data/src/particles/cpu.rs',[
('''        self.about + og_core::math::quat_from_scaled_axis(self.angular * seconds) * from
''','''        let spin = self.angular.length();
        let axis = self.angular.normalize_or_zero();
        self.about + og_core::math::quat_from_axis_angle(axis, spin * seconds) * from
'''),
("since.map_or(0.0, |last| (sys.tick - last) as f32 / tick_rate)","since.map_or(0.0, |last| sys.tick.saturating_sub(last) as f32 / tick_rate)"),
])
# tests
p='crates/og-render-data/tests/particles.rs'
s=open(p).read()
s=s.replace("    Attractor, Burst, CpuParticles,","    Attractor, Burst, ColliderMotion, CpuParticles,",1)
a="            cpu.advance(&emitter, &s, 60.0, &[], &solids, &[], None, None, &forces);\n"
assert s.count(a)==1
s=s.replace(a,'''            let up = (rise - (t.saturating_sub(61) as f32 * 0.01).min(0.3)) * 60.0;
            let motion = [ColliderMotion {
                collider: 0,
                about: Vec3::Y * rise,
                linear: Vec3::Y * up,
                angular: Vec3::ZERO,
            }];
            let solids = (&solids[..], &motion[..]);
            cpu.advance_scaled(
                &emitter, &s, 60.0, &[], solids, &[], None, None, &forces, 1.0,
            );
''')
a='''    let p = tilt
        .inverse()
        .transform_point3(Vec3::from_slice(&cpu.slots[0].pos_age));
    assert!(p.y > 1.0, "{p}");
}
'''
assert s.count(a)==1
s=s.replace(a,a[:-2]+'''    // Let go 2 cm under an open sheet that faces up, which stands still.
    let drop = one(0.0, Vec3::Y * -9.81);
    let at = Mat4::from_translation(Vec3::Y * -0.02);
    let mut cpu = CpuParticles::default();
    for t in 0..20 {
        let s = ParticleSystem::new(11, EmitterHandle(0), at, 1, t);
        let solids = [sheet.clone()];
        cpu.advance(&drop, &s, 60.0, &[], &solids, &[], None, None, &forces);
    }
    assert!(cpu.slots[0].pos_age[1] < -0.2, "{:?}", cpu.slots[0]);
}
''')
open(p,'w').write(s)
# renderer CPU path
import subprocess
