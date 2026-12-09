//! Origin Engine `og-play`: the mechanisms that span domains,
//! such as a volume on a bone that hits colliders or the candidates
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

pub mod attributes;
pub mod candidates;
pub mod contact;
pub mod facts;
pub mod hits;
pub mod shape;
pub mod smart_object;
pub mod surface;
pub mod tactics;
pub mod tags;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hits::{Hurt, NoColliders, Swings, Volume};
    use crate::shape::{Pose, Shape};
    use og_core::glam::{Quat, Vec3};

    #[test]
    fn hit_volume_broad_phase_and_auto_swing_edge() {
        let mut swings = Swings::default();
        let hurts = vec![
            Hurt {
                entity: 100,
                owner: 10,
                team: 2,
                zone: 0,
                multiplier: 1.0,
                solid: Shape::Sphere { radius: 0.5 }
                    .place(&Pose::new(Vec3::new(0.0, 0.0, 0.0), Quat::IDENTITY)),
            },
            Hurt {
                entity: 200,
                owner: 20,
                team: 2,
                zone: 0,
                multiplier: 1.0,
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
            zone: 0,
            multiplier: 1.0,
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
            zone: 0,
            multiplier: 1.0,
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
    fn candidates_limit_respects_filter_and_cap() {
        let pts = vec![
            (1, Vec3::new(2.0, 0.0, 0.0)),
            (2, Vec3::new(4.0, 0.0, 0.0)),
            (3, Vec3::new(8.0, 0.0, 0.0)),
        ];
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

    #[test]
    fn hit_zone_prefers_highest_multiplier_per_owner_per_swing() {
        let mut swings = Swings::default();
        let hurts = vec![
            Hurt {
                entity: 100,
                owner: 10,
                team: 2,
                zone: 0,
                multiplier: 1.0,
                solid: Shape::Sphere { radius: 1.0 }
                    .place(&Pose::new(Vec3::new(0.0, 0.0, 0.0), Quat::IDENTITY)),
            },
            Hurt {
                entity: 101,
                owner: 10,
                team: 2,
                zone: 1,
                multiplier: 2.5,
                solid: Shape::Sphere { radius: 0.5 }
                    .place(&Pose::new(Vec3::new(0.2, 0.0, 0.0), Quat::IDENTITY)),
            },
        ];
        let vol = Volume {
            entity: 1,
            owner: 1,
            team: 1,
            swing: 1,
            active: true,
            auto_swing: false,
            shape: Shape::Sphere { radius: 0.5 },
            from: Some(Pose::new(Vec3::new(-2.0, 0.0, 0.0), Quat::IDENTITY)),
            to: Pose::new(Vec3::new(2.0, 0.0, 0.0), Quat::IDENTITY),
            colliders: 0,
        };
        let hits = swings.step(&[vol], &hurts, &NoColliders);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].hurt, 101);
        assert_eq!(hits[0].zone, 1);
        assert_eq!(hits[0].multiplier, 2.5);
    }

    #[test]
    fn tags_attributes_smart_objects_tactics_surface_and_facts_roundtrip() {
        use og_core::bytes::{ByteReader, ByteWriter};

        // 1. Hierarchical ref-counted tags
        let mut tags = tags::TagStore::default();
        assert_eq!(tags.add(1, "State.Combat.Stunned"), 1);
        assert_eq!(tags.add(1, "State.Combat.Stunned"), 2);
        assert!(tags.has(1, "State"));
        assert!(tags.has(1, "State.Combat"));
        assert!(tags.has(1, "State.Combat.Stunned"));
        assert!(!tags.has(1, "State.Com"));
        assert_eq!(tags.remove(1, "State.Combat.Stunned"), 1);
        assert!(tags.has(1, "State.Combat"));
        assert_eq!(tags.remove(1, "State.Combat.Stunned"), 0);
        assert!(!tags.has(1, "State"));

        // 2. Attributes & timed modifiers
        let mut attrs = attributes::AttributeStore::default();
        attrs.define(1, "stamina", 100.0, 0.0, 500.0);
        attrs.add_modifier(1, "stamina", 99, attributes::AttrModifierOp::Add, 20.0, 2);
        attrs.add_modifier(
            1,
            "stamina",
            100,
            attributes::AttrModifierOp::Percent,
            0.5,
            0,
        );
        // (100 + 20) * 1.5 = 180
        assert!((attrs.value(1, "stamina").unwrap() - 180.0).abs() < 1e-4);
        assert!(attrs.spend(1, "stamina", 40.0));
        assert!((attrs.current(1, "stamina").unwrap() - 60.0).abs() < 1e-4);
        attrs.tick();
        attrs.tick(); // timed +20 expires -> 100 * 1.5 = 150
        assert!((attrs.value(1, "stamina").unwrap() - 150.0).abs() < 1e-4);

        // 3. Smart objects
        tags.add(7, "Role.Blacksmith");
        let mut smart = smart_object::SmartObjectStore::default();
        smart.register(
            50,
            smart_object::SmartObject {
                tag: "Affordance.Forge".into(),
                slots: vec![smart_object::SmartSlot {
                    offset: Vec3::new(1.0, 0.0, 0.0),
                    forward: Vec3::Z,
                    required_tags: vec!["Role.Blacksmith".into()],
                    blocked_tags: vec!["State.Stunned".into()],
                    claimed_by: 0,
                    remaining_ticks: 0,
                }],
            },
        );
        assert_eq!(smart.claim(50, 8, None, 10, &tags), None); // lacks Role.Blacksmith
        assert_eq!(smart.claim(50, 7, None, 2, &tags), Some(0));
        smart.tick();
        smart.tick(); // claim expires
        assert_eq!(
            smart
                .find_available(Vec3::ZERO, 5.0, "Affordance", 7, &tags, |_| Some(
                    Vec3::ZERO
                ))
                .len(),
            1
        );

        // 4. EQS & Attack Tickets
        let eqs = tactics::run_eqs(
            &tactics::EqsQuery {
                origin: Vec3::ZERO,
                target: Vec3::ZERO,
                target_forward: Vec3::Z,
                generator: tactics::EqsGenerator::Ring {
                    inner_radius: 2.0,
                    outer_radius: 4.0,
                    rings: 2,
                    points_per_ring: 8,
                },
                ideal_distance: 3.0,
                distance_weight: 1.0,
                facing_weight: -2.0, // prefer behind target (-Z)
                require_los: false,
                require_nav: false,
                limit: 3,
            },
            Some,
            |_, _| true,
        );
        assert_eq!(eqs.len(), 3);
        assert!(eqs[0].position.z < 0.0);

        let mut pool = tactics::TicketPool::default();
        assert!(pool.request(10, 1, 2, 1, 5));
        assert!(pool.request(10, 2, 2, 1, 5));
        assert!(!pool.request(10, 3, 2, 1, 5)); // budget 2 exhausted
        assert!(pool.release(10, 1));
        assert!(pool.request(10, 3, 2, 1, 5));

        // 5. Surface Matrix
        let mut surfaces = surface::SurfaceMatrix::default();
        surfaces.define(
            3,
            1,
            surface::SurfaceResponse {
                vfx: "fx/sparks".into(),
                sound: "sfx/metal_hit".into(),
                decal: "decals/scratch".into(),
                loudness: 0.9,
            },
        );
        assert_eq!(surfaces.resolve(3, 1).unwrap().sound, "sfx/metal_hit");

        // 6. WorldFacts + Valve-style specificity ResponseRules
        let mut facts = facts::WorldFacts::default();
        facts.set(0, "weather", facts::FactValue::Text("rain".into()));
        facts.set(7, "hp", facts::FactValue::Num(15.0));
        facts.add_rule(facts::ResponseRule {
            id: "generic".into(),
            concept: "bark_hurt".into(),
            priority: 10,
            criteria: vec![facts::Criterion {
                key: "hp".into(),
                op: facts::CriterionOp::Max,
                value: facts::FactValue::Num(50.0),
            }],
            response: "ouch".into(),
        });
        facts.add_rule(facts::ResponseRule {
            id: "specific".into(),
            concept: "bark_hurt".into(),
            priority: 1,
            criteria: vec![
                facts::Criterion {
                    key: "hp".into(),
                    op: facts::CriterionOp::Max,
                    value: facts::FactValue::Num(20.0),
                },
                facts::Criterion {
                    key: "weather".into(),
                    op: facts::CriterionOp::Eq,
                    value: facts::FactValue::Text("rain".into()),
                },
            ],
            response: "bleeding_in_rain".into(),
        });
        // 2 criteria beats 1 criterion even with lower priority.
        assert_eq!(
            facts.match_rule(7, "bark_hurt").unwrap().response,
            "bleeding_in_rain"
        );

        // Binary roundtrips
        let mut buf = Vec::new();
        {
            let mut w = ByteWriter::new(&mut buf);
            tags.encode(&mut w);
            attrs.encode(&mut w);
            smart.encode(&mut w);
            pool.encode(&mut w);
            surfaces.encode(&mut w);
            facts.encode(&mut w);
        }
        let mut r = ByteReader::new(&buf, "play");
        assert_eq!(tags::TagStore::decode(&mut r).unwrap(), tags);
        assert_eq!(attributes::AttributeStore::decode(&mut r).unwrap(), attrs);
        assert_eq!(
            smart_object::SmartObjectStore::decode(&mut r).unwrap(),
            smart
        );
        assert_eq!(tactics::TicketPool::decode(&mut r).unwrap(), pool);
        assert_eq!(surface::SurfaceMatrix::decode(&mut r).unwrap(), surfaces);
        assert_eq!(facts::WorldFacts::decode(&mut r).unwrap(), facts);
        r.finish().unwrap();
    }
}
