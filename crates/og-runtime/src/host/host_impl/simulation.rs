//! Simulation's bindings (PhysicsApi, DestructionApi, NavApi, AiApi, TilemapApi,
//! VoxelsApi).
//! Expanded for a host by [`crate::host_bindings!`].

#[doc(hidden)]
#[macro_export]
macro_rules! __og_host_bindings_simulation {
    ($host:ty) => {
        impl $crate::host_impl::api::PhysicsApi for $host {
            fn og_physics_fabric(&self, world: u32, kind: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_fabric(world, kind))
            }
            fn og_physics_rope_points(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_rope_points(world, entity))
            }
            fn og_physics_cloth_points(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_cloth_points(world, entity))
            }
            fn og_physics_soft_body_points(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_soft_body_points(
                    world, entity,
                ))
            }

            fn og_physics_garment_points(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_garment_points(
                    world, entity,
                ))
            }
            fn og_physics_fluid_overlaps(
                &self,
                world: u32,
                entity: f64,
                min: Self::Bytes,
                max: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_fluid_overlaps(
                    world, entity, &min, &max,
                ))
            }
            fn og_physics_fluid_particles(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_fluid_particles(
                    world, entity,
                ))
            }
            fn og_physics_fluid3d_particles(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_fluid3d_particles(
                    world, entity,
                ))
            }
            fn og_physics_water(&self, world: u32, point: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_water(world, &point))
            }
            fn og_physics_breaking_water(
                &self,
                world: u32,
                point: Self::Bytes,
                radius: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_breaking_water(
                    world, &point, radius,
                ))
            }
            fn og_physics_water_height(
                &self,
                world: u32,
                entity: f64,
                x: f64,
                z: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_water_height(
                    world, entity, x, z,
                ))
            }
            fn og_physics_vehicle_wheels(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_vehicle_wheels(
                    world, entity,
                ))
            }
            fn og_physics_sunk(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_sunk(world, entity))
            }
            fn og_physics_pressed(&self, world: u32, point: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_pressed(world, &point))
            }
            fn og_physics_lay_track(
                &self,
                world: u32,
                ground: f64,
                track: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_lay_track(
                    world,
                    ground,
                    track.as_deref(),
                ))
            }
            fn og_physics_resize_character(
                &self,
                world: u32,
                entity: f64,
                height: f64,
                radius: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_resize_character(
                    world, entity, height, radius,
                ))
            }
            fn og_physics_apply_force(
                &self,
                world: u32,
                entity: f64,
                force: Self::Bytes,
                point: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_apply_force(
                    world,
                    entity,
                    &force,
                    point.as_deref(),
                ))
            }
            fn og_physics_apply_impulse(
                &self,
                world: u32,
                entity: f64,
                impulse: Self::Bytes,
                point: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_apply_impulse(
                    world,
                    entity,
                    &impulse,
                    point.as_deref(),
                ))
            }
            fn og_physics_apply_torque(
                &self,
                world: u32,
                entity: f64,
                torque: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_apply_torque(
                    world, entity, &torque,
                ))
            }
            fn og_physics_apply_torque_impulse(
                &self,
                world: u32,
                entity: f64,
                torque: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_apply_torque_impulse(
                    world, entity, &torque,
                ))
            }
            fn og_physics_ragdoll_rig_from_skeleton(
                &self,
                world: u32,
                skeleton: f64,
                bones: Self::Bytes,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_ragdoll_rig_from_skeleton(
                    world,
                    skeleton,
                    &bones,
                    desc.as_deref(),
                ))
            }
            fn og_physics_apply_ragdoll_impulse(
                &self,
                world: u32,
                entity: f64,
                bone_index: u32,
                impulse: Self::Bytes,
                point: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_apply_ragdoll_impulse(
                    world, entity, bone_index, &impulse, &point,
                ))
            }
            fn og_physics_set_ragdoll_rig(
                &self,
                world: u32,
                entity: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_set_ragdoll_rig(
                    world,
                    entity,
                    desc.as_deref(),
                ))
            }
            fn og_physics_ragdoll_pose(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_ragdoll_pose(world, entity))
            }
            fn og_physics_stats(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_stats(world))
            }
            fn og_physics_cast_ray(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_raycast(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_physics_cast_rays(&self, world: u32, rays: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_raycasts(world, &rays))
            }
            fn og_physics_cast_ray_all(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_raycast_all(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_physics_project_point(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_project_point(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_physics_cast_motion(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_cast_motion(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_physics_pid_correction(
                &self,
                world: u32,
                entity: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_pid_correction(
                    world,
                    entity,
                    desc.as_deref(),
                ))
            }
            fn og_physics_cast_shape(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_shape_cast(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_physics_cast_shapes(&self, world: u32, casts: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_shape_casts(world, &casts))
            }
            fn og_physics_cast_shape_all(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_shape_cast_all(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_physics_overlap(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_overlap(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_physics_overlap_point(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_overlap_point(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_physics_contacts(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_contacts(world, entity))
            }
            fn og_physics_mass_properties(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_mass_properties(
                    world, entity,
                ))
            }
            fn og_physics_velocity_at_point(
                &self,
                world: u32,
                entity: f64,
                point: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_velocity_at_point(
                    world, entity, &point,
                ))
            }
            fn og_physics_sensor_contents(&self, world: u32, sensor: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::host_impl::og_physics_sensor_contents(
                    world, sensor,
                ))
            }
            fn og_physics_set_mesh(
                &self,
                world: u32,
                mesh: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_physics_set_mesh(
                    world,
                    mesh,
                    desc.as_deref(),
                ))
            }
        }

        impl $crate::host_impl::api::PlayApi for $host {
            fn og_play_candidates(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_candidates(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_play_entities_with(&self, world: u32, component: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_entities_with(
                    world, component,
                ))
            }
            fn og_play_tag_add(&self, world: u32, entity: f64, tag: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_tag_add(world, entity, tag))
            }
            fn og_play_tag_remove(&self, world: u32, entity: f64, tag: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_tag_remove(world, entity, tag))
            }
            fn og_play_tag_has(&self, world: u32, entity: f64, tag: String) -> bool {
                $crate::og_play_tag_has(world, entity, tag)
            }
            fn og_play_tag_has_all(&self, world: u32, entity: f64, tags: Self::Bytes) -> bool {
                $crate::og_play_tag_has_all(world, entity, &tags)
            }
            fn og_play_tag_has_any(&self, world: u32, entity: f64, tags: Self::Bytes) -> bool {
                $crate::og_play_tag_has_any(world, entity, &tags)
            }
            fn og_play_tags(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_play_tags(world, entity))
            }
            fn og_play_attr_define(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_attr_define(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_play_attr_get(&self, world: u32, entity: f64, name: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_play_attr_get(world, entity, name))
            }
            fn og_play_attr_current(&self, world: u32, entity: f64, name: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_play_attr_current(
                    world, entity, name,
                ))
            }
            fn og_play_attr_base(&self, world: u32, entity: f64, name: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_play_attr_base(world, entity, name))
            }
            fn og_play_attr_set_base(
                &self,
                world: u32,
                entity: f64,
                name: String,
                base: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_attr_set_base(
                    world, entity, name, base,
                ))
            }
            fn og_play_attr_spend(
                &self,
                world: u32,
                entity: f64,
                name: String,
                cost: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_attr_spend(
                    world, entity, name, cost,
                ))
            }
            fn og_play_attr_restore(
                &self,
                world: u32,
                entity: f64,
                name: String,
                amount: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_attr_restore(
                    world, entity, name, amount,
                ))
            }
            fn og_play_attr_add_modifier(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_attr_add_modifier(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_play_attr_remove_modifier(
                &self,
                world: u32,
                entity: f64,
                name: String,
                source: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_attr_remove_modifier(
                    world, entity, name, source,
                ))
            }
            fn og_play_smart_register(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_smart_register(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_play_smart_unregister(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_smart_unregister(
                    world, entity,
                ))
            }
            fn og_play_smart_claim(
                &self,
                world: u32,
                object: f64,
                user: f64,
                slot: i32,
                duration_ticks: u32,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_smart_claim(
                    world,
                    object,
                    user,
                    slot,
                    duration_ticks,
                ))
            }
            fn og_play_smart_release(&self, world: u32, object: f64, user: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_smart_release(
                    world, object, user,
                ))
            }
            fn og_play_smart_find(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_smart_find(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_play_eqs_query(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_eqs_query(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_play_ticket_request(
                &self,
                world: u32,
                target: f64,
                attacker: f64,
                budget: u32,
                weight: u32,
                ttl_ticks: u32,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_ticket_request(
                    world, target, attacker, budget, weight, ttl_ticks,
                ))
            }
            fn og_play_ticket_release(
                &self,
                world: u32,
                target: f64,
                attacker: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_ticket_release(
                    world, target, attacker,
                ))
            }
            fn og_play_fact_set(
                &self,
                world: u32,
                scope: f64,
                key: String,
                value: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_fact_set(
                    world, scope, key, &value,
                ))
            }
            fn og_play_fact_get(&self, world: u32, scope: f64, key: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_play_fact_get(world, scope, key))
            }
            fn og_play_fact_remove(&self, world: u32, scope: f64, key: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_fact_remove(world, scope, key))
            }
            fn og_play_rule_add(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_play_rule_add(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_play_rule_match(&self, world: u32, scope: f64, concept: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_play_rule_match(
                    world, scope, concept,
                ))
            }
        }

        impl $crate::host_impl::api::MindApi for $host {
            fn og_mind_remember(
                &self,
                world: u32,
                entity: f64,
                tag: String,
                text: String,
                importance: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_mind_remember(
                    world,
                    entity,
                    tag,
                    text,
                    importance as f32,
                ))
            }
            fn og_mind_recall(&self, world: u32, entity: f64, limit: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_mind_recall(world, entity, limit))
            }
            fn og_mind_forget(&self, world: u32, entity: f64) {
                $crate::og_mind_forget(world, entity)
            }
            fn og_mind_context(
                &self,
                world: u32,
                entity: f64,
                radius: f64,
                max_memories: u32,
            ) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_mind_context(
                    world,
                    entity,
                    radius as f32,
                    max_memories,
                ))
            }
            fn og_mind_request(
                &self,
                world: u32,
                entity: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_mind_request(
                    world,
                    entity,
                    desc.as_deref(),
                ))
            }
            fn og_mind_dispatch_action(
                &self,
                world: u32,
                entity: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_mind_dispatch_action(
                    world,
                    entity,
                    desc.as_deref(),
                ))
            }
        }

        impl $crate::host_impl::api::DestructionApi for $host {
            fn og_destruction_damage(
                &self,
                world: u32,
                entity: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_destruction_damage(
                    world,
                    entity,
                    desc.as_deref(),
                ))
            }
            fn og_destruction_explode(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_destruction_explode(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_destruction_fracture(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_destruction_fracture(world, entity))
            }
            fn og_destruction_info(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_destruction_info(world, entity))
            }
            fn og_destruction_material(&self, world: u32, kind: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_destruction_material(world, kind))
            }
            fn og_destruction_capabilities(&self, world: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_destruction_capabilities(world))
            }
            fn og_destruction_carve2d(
                &self,
                world: u32,
                entity: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_destruction_carve2d(
                    world,
                    entity,
                    desc.as_deref(),
                ))
            }
            fn og_destruction_fill2d(
                &self,
                world: u32,
                entity: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_destruction_fill2d(
                    world,
                    entity,
                    desc.as_deref(),
                ))
            }
            fn og_destruction_explode2d(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_destruction_explode2d(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_destruction_fracture2d(
                &self,
                world: u32,
                entity: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_destruction_fracture2d(
                    world,
                    entity,
                    desc.as_deref(),
                ))
            }
            fn og_destruction_cell2d(
                &self,
                world: u32,
                entity: f64,
                point: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_destruction_cell2d(
                    world, entity, &point,
                ))
            }
        }

        impl $crate::host_impl::api::TownApi for $host {
            fn og_town_open(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_town_open(world, desc.as_deref()))
            }
            fn og_town_close(&self, world: u32, town: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_town_close(world, town))
            }
            fn og_town_residents(
                &self,
                world: u32,
                town: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_town_residents(
                    world,
                    town,
                    desc.as_deref(),
                ))
            }
        }

        impl $crate::host_impl::api::TrafficApi for $host {
            fn og_traffic_roads(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_traffic_roads(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_traffic_destroy(&self, world: u32, roads: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_traffic_destroy(world, roads))
            }
            fn og_traffic_starts(
                &self,
                world: u32,
                roads: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_traffic_starts(
                    world,
                    roads,
                    desc.as_deref(),
                ))
            }
        }

        impl $crate::host_impl::api::NavApi for $host {
            fn og_nav_grid(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_grid(world, desc.as_deref()))
            }
            fn og_nav_grid_from_tilemap(
                &self,
                world: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_grid_from_tilemap(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_nav_from_voxels(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_from_voxels(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_nav_set_cost(
                &self,
                world: u32,
                grid: f64,
                x: u32,
                y: u32,
                cost: u32,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_set_cost(
                    world, grid, x, y, cost,
                ))
            }
            fn og_nav_cell_at(&self, world: u32, grid: f64, point: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_nav_cell_at(world, grid, &point))
            }
            fn og_nav_find_path(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_find_path(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_nav_flow_field(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_flow_field(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_nav_destroy(&self, world: u32, nav: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_destroy(world, nav))
            }
            fn og_nav_set_flow_targets(
                &self,
                world: u32,
                field: f64,
                targets: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_set_flow_targets(
                    world, field, &targets,
                ))
            }
            fn og_nav_flow_cost_at(
                &self,
                world: u32,
                field: f64,
                point: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_flow_cost_at(
                    world, field, &point,
                ))
            }
            fn og_nav_flow_at(&self, world: u32, field: f64, point: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_nav_flow_at(world, field, &point))
            }
            fn og_nav_load(
                &self,
                world: u32,
                path: String,
                profile: Option<String>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_load(world, path, profile))
            }
            fn og_nav_profiles(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_profiles(world, path))
            }
            fn og_nav_load_for_radius(&self, world: u32, path: String, radius: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_load_for_radius(
                    world,
                    path,
                    radius as f32,
                ))
            }
            fn og_nav_build(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_build(world, desc.as_deref()))
            }
            fn og_nav_set_obstacle(
                &self,
                world: u32,
                mesh: f64,
                id: u32,
                obstacle: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_set_obstacle(
                    world,
                    mesh,
                    id,
                    obstacle.as_deref(),
                ))
            }
            fn og_nav_carve(
                &self,
                world: u32,
                mesh: f64,
                id: u32,
                shape: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_carve(
                    world,
                    mesh,
                    id,
                    shape.as_deref(),
                ))
            }
            fn og_nav_carve_colliders(
                &self,
                world: u32,
                mesh: f64,
                first_id: u32,
                capacity: u32,
                colliders: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_carve_colliders(
                    world,
                    mesh,
                    first_id,
                    capacity,
                    colliders.as_deref(),
                ))
            }
            fn og_nav_set_area(
                &self,
                world: u32,
                mesh: f64,
                id: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_set_area(
                    world,
                    mesh,
                    id,
                    desc.as_deref(),
                ))
            }
            fn og_nav_set_link(
                &self,
                world: u32,
                mesh: f64,
                id: u32,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_set_link(
                    world,
                    mesh,
                    id,
                    desc.as_deref(),
                ))
            }
            fn og_nav_set_link_open(
                &self,
                world: u32,
                mesh: f64,
                id: u32,
                open: bool,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_set_link_open(
                    world, mesh, id, open,
                ))
            }
            fn og_nav_same_mesh(&self, world: u32, a: f64, b: f64) -> bool {
                $crate::og_nav_same_mesh(world, a, b)
            }
            fn og_nav_finish_link(&self, world: u32, entity: f64) -> bool {
                $crate::og_nav_finish_link(world, entity)
            }
            fn og_nav_cancel_link(&self, world: u32, entity: f64) -> bool {
                $crate::og_nav_cancel_link(world, entity)
            }
            fn og_nav_nearest(
                &self,
                world: u32,
                mesh: f64,
                point: Self::Bytes,
                extent: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_nav_nearest(
                    world,
                    mesh,
                    &point,
                    extent.as_deref(),
                ))
            }
            fn og_nav_raycast(
                &self,
                world: u32,
                mesh: f64,
                from: Self::Bytes,
                to: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_nav_raycast(world, mesh, &from, &to))
            }
            fn og_nav_random_point(&self, world: u32, mesh: f64, seed: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_nav_random_point(world, mesh, seed))
            }
            fn og_nav_remove_tile(&self, world: u32, mesh: f64, tx: u32, tz: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_remove_tile(
                    world, mesh, tx, tz,
                ))
            }
            fn og_nav_bake_triangles(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_bake_triangles(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_nav_rebuild_tile(
                &self,
                world: u32,
                mesh: f64,
                tx: u32,
                tz: u32,
                positions: Self::Bytes,
                indices: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_nav_rebuild_tile(
                    world, mesh, tx, tz, &positions, &indices,
                ))
            }
            fn og_nav_path_of(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_nav_path_of(world, entity))
            }
        }

        impl $crate::host_impl::api::AiApi for $host {
            fn og_ai_load(&self, world: u32, path: String) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_ai_load(world, path))
            }
            fn og_ai_create(&self, world: u32, definition: Self::Bytes) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_ai_create(world, &definition))
            }
            fn og_ai_get(&self, world: u32, entity: f64, key: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_ai_get(world, entity, key))
            }
            fn og_ai_set(
                &self,
                world: u32,
                entity: f64,
                key: String,
                value: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_ai_set(world, entity, key, &value))
            }
            fn og_ai_noise(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_ai_noise(world, desc.as_deref()))
            }
            fn og_ai_restart(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_ai_restart(world, entity))
            }

            fn og_ai_finish(
                &self,
                world: u32,
                entity: f64,
                success: bool,
                action: Option<String>,
            ) -> bool {
                $crate::og_ai_finish(world, entity, success, action)
            }
            fn og_ai_describe(&self, world: u32, entity: f64) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_ai_describe(world, entity))
            }
            fn og_ai_threat_add(
                &self,
                world: u32,
                agent: f64,
                target: f64,
                amount: f64,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_ai_threat_add(
                    world, agent, target, amount,
                ))
            }
            fn og_ai_threat_top(&self, world: u32, agent: f64) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_ai_threat_top(world, agent))
            }
            fn og_ai_threat_clear(&self, world: u32, agent: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_ai_threat_clear(world, agent))
            }
            fn og_ai_squad_set(
                &self,
                world: u32,
                squad: u32,
                key: String,
                value: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_ai_squad_set(
                    world, squad, key, &value,
                ))
            }
            fn og_ai_squad_get(&self, world: u32, squad: u32, key: String) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_ai_squad_get(world, squad, key))
            }
            fn og_ai_squad_clear(&self, world: u32, squad: u32) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_ai_squad_clear(world, squad))
            }
        }

        impl $crate::host_impl::api::TilemapApi for $host {
            fn og_tilemap_set_tile(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_tilemap_set_tile(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_tilemap_fill(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_tilemap_fill(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_tilemap_create(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_tilemap_create(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_tilemap_destroy(&self, world: u32, map: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_tilemap_destroy(world, map))
            }
            fn og_tilemap_resize(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_tilemap_resize(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_tilemap_neighbours(&self, world: u32, map: f64, x: u32, y: u32) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_tilemap_neighbours(world, map, x, y))
            }
            fn og_tilemap_get_tile(
                &self,
                world: u32,
                entity: f64,
                layer: String,
                x: u32,
                y: u32,
            ) -> i32 {
                $crate::og_tilemap_get_tile(world, entity, layer, x, y)
            }
            fn og_tilemap_cell_at(
                &self,
                world: u32,
                entity: f64,
                point: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_tilemap_cell_at(
                    world, entity, &point,
                ))
            }
            fn og_tilemap_cell_center(
                &self,
                world: u32,
                entity: f64,
                x: u32,
                y: u32,
            ) -> Self::Bytes {
                $crate::host_impl::value::<Self, _>($crate::og_tilemap_cell_center(
                    world, entity, x, y,
                ))
            }
        }

        impl $crate::host_impl::api::VoxelsApi for $host {
            fn og_voxels_create(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_voxels_create(
                    world,
                    desc.as_deref(),
                ))
            }
            fn og_voxels_set(
                &self,
                world: u32,
                grid: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_voxels_set(
                    world,
                    grid,
                    desc.as_deref(),
                ))
            }
            fn og_voxels_fill(
                &self,
                world: u32,
                grid: f64,
                desc: Option<Self::Bytes>,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_voxels_fill(
                    world,
                    grid,
                    desc.as_deref(),
                ))
            }
            fn og_voxels_get(&self, world: u32, grid: f64, x: i32, y: i32, z: i32) -> u32 {
                $crate::og_voxels_get(world, grid, x, y, z)
            }
            fn og_voxels_cell_at(
                &self,
                world: u32,
                entity: f64,
                point: Self::Bytes,
            ) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_voxels_cell_at(
                    world, entity, &point,
                ))
            }
            fn og_voxels_destroy(&self, world: u32, grid: f64) -> Self::Bytes {
                $crate::host_impl::answer::<Self, _>($crate::og_voxels_destroy(world, grid))
            }
        }
    };
}
