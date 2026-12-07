//! Origin Engine `og-play`: the mechanisms that span domains (`docs/design.md`
//! §2.1), such as a volume on a bone that hits colliders or the candidates
//! in range and in sight of an entity.
//!
//! A domain crate that depends on no other domain: it takes poses, shapes
//! and query answers as data through its own traits, and og-runtime's
//! `bind/play.rs` feeds it. It reports facts (a hit, a candidate) and never
//! decides what they mean. Its state is world state. Plain f32 arithmetic,
//! sqrt and og-core's deterministic transcendentals, in a fixed order, so
//! every host computes the same bits.
//!
//! | module | what it owns |
//! |---|---|
//! | [`shape`] | [`shape::Shape`], a volume's shape; [`shape::Pose`]; [`shape::Motion`], the screw between two poses |
//! | [`contact`] | [`contact::touch`]: whether two placed solids overlap, and where |
//! | [`hits`] | [`hits::Swings`]: hit volumes swept between ticks against hurt volumes and colliders, each target once a swing |
//! | [`candidates`] | [`candidates::candidates`]: what is in range and in a cone, nearest first |

pub mod candidates;
pub mod contact;
pub mod hits;
pub mod projectile;
pub mod shape;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hits::{Hurt, NoColliders, Swings, Volume};
    use crate::projectile::{AoeQuery, AoeShape, ProjectileSweep};
    use crate::shape::{Pose, Shape};
    use og_core::glam::{Quat, Vec3};
    use std::collections::BTreeSet;

    #[test]
    fn hit_volume_broad_phase_and_auto_swing_edge() {
        let mut swings = Swings::default();
        let hurts = vec![
            Hurt {
                entity: 100,
                owner: 10,
                team: 2,
                solid: Shape::Sphere { radius: 0.5 }
                    .place(&Pose::new(Vec3::new(0.0, 0.0, 0.0), Quat::IDENTITY)),
            },
            Hurt {
                entity: 200,
                owner: 20,
                team: 2,
                solid: Shape::Sphere { radius: 0.5 }
                    .place(&Pose::new(Vec3::new(50.0, 0.0, 0.0), Quat::IDENTITY)),
            },
        ];
        let mut vol = Volume {
            entity: 1,
            owner: 1,
            team: 1,
            swing: 0,
            active: true,
            auto_swing: true,
            shape: Shape::Sphere { radius: 0.5 },
            from: Some(Pose::new(Vec3::new(-2.0, 0.0, 0.0), Quat::IDENTITY)),
            to: Pose::new(Vec3::new(2.0, 0.0, 0.0), Quat::IDENTITY),
            colliders: 0,
        };
        // First activation hits owner 10 (swept across 0,0,0), prunes owner 20 at x=50.
        let hits1 = swings.step(&[vol], &hurts, &NoColliders);
        assert_eq!(hits1.len(), 1);
        assert_eq!(hits1[0].target, 10);

        // Staying active on the same swing must NOT hit owner 10 again.
        let hits2 = swings.step(&[vol], &hurts, &NoColliders);
        assert!(hits2.is_empty());

        // Deactivate then reactivate WITHOUT manually incrementing `swing`:
        // `auto_swing` auto-increments on false -> true edge!
        vol.active = false;
        assert!(swings.step(&[vol], &hurts, &NoColliders).is_empty());
        vol.active = true;
        let hits3 = swings.step(&[vol], &hurts, &NoColliders);
        assert_eq!(hits3.len(), 1);
        assert_eq!(hits3[0].target, 10);

        // Binary round-trip preserves swings + auto_state.
        let bytes = swings.to_bytes();
        let restored = Swings::from_bytes(&bytes).expect("valid swings bytes");
        assert_eq!(swings, restored);
    }

    #[test]
    fn explicit_swing_id_is_preserved_with_auto_swing() {
        let mut swings = Swings::default();
        let hurts = vec![Hurt {
            entity: 100,
            owner: 10,
            team: 2,
            solid: Shape::Sphere { radius: 0.5 }
                .place(&Pose::new(Vec3::new(0.0, 0.0, 0.0), Quat::IDENTITY)),
        }];
        let mut vol = Volume {
            entity: 1,
            owner: 42,
            team: 1,
            swing: 1,
            active: false,
            auto_swing: true,
            shape: Shape::Sphere { radius: 0.5 },
            from: None,
            to: Pose::new(Vec3::new(0.0, 0.0, 0.0), Quat::IDENTITY),
            colliders: 0,
        };
        assert!(swings.step(&[vol], &hurts, &NoColliders).is_empty());

        // Transitioning false -> true with an explicit non-zero swing preserves `Hit.swing == 1`.
        vol.active = true;
        let hits1 = swings.step(&[vol], &hurts, &NoColliders);
        assert_eq!(hits1.len(), 1);
        assert_eq!(hits1[0].swing, 1);

        // Staying on swing 1 must not double-hit.
        assert!(swings.step(&[vol], &hurts, &NoColliders).is_empty());

        // Advancing explicit swing to 2 strikes again with `Hit.swing == 2`.
        vol.swing = 2;
        let hits2 = swings.step(&[vol], &hurts, &NoColliders);
        assert_eq!(hits2.len(), 1);
        assert_eq!(hits2[0].swing, 2);
    }

    #[test]
    fn explicit_zero_then_one_swing_does_not_collide_with_auto_swing() {
        let mut swings = Swings::default();
        let hurts = vec![Hurt {
            entity: 100,
            owner: 10,
            team: 2,
            solid: Shape::Sphere { radius: 0.5 }
                .place(&Pose::new(Vec3::new(0.0, 0.0, 0.0), Quat::IDENTITY)),
        }];
        let mut vol = Volume {
            entity: 1,
            owner: 7,
            team: 1,
            swing: 0,
            active: true,
            auto_swing: true,
            shape: Shape::Sphere { radius: 0.5 },
            from: None,
            to: Pose::new(Vec3::new(0.0, 0.0, 0.0), Quat::IDENTITY),
            colliders: 0,
        };
        let hits0 = swings.step(&[vol], &hurts, &NoColliders);
        assert_eq!(hits0.len(), 1);
        assert_eq!(hits0[0].swing, 0);

        // Advancing explicit swing from 0 to 1 while continuously active must not collide.
        vol.swing = 1;
        let hits1 = swings.step(&[vol], &hurts, &NoColliders);
        assert_eq!(hits1.len(), 1);
        assert_eq!(hits1[0].swing, 1);

        vol.swing = 2;
        let hits2 = swings.step(&[vol], &hurts, &NoColliders);
        assert_eq!(hits2.len(), 1);
        assert_eq!(hits2[0].swing, 2);
    }

    #[test]
    fn projectile_sweep_and_aoe_query_and_candidates_limit() {
        let hurts = vec![
            Hurt {
                entity: 101,
                owner: 11,
                team: 2,
                solid: Shape::Sphere { radius: 0.5 }
                    .place(&Pose::new(Vec3::new(5.0, 0.0, 0.0), Quat::IDENTITY)),
            },
            Hurt {
                entity: 102,
                owner: 12,
                team: 2,
                solid: Shape::Sphere { radius: 0.5 }
                    .place(&Pose::new(Vec3::new(10.0, 0.0, 0.0), Quat::IDENTITY)),
            },
        ];
        let proj = ProjectileSweep {
            entity: 50,
            owner: 1,
            team: 1,
            position: Vec3::ZERO,
            velocity: Vec3::new(20.0, 0.0, 0.0),
            gravity: Vec3::ZERO,
            radius: 0.25,
            max_pierce: 1,
            pierced: 0,
            colliders: 0,
        };
        let res = proj.step(0.6, &hurts, &NoColliders, &BTreeSet::new());
        assert_eq!(res.hits.len(), 2);
        assert_eq!(res.hits[0].target, 11);
        assert_eq!(res.hits[1].target, 12);
        assert!(res.expired);

        let pts = vec![
            (1, Vec3::new(2.0, 0.0, 0.0)),
            (2, Vec3::new(4.0, 0.0, 0.0)),
            (3, Vec3::new(8.0, 0.0, 0.0)),
        ];
        let aoe = AoeQuery {
            origin: Vec3::ZERO,
            shape: AoeShape::Ring {
                inner_radius: 3.0,
                outer_radius: 6.0,
                half_height: 1.0,
            },
            limit: 0,
        };
        let ring_hits = aoe.query(&pts, None);
        assert_eq!(ring_hits.len(), 1);
        assert_eq!(ring_hits[0].entity, 2);

        let limited = candidates::candidates_limited(
            &candidates::Around {
                from: Vec3::ZERO,
                forward: Vec3::X,
                range: 10.0,
                cone: 0.0,
            },
            &pts,
            Some(&|e, _| e != 1),
            1,
        );
        assert_eq!(limited.len(), 1);
        assert_eq!(limited[0].entity, 2);
    }
}
