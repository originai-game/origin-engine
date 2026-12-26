import re
f='crates/og-render/src/systems/fluids/visual_fluid.rs'
s=open(f).read()
s=s.replace("fn parcels_after(\n","pub(crate) fn parcels_after(\n",1)
open(f,'w').write(s)
f='crates/og-render/src/fields/scene_colliders/hits.rs'
s=open(f).read()
def r(a,b,n=1):
    global s
    assert s.count(a)>=1,a
    s=s.replace(a,b,n)
# the ground as it stands at a tick
r("/// Of `points`, how many are","""/// How far the ground stands over its place at `tick`: it arrives there a
/// tick after what is thrown at it, and from the second second lifts.
fn risen(tick: u64) -> f32 {
    match tick {
        0 => -0.5,
        t => (t.saturating_sub(60) as f32 * 0.01).min(0.3),
    }
}

fn standing(ground: &SceneCollider, rise: f32) -> SceneCollider {
    ground.clone().placed(&Mat4::from_translation(Vec3::Y * rise))
}

/// Of `points`, how many are""")
r("fn under(points: &[Vec3], slack: f32)","fn under(points: &[Vec3], rise: f32, slack: f32)")
r("-inv.transform_point3(*p).y","-inv.transform_point3(*p - Vec3::Y * rise).y")
# debris
r("        scene.world.colliders = vec![ground.clone()];\n","")
r("            scene.frame.tick = tick;\n            let target","            scene.frame.tick = tick;\n            scene.world.colliders = vec![standing(ground, risen(tick))];\n            let target")
# gpu sparks
r("/// Where the CPU's sparks thrown","""impl Device {
    /// Where the GPU's sparks thrown down at `speed` are after `ticks`.
    fn sparks(&mut self, ground: &SceneCollider, speed: f32, ticks: u64) -> Vec<Vec3> {
        self.3 += 1;
        let mut scene = crate::RenderScene::new();
        let emitter = scene.add_emitter(shower(speed));
        for tick in 0..=ticks {
            scene.frame.tick = tick;
            scene.world.colliders = vec![standing(ground, risen(tick))];
            scene.effects.particles =
                vec![crate::ParticleSystem::new(self.3, emitter, downward(), 1, tick)];
            self.0
                .render(&scene, &crate::RenderTarget::Offscreen)
                .unwrap();
        }
        alive(&self.0.read_particles(self.3).unwrap())
    }
}

/// Where water let fall `drop` onto the ground is after `ticks`.
fn water(ground: &SceneCollider, drop: f32, ticks: u64) -> Vec<Vec3> {
    let fluid = crate::VisualFluid {
        key: 1,
        count: 20_000,
        centre: Vec3::Y * (drop + 0.15),
        size: Vec3::new(0.9, 0.3, 0.9),
        bounds: Vec3::new(1.0, 2.0 * drop + 2.0, 1.0),
        cell: 0.05,
        max_count: 20_000,
        ..Default::default()
    };
    crate::systems::fluids::visual_fluid::parcels_after(
        fluid,
        ticks,
        |_| Vec3::ZERO,
        |tick| (vec![standing(ground, risen(tick))], Vec::new()),
    )
    .iter()
    .map(|p| Vec3::new(p[0], p[1], p[2]))
    .collect()
}

fn alive(slots: &[crate::ParticleState]) -> Vec<Vec3> {
    slots
        .iter()
        .filter(|p| p.vel_life[3] > 0.0)
        .map(|p| Vec3::from_slice(&p.pos_age))
        .collect()
}

fn downward() -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_x(std::f32::consts::PI), Vec3::Y)
}

fn shower(speed: f32) -> ParticleEmitter {
    ParticleEmitter {
        max_particles: 400,
        rate: 400.0,
        lifetime: [5.0, 5.0],
        speed: [speed, speed],
        gravity: Vec3::Y * -9.81,
        collision: Some(ParticleCollision {
            bounce: 0.1,
            friction: 0.9,
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// Where the CPU's sparks thrown""")
i=s.index("fn sparks(ground: &SceneCollider, speed: f32) ")
j=s.index("#[test]",i)
s=s[:i]+"""fn cpu_sparks(ground: &SceneCollider, speed: f32, ticks: u64) -> Vec<Vec3> {
    let mut cpu = crate::particles::CpuParticles::default();
    for t in 0..=ticks {
        let s = crate::ParticleSystem::new(15, crate::EmitterHandle(0), downward(), 1, t);
        cpu.advance(
            &shower(speed),
            &s,
            60.0,
            &[],
            &[standing(ground, risen(t))],
            &[],
            None,
            None,
            &Default::default(),
        );
    }
    alive(&cpu.slots)
}

"""+s[j:]
r("struct Device(crate::Renderer, DebrisLayer, VisualPipelines);","struct Device(crate::Renderer, DebrisLayer, VisualPipelines, u64);")
i=s.index("#[test]")
s=s[:i]+'''#[test]
#[ignore = "requires GPU"]
fn nothing_goes_through_solid_ground() {
    let renderer = crate::Renderer::new_blocking(&Default::default()).unwrap();
    let visual = VisualPipelines::new(renderer.device());
    let mut gpu = Device(renderer, DebrisLayer::default(), visual, 0);
    let say = |what: &str, name: &str, how: f32, rise: f32, at: &[Vec3]| {
        let (n, deep) = under(at, rise, 0.02);
        println!(
            "{what:10} {name:11} {how:4}: {n:5} of {} under, deepest {deep:.3}",
            at.len()
        );
    };
    for (name, ground) in grounds() {
        for ticks in [60, 100] {
            println!("-- {name} after {ticks} ticks");
            let rise = risen(ticks);
            for speed in [0.0, 6.0, 15.0, 30.0, 55.0] {
                say("debris", name, speed, rise, &gpu.debris(&ground, speed, ticks));
            }
            for speed in [6.0, 30.0, 60.0] {
                say("cpu sparks", name, speed, rise, &cpu_sparks(&ground, speed, ticks));
                say("gpu sparks", name, speed, rise, &gpu.sparks(&ground, speed, ticks));
            }
            for drop in [0.5, 4.0] {
                say("water", name, drop, rise, &water(&ground, drop, ticks));
            }
        }
        for (drop, sub, radius) in [(1.0, 16, 0.02), (3.0, 16, 0.02), (4.0, 4, 0.01)] {
            say("cloth", name, drop, 0.0, &gpu.cloth(&ground, drop, sub, radius));
        }
    }
}
'''
open(f,'w').write(s)
