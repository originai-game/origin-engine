//! Simulation determinism domains: `ai` (`og-ai` grid A*, `FlowField`,
//! `NavMesh` pathing & 300-tick ORCA avoidance) and `story` (`og-story`
//! Yarn 3 `when:` + saliency + save/restore consistency).
//!
//! Avoids `HashMap`, platform `libm`, and target pointer-width assumptions so
//! Native and WASM targets produce bit-identical 64-bit FNV-1a digests.

use super::put;
use og_core::Rng;
use og_core::hash::StableHasher;
use og_core::math::{Vec2, Vec3, sin_cos};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Deterministic `og-ai` grid A*, variable-cost `FlowField`, `NavMesh` pathing,
/// and 300-tick ORCA crowd avoidance digest.
pub fn ai_hash() -> u64 {
    use og_ai::nav::{Algorithm, BLOCKED, FlowField, Grid, NavMesh, NavParams, Scratch};
    use og_ai::steer::orca;

    let mut h = StableHasher::new();

    // 1. Weighted cost grid + A* paths.
    let mut grid = Grid::new(24, 24, 1.0, Vec2::ZERO);
    for y in 3..20 {
        if y != 11 {
            grid.set(8, y, BLOCKED);
        }
    }
    for x in 10..21 {
        if x != 15 {
            grid.set(x, 12, BLOCKED);
        }
    }
    for y in 6..18 {
        for x in 12..19 {
            if grid.walkable(x as i32, y as i32) {
                let cost = 2 + (((x * 7 + y * 13) % 7) as u8);
                grid.set(x, y, cost);
            }
        }
    }
    h.write_u64(grid.asset_hash());
    let mut scratch = Scratch::default();
    for (start, goal) in [((1, 1), (22, 22)), ((2, 20), (21, 3)), ((1, 12), (22, 14))] {
        let path = grid
            .find_path(start, goal, Algorithm::AStar, &mut scratch)
            .expect("determinism grid path exists");
        h.write_u64(path.cost);
        h.write_u32(path.expanded);
        h.write_u32(path.cells.len() as u32);
        for &(cx, cy) in &path.cells {
            h.write_u32(cx);
            h.write_u32(cy);
        }
    }

    // 2. FlowField over the weighted grid.
    let field = FlowField::build(&grid, &[(22, 22), (21, 5)]);
    h.write_u32(field.reached);
    for i in 0..32u32 {
        let p = Vec2::new(1.25 + (i % 8) as f32 * 2.75, 1.5 + (i / 8) as f32 * 5.25);
        h.write_u64(field.cost_at(p).unwrap_or(u64::MAX));
        let dir = field.sample(p);
        put(&mut h, &[dir.x, dir.y]);
    }

    // 3. NavMesh build + funnel path around a barrier.
    let nav = NavMesh::build_flat(NavParams::default(), Vec3::ZERO, 32, 32, |x, z| {
        x == 16 && (5..26).contains(&z)
    });
    h.write_u64(nav.asset_hash());
    h.write_u32(nav.poly_count() as u32);
    let mpath = nav
        .find_path(
            Vec3::new(1.0, 0.0, 4.0),
            Vec3::new(7.0, 0.0, 4.0),
            Vec3::splat(2.0),
        )
        .expect("determinism navmesh path exists");
    h.write_u32(mpath.expanded);
    h.write_u32(u32::from(mpath.complete));
    h.write_u32(mpath.points.len() as u32);
    for pt in &mpath.points {
        put(&mut h, &[pt.x, pt.y, pt.z]);
    }

    // 4. 300-tick ORCA crowd ring-swap (12 agents + 2 obstacle walls, Jacobi step).
    const AGENTS: usize = 12;
    const TICKS: u32 = 300;
    const DT: f32 = 1.0 / 60.0;
    let walls = [
        orca::Wall::Segment(Vec2::new(-1.5, -0.35), Vec2::new(1.5, -0.35)),
        orca::Wall::Segment(Vec2::new(-1.5, 0.35), Vec2::new(1.5, 0.35)),
    ];
    let mut pos = Vec::with_capacity(AGENTS);
    let mut goal = Vec::with_capacity(AGENTS);
    let mut vel = [Vec2::ZERO; AGENTS];
    for i in 0..AGENTS {
        let angle = (i as f32) * (std::f32::consts::TAU / AGENTS as f32);
        let (s, c) = sin_cos(angle);
        let p = Vec2::new(c * 6.0, s * 6.0);
        pos.push(p);
        goal.push(-p);
    }
    let mut next_vel = [Vec2::ZERO; AGENTS];
    for _ in 0..TICKS {
        for i in 0..AGENTS {
            let to_goal = goal[i] - pos[i];
            let dist = to_goal.length();
            let preferred = if dist > 0.1 {
                (to_goal / dist) * (dist / DT).min(2.5)
            } else {
                Vec2::ZERO
            };
            let mut order: Vec<(u32, usize)> = (0..AGENTS)
                .filter(|&j| j != i)
                .map(|j| ((pos[j] - pos[i]).length_squared().to_bits(), j))
                .collect();
            order.sort_unstable();
            let neighbours: Vec<orca::Neighbour> = order
                .into_iter()
                .map(|(_, j)| orca::Neighbour {
                    position: pos[j],
                    velocity: vel[j],
                    radius: 0.45,
                    share: 0.5,
                    seed: (j as u64) + 1,
                })
                .collect();
            let agent = orca::Agent {
                position: pos[i],
                velocity: vel[i],
                radius: 0.45,
                wall_radius: 0.45,
                preferred,
                max_speed: 2.5,
                horizon: 2.0,
                obstacle_horizon: 1.5,
                seed: (i as u64) + 1,
            };
            next_vel[i] = orca::velocity(&agent, &walls, &neighbours, DT);
        }
        vel.copy_from_slice(&next_vel);
        for (p, v) in pos.iter_mut().zip(vel.iter()) {
            *p += *v * DT;
        }
    }
    for i in 0..AGENTS {
        put(&mut h, &[pos[i].x, pos[i].y, vel[i].x, vel[i].y]);
    }
    h.finish()
}

/// Deterministic `og-story` Yarn 3 `when:` branching, saliency policies, and
/// mid-conversation save/restore consistency digest.
pub fn story_hash() -> u64 {
    use og_story::yarn::saliency::Saliency;
    use og_story::{Library, Story, Val, Wait, yarn};

    const YARN_SRC: &str = "\
#og-profile:yarn-spinner-3.2.2
#og-name:gatehouse
title: Encounter
when: $has_key
when: $trust >= 2
---
<<declare $has_key = false>>
<<declare $trust = 0>>
<<declare $opened = false>>
The warden unlocks the inner gate immediately. #line:vip_open
-> Enter the vault #line:opt_vault
    <<set $opened = true>>
    The iron bolt slides clear. #line:vault_clear
-> Ask about the archive #line:opt_archive
    The archive lies past the bridge. #line:archive_hint
===
title: Encounter
when: $has_key
---
You have the key, though the warden watches closely. #line:key_only
<<set $trust = $trust + 2>>
===
title: Encounter
when: always
---
The gate stays shut until you earn passage. #line:fallback
<<set $has_key = true>>
<<set $trust = $trust + 1>>
===
";

    let dialogue = yarn::compile(YARN_SRC).expect("compile determinism Yarn dialogue");
    let mut lib = Library::default();
    lib.dialogues.insert("gatehouse".into(), Arc::new(dialogue));

    let mut h = StableHasher::new();

    for (policy_id, policy) in [
        (0u32, Saliency::BestLeastRecentlyViewed),
        (1u32, Saliency::ConditionalFirstWeighted),
    ] {
        h.write_u32(policy_id);
        let mut story = Story::new(Rng::new(0x5708_1000u32.wrapping_add(policy_id)));
        story.saliency = policy;

        // Pass 1: fallback branch sets $has_key = true, $trust = 1.
        let c1 = story
            .start(
                &lib,
                "gatehouse",
                BTreeMap::new(),
                BTreeMap::new(),
                Some("Encounter"),
            )
            .expect("start pass 1");
        while story.convs[&c1].wait == Wait::Line {
            story.advance(&lib, c1).expect("advance pass 1");
        }

        // Pass 2: key-only branch raises $trust to 3.
        let c2 = story
            .start(
                &lib,
                "gatehouse",
                BTreeMap::new(),
                BTreeMap::new(),
                Some("Encounter"),
            )
            .expect("start pass 2");
        while story.convs[&c2].wait == Wait::Line {
            story.advance(&lib, c2).expect("advance pass 2");
        }

        // Pass 3: VIP multi-when branch reaches choices; save mid-conversation,
        // restore into a second Story, and assert both diverge by zero bits.
        let c3 = story
            .start(
                &lib,
                "gatehouse",
                BTreeMap::new(),
                BTreeMap::new(),
                Some("Encounter"),
            )
            .expect("start pass 3");
        if story.convs[&c3].wait == Wait::Line {
            story.advance(&lib, c3).expect("advance to choices");
        }

        let mut saved = Vec::new();
        story.save(&mut saved);
        h.write_u32(saved.len() as u32);
        h.write(&saved);

        let mut restored = Story::load(&saved).expect("load saved story");
        if policy_id == 0 {
            assert_eq!(
                story.convs[&c3].wait,
                Wait::Choices,
                "BestLeastRecentlyViewed pass 3 must reach VIP choices"
            );
        }
        if story.convs[&c3].wait == Wait::Choices {
            let choice_idx = policy_id % 2;
            story.choose(&lib, c3, choice_idx).expect("choose original");
            restored
                .choose(&lib, c3, choice_idx)
                .expect("choose restored");
        }
        while story.convs[&c3].wait == Wait::Line {
            story.advance(&lib, c3).expect("advance original");
            restored.advance(&lib, c3).expect("advance restored");
        }

        let mut after_orig = Vec::new();
        let mut after_restored = Vec::new();
        story.save(&mut after_orig);
        restored.save(&mut after_restored);
        assert_eq!(
            after_orig, after_restored,
            "story save/restore diverged during lockstep continuation"
        );
        h.write_u32(after_orig.len() as u32);
        h.write(&after_orig);

        for cid in [c1, c2, c3] {
            let conv = &story.convs[&cid];
            h.write_str(&conv.node);
            h.write_u32(conv.history.len() as u32);
            for shown in &conv.history {
                h.write_str(&shown.node);
                h.write_str(&shown.key);
                h.write_u32(shown.seq);
            }
        }
        for (k, v) in &story.globals {
            h.write_str(k);
            match v {
                Val::Bool(b) => {
                    h.write_u32(1);
                    h.write_u32(u32::from(*b));
                }
                Val::Num(n) => {
                    h.write_u32(2);
                    h.write_u64(n.to_bits());
                }
                Val::Str(s) => {
                    h.write_u32(3);
                    h.write_str(s);
                }
            }
        }
    }

    h.finish()
}
