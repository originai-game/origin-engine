//! Determinism and contract tests for particle clock, scheduling, simulation,
//! colliders, attractors, trails, and conical ring geometry.

use glam::{Mat4, Vec3};
use og_env::force::Forces;
use og_render_data::{
    Attractor, Burst, ColliderMotion, CpuParticles, Curve, EffectRing, EmitterHandle,
    ParticleClock, ParticleCollision, ParticleEmitter, ParticleEventKind, ParticleHistory,
    ParticleSystem, ParticleTrail, SceneCollider, SheetMode, SimulationSpace, Solids, SpriteSheet,
    Stand, SubEmitter, SubTrigger, VectorField, appearance, effect_ring, live_spawns,
    trail_samples,
};

fn sys(tick: u64, start_tick: u64, stop_tick: Option<u64>, time_scale: f32) -> ParticleSystem {
    ParticleSystem {
        start_tick,
        stop_tick,
        time_scale,
        ..ParticleSystem::new(1, EmitterHandle(0), Mat4::IDENTITY, 7, tick)
    }
}

#[test]
fn motors_sample_each_particle_in_world_space_and_turn_sprites_about_z() {
    use og_env::air::{Air, Motor, MotorKind};
    use og_render_data::ParticleRender;

    let mut s = sys(0, 0, None, 1.0);
    let centre = Vec3::X * 10.0;
    s.transform = Mat4::from_translation(centre) * Mat4::from_scale(Vec3::splat(2.0));
    s.air = Air {
        wind: Vec3::X * 2.0,
        motors: vec![Motor {
            position: centre,
            radius: 3.0,
            band_width: 2.0,
            strength: -8.0,
            kind: MotorKind::Vortex,
            ..Default::default()
        }],
        ..Default::default()
    }
    .into();
    for (render, tangent) in [
        (ParticleRender::Sprite { layer: 0 }, -Vec3::Y),
        (ParticleRender::Billboard, Vec3::Z),
    ] {
        for space in [SimulationSpace::World, SimulationSpace::Local] {
            for wind in [0.0, 0.5, 1.0] {
                let e = ParticleEmitter {
                    render,
                    space,
                    wind,
                    drag: 60.0,
                    gravity: Vec3::ZERO,
                    rate: 0.0,
                    bursts: vec![Burst::once(0.0, 3)],
                    speed: [0.0; 2],
                    ..Default::default()
                };
                let mut cpu = CpuParticles::default();
                let forces = Forces::default();
                s.tick = 0;
                cpu.advance(&e, &s, 60.0, &[], &[], &[], None, None, &forces);
                let local = space == SimulationSpace::Local;
                for (p, x) in cpu.slots.iter_mut().zip([-1.0, 1.0, 2.0]) {
                    let pos = if local {
                        Vec3::X * x
                    } else {
                        centre + Vec3::X * (2.0 * x)
                    };
                    p.pos_age = pos.extend(0.0).to_array();
                }
                s.tick = 1;
                cpu.advance(&e, &s, 60.0, &[], &[], &[], None, None, &forces);
                for (p, sign) in cpu.slots.iter().zip([-1.0, 1.0, 0.0]) {
                    let expected = (s.air.wind + tangent * (8.0 * sign))
                        * wind
                        * if local { 0.25 } else { 0.5 };
                    assert!((Vec3::from_slice(&p.vel_life[..3]) - expected).length() < 1e-5);
                }
            }
        }
    }
}

#[test]
fn replay_uses_the_recorded_motor_even_after_origin_shift() {
    use og_env::air::{Air, Motor};
    let e = ParticleEmitter {
        shape: og_render_data::EmitterShape::Point,
        rate: 0.0,
        bursts: vec![Burst::once(0.0, 1)],
        speed: [0.0; 2],
        wind: 1.0,
        drag: 60.0,
        gravity: Vec3::ZERO,
        ..Default::default()
    };
    let mut h = ParticleHistory::default();
    h.record(&e, &[], &sys(0, 0, None, 1.0), 60.0);
    let mut gust = sys(1, 0, None, 1.0);
    gust.air = Air {
        motors: vec![Motor {
            position: -Vec3::X,
            radius: 2.0,
            strength: 16.0,
            ..Default::default()
        }],
        ..Default::default()
    }
    .into();
    h.record(&e, &[], &gust, 60.0);
    let delta = Vec3::X * 100.0;
    h.shift(delta);
    let mut now = sys(2, 0, None, 1.0);
    now.transform = Mat4::from_translation(delta);
    let mut cpu = CpuParticles::default();
    cpu.advance(
        &e,
        &now,
        60.0,
        &[],
        &[],
        &[],
        None,
        Some(&h),
        &Forces::default(),
    );
    // Tick 1 closes halfway on 4 m/s, tick 2 halfway on rest.
    assert!((cpu.slots[0].vel_life[0] - 1.0).abs() < 1e-5);
    assert_eq!(gust.air.motors[0].position, -Vec3::X);
}

#[test]
fn clock_handles_restart_delayed_start_stop_latch_and_hitstop() {
    let e = ParticleEmitter {
        max_particles: 64,
        rate: 60.0,
        lifetime: [0.5, 0.5],
        duration: 1.0,
        looping: false,
        bursts: vec![Burst {
            time: 0.0,
            count: 4,
            cycles: 1,
            interval: 0.0,
        }],
        ..Default::default()
    };
    let rate = 60.0;
    let mut cpu = CpuParticles::default();
    let forces = Forces::default();

    // Delayed start at tick 10: changing time_scale before tick 10 must not spawn early or shift start.
    for t in 0..10 {
        let s = sys(t, 10, None, if t < 5 { 0.5 } else { 2.0 });
        cpu.advance(&e, &s, rate, &[], &[], &[], None, None, &forces);
        assert_eq!(cpu.alive(), 0, "must not spawn before delayed startTick");
    }
    cpu.advance(
        &e,
        &sys(10, 10, None, 1.0),
        rate,
        &[],
        &[],
        &[],
        None,
        None,
        &forces,
    );
    assert!(cpu.alive() >= 4, "burst fires right on delayed startTick");

    // Rewriting startTick to 15 resets and fires the burst again cleanly.
    cpu.advance(
        &e,
        &sys(15, 15, None, 1.0),
        rate,
        &[],
        &[],
        &[],
        None,
        None,
        &forces,
    );
    assert!(cpu.alive() >= 4, "rewriting startTick must restart emitter");
    assert_eq!(cpu.clock.start_tick, 15);

    // Latching stopTick at tick 18 must survive a subsequent time_scale change without resuming spawns.
    let mut hist = ParticleHistory::default();
    let mut c2 = CpuParticles::default();
    let looping = ParticleEmitter {
        looping: true,
        bursts: Vec::new(),
        ..e.clone()
    };
    for t in 0..20 {
        let s = sys(t, 0, (t >= 5).then_some(5), if t < 10 { 1.0 } else { 2.0 });
        hist.record(&looping, &[], &s, rate);
        c2.advance(
            &looping,
            &s,
            rate,
            &[],
            &[],
            &[],
            None,
            Some(&hist),
            &forces,
        );
    }
    let spawned_at_20 = c2.alive();
    for t in 20..60 {
        let s = sys(t, 0, Some(5), 2.0);
        hist.record(&looping, &[], &s, rate);
        c2.advance(
            &looping,
            &s,
            rate,
            &[],
            &[],
            &[],
            None,
            Some(&hist),
            &forces,
        );
    }
    assert_eq!(c2.alive(), 0, "latched stopTick must never resume spawning");
    assert!(spawned_at_20 > 0);

    // Hitstop (time_scale == 0) must keep already-living particles in live_spawns.
    let mut c3 = CpuParticles::default();
    for t in 0..10 {
        let s = sys(t, 0, None, 1.0);
        c3.advance(&looping, &s, rate, &[], &[], &[], None, None, &forces);
    }
    let frozen = sys(11, 0, None, 0.0);
    c3.advance(&looping, &frozen, rate, &[], &[], &[], None, None, &forces);
    let live = live_spawns(&looping, &frozen, rate, &c3.clock);
    assert!(
        live.end > live.start,
        "hitstop must keep live spawn window non-empty"
    );
}

#[test]
fn distance_crossings_keep_their_phase_across_ticks_and_time_emissions() {
    let e = ParticleEmitter {
        shape: og_render_data::EmitterShape::Point,
        speed: [0.0; 2],
        gravity: Vec3::ZERO,
        rate: 20.0,
        rate_over_distance: 4.0,
        ..Default::default()
    };
    let mut cpu = CpuParticles::default();
    for (tick, x) in [0.0, 0.125, 0.625, 0.75].into_iter().enumerate() {
        let mut s = sys(tick as u64, 0, None, 1.0);
        s.transform = Mat4::from_translation(Vec3::X * x);
        cpu.advance(&e, &s, 60.0, &[], &[], &[], None, None, &Forces::default());
    }
    assert_eq!(cpu.alive(), 4);
    // Timer at the third tick's midpoint, crossings every quarter metre.
    for (slot, (x, age_ticks)) in
        cpu.slots
            .iter()
            .zip([(0.375, 1.5), (0.25, 1.75), (0.5, 1.25), (0.75, 0.0)])
    {
        assert!((slot.pos_age[0] - x).abs() < 1e-6);
        assert!((slot.pos_age[3] * 60.0 - age_ticks).abs() < 1e-5);
    }
}

#[test]
fn prewarm_distance_emission_swirl_field_scale_and_trails_behave_deterministically() {
    let forces = Forces::default();
    let rate = 60.0;

    // Prewarm fills a looping emitter on its very first tick.
    let pre = ParticleEmitter {
        max_particles: 64,
        rate: 30.0,
        lifetime: [0.5, 0.5],
        duration: 1.0,
        looping: true,
        prewarm: true,
        ..Default::default()
    };
    let mut cpu = CpuParticles::default();
    cpu.advance(
        &pre,
        &sys(0, 0, None, 1.0),
        rate,
        &[],
        &[],
        &[],
        None,
        None,
        &forces,
    );
    assert!(
        cpu.alive() >= 10,
        "prewarm must populate emitter on tick 0 (got {})",
        cpu.alive()
    );

    // rate_over_distance spawns proportionally to travel distance and zero when stationary.
    let dist_em = ParticleEmitter {
        max_particles: 64,
        rate: 0.0,
        rate_over_distance: 10.0,
        lifetime: [1.0, 1.0],
        duration: 2.0,
        looping: true,
        ..Default::default()
    };
    let mut dcpu = CpuParticles::default();
    let s0 = ParticleSystem::new(2, EmitterHandle(0), Mat4::IDENTITY, 1, 0);
    dcpu.advance(&dist_em, &s0, rate, &[], &[], &[], None, None, &forces);
    assert_eq!(dcpu.alive(), 0, "stationary emitter emits 0 over distance");
    let s1 = ParticleSystem::new(
        2,
        EmitterHandle(0),
        Mat4::from_translation(Vec3::X * 0.5),
        1,
        1,
    );
    dcpu.advance(&dist_em, &s1, rate, &[], &[], &[], None, None, &forces);
    assert_eq!(
        dcpu.alive(),
        5,
        "0.5 m * 10 particles/m should spawn 5 particles"
    );

    // Attractor swirl applies tangential velocity perpendicular to radial vector & up axis.
    let swirl_em = ParticleEmitter {
        max_particles: 8,
        rate: 0.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 1,
            cycles: 1,
            interval: 0.0,
        }],
        lifetime: [2.0, 2.0],
        speed: [0.0, 0.0],
        gravity: Vec3::ZERO,
        attractors: vec![Attractor {
            position: Vec3::new(-1.0, 0.0, 0.0),
            strength: 0.0,
            radius: 0.0,
            swirl: 10.0,
        }],
        ..Default::default()
    };
    let mut scpu = CpuParticles::default();
    for t in 0..5 {
        scpu.advance(
            &swirl_em,
            &sys(t, 0, None, 1.0),
            rate,
            &[],
            &[],
            &[],
            None,
            None,
            &forces,
        );
    }
    let p = scpu.slots[0];
    assert!(
        p.vel_life[2].abs() > 0.05,
        "swirl must accelerate tangentially along Z: {p:?}"
    );

    // VectorField::Grid acceleration scales with world transform scale.
    let grid_em = ParticleEmitter {
        max_particles: 4,
        rate: 0.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 1,
            cycles: 1,
            interval: 0.0,
        }],
        lifetime: [2.0, 2.0],
        speed: [0.0, 0.0],
        gravity: Vec3::ZERO,
        field: Some(VectorField::Grid {
            cells: 1,
            size: 1.0,
            strength: 4.0,
            vectors: vec![Vec3::X],
        }),
        ..Default::default()
    };
    let (mut g1, mut g2) = (CpuParticles::default(), CpuParticles::default());
    for t in 0..3 {
        let s1 = ParticleSystem::new(3, EmitterHandle(0), Mat4::IDENTITY, 1, t);
        let s2 = ParticleSystem::new(
            3,
            EmitterHandle(0),
            Mat4::from_scale(Vec3::splat(3.0)),
            1,
            t,
        );
        g1.advance(&grid_em, &s1, rate, &[], &[], &[], None, None, &forces);
        g2.advance(&grid_em, &s2, rate, &[], &[], &[], None, None, &forces);
    }
    assert!(
        (g2.slots[0].vel_life[0] - 3.0 * g1.slots[0].vel_life[0]).abs() < 1e-4,
        "vector field acceleration must scale with transform scale"
    );

    // Multi-slot trail sampling under time_scale > 1 crosses >1 sample per tick without gaps.
    let iv = ParticleTrail {
        lifetime: 0.4,
        width: 1.0,
        head: true,
    }
    .interval(60.0);
    let (_, count) = trail_samples(0.25, 0.2, iv);
    assert!(
        count >= 3,
        "large dt must fill every crossed trail slot, got {count}"
    );

    // SheetMode::OverLife holds final frame at t == 1.0 instead of wrapping back to 0.
    let sheet_em = ParticleEmitter {
        sheet: SpriteSheet {
            columns: 4,
            rows: 1,
            frames: 4,
            directions: 1,
            mode: SheetMode::OverLife { cycles: 1.0 },
            blend: false,
        },
        ..Default::default()
    };
    let end_p = og_render_data::ParticleState {
        pos_age: [0.0, 0.0, 0.0, 1.0],
        vel_life: [0.0, 0.0, 0.0, 1.0],
        misc: [1.0, 0.0, 0.0, 0.0],
    };
    assert_eq!(
        appearance(&sheet_em, &end_p, 4).3,
        3,
        "OverLife at t=1 holds last frame"
    );
}

#[test]
fn sub_emitters_scale_with_parent_colliders_push_out_and_conical_ring_normals_tilt() {
    let forces = Forces::default();
    let rate = 60.0;

    // Sub-emitter inherits parent scale for child size and speed.
    let child = ParticleEmitter {
        max_particles: 8,
        size: [1.0, 1.0],
        speed: [2.0, 2.0],
        gravity: Vec3::ZERO,
        lifetime: [1.0, 1.0],
        ..Default::default()
    };
    let parent = ParticleEmitter {
        max_particles: 4,
        rate: 0.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 1,
            cycles: 1,
            interval: 0.0,
        }],
        lifetime: [1.0, 1.0],
        speed: [0.0, 0.0],
        gravity: Vec3::ZERO,
        sub_emitters: vec![SubEmitter {
            trigger: SubTrigger::Event(og_render_data::ParticleEventKind::Birth),
            emitter: EmitterHandle(1),
            count: 1,
            inherit_velocity: 0.0,
        }],
        ..Default::default()
    };
    let mut cpu = CpuParticles::default();
    let scaled = ParticleSystem::new(
        4,
        EmitterHandle(0),
        Mat4::from_scale(Vec3::splat(2.5)),
        1,
        0,
    );
    cpu.advance(
        &parent,
        &scaled,
        rate,
        &[],
        &[],
        &[Some(&child)],
        None,
        None,
        &forces,
    );
    assert!(
        (cpu.children[0].slots[0].misc[0] - 2.5).abs() < 1e-4,
        "child size must scale"
    );
    let cvel = Vec3::from_slice(&cpu.children[0].slots[0].vel_life[..3]).length();
    assert!((cvel - 5.0).abs() < 1e-3, "child speed must scale: {cvel}");

    // Particle hitting a corner (wall + floor) bounces off the first plane and push_out resolves the second.
    let col_em = ParticleEmitter {
        max_particles: 4,
        rate: 0.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 1,
            cycles: 1,
            interval: 0.0,
        }],
        lifetime: [2.0, 2.0],
        speed: [0.0, 0.0],
        gravity: Vec3::new(-30.0, -30.0, 0.0),
        collision: Some(ParticleCollision {
            bounce: 0.5,
            friction: 0.1,
            die: false,
            against: og_render_data::CollisionTarget::Colliders,
        }),
        space: SimulationSpace::World,
        ..Default::default()
    };
    let wall = SceneCollider::Plane {
        normal: Vec3::X,
        offset: 0.0,
    };
    let floor = SceneCollider::Plane {
        normal: Vec3::Y,
        offset: 0.0,
    };
    let mut ccpu = CpuParticles::default();
    let start_pos = Mat4::from_translation(Vec3::new(0.02, 0.02, 0.0));
    for t in 0..10 {
        let s = ParticleSystem::new(5, EmitterHandle(0), start_pos, 1, t);
        ccpu.advance(
            &col_em,
            &s,
            rate,
            &[],
            &[wall.clone(), floor.clone()],
            &[],
            None,
            None,
            &forces,
        );
    }
    assert!(
        ccpu.slots[0].pos_age[0] >= -1e-4 && ccpu.slots[0].pos_age[1] >= -1e-4,
        "multi-collider push_out must keep particle outside both wall and floor: pos={:?}",
        &ccpu.slots[0].pos_age[..3]
    );

    // Conical effect_ring has non-Z normals perpendicular to the slanted wall; flat ring stays +Z.
    let flat = effect_ring(&EffectRing {
        inner: 0.5,
        band: 0.5,
        height: [0.0, 0.0],
        ..Default::default()
    });
    assert!((Vec3::from(flat.vertices[0].normal) - Vec3::Z).length() < 1e-5);
    let cone = effect_ring(&EffectRing {
        inner: 0.5,
        band: 0.5,
        height: [0.0, 1.0],
        ..Default::default()
    });
    let n = Vec3::from(cone.vertices[0].normal);
    assert!((n.length() - 1.0).abs() < 1e-4);
    assert!(
        n.z.abs() < 0.9,
        "conical ring normal must tilt outward, got {n:?}"
    );
    let _ = ParticleClock::default();
    let _ = Curve::default();
}

/// A ring's width along its arc draws the edges in towards the band and
/// leaves the band line where it was: a crescent keeps its outer edge.
#[test]
fn a_ring_narrows_towards_its_band() {
    let radii = |band, width| {
        let m = effect_ring(&EffectRing {
            inner: 0.4,
            band,
            length: 180.0,
            width,
            segments: 8,
            ..Default::default()
        });
        let at = |i: usize| Vec3::from(m.vertices[i].position).length();
        // Outer and inner edge at the start, the middle and the end.
        [0, 4, 8].map(|k| [at(k * 3), at(k * 3 + 2)])
    };
    let near = |a: [[f32; 2]; 3], b: [[f32; 2]; 3]| {
        (a.as_flattened().iter().zip(b.as_flattened())).all(|(x, y)| (x - y).abs() < 1e-5)
    };
    let slash = radii(1.0, [0.0, 1.0, 0.0]);
    assert!(
        near(slash, [[1.0, 1.0], [1.0, 0.4], [1.0, 1.0]]),
        "{slash:?}"
    );
    let tail = radii(0.0, [0.5, 1.0, 2.0]);
    assert!(near(tail, [[0.7, 0.4], [1.0, 0.4], [1.6, 0.4]]), "{tail:?}");
}

/// A system spawned in its start tick is first recorded the tick after it
/// (the host records each tick as the next starts): drawn first some ticks
/// later, from that history, it holds the burst it holds drawn every tick.
#[test]
fn a_burst_first_drawn_late_from_its_history_holds_the_particles_drawn_every_tick() {
    let e = ParticleEmitter {
        max_particles: 36,
        rate: 0.0,
        lifetime: [0.7, 0.7],
        duration: 0.05,
        looping: false,
        bursts: vec![Burst {
            time: 0.0,
            count: 32,
            cycles: 1,
            interval: 0.0,
        }],
        ..Default::default()
    };
    let (rate, start) = (60.0, 30);
    let forces = Forces::default();
    let alive = |first: u64, last: u64| {
        let mut cpu = CpuParticles::default();
        let mut hist = ParticleHistory::default();
        for t in start + 1..=last {
            let s = sys(t, start, None, 1.0);
            if t >= first {
                cpu.advance(&e, &s, rate, &[], &[], &[], None, Some(&hist), &forces);
            }
            hist.record(&e, &[], &s, rate);
        }
        cpu.alive()
    };
    for late in [2, 4, 10] {
        let every = alive(start + 1, start + late);
        assert_eq!(every, 32, "drawn every tick, {late} ticks in");
        assert_eq!(
            alive(start + late, start + late),
            every,
            "drawn first {late} ticks in"
        );
    }
}

/// A rate is never negative: an emitter whose rate over time dips below 0
/// is refused, so the count of particles spawned by a time never falls.
#[test]
fn a_negative_rate_over_time_is_refused() {
    let e = ParticleEmitter {
        rate_over_time: Some(Curve::new(&[(0.0, 1.0), (0.5, -1.0), (1.0, 1.0)])),
        ..Default::default()
    };
    let err = e.validate().expect_err("a negative rate share");
    assert!(err.contains("rate_over_time"), "{err}");
    let ok = ParticleEmitter {
        rate_over_time: Some(Curve::new(&[(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)])),
        ..Default::default()
    };
    assert_eq!(ok.validate(), Ok(()));
}

/// Every emission cycle has a length and every burst fires in it: a looping
/// emitter of no duration and a burst at or past the duration are refused,
/// and a burst repeated four billion times counts in closed form.
#[test]
fn cycles_have_a_length_and_bursts_fire_within_them() {
    let looping = ParticleEmitter {
        duration: 0.0,
        looping: true,
        ..Default::default()
    };
    assert!(looping.validate().is_err(), "a looping cycle of 0 s");
    let instant = ParticleEmitter {
        duration: 0.0,
        looping: false,
        rate: 0.0,
        bursts: vec![Burst::once(0.0, 5)],
        ..Default::default()
    };
    assert_eq!(instant.validate(), Ok(()));
    let late = ParticleEmitter {
        duration: 1.0,
        bursts: vec![Burst::once(1.0, 5)],
        ..Default::default()
    };
    assert!(late.validate().is_err(), "a burst at the duration");
    let endless = ParticleEmitter {
        max_particles: 16,
        rate: 0.0,
        duration: 1.0,
        looping: true,
        bursts: vec![Burst {
            time: 0.0,
            count: 1,
            cycles: u32::MAX,
            interval: 0.25,
        }],
        ..Default::default()
    };
    assert_eq!(endless.validate(), Ok(()));
    let mut cpu = CpuParticles::default();
    let forces = Forces::default();
    // Four repeats a second, each cycle: 0, 0.25, 0.5 and 0.75 s.
    for t in 0..60 {
        cpu.advance(
            &endless,
            &sys(t, 0, None, 1.0),
            60.0,
            &[],
            &[],
            &[],
            None,
            None,
            &forces,
        );
    }
    assert_eq!(cpu.clock.start_tick, 0);
    let live = live_spawns(&endless, &sys(59, 0, None, 1.0), 60.0, &cpu.clock);
    assert_eq!(live.end, 4, "one cycle fires its four repeats");
}

/// An emitter's motion is refused where the simulation or the draw could
/// not read it: a bounce below 0, a friction past 1, a field, an axis or a
/// spline point that is not finite, an axis of 0 0 0.
#[test]
fn values_the_simulation_cannot_read_are_refused() {
    let refused = |e: ParticleEmitter| assert!(e.validate().is_err(), "{e:?}");
    let collide = |bounce, friction| ParticleEmitter {
        collision: Some(ParticleCollision {
            bounce,
            friction,
            ..Default::default()
        }),
        ..Default::default()
    };
    refused(collide(-0.5, 0.2));
    refused(collide(0.5, 1.5));
    refused(collide(f32::NAN, 0.2));
    assert_eq!(collide(1.0, 1.0).validate(), Ok(()));
    refused(ParticleEmitter {
        field: Some(VectorField::Curl {
            strength: 1.0,
            frequency: f32::INFINITY,
            scroll: 0.0,
        }),
        ..Default::default()
    });
    refused(ParticleEmitter {
        align: og_render_data::ParticleAlign::Upright { axis: Vec3::ZERO },
        ..Default::default()
    });
    let mut points = [Vec3::ZERO; og_render_data::MAX_SPLINE_POINTS];
    points[1] = Vec3::new(f32::NAN, 0.0, 0.0);
    refused(ParticleEmitter {
        shape: og_render_data::EmitterShape::Spline {
            points,
            count: 2,
            closed: false,
        },
        ..Default::default()
    });
}

/// One particle burst from the origin of its system, colliding.
fn one(speed: f32, gravity: Vec3) -> ParticleEmitter {
    ParticleEmitter {
        max_particles: 1,
        rate: 0.0,
        bursts: vec![Burst::once(0.0, 1)],
        shape: og_render_data::EmitterShape::Point,
        lifetime: [2.0, 2.0],
        speed: [speed, speed],
        gravity,
        collision: Some(ParticleCollision {
            bounce: 0.5,
            friction: 0.0,
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// The collision contract both paths keep (`collide` in cpu.rs,
/// `bounce_off_colliders` in particles_sim.wgsl): a particle inside one
/// collider still bounces off the others it moves into, and a box turns it
/// back through the face its step came in by, however deep the step ends.
#[test]
fn a_step_bounces_off_what_it_enters_through_the_face_it_came_in_by() {
    let forces = Forces::default();
    let rate = 60.0;
    // Born in a brazier that sinks below the ground, it falls onto the ground.
    let brazier = SceneCollider::Box {
        transform: Mat4::from_translation(Vec3::new(0.0, 0.1, 0.0)),
        half_extents: Vec3::splat(0.5),
    };
    let ground = SceneCollider::Plane {
        normal: Vec3::Y,
        offset: 0.0,
    };
    let solids = [brazier, ground];
    let falling = one(0.0, Vec3::new(0.0, -30.0, 0.0));
    let at = Mat4::from_translation(Vec3::Y * 0.3);
    let mut cpu = CpuParticles::default();
    for t in 0..20 {
        let s = ParticleSystem::new(9, EmitterHandle(0), at, 1, t);
        cpu.advance(&falling, &s, rate, &[], &solids, &[], None, None, &forces);
        let y = cpu.slots[0].pos_age[1];
        assert!(
            y >= -1e-4,
            "through the ground in the brazier at tick {t}: {y}"
        );
    }
    // Fired along +x at a box's side just below its top: a step ending at
    // its middle (nearest its top face) still turns back through the side.
    let side_on = Mat4::from_translation(Vec3::new(-1.0, 0.45, 0.0))
        * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    let block = [SceneCollider::Box {
        transform: Mat4::IDENTITY,
        half_extents: Vec3::splat(0.5),
    }];
    let fired = one(60.0, Vec3::ZERO);
    let mut cpu = CpuParticles::default();
    for t in 0..2 {
        let s = ParticleSystem::new(10, EmitterHandle(0), side_on, 1, t);
        cpu.advance(&fired, &s, rate, &[], &block, &[], None, None, &forces);
    }
    let p = cpu.slots[0];
    assert!(p.vel_life[0] < 0.0, "turned back through its side: {p:?}");
    assert!(p.pos_age[0] <= -0.5 + 1e-4, "outside the box: {p:?}");
}

/// A triangle mesh with its tree, as extraction hands one over.
fn mesh(faces: &[[Vec3; 3]]) -> SceneCollider {
    let (nodes, order) = og_core::bvh::build(faces);
    SceneCollider::TriMesh {
        transform: Mat4::IDENTITY,
        positions: faces.iter().flatten().copied().collect(),
        indices: (0..faces.len() as u32)
            .map(|f| [f * 3, f * 3 + 1, f * 3 + 2])
            .collect(),
        nodes: nodes.into(),
        order: order.into(),
    }
}

/// Sparks thrown at ground of any shape, thick or thin, from the instant they
/// are born, stay on it, still or as it rises under them; those born deep
/// inside it still leave it.
#[test]
fn particles_stay_on_ground_that_rises_under_them() {
    let tilt = Mat4::from_rotation_z(0.2);
    let down = |by: f32| tilt * Mat4::from_translation(Vec3::Y * -by);
    let slab = |thick: f32| SceneCollider::Box {
        transform: down(thick),
        half_extents: Vec3::new(8.0, thick, 8.0),
    };
    let hull = |half: Vec3| SceneCollider::Convex {
        transform: down(half.y),
        planes: (Vec3::AXES.into_iter())
            .flat_map(|n| [n.extend(n.dot(half)), (-n).extend(n.dot(half))])
            .collect(),
    };
    let corner = |x: f32, z: f32| Vec3::new(x * 8.0, 0.0, z * 8.0);
    let sheet = mesh(&[
        [corner(-1., -1.), corner(-1., 1.), corner(1., 1.)],
        [corner(-1., -1.), corner(1., 1.), corner(1., -1.)],
    ]);
    let half = Vec3::splat(0.5);
    let rock = SceneCollider::Box {
        transform: Mat4::IDENTITY,
        half_extents: half,
    };
    let places = (0..256)
        .map(|k| Vec3::new((k % 16) as f32 - 7.5, 0.0, (k / 16) as f32 - 7.5))
        .map(Mat4::from_translation)
        .collect();
    let grounds = [
        ("box", slab(0.5)),
        ("plank", slab(0.02)),
        ("hull", hull(Vec3::new(8.0, 0.5, 8.0))),
        ("hull plank", hull(Vec3::new(8.0, 0.02, 8.0))),
        (
            "terrain",
            SceneCollider::HeightField {
                data: og_render_data::TerrainData::flat(glam::Vec2::splat(16.0), 25, 25),
                transform: tilt,
            },
        ),
        ("sheet", sheet.placed(&tilt)),
        (
            "rocks",
            SceneCollider::Stand {
                transform: down(0.5),
                stand: std::sync::Arc::new(Stand::new(rock, (-half, half), places).unwrap()),
            },
        ),
    ];
    let from =
        Mat4::from_rotation_translation(glam::Quat::from_rotation_x(std::f32::consts::PI), Vec3::Y);
    let forces = Forces::default();
    let mut through = Vec::new();
    for ((kind, ground), speed) in
        (grounds.iter()).flat_map(|g| [6.0, 30.0, 60.0].map(|speed| (g, speed)))
    {
        let emitter = ParticleEmitter {
            max_particles: 400,
            rate: 400.0,
            lifetime: [5.0; 2],
            speed: [speed; 2],
            gravity: Vec3::Y * -9.81,
            collision: Some(ParticleCollision {
                bounce: 0.1,
                friction: 0.9,
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut cpu = CpuParticles::default();
        for t in 0..=100u64 {
            let rise = (t.saturating_sub(60) as f32 * 0.01).min(0.3);
            let lift = Mat4::from_translation(Vec3::Y * rise);
            let s = ParticleSystem::new(9, EmitterHandle(0), from, 1, t);
            let solids = [ground.placed(&lift)];
            let up = (rise - (t.saturating_sub(61) as f32 * 0.01).min(0.3)) * 60.0;
            let motion = [ColliderMotion {
                collider: 0,
                about: Vec3::Y * rise,
                linear: Vec3::Y * up,
                angular: Vec3::ZERO,
            }];
            let solids = (&solids[..], &motion[..]);
            cpu.advance_scaled(
                &emitter,
                &s,
                60.0,
                &[],
                solids,
                &[],
                None,
                None,
                &forces,
                1.0,
            );
            let inv = (lift * tilt).inverse();
            let under = (cpu.slots.iter().filter(|p| p.alive()))
                .map(|p| inv.transform_point3(Vec3::from_slice(&p.pos_age)))
                .filter(|at| at.y < -0.02 && at.x.abs().max(at.z.abs()) < 7.0)
                .count();
            if under > 0 {
                through.push(format!("{kind}, {speed} m/s, tick {t}: {under}"));
                break;
            }
        }
    }
    assert!(through.is_empty(), "{through:#?}");
    // Thrown up from 0.3 m inside the box.
    let up = one(6.0, Vec3::ZERO);
    let at = tilt * Mat4::from_translation(Vec3::Y * -0.3);
    let mut cpu = CpuParticles::default();
    for t in 0..20 {
        let s = ParticleSystem::new(10, EmitterHandle(0), at, 1, t);
        let solids = [grounds[0].1.clone()];
        cpu.advance(&up, &s, 60.0, &[], &solids, &[], None, None, &forces);
    }
    let p = tilt
        .inverse()
        .transform_point3(Vec3::from_slice(&cpu.slots[0].pos_age));
    assert!(p.y > 1.0, "{p}");
    // Let go 2 cm under an open sheet that faces up, which stands still.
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

/// Particles bounce about a stand of boxes just as about as many boxes.
#[test]
fn particles_meet_a_stand_as_the_shapes_it_is_made_of() {
    let forces = Forces::default();
    let shape = SceneCollider::Box {
        transform: Mat4::IDENTITY,
        half_extents: Vec3::splat(0.5),
    };
    let places: Vec<Mat4> = (0..400)
        .map(|k| {
            let at = Vec3::new(
                (k % 20) as f32 - 10.0,
                -0.1 * (k % 7) as f32,
                (k / 20) as f32 - 10.0,
            );
            Mat4::from_rotation_translation(glam::Quat::from_rotation_x(0.4 * k as f32), at * 1.7)
        })
        .collect();
    let moved = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(0.7), Vec3::X);
    let flat: Vec<_> = places.iter().map(|m| shape.placed(&(moved * *m))).collect();
    let half = Vec3::splat(0.5);
    let stand = Stand::new(shape, (-half, half), places).unwrap();
    let stand = [SceneCollider::Stand {
        transform: moved,
        stand: std::sync::Arc::new(stand),
    }];
    let shower = ParticleEmitter {
        max_particles: 600,
        rate: 300.0,
        lifetime: [2.0, 2.0],
        speed: [3.0, 6.0],
        gravity: Vec3::new(0.0, -10.0, 0.0),
        collision: Some(ParticleCollision {
            bounce: 0.5,
            ..Default::default()
        }),
        ..Default::default()
    };
    let start = Mat4::from_translation(Vec3::Y * 3.0);
    let run = |colliders: &[SceneCollider]| {
        let (mut cpu, mut events) = (CpuParticles::default(), Vec::new());
        for t in 0..120 {
            let s = ParticleSystem::new(15, EmitterHandle(0), start, 1, t);
            let told = Some(&mut events);
            cpu.advance(&shower, &s, 60.0, &[], colliders, &[], told, None, &forces);
        }
        let hit = ParticleEventKind::Collision;
        (cpu.slots, events.iter().filter(|e| e.kind == hit).count())
    };
    let (a, b) = (run(&stand), run(&flat));
    assert!(a.1 > 100, "{} hits", a.1);
    assert_eq!(a, b);
}

/// A particle dropped on a sloping sheet of triangles comes down on it and
/// slides off along it, never through it nor thrown off it; one behind the
/// sheet is in the open and flies on out through its back.
#[test]
fn a_particle_slides_down_a_sheet_and_passes_out_through_its_back() {
    let forces = Forces::default();
    // Falling 1 in 2 along x, 8 m long: y = -x / 2.
    let at = |x: f32, z: f32| Vec3::new(x, -0.5 * x, z);
    let up = Vec3::new(1.0, 2.0, 0.0).normalize();
    let sheet = [mesh(&[
        [at(-4.0, -4.0), at(-4.0, 4.0), at(4.0, 4.0)],
        [at(-4.0, -4.0), at(4.0, 4.0), at(4.0, -4.0)],
    ])];
    let mut falling = one(0.0, Vec3::new(0.0, -10.0, 0.0));
    falling.collision = Some(ParticleCollision {
        bounce: 0.0,
        friction: 0.0,
        ..Default::default()
    });
    falling.looping = false;
    let start = Mat4::from_translation(Vec3::new(-2.0, 2.0, 0.3));
    let mut cpu = CpuParticles::default();
    let mut landed = false;
    for t in 0..85 {
        let s = ParticleSystem::new(12, EmitterHandle(0), start, 1, t);
        cpu.advance(&falling, &s, 60.0, &[], &sheet, &[], None, None, &forces);
        let [x, y, z, _] = cpu.slots[0].pos_age;
        let off = Vec3::new(x, y, z).dot(up);
        assert!(off > 0.0, "through the sheet at tick {t}: {off}");
        landed |= off < 0.05;
        assert!(!landed || off < 0.05, "thrown off it at tick {t}: {off}");
    }
    let x = cpu.slots[0].pos_age[0];
    assert!(landed && x > 0.0, "slid down it: {x}");
    // Thrown up from under it.
    let mut cpu = CpuParticles::default();
    let rising = one(6.0, Vec3::ZERO);
    let start = Mat4::from_translation(Vec3::new(0.0, -1.0, 0.0));
    for t in 0..30 {
        let s = ParticleSystem::new(13, EmitterHandle(0), start, 1, t);
        cpu.advance(&rising, &s, 60.0, &[], &sheet, &[], None, None, &forces);
    }
    let y = cpu.slots[0].pos_age[1];
    assert!(
        (y - (-1.0 + 6.0 * 0.5)).abs() < 0.2,
        "stopped behind it: {y}"
    );
}

/// A local-space particle meets the colliders where it is drawn: its
/// emitter's space carried into the world, scale and all.
#[test]
fn a_local_space_particle_collides_where_it_is_drawn() {
    let forces = Forces::default();
    let ground = [SceneCollider::Plane {
        normal: Vec3::Y,
        offset: 0.0,
    }];
    let falling = ParticleEmitter {
        space: SimulationSpace::Local,
        ..one(0.0, Vec3::new(0.0, -10.0, 0.0))
    };
    // Its space one metre up and doubled: the ground is half a unit below.
    let at = Mat4::from_translation(Vec3::Y) * Mat4::from_scale(Vec3::splat(2.0));
    let mut cpu = CpuParticles::default();
    let mut lowest = f32::MAX;
    let mut bounced = false;
    for t in 0..90 {
        let s = ParticleSystem::new(11, EmitterHandle(0), at, 1, t);
        cpu.advance(&falling, &s, 60.0, &[], &ground, &[], None, None, &forces);
        let p = cpu.slots[0];
        lowest = lowest.min(p.pos_age[1]);
        bounced |= p.vel_life[1] > 0.0;
    }
    assert!(bounced, "never met the ground");
    assert!(lowest < -0.4, "met the ground above it: {lowest}");
    assert!(lowest >= -0.5 - 1e-4, "through the ground: {lowest}");
}

/// A parent that dies on a hit runs its life sub-emitter's emission up to
/// the hit, not through the rest of the lifetime it never lived.
#[test]
fn a_life_sub_emitter_stops_where_its_parent_dies_on_a_hit() {
    let forces = Forces::default();
    let ground = [SceneCollider::Plane {
        normal: Vec3::Y,
        offset: 0.0,
    }];
    let mut falling = one(0.0, Vec3::new(0.0, -20.0, 0.0));
    falling.lifetime = [10.0, 10.0];
    falling.looping = false;
    falling.collision = Some(ParticleCollision {
        die: true,
        ..Default::default()
    });
    falling.sub_emitters = vec![SubEmitter {
        trigger: SubTrigger::Life,
        emitter: EmitterHandle(1),
        count: 0,
        inherit_velocity: 0.0,
    }];
    let smoke = ParticleEmitter {
        max_particles: 2000,
        rate: 100.0,
        lifetime: [0.1, 0.1],
        ..Default::default()
    };
    let at = Mat4::from_translation(Vec3::Y * 0.5);
    let mut cpu = CpuParticles::default();
    for t in 0..120 {
        let s = ParticleSystem::new(12, EmitterHandle(0), at, 1, t);
        cpu.advance(
            &falling,
            &s,
            60.0,
            &[],
            &ground,
            &[Some(&smoke)],
            None,
            None,
            &forces,
        );
    }
    assert!(!cpu.slots[0].alive(), "never hit the ground");
    // It falls half a metre in under a quarter of a second: some 22 puffs
    // (not the thousand of its ten seconds).
    let born = cpu.children[0].born;
    assert!((18..=26).contains(&born), "{born} puffs");
}

/// Gameplay hears the ticks a system lives, not the past a prewarm or a
/// restart rebuilds: a prewarmed fountain started now, or one first
/// stepped ten ticks after its start, reports only this tick's events.
#[test]
fn a_rebuilt_past_reports_no_events() {
    let forces = Forces::default();
    let fountain = ParticleEmitter {
        max_particles: 200,
        rate: 60.0,
        lifetime: [0.5, 0.5],
        prewarm: true,
        ..Default::default()
    };
    for (start, tick) in [(0, 0), (0, 10)] {
        let s = ParticleSystem {
            start_tick: start,
            ..ParticleSystem::new(13, EmitterHandle(0), Mat4::IDENTITY, 1, tick)
        };
        let mut events = Vec::new();
        let mut cpu = CpuParticles::default();
        let stepped = cpu.advance(
            &fountain,
            &s,
            60.0,
            &[],
            &[],
            &[],
            Some(&mut events),
            None,
            &forces,
        );
        assert!(stepped > 1, "nothing replayed");
        assert!(!events.is_empty(), "this tick's births");
        assert!(
            events.iter().all(|ev| ev.tick == tick),
            "a replayed tick reported: {:?}",
            events.iter().map(|ev| ev.tick).collect::<Vec<_>>()
        );
        assert!(events.len() <= 2, "{} events in one tick", events.len());
    }
}

/// A restart replays far enough back for its sub-emitters' particles: a
/// spark that died in a burst of long-lived embers comes back with them.
#[test]
fn a_restart_replays_its_sub_emitters_long_lives() {
    let forces = Forces::default();
    let spark = ParticleEmitter {
        max_particles: 8,
        rate: 0.0,
        bursts: vec![Burst::once(0.0, 8)],
        looping: false,
        lifetime: [0.1, 0.1],
        sub_emitters: vec![SubEmitter {
            trigger: SubTrigger::Event(og_render_data::ParticleEventKind::Death),
            emitter: EmitterHandle(1),
            count: 4,
            inherit_velocity: 0.0,
        }],
        ..Default::default()
    };
    let ember = ParticleEmitter {
        max_particles: 64,
        lifetime: [2.0, 2.0],
        ..Default::default()
    };
    let subs = [Some(&ember)];
    let at = |t| ParticleSystem::new(14, EmitterHandle(0), Mat4::IDENTITY, 3, t);
    let mut stepped = CpuParticles::default();
    for t in 0..=60 {
        stepped.advance(&spark, &at(t), 60.0, &[], &[], &subs, None, None, &forces);
    }
    let mut restarted = CpuParticles::default();
    restarted.advance(&spark, &at(60), 60.0, &[], &[], &subs, None, None, &forces);
    let alive = |c: &CpuParticles| c.children[0].slots.iter().filter(|p| p.alive()).count();
    assert_eq!(alive(&stepped), 32, "the embers live on");
    assert_eq!(restarted.children[0].slots, stepped.children[0].slots);
}

#[test]
fn particles_stay_on_a_slope_however_far_out_it_is() {
    // The slope y = x - far. A ray that starts or ends on it need not meet
    // it, and far out a position rounds onto it now and then.
    for far in [0.0f32, 8000.0, 16000.0] {
        let above = |p: Vec3| f64::from(p.y) - (f64::from(p.x) - f64::from(far));
        let ray = |from: Vec3, to: Vec3| {
            let (a, b) = (above(from), above(to));
            (a > 0.0 && b < 0.0)
                .then(|| ((a / (a - b)) as f32, Vec3::new(-1.0, 1.0, 0.0).normalize()))
        };
        let e = ParticleEmitter {
            max_particles: 2000,
            rate: 500.0,
            lifetime: [4.0, 4.0],
            speed: [0.5, 3.0],
            gravity: Vec3::Y * -9.0,
            collision: Some(ParticleCollision::default()),
            ..Default::default()
        };
        let mut cpu = CpuParticles::default();
        for tick in 0..900 {
            let mut s = sys(tick, 0, None, 1.0);
            s.transform = Mat4::from_translation(Vec3::new(far, 1.5, far));
            let solids = Solids::Rays {
                enters: &ray,
                passed: &|_| None,
            };
            cpu.advance(
                &e,
                &s,
                60.0,
                &[],
                solids,
                &[],
                None,
                None,
                &Forces::default(),
            );
        }
        let at = cpu.slots.iter().filter(|p| p.alive());
        let under = at.filter(|p| above(Vec3::from_slice(&p.pos_age[..3])) < 0.0);
        assert_eq!(under.count(), 0, "{far} m out");
    }
}

#[test]
fn seeking_particles_burst_out_and_reach_a_moving_target_as_they_die() {
    for space in [SimulationSpace::World, SimulationSpace::Local] {
        let e = ParticleEmitter {
            space,
            gravity: Vec3::ZERO,
            rate: 0.0,
            bursts: vec![Burst::once(0.0, 24)],
            lifetime: [1.0, 1.0],
            speed: [3.0, 3.0],
            seek: Some(0.4),
            ..Default::default()
        };
        let place = Mat4::from_translation(Vec3::X * 10.0) * Mat4::from_scale(Vec3::splat(2.0));
        let free = ParticleEmitter {
            seek: None,
            ..e.clone()
        };
        // In the emitter's frame; it moves on while they fly.
        let goal = |tick: u64| Vec3::new(0.0, 4.0, 0.05 * tick as f32);
        let run = |e: &ParticleEmitter, last: u64| {
            let mut cpu = CpuParticles::default();
            for tick in 0..=last {
                let s = ParticleSystem {
                    transform: place,
                    target: goal(tick),
                    ..sys(tick, 0, None, 1.0)
                };
                cpu.advance(e, &s, 60.0, &[], &[], &[], None, None, &Forces::default());
            }
            let live = cpu.slots.iter().filter(|p| p.pos_age[3] < p.vel_life[3]);
            live.map(|p| Vec3::from_slice(&p.pos_age[..3]))
                .collect::<Vec<_>>()
        };
        // Up to the share it names it flies as any other.
        assert_eq!(run(&e, 23), run(&free, 23), "{space:?}");
        // The last tick they live: a twentieth of the way is left, about half a metre.
        let last = 59;
        let at = match space {
            SimulationSpace::World => place.transform_point3(goal(last)),
            SimulationSpace::Local => goal(last),
        };
        let ends = run(&e, last);
        assert_eq!(ends.len(), 24, "{space:?}");
        for p in ends {
            assert!(p.distance(at) < 0.8, "{space:?}: {p} is not at {at}");
        }
    }
}

/// A leaf (`ParticleEmitter::blade`) sways or turns over as it comes down, no
/// faster than a leaf does, goes with the wind, lies flat on what it lands on,
/// stays there and is gone in its time.
#[test]
fn a_blade_falls_as_a_leaf_does_and_lies_where_it_lands() {
    use og_render_data::particles::{EmitterShape, ParticleState, blade::LIES};
    let rate = 60.0;
    let slope = Vec3::new(0.25, 1.0, 0.0).normalize();
    let ground = [SceneCollider::Plane {
        normal: slope,
        offset: 0.0,
    }];
    let leaves = ParticleEmitter {
        max_particles: 64,
        bursts: vec![Burst::once(0.0, 64)],
        rate: 0.0,
        lifetime: [60.0, 60.0],
        speed: [0.0; 2],
        size: [0.08, 0.08],
        shape: EmitterShape::Point,
        rotation_degrees: [-180.0, 180.0],
        angular_velocity_degrees: [-120.0, 120.0],
        gravity: Vec3::Y * -9.81,
        drag: 1.0,
        wind: 1.0,
        blade: 0.1,
        looping: false,
        duration: 1.0,
        collision: Some(ParticleCollision {
            bounce: 0.0,
            friction: 1.0,
            ..ParticleCollision::default()
        }),
        ..ParticleEmitter::default()
    };
    let run = |wind: Vec3, ticks: u64, each: &mut dyn FnMut(u64, &CpuParticles)| {
        let mut cpu = CpuParticles::default();
        for t in 0..ticks {
            let at = Mat4::from_translation(Vec3::Y * 12.0);
            let mut s = ParticleSystem::new(5, EmitterHandle(0), at, 3, t);
            s.air = std::sync::Arc::new(og_env::air::Air {
                wind,
                ..Default::default()
            });
            let still = Forces::default();
            cpu.advance(&leaves, &s, rate, &[], &ground, &[], None, None, &still);
            each(t, &cpu);
        }
        cpu
    };
    // In still air: 3 s on the way, each its own way down.
    let (mut swayed, mut turned) = (vec![0u32; 64], vec![0.0f32; 64]);
    let mut spins = vec![0.0f32; 64];
    let aloft = run(Vec3::ZERO, 180, &mut |t, cpu| {
        for (i, p) in cpu.slots.iter().enumerate() {
            if t > 30 && spins[i] * p.misc[2] < 0.0 {
                swayed[i] += 1;
            }
            spins[i] = p.misc[2];
            turned[i] = p.misc[1].abs();
        }
    });
    let fell = |p: &ParticleState| 12.0 - p.pos_age[1];
    let mean = aloft.slots.iter().map(fell).sum::<f32>() / 64.0;
    assert!((1.5..6.0).contains(&mean), "{mean} m in 3 s");
    let sways = swayed.iter().filter(|n| **n >= 3).count();
    let tumbles = turned.iter().filter(|a| **a > 15.0).count();
    assert!(
        sways >= 10 && tumbles >= 4,
        "{sways} sway, {tumbles} tumble"
    );
    // The wind takes them along.
    let blown = run(Vec3::X * 5.0, 120, &mut |_, _| ());
    let went = blown.slots.iter().map(|p| p.pos_age[0]).sum::<f32>() / 64.0;
    assert!((6.0..11.0).contains(&went), "{went} m in 2 s at 5 m/s");
    // At last every one lies on the slope, flat on it, and then is gone.
    let mut landed = vec![None; 64];
    let gone = run(Vec3::ZERO, 60 * 60, &mut |t, cpu| {
        for (i, p) in cpu.slots.iter().enumerate().filter(|(_, p)| p.alive()) {
            let at = Vec3::from_slice(&p.pos_age[..3]);
            assert!(at.dot(slope) > -1e-3, "leaf {i} under the ground: {at}");
            if p.misc[2] != 0.0 {
                landed[i] = None;
                continue;
            }
            let (since, lay) = *landed[i].get_or_insert((t, at));
            let lies = (t - since) as f32 / rate;
            assert!(lay.distance(at) < 0.05 && lies <= LIES[1] + 0.1);
            // Bent, it would be half in the ground with its middle on it.
            assert!(
                (at.dot(slope) - 0.1 * p.misc[0]).abs() < 2e-3,
                "leaf {i}: {at}"
            );
            if lies > 1.0 {
                let up = 12.0 - at.y;
                let a = std::f32::consts::TAU * (p.misc[3] * 43.758).fract() - 0.35 * up;
                let ahead = Vec3::new(a.cos(), 0.0, a.sin());
                let face = Vec3::Y * p.misc[1].cos() - ahead * p.misc[1].sin();
                let level = slope
                    - Vec3::new(-ahead.z, 0.0, ahead.x).dot(slope)
                        * Vec3::new(-ahead.z, 0.0, ahead.x);
                assert!(
                    face.dot(level.normalize()).abs() > 0.99,
                    "leaf {i} stands up"
                );
            }
        }
    });
    assert!(landed.iter().all(Option::is_some) && gone.slots.iter().all(|p| !p.alive()));
}
