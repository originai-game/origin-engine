def edit(p, reps):
    s=open(p).read()
    for a,b in reps:
        assert s.count(a)==1,(p,s.count(a),a); s=s.replace(a,b)
    open(p,'w').write(s)
edit('crates/og-render/src/particles/particles_gpu/gpu_plan.rs',[
('''    let mut next_time = if reset { 0.0 } else { g.time };
''','''    let mut next_time = if reset { 0.0 } else { g.time };
    // The colliders stand where they are now in every wave: all their way
    // since the last tick simulated is the first one's (as on the CPU).
    let since = g.last_tick.filter(|_| !reset);
    let since = since.map_or(0.0, |last| {
        sys.tick.saturating_sub(last) as f32 / cx.tick_rate
    });
'''),
('''        let step_emission = s.emission.clamp(0.0, 1.0) * cx.quality_thinning;
''','''        let step_emission = s.emission.clamp(0.0, 1.0) * cx.quality_thinning;
        let came = if wave_idx == 0 { since } else { 0.0 };
'''),
('''                work.set_air(&mut cs, ce, &s.air);
''','''                cs.collision[3] = came;
                work.set_air(&mut cs, ce, &s.air);
'''),
('''        work.set_air(&mut step_gpu, e, &s.air);
''','''        step_gpu.collision[3] = came;
        work.set_air(&mut step_gpu, e, &s.air);
'''),
])
edit('crates/og-render/src/particles/particles_gpu/prepare.rs',[
('''                let bounds: Vec<(Vec3, Vec3)> = work.colliding.iter().map(|(_, b)| *b).collect();
''','''                let entries = &self.pool.sim_entries_cpu;
                let motion = &scene.world.collider_motion;
                let bounds: Vec<(Vec3, Vec3)> = (work.colliding.iter())
                    .map(|(near, b)| {
                        let came = near.iter().map(|&k| entries[k as usize].collision[3]);
                        crate::scene_colliders::swept(*b, motion, came.fold(0.0, f32::max))
                    })
                    .collect();
'''),
])
edit('crates/og-render/src/systems/destruction/debris.rs',[
('''                    bounds.push((c - Vec3::splat(r), c + Vec3::splat(r)));
''','''                    let about = (c - Vec3::splat(r), c + Vec3::splat(r));
                    let came = steps as f32 / scene.frame.tick_rate.max(1e-3);
                    let motion = &scene.world.collider_motion;
                    bounds.push(crate::scene_colliders::swept(about, motion, came));
'''),
])
p='crates/og-render/src/fields/scene_colliders.rs'
s=open(p).read()
a='''/// The most samples a height field's patch has a side.
'''
assert s.count(a)==1
s=s.replace(a,'''/// The box `lo`..`hi` and all that `motion` may have brought past what is in
/// it in `seconds`, as far as anything is carried (`CARRY` in particles/cpu.rs).
pub(crate) fn swept(
    (lo, hi): (Vec3, Vec3),
    motion: &[ColliderMotion],
    seconds: f32,
) -> (Vec3, Vec3) {
    let by = motion.iter().fold(0.0f32, |by, m| {
        let arm = (lo - m.about).abs().max((hi - m.about).abs());
        by.max((m.linear.length() + m.angular.length() * arm.length()) * seconds)
    });
    let by = Vec3::splat(by.min(1.0));
    (lo - by, hi + by)
}

'''+a)
s=s.replace('''/// bits; 0 without the table). Only the fluid solver reads it.''','''/// bits; 0 without the table).''').replace("//! bits; 0 without the table). Only the fluid solver reads it.","//! bits; 0 without the table).")
open(p,'w').write(s)
p='crates/og-render/src/particles/particles_gpu.rs'
s=open(p).read()
i=s.index("/// ",s.index("use "))
print(s[i-300:i+200])
# hits test: motion, planks
p='crates/og-render/src/fields/scene_colliders/hits.rs'
s=open(p).read()
a='''            scene.world.colliders = vec![standing(ground, risen(tick))];
'''
assert s.count(a)==2
s=s.replace(a,'''            stand(&mut scene, ground, tick);
''')
a='''fn standing(ground: &SceneCollider, rise: f32) -> SceneCollider {
    ground.placed(&Mat4::from_translation(Vec3::Y * rise))
}
'''
assert s.count(a)==1
s=s.replace(a,'''fn stand(scene: &mut crate::RenderScene, ground: &SceneCollider, tick: u64) {
    let rise = risen(tick);
    scene.world.colliders = vec![ground.placed(&Mat4::from_translation(Vec3::Y * rise))];
    let up = tick.checked_sub(1).map_or(0.0, |was| rise - risen(was));
    scene.world.collider_motion = vec![ColliderMotion {
        collider: 0,
        about: Vec3::Y * rise,
        linear: Vec3::Y * up * scene.frame.tick_rate,
        angular: Vec3::ZERO,
    }];
}
''')
a='''                // A plank that comes up under a chip may pass it between two
                // ticks: nothing tells a chip how its ground moves.
                if ticks > 60 && name.ends_with("plank") {
                    continue;
                }
'''
assert s.count(a)==1
s=s.replace(a,'')
open(p,'w').write(s)
